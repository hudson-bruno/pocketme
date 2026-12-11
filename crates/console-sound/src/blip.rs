//! [`Blip`]: the console's own small sounds (menu clicks, notices, the
//! boot chime), with no bank and no game.
//!
//! One voice plays a short queue of [`Note`]s one after the other. Each
//! note is a sine, a triangle or a soft square (a clipped triangle),
//! may slide from one pitch to another, and falls from its level to
//! silence as the square of the time left, so every note ends at zero
//! by itself. The level follows its target through a small smoothing
//! (16 samples, under 1 ms), so a note that starts while another sounds,
//! or a new queue that cuts an old one, never clicks. Its phase runs on
//! from note to note.
//!
//! Whole numbers only. A [`Blip`] is about 90 bytes, all zero when new.

use game_api::sound::RATE;

use crate::sine;

/// Notes one [`Blip::play`] takes; more are left out.
pub const BLIP_NOTES: usize = 6;
/// Samples over which a sound cut by a new [`Blip::play`] fades out
/// (under 1 ms) before the new one starts.
const CUT: u8 = 16;

/// A note's wave.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Wave {
    /// Round and soft: chimes.
    #[default]
    Sine = 0,
    /// A little brighter: clicks.
    Triangle,
    /// A triangle clipped at a third of its height: brighter still,
    /// without a square wave's harsh edges.
    Soft,
}

/// One note of a [`Blip`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Note {
    /// Pitch at the start, in hertz (0: a rest, silent for `ms`).
    pub hz: u16,
    /// Pitch at the end (0: the same as `hz`); the pitch moves straight
    /// from one to the other.
    pub to_hz: u16,
    /// Length in milliseconds.
    pub ms: u16,
    /// The note's top level, in the synthesiser's mix units (one game
    /// voice at full is 8,192).
    pub level: u16,
    pub wave: Wave,
}

impl Note {
    /// A note of `ms` milliseconds at `hz` and `level`.
    pub const fn new(wave: Wave, hz: u16, ms: u16, level: u16) -> Note {
        Note {
            hz,
            to_hz: 0,
            ms,
            level,
            wave,
        }
    }

    /// A rest of `ms` milliseconds.
    pub const fn rest(ms: u16) -> Note {
        Note::new(Wave::Sine, 0, ms, 0)
    }

    /// The same note, sliding to `to_hz` by its end.
    pub const fn slide(mut self, to_hz: u16) -> Note {
        self.to_hz = to_hz;
        self
    }

    /// Its length in samples (at least one).
    pub const fn samples(&self) -> u32 {
        let n = self.ms as u32 * RATE / 1000;
        if n == 0 { 1 } else { n }
    }
}

/// The phase step of `hz`.
fn inc_of(hz: u16) -> i64 {
    ((u64::from(hz) << 32) / u64::from(RATE)) as i64
}

/// The console's small sound maker. See the module's words.
#[derive(Clone, Copy, Debug, Default)]
pub struct Blip {
    notes: [Note; BLIP_NOTES],
    count: u8,
    /// The note playing (`count`: none left).
    at: u8,
    /// Samples left of the note playing, and its whole length.
    left: u32,
    len: u32,
    phase: u32,
    /// The phase step now, and its change per sample (the slide).
    inc: i64,
    slide: i64,
    /// The level now, Q0 mix units.
    amp: i32,
    /// The wave of the last sample made.
    wave: Wave,
    /// Samples left of the quick fade of a sound cut by `play`.
    cut: u8,
}

impl Blip {
    /// Silent. All zero bytes.
    pub const fn new() -> Self {
        Blip {
            notes: [Note {
                hz: 0,
                to_hz: 0,
                ms: 0,
                level: 0,
                wave: Wave::Sine,
            }; BLIP_NOTES],
            count: 0,
            at: 0,
            left: 0,
            len: 0,
            phase: 0,
            inc: 0,
            slide: 0,
            amp: 0,
            wave: Wave::Sine,
            cut: 0,
        }
    }

    /// Plays `notes` (the first [`BLIP_NOTES`]) from now on, in place of
    /// what played before.
    pub fn play(&mut self, notes: &[Note]) {
        // A sound still on is faded out first, in its own wave (a jump
        // from one wave to another at full level would click).
        self.cut = if self.amp != 0 { CUT } else { 0 };
        let n = notes.len().min(BLIP_NOTES);
        self.notes[..n].copy_from_slice(&notes[..n]);
        self.count = n as u8;
        self.at = 0;
        self.begin();
    }

    /// Silence at once (the level still falls smoothly in the next
    /// samples rendered).
    pub fn stop(&mut self) {
        self.count = 0;
        self.at = 0;
        self.left = 0;
    }

    /// Whether anything still sounds (a note, or the last one's tail).
    pub fn busy(&self) -> bool {
        self.at < self.count || self.amp != 0 || self.cut > 0
    }

    /// Samples still to come of the queue, the note playing included.
    pub fn left(&self) -> u32 {
        if self.at >= self.count {
            return 0;
        }
        let later: u32 = self.notes[usize::from(self.at) + 1..usize::from(self.count)]
            .iter()
            .map(Note::samples)
            .sum();
        self.left + later
    }

    /// Starts note `at` (or nothing, past the last).
    fn begin(&mut self) {
        if self.at >= self.count {
            self.left = 0;
            return;
        }
        let n = self.notes[usize::from(self.at)];
        self.len = n.samples();
        self.left = self.len;
        let from = inc_of(n.hz);
        let to = if n.to_hz == 0 { from } else { inc_of(n.to_hz) };
        self.inc = from;
        self.slide = (to - from) / i64::from(self.len);
    }

    /// Adds the next `out.len()` samples to `out` (the synthesiser's mix
    /// units, so they can go into the same mix as a game's sound).
    pub fn render(&mut self, out: &mut [i32]) {
        for o in out.iter_mut() {
            if !self.busy() {
                return;
            }
            let (target, wave) = if self.cut > 0 {
                self.cut -= 1;
                self.amp -= (self.amp + 3) / 4;
                if self.cut == 0 {
                    self.amp = 0;
                }
                (self.amp, self.wave)
            } else if self.at < self.count && self.left > 0 {
                let n = self.notes[usize::from(self.at)];
                // (left / len)^2 of the level, all in whole numbers.
                let r = ((u64::from(self.left) << 15) / u64::from(self.len)) as i64;
                let t = (i64::from(n.level) * r * r) >> 30;
                self.left -= 1;
                if self.left == 0 {
                    self.at += 1;
                    self.begin();
                }
                ((if n.hz == 0 { 0 } else { t as i32 }), n.wave)
            } else {
                (0, self.wave)
            };
            if self.cut == 0 {
                self.amp += (target - self.amp) >> 4;
            }
            self.wave = wave;
            let p = self.phase;
            self.phase = p.wrapping_add(self.inc.clamp(0, u32::MAX as i64) as u32);
            self.inc += self.slide;
            let t = (p >> 16) as i32;
            let tri = {
                let x = (t << 2) - (2 << 16);
                ((if x < 0 { -x } else { x }) - (1 << 16)) / 2
            };
            let x = match wave {
                Wave::Sine => sine(p),
                Wave::Triangle => tri,
                Wave::Soft => (tri * 3).clamp(-32767, 32767),
            };
            *o += ((i64::from(x) * i64::from(self.amp)) >> 15) as i32;
        }
    }
}
