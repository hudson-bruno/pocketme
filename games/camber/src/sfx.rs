//! What CAMBER sounds like: the console plays it ([`game_kit::sound`]);
//! this module tells it what to play once a call.
//!
//! * The bank ([`crate::bank`]): the one of the song wanted, ZENITH or
//!   ACID THRONE ([`Tune::of_track`]: the race's track, or on the title
//!   the track the menu shows). It is handed over once when the wanted
//!   song changes (a new bank stops all the old one played, so the
//!   engine, the riser and the song are started again after it); in
//!   the other calls [`game_kit::sound::Sound::bank`] costs nothing.
//!   The bank is handed before this call's effects are written, and the
//!   console takes a call's bank before its commands, so the menu click
//!   of the TRACK change that swapped it still sounds.
//! * The engine: three held tones on voices 0..2 (the growl, the turbine
//!   and the wind) that follow the player's speed, boost and flight, from
//!   the count to the results; the dive's riser on voice 3 while a dive
//!   charges, brighter while letting go pays the bonus.
//! * The effects [`App`] queued in this call (menus, count, boosts,
//!   slings, walls, landings, laps), on voices 4..7 in turn.
//! * The song: from its count-in with each race (the count-in lasts the
//!   three seconds of the count), from its hook ([`Tune::hook`]) on the
//!   title and again when TRACK changes to a track with the other song,
//!   quieter while the race is paused.
//!
//! The AUDIO option ([`crate::app::Audio`]) leaves out the effects and
//! the engine, the music, or both.

use game_kit::Ctx;
use game_kit::sound::Sound;

use crate::app::{App, Scene};
use crate::bank::{CHARGE, ENGINE, Tune, WHINE, WIND};
use crate::race::{BOOST_TICKS, CHAIN_MAX, DIVE_CHARGE_MAX, Phase, Ship};

/// The engine's voices, the riser's and the first of the effects'.
const V_ENGINE: u8 = 0;
const V_WHINE: u8 = 1;
const V_WIND: u8 = 2;
const V_RISER: u8 = 3;
const V_FX: u8 = 4;
/// How many effects can sound at once (voices `V_FX..GAME_VOICES`).
const FX_VOICES: usize = (game_kit::api::sound::GAME_VOICES - V_FX) as usize;
/// The engine's ramps (a little over a picture at 30 a second).
const RAMP_MS: u16 = 40;
/// Song volumes: in a race (under the engine), on the title, paused.
const MUSIC_RACE: u8 = 150;
const MUSIC_TITLE: u8 = 170;
const MUSIC_PAUSED: u8 = 60;

/// Which song part plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Music {
    None,
    Title,
    /// The race with this [`App::starts`].
    Race(u32),
}

/// What the console was last told (so only changes are sent).
pub struct Mixer {
    engine: bool,
    riser: bool,
    /// Growl pitch, cutoff and volume, turbine cutoff and volume, wind
    /// volume and cutoff, riser pitch, riser cutoff.
    last: [i16; 9],
    music: Music,
    /// The bank the console was handed (None: none yet, or the console
    /// made no sound in the last call).
    tune: Option<Tune>,
    /// The song's volume as last set.
    music_vol: u8,
    /// The next effect's voice (`V_FX..GAME_VOICES`).
    next: u8,
}

impl Mixer {
    pub const fn new() -> Mixer {
        Mixer {
            engine: false,
            riser: false,
            last: [i16::MIN; 9],
            music: Music::None,
            tune: None,
            music_vol: 0,
            next: V_FX,
        }
    }

    /// One call's sound. Drains [`App::take_sound`] even when nothing is
    /// heard.
    pub fn update(&mut self, ctx: &mut Ctx, app: &mut App) {
        let mut s = ctx.sound();
        if !s.on() {
            while app.take_sound().is_some() {}
            self.tune = None;
            return;
        }
        let tune = Tune::of_track(app.theme());
        if self.tune != Some(tune) {
            // A new bank: the console stops everything the old one
            // played, so all of it starts again from here.
            s.bank_switch(tune.bank());
            self.tune = Some(tune);
            self.engine = false;
            self.riser = false;
            self.music = Music::None;
            self.music_vol = 0;
        } else {
            s.bank(tune.bank());
        }
        let audio = app.opts.audio;
        // Only the last effects of a frame, one per effect voice: more
        // would only replace each other there, and use up the frame's
        // command list the engine and the music need (a pad and a top
        // sling in one frame queue seven).
        let mut got = [(0, 0); FX_VOICES];
        let mut k = 0;
        while let Some(e) = app.take_sound() {
            got[k % FX_VOICES] = e;
            k += 1;
        }
        if audio.fx() {
            for i in k.saturating_sub(FX_VOICES)..k {
                let (n, pitch) = got[i % FX_VOICES];
                s.sfx_on(self.next, n, 0, pitch);
                self.next = if self.next + 1 >= game_kit::api::sound::GAME_VOICES {
                    V_FX
                } else {
                    self.next + 1
                };
            }
        }
        self.engine(&mut s, app, audio.fx());
        self.music(&mut s, app, audio.music(), tune);
    }

    /// The song whose bank the console was handed last.
    pub fn tune(&self) -> Option<Tune> {
        self.tune
    }

    fn engine(&mut self, s: &mut Sound, app: &App, on: bool) {
        let race = &app.race;
        let want = on && app.scene == Scene::Race && app.pause.is_none() && !app.results();
        if !want {
            if self.engine {
                s.stop(V_ENGINE);
                s.stop(V_WHINE);
                s.stop(V_WIND);
                self.engine = false;
            }
            if self.riser {
                s.stop(V_RISER);
                self.riser = false;
            }
            return;
        }
        let sh = &race.ships[0];
        // A fresh start sets its levels at once (no swell from full).
        let fresh = !self.engine;
        if fresh {
            s.tone(V_ENGINE, ENGINE, 28 * 256, 0);
            s.tone(V_WHINE, WHINE, NOISE_PITCH, 0);
            s.tone(V_WIND, WIND, NOISE_PITCH, 0);
            self.engine = true;
            self.last = [i16::MIN; 9];
        }
        let gone = sh.fall > 0 || sh.out != 0;
        let m = engine_mix(EngineIn {
            f: speed_share(sh.vf, race.class.top()),
            push: push(sh),
            air: sh.fly > 0 && !gone,
            gone,
        });
        let ms = if fresh { 0 } else { m.ms };
        let b = |v: i32| v.clamp(1, 255) as u8;
        if self.moved(0, m.growl, 16) {
            s.pitch(V_ENGINE, m.growl as i16, ms);
        }
        if self.moved(1, m.growl_cut, 2) {
            s.cutoff(V_ENGINE, b(m.growl_cut), ms);
        }
        if self.moved(2, m.growl_vol, 3) {
            s.volume(V_ENGINE, b(m.growl_vol), ms);
        }
        if self.moved(3, m.turbine_cut, 2) {
            s.cutoff(V_WHINE, b(m.turbine_cut), ms);
        }
        if self.moved(4, m.turbine_vol, 3) {
            s.volume(V_WHINE, b(m.turbine_vol), ms);
        }
        if self.moved(5, m.wind_vol, 3) {
            s.volume(V_WIND, b(m.wind_vol), ms);
        }
        if self.moved(6, m.wind_cut, 2) {
            s.cutoff(V_WIND, b(m.wind_cut), ms);
        }

        // The dive's riser: its pitch climbs with the charge, two octaves
        // at the most; it opens up while letting go pays the bonus.
        let charging = sh.diving() && !gone && race.phase == Phase::Run;
        if charging != self.riser {
            if charging {
                s.tone(V_RISER, CHARGE, 55 * 256, 120);
                self.last[7] = i16::MIN;
                self.last[8] = i16::MIN;
            } else {
                s.cut(V_RISER);
            }
            self.riser = charging;
        }
        if charging {
            let c = sh.charge.clamp(0, DIVE_CHARGE_MAX);
            let up = (i64::from(c) * 24 * 256 / i64::from(DIVE_CHARGE_MAX)) as i32;
            let p = 55 * 256 + up;
            if self.moved(7, p, 16) {
                s.pitch(V_RISER, p as i16, RAMP_MS);
            }
            let cut = if app.cues.pays { 250 } else { 150 };
            if self.moved(8, cut, 1) {
                s.cutoff(V_RISER, cut as u8, 30);
            }
        }
    }

    /// Whether `v` is at least `by` away from what slot `k` last sent;
    /// keeps it when it is.
    fn moved(&mut self, k: usize, v: i32, by: i32) -> bool {
        let old = i32::from(self.last[k]);
        if self.last[k] == i16::MIN || (v - old).abs() >= by {
            self.last[k] = v.clamp(i32::from(i16::MIN) + 1, i32::from(i16::MAX)) as i16;
            true
        } else {
            false
        }
    }

    fn music(&mut self, s: &mut Sound, app: &App, on: bool, tune: Tune) {
        let want = if !on {
            Music::None
        } else if app.scene == Scene::Title {
            Music::Title
        } else {
            Music::Race(app.starts)
        };
        if want != self.music {
            match want {
                Music::None => {
                    s.music_stop(400);
                }
                Music::Title => {
                    s.music(0, MUSIC_TITLE, tune.hook());
                }
                // From the count-in, unless the music was turned on in
                // the middle of a race (then from the hook).
                Music::Race(_) => {
                    let from = if app.race.phase == Phase::Count && app.race.tick < 20 {
                        0
                    } else {
                        tune.hook()
                    };
                    s.music(0, MUSIC_RACE, from);
                }
            }
            self.music = want;
            self.music_vol = match want {
                Music::None => 0,
                Music::Title => MUSIC_TITLE,
                Music::Race(_) => MUSIC_RACE,
            };
        }
        if let Music::Race(_) = self.music {
            let vol = if app.pause.is_some() {
                MUSIC_PAUSED
            } else {
                MUSIC_RACE
            };
            if vol != self.music_vol {
                s.music_volume(vol, 250);
                self.music_vol = vol;
            }
        }
    }
}

/// The pitch the engine's two noise voices are held at: the noise runs
/// fast enough to be smooth (its filters shape it).
pub const NOISE_PITCH: i16 = 96 * 256;

/// The player's ship as the engine hears it ([`engine_mix`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EngineIn {
    /// The speed as a share of the class's top (256: top; a pad or a
    /// sling goes over it): [`speed_share`].
    pub f: i32,
    /// How hard a pad or a sling pushes now (0..=256): [`push`].
    pub push: i32,
    /// Off the ground.
    pub air: bool,
    /// Falling, or flown out.
    pub gone: bool,
}

/// What the engine's three voices are moved to ([`engine_mix`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineMix {
    /// The growl's pitch (1/256 semitones), filter cutoff and volume
    /// (bytes).
    pub growl: i32,
    pub growl_cut: i32,
    pub growl_vol: i32,
    /// The turbine's band (its filter cutoff) and volume.
    pub turbine_cut: i32,
    pub turbine_vol: i32,
    /// The wind's volume and filter cutoff.
    pub wind_vol: i32,
    pub wind_cut: i32,
    /// How long the moves take.
    pub ms: u16,
}

/// The speed `vf` as a share of the class's top `top` (256: top), up to
/// the fastest sling's 186 %.
pub fn speed_share(vf: i32, top: i32) -> i32 {
    (i64::from(vf.max(0)) * 256 / i64::from(top.max(1))).clamp(0, 480) as i32
}

/// How hard a pad or a sling pushes the ship now (0..=256): a surge
/// at the moment it starts, falling in half a second to what it holds
/// while it lasts. A pad surges fully; a sling the more, and holds the
/// more, the higher its chain.
pub fn push(sh: &Ship) -> i32 {
    let mut p = 0;
    if sh.boost > 0 {
        let since = i32::from(BOOST_TICKS.saturating_sub(sh.boost));
        p = 96 + 160 * (15 - since).max(0) / 15;
    }
    if sh.sling > 0 {
        let c = i32::from(sh.chain.max(sh.sling_step).clamp(1, CHAIN_MAX));
        let since = i32::from(sh.sling_full.saturating_sub(sh.sling)).min(255);
        let (peak, hold) = (136 + 20 * c, 32 + 12 * c);
        p = p.max(hold + (peak - hold) * (15 - since).max(0) / 15);
    }
    p
}

/// The engine's three voices for the ship `e` (the examples' renders
/// use it too). Everything rises with the speed, and goes on rising
/// past the top at half the rate (a sling's chain keeps climbing); a
/// push swells it: the growl lifts and opens, the turbine and the wind
/// rush. Only the growl is a tone (low, three detuned saws, closed);
/// the turbine and the wind are filtered noise under 2 kHz and 3 kHz,
/// so nothing piercing is held for minutes.
pub fn engine_mix(e: EngineIn) -> EngineMix {
    if e.gone {
        // Falling or flown out: the growl sinks away, the air goes.
        return EngineMix {
            growl: 20 * 256,
            growl_cut: 80,
            growl_vol: 120,
            turbine_cut: 120,
            turbine_vol: 1,
            wind_vol: 1,
            wind_cut: 110,
            ms: 600,
        };
    }
    let d = if e.f > 256 {
        256 + (e.f - 256) / 2
    } else {
        e.f
    };
    let p = e.push.clamp(0, 256);
    // Off the ground the growl loses its load and climbs.
    let air = if e.air { 2 * 256 } else { 0 };
    EngineMix {
        growl: 28 * 256 + 19 * d + 3 * p + air,
        growl_cut: (104 + 52 * d / 256 + 28 * p / 256).min(200),
        growl_vol: (150 + 50 * d / 256 + 40 * p / 256).min(255),
        turbine_cut: (118 + 36 * d / 256).min(160) + 14 * p / 256,
        turbine_vol: (24 + 110 * d / 256).min(150) + 50 * p / 256,
        wind_vol: ((200 * d * d / 65_536).min(200) + 70 * p / 256 + if e.air { 40 } else { 0 })
            .min(255),
        wind_cut: (96 + 56 * d / 256).min(160) + 32 * p / 256,
        ms: RAMP_MS,
    }
}

impl Default for Mixer {
    fn default() -> Self {
        Mixer::new()
    }
}
