//! Sound (feature `sound`): the running game's synthesiser, fed by the
//! commands the game writes in each call ([`game_api::sound`]), and the
//! console's own small sounds ([`Cue`]: menu clicks, notices, the boot
//! chime), mixed together, set to the player's volume and handed to the
//! board's [`board_api::Audio`].
//!
//! Timing: one output sample clock runs with the console's clock. Each
//! step makes the samples up to [`LEAD`] past "now", so the board
//! always holds about that much (46 ms). A command the game wrote in a
//! call plays at "now" plus [`LEAD`] plus its `AT` offset: always the
//! same delay, so the sounds keep the game's rhythm. When nothing
//! sounds, no samples are made (the board plays silence by itself) and
//! the clock just keeps up.
//!
//! The pause menu fades the game's sound out in [`FADE`] samples and
//! freezes it (the song waits where it was); resuming fades it in again.
//! A game that ends fades out and its bank is dropped. The console's own
//! sounds play on through all of it, also on the home screen and in the
//! settings app with no game at all.
//!
//! Volume: six steps, 0 (off) to [`VOLUME_MAX`] (full). The gain of
//! each is in [`VOLUME_GAIN`]: even steps of loudness, not of the
//! samples' size (see there). It is applied to the whole mix, after the
//! game's fade, so a change is heard at once. At 0 the console makes no
//! sounds of its own at all (a game's sound still runs, silent, so its
//! song keeps its place).
//!
//! Memory (in [`GameSound`]): the synthesiser with its echo (about 20 KB
//! on the PC), the bank buffer ([`BANK`]), the command list, one chunk
//! of samples and the console's [`Blip`] (about 100 bytes).

use board_api::{Audio, LogOut};
use console_sound::{BLOCK, Blip, Note, Synth, Wave, finish};
use game_api::sound::{LEAD, RATE, SoundCmd, bank_ok, flag, op};

use crate::game::Lend;
use crate::theme::VOLUME_MAX;

/// Commands a game may write in one call.
pub const CMDS: usize = 16;
/// The bank buffer lent to a game, in bytes.
pub const BANK: usize = 4096;
/// The echo's longest delay, in samples (370 ms).
pub const ECHO: usize = 8192;
/// Samples mixed at once.
const CHUNK: usize = 256;
/// Most samples made in one step: after a longer gap the sound skips.
const MAX_STEP: u64 = 4096;
/// Samples of a fade (3 ms).
pub const FADE: i32 = 64;
/// The longest `AT` offset taken (later ones are cut to it): 10 s.
const AT_MAX_US: i64 = 10_000_000;
/// Full gain, Q8.
const FULL: i32 = 256;
/// While sound plays, the console steps at least this often.
pub const WAKE_US: u64 = 20_000;

/// The gain (Q8, 256 = as mixed) of each volume step, 0 to
/// [`VOLUME_MAX`].
///
/// How loud a sound seems grows about as its size (the sound pressure)
/// to the power 0.6 (Stevens' power law for loudness). So for five
/// evenly spaced steps of loudness, step `k` has the size
/// `(k / 5)^(1 / 0.6)` of full: 6.8 %, 21.7 %, 42.7 %, 68.9 %, 100 %
/// (-23, -13, -7.4, -3.2 and 0 dB). Plain even sizes (20 %, 40 %, ...)
/// would sound almost all alike in the upper steps and leave a big
/// jump from off to the first.
pub const VOLUME_GAIN: [u16; VOLUME_MAX as usize + 1] = [0, 18, 56, 109, 176, 256];

/// The console's own sounds (no bank, no game; see [`Cue::notes`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// The selection moved (a menu line, a tile, a page's line).
    Move,
    /// A value changed to step `n` of a row of bars (0..=5): a note
    /// that rises with the step.
    Adjust(u8),
    /// Confirm: a menu or a page opened, a choice was taken.
    Open,
    /// Back: a menu or a page closed.
    Back,
    /// A game starts.
    Start,
    /// A notice of good or plain news slides in.
    Good,
    /// A warning slides in.
    Warn,
    /// The GATHER boot animation's chime (as its gold gleam starts).
    Chime,
}

/// Levels, in the synthesiser's mix units (one game voice at full is
/// 8,192): the console's sounds stay well under a game's.
const TICK: u16 = 2600;
const MID: u16 = 3800;
const BELL: u16 = 4400;

/// Pitches (hertz) of the bars' steps: C5 D5 E5 G5 A5 C6.
const STEP_HZ: [u16; 6] = [523, 587, 659, 784, 880, 1047];

const MOVE: [Note; 1] = [Note::new(Wave::Triangle, 1319, 28, TICK).slide(1175)];
const ADJUST: [[Note; 1]; 6] = {
    let mut a = [[Note::new(Wave::Triangle, 0, 0, 0)]; 6];
    let mut i = 0;
    while i < 6 {
        a[i] = [Note::new(Wave::Triangle, STEP_HZ[i], 45, MID)];
        i += 1;
    }
    a
};
const OPEN: [Note; 2] = [
    Note::new(Wave::Triangle, 784, 35, MID),
    Note::new(Wave::Triangle, 1175, 60, MID),
];
const BACK: [Note; 2] = [
    Note::new(Wave::Triangle, 1175, 35, MID - 400),
    Note::new(Wave::Triangle, 784, 55, MID - 400),
];
const START: [Note; 2] = [
    Note::new(Wave::Sine, 523, 70, BELL).slide(1047),
    Note::new(Wave::Sine, 1568, 50, BELL),
];
const GOOD: [Note; 2] = [
    Note::new(Wave::Sine, 1047, 50, BELL),
    Note::new(Wave::Sine, 1568, 70, BELL),
];
const WARN: [Note; 2] = [
    Note::new(Wave::Soft, 392, 55, MID - 600),
    Note::new(Wave::Soft, 330, 60, MID - 600),
];
const CHIME: [Note; 5] = [
    Note::new(Wave::Triangle, 523, 60, MID),
    Note::new(Wave::Triangle, 659, 60, MID),
    Note::new(Wave::Triangle, 784, 60, MID),
    Note::new(Wave::Triangle, 1047, 60, MID),
    Note::new(Wave::Sine, 1568, 340, BELL + 600),
];

impl Cue {
    /// Its notes: short (30 to 120 ms), the boot chime 580 ms.
    pub fn notes(self) -> &'static [Note] {
        match self {
            Cue::Move => &MOVE,
            Cue::Adjust(n) => &ADJUST[usize::from(n.min(5))],
            Cue::Open => &OPEN,
            Cue::Back => &BACK,
            Cue::Start => &START,
            Cue::Good => &GOOD,
            Cue::Warn => &WARN,
            Cue::Chime => &CHIME,
        }
    }
}

pub struct GameSound {
    synth: Synth<ECHO>,
    cmds: [SoundCmd; CMDS],
    bank: [u8; BANK],
    /// The bank taken (0: none).
    bank_len: u16,
    /// Samples made but not yet taken by the board.
    pend: [i16; CHUNK],
    pend_at: u16,
    pend_len: u16,
    /// The output's sample `anchor_pos` was due at clock `anchor_us`.
    anchor_us: u64,
    anchor_pos: u64,
    /// Output samples made so far (the game's and the console's sounds
    /// together; the synthesiser's own clock stands still while the
    /// game's sound is frozen).
    out_pos: u64,
    /// A game with sound runs (from `begin` to the end of its fade-out).
    on: bool,
    /// The game's gain now and the gain it moves to, Q8 (0..=FULL).
    gain: i32,
    want: i32,
    /// Fading out for good: the game ended.
    ending: bool,
    /// Banks refused so far (for tests and logs).
    refused: u16,
    /// The console's own sounds.
    blip: Blip,
}

impl GameSound {
    pub const fn new() -> Self {
        GameSound {
            synth: Synth::new(),
            cmds: [SoundCmd {
                op: 0,
                voice: 0,
                a: 0,
                b: 0,
                c: 0,
                d: 0,
            }; CMDS],
            bank: [0; BANK],
            bank_len: 0,
            pend: [0; CHUNK],
            pend_at: 0,
            pend_len: 0,
            anchor_us: 0,
            anchor_pos: 0,
            out_pos: 0,
            on: false,
            gain: 0,
            want: 0,
            ending: false,
            refused: 0,
            blip: Blip::new(),
        }
    }

    /// The bank the console holds for the game (0: none).
    pub fn bank_len(&self) -> u16 {
        self.bank_len
    }

    /// Banks refused since the console started.
    pub fn refused(&self) -> u16 {
        self.refused
    }

    /// Output samples made since the console started.
    pub fn made(&self) -> u64 {
        self.out_pos
    }

    /// Whether the board must hear from the console soon: something
    /// sounds, waits, fades or was not taken yet.
    pub fn active(&self) -> bool {
        self.pend_len > 0 || self.blip.busy() || self.game_sounds()
    }

    /// The game's sound is on and not frozen (paused, faded out).
    fn game_live(&self) -> bool {
        self.on && !(self.gain == 0 && self.want == 0)
    }

    /// The game's synthesiser has samples to make.
    fn game_sounds(&self) -> bool {
        self.game_live()
            && (self.gain != self.want
                || self.ending
                || (self.want > 0 && (self.synth.busy() || self.synth.queued() > 0)))
    }

    /// Plays one of the console's own sounds (in place of the one
    /// sounding), unless the volume `vol` is 0.
    pub fn cue(&mut self, cue: Cue, vol: u8) {
        if vol > 0 {
            self.blip.play(cue.notes());
        }
    }

    /// A game starts: silence, no bank, its sample clock at 0. The
    /// console's own sound plays on.
    pub fn begin(&mut self, _now: u64) {
        self.synth.reset();
        self.bank_len = 0;
        self.on = true;
        self.gain = FULL;
        self.want = FULL;
        self.ending = false;
    }

    /// The pause menu opened: fade out, then freeze.
    pub fn pause(&mut self) {
        self.want = 0;
    }

    /// The pause menu closed: fade in from where the sound froze (the
    /// output clock kept up meanwhile, so nothing is made twice).
    pub fn resume(&mut self, _now: u64) {
        if self.on && !self.ending {
            self.want = FULL;
        }
    }

    /// The game ended: fade out, then drop everything.
    pub fn end(&mut self) {
        if self.on {
            self.want = 0;
            self.ending = true;
        }
    }

    /// What one call lends the game.
    pub fn lend(&mut self) -> Lend<'_> {
        let live = self.on && !self.ending;
        Lend {
            cmds: live.then_some(&mut self.cmds[..]),
            bank: if live { Some(&mut self.bank[..]) } else { None },
            bank_len: self.bank_len,
            flags: flag::ON,
            music_pos: self.synth.music_pos(),
            called: false,
            said: 0,
            new_bank: None,
        }
    }

    /// The output sample due at clock `now`.
    fn due(&self, now: u64) -> u64 {
        let us = now.saturating_sub(self.anchor_us);
        self.anchor_pos + us * u64::from(RATE) / 1_000_000
    }

    /// After a call: takes the bank it asked for and queues its commands.
    /// `said` and `new_bank` are what [`Lend`] read back.
    pub fn heard<L: LogOut>(&mut self, now: u64, said: u16, new_bank: Option<u16>, log: &mut L) {
        if let Some(len) = new_bank {
            let len = usize::from(len).min(BANK);
            if len > 0 && bank_ok(&self.bank[..len]) {
                // A new bank: what played with the old one stops.
                if self.bank_len != 0 {
                    self.synth.reset();
                }
                self.bank_len = len as u16;
                log.line("console: sound bank taken");
            } else {
                self.bank_len = 0;
                self.refused = self.refused.saturating_add(1);
                log.line("console: sound bank refused");
            }
        }
        // "Now" plus LEAD on the output clock, as a sample of the
        // synthesiser's own clock (the two move together while the game
        // sounds).
        let ahead = (self.due(now) + LEAD as u64).saturating_sub(self.out_pos);
        let base = self.synth.pos() + ahead;
        let mut off: i64 = 0;
        for c in &self.cmds[..usize::from(said).min(CMDS)] {
            if c.op == op::AT {
                let us = (u32::from(c.c as u16) << 16 | u32::from(c.d)) as i32;
                off = i64::from(us).clamp(0, AT_MAX_US);
                continue;
            }
            let at = base + (off as u64) * u64::from(RATE) / 1_000_000;
            self.synth.push(at, *c);
        }
    }

    /// Makes the samples due by `now` (plus [`LEAD`]) and hands them to
    /// the board, at volume `vol` (0 off .. [`VOLUME_MAX`] full). Call at
    /// every step (calling twice in one step is harmless).
    pub fn pump<A: Audio>(&mut self, now: u64, vol: u8, audio: &mut A) {
        // What the board refused last time goes first.
        if !self.flush(audio) {
            return;
        }
        // A game that ended and faded out: drop it.
        if self.on && self.ending && !self.game_live() {
            self.synth.reset();
            self.bank_len = 0;
            self.on = false;
            self.ending = false;
        }
        // Nothing sounds: no samples are made (the board plays silence
        // by itself), the clock just keeps up.
        if !self.game_sounds() && !self.blip.busy() {
            self.anchor_us = now;
            self.anchor_pos = self.out_pos;
            return;
        }
        let target = self.due(now) + LEAD as u64;
        let mut todo = target.saturating_sub(self.out_pos);
        if todo > MAX_STEP {
            // A long gap: skip what was missed.
            self.anchor_pos -= (todo - MAX_STEP).min(self.anchor_pos);
            todo = MAX_STEP;
        }
        let gain = VOLUME_GAIN[usize::from(vol.min(VOLUME_MAX))];
        let bank_len = usize::from(self.bank_len);
        while todo >= BLOCK as u64 {
            let game = self.game_sounds();
            if !game && !self.blip.busy() {
                break;
            }
            let n = (todo as usize).min(CHUNK) / BLOCK * BLOCK;
            let mut mix = [0i32; CHUNK];
            if game {
                self.synth.render(&self.bank[..bank_len], &mut mix[..n]);
                // The fade, one step a sample.
                let step = FULL / FADE;
                for m in &mut mix[..n] {
                    if self.gain != self.want {
                        self.gain = if self.gain < self.want {
                            (self.gain + step).min(self.want)
                        } else {
                            (self.gain - step).max(self.want)
                        };
                    }
                    *m = ((i64::from(*m) * i64::from(self.gain)) >> 8) as i32;
                }
            }
            // The console's own sound over the game's.
            self.blip.render(&mut mix[..n]);
            finish(&mix[..n], gain, &mut self.pend[..n]);
            self.pend_at = 0;
            self.pend_len = n as u16;
            self.out_pos += n as u64;
            todo -= n as u64;
            if !self.flush(audio) {
                break;
            }
        }
    }

    /// Hands the waiting samples to the board; true when all were taken.
    fn flush<A: Audio>(&mut self, audio: &mut A) -> bool {
        while self.pend_len > 0 {
            let (a, n) = (usize::from(self.pend_at), usize::from(self.pend_len));
            let took = audio.push(&self.pend[a..a + n]).min(n);
            if took == 0 {
                return false;
            }
            self.pend_at += took as u16;
            self.pend_len -= took as u16;
        }
        true
    }
}

impl Default for GameSound {
    fn default() -> Self {
        Self::new()
    }
}
