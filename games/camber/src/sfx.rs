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
use crate::race::{DIVE_CHARGE_MAX, Phase};

/// The engine's voices, the riser's and the first of the effects'.
const V_ENGINE: u8 = 0;
const V_WHINE: u8 = 1;
const V_WIND: u8 = 2;
const V_RISER: u8 = 3;
const V_FX: u8 = 4;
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
    /// Engine pitch, growl cutoff, turbine pitch, turbine volume, wind
    /// volume, wind cutoff, riser pitch, riser cutoff.
    last: [i16; 8],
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
            last: [i16::MIN; 8],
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
        while let Some((n, pitch)) = app.take_sound() {
            if audio.fx() {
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
        if !self.engine {
            s.tone(V_ENGINE, ENGINE, 28 * 256, 0);
            s.tone(V_WHINE, WHINE, 66 * 256, 60);
            s.tone(V_WIND, WIND, 60 * 256, 1);
            self.engine = true;
            self.last = [i16::MIN; 8];
        }
        // The speed as a share of the class's top (256: top; a boost or
        // a sling goes over it).
        let top = race.class.top().max(1);
        let f = (i64::from(sh.vf.max(0)) * 256 / i64::from(top)).clamp(0, 320) as i32;
        let gone = sh.fall > 0 || sh.out != 0;
        // Off the ground the growl loses its load and climbs; falling or
        // flown out it sinks away.
        let air = if sh.fly > 0 && !gone { 2 * 256 } else { 0 };
        let boost = if sh.boost > 0 || sh.sling > 0 {
            3 * 256
        } else {
            0
        };
        let (growl, turbine) = if gone {
            (20 * 256, 50 * 256)
        } else {
            (28 * 256 + 22 * f + air, 66 * 256 + 26 * f + boost)
        };
        let gain = if gone { 0 } else { f };
        let want = [
            growl,
            110 + 70 * f / 256,
            turbine,
            (60 + 160 * gain / 256).min(255),
            (255 * gain * gain / 65_536).min(255) + if sh.fly > 0 && !gone { 40 } else { 0 },
            (120 + 100 * f / 256).min(255),
        ];
        let ms = if gone { 600 } else { RAMP_MS };
        if self.moved(0, want[0], 16) {
            s.pitch(V_ENGINE, want[0] as i16, ms);
        }
        if self.moved(1, want[1], 3) {
            s.cutoff(V_ENGINE, want[1].clamp(0, 255) as u8, ms);
        }
        if self.moved(2, want[2], 16) {
            s.pitch(V_WHINE, want[2] as i16, ms);
        }
        if self.moved(3, want[3], 3) {
            s.volume(V_WHINE, want[3].clamp(1, 255) as u8, ms);
        }
        if self.moved(4, want[4], 3) {
            s.volume(V_WIND, want[4].clamp(1, 255) as u8, ms);
        }
        if self.moved(5, want[5], 3) {
            s.cutoff(V_WIND, want[5].clamp(0, 255) as u8, ms);
        }

        // The dive's riser: its pitch climbs with the charge, two octaves
        // at the most; it opens up while letting go pays the bonus.
        let charging = sh.diving() && !gone && race.phase == Phase::Run;
        if charging != self.riser {
            if charging {
                s.tone(V_RISER, CHARGE, 55 * 256, 120);
                self.last[6] = i16::MIN;
                self.last[7] = i16::MIN;
            } else {
                s.cut(V_RISER);
            }
            self.riser = charging;
        }
        if charging {
            let c = sh.charge.clamp(0, DIVE_CHARGE_MAX);
            let up = (i64::from(c) * 24 * 256 / i64::from(DIVE_CHARGE_MAX)) as i32;
            let p = 55 * 256 + up;
            if self.moved(6, p, 16) {
                s.pitch(V_RISER, p as i16, RAMP_MS);
            }
            let cut = if app.cues.pays { 250 } else { 150 };
            if self.moved(7, cut, 1) {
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

impl Default for Mixer {
    fn default() -> Self {
        Mixer::new()
    }
}
