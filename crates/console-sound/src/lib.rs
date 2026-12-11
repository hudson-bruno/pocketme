//! The console's synthesiser: turns a game's sound bank and its sound
//! commands ([`game_api::sound`]) into samples.
//!
//! No std, no heap, no unsafe, no floating point. A [`Synth`] owns
//! [`VOICES`] voices: the first [`GAME_VOICES`] are the game's, the rest
//! are the music player's channels. Its sample clock ([`Synth::pos`])
//! moves only while it renders; commands wait in a small queue until the
//! sample they are stamped with.
//!
//! Everything runs in blocks of [`BLOCK`] samples: commands, effect
//! steps, music rows, envelopes and pitch changes are taken at block
//! starts; inside a block only the oscillators, the filter and a
//! straight volume ramp run per sample.
//!
//! [`Blip`] is apart from the synthesiser: one tiny voice for the
//! console's own clicks and chimes, with no bank (see its module).

#![no_std]

mod blip;
mod tables;

pub use blip::{BLIP_NOTES, Blip, Note, Wave};

use game_api::sound::{
    ANY_VOICE, GAME_VOICES, MUSIC_CHANNELS, NO_MUSIC, NOTE_OFF, SoundCmd, bank, code_ms, fx, op,
    set, step, wave,
};

/// Samples in one block.
pub const BLOCK: usize = 32;
/// Every voice of a synth: the game's, then the music's.
pub const VOICES: usize = GAME_VOICES as usize + MUSIC_CHANNELS;
/// Commands that can wait at once; more are dropped.
pub const QUEUE: usize = 64;

/// Q16 full level.
const ONE: i32 = 1 << 16;
/// Highest pitch played (note 127).
const PITCH_MAX: i32 = 127 * 256;

/// Blocks in `ms` milliseconds (22.05 samples a millisecond).
const fn ms_blocks(ms: u32) -> u32 {
    (ms * 441 + 320) / 640
}

/// Blocks in a time code.
const fn code_blocks(t: u8) -> u32 {
    ms_blocks(code_ms(t))
}

/// Per-block factor (Q16) of a fall that is 95 % done after `blocks`.
const fn fall(blocks: u32) -> i32 {
    if blocks == 0 {
        0
    } else {
        ONE - (3 * ONE) / (if blocks < 3 { 3 } else { blocks as i32 })
    }
}

fn byte(b: &[u8], i: usize) -> u8 {
    b.get(i).copied().unwrap_or(0)
}

fn word(b: &[u8], i: usize) -> usize {
    usize::from(u16::from_le_bytes([byte(b, i), byte(b, i + 1)]))
}

/// The phase step of a pitch.
fn pitch_inc(pitch: i32) -> u32 {
    let p = pitch.clamp(0, PITCH_MAX) as u32;
    let oct = p / 3072;
    let within = p % 3072;
    let i = (within / 16) as usize;
    let frac = within % 16;
    let a = tables::INC[i];
    let b = tables::INC[i + 1];
    let v = a + (((b - a) * frac) >> 4);
    v << oct
}

/// Sine of a phase, Q15.
fn sine(phase: u32) -> i32 {
    let i = (phase >> 24) as usize;
    let frac = ((phase >> 8) & 0xFFFF) as i32;
    let a = i32::from(tables::SINE[i]);
    let b = i32::from(tables::SINE[i + 1]);
    a + (((b - a) * frac) >> 16)
}

/// The PolyBLEP step correction (Q15) at phase `t` for a step of `dt`
/// (both Q16 of a cycle).
fn blep(t: i32, dt: i32) -> i32 {
    if dt <= 0 {
        return 0;
    }
    if t < dt {
        let x = (t << 15) / dt; // Q15, 0..1
        (x + x) - ((x * x) >> 15) - 32768
    } else if t > ONE - dt {
        let x = ((t - ONE) << 15) / dt; // Q15, -1..0
        ((x * x) >> 15) + x + x + 32768
    } else {
        0
    }
}

/// A soft clip of a Q15 value pushed `gain` (Q8) hard: never past full.
fn soft(x: i32, gain: i32) -> i32 {
    // u in Q15, clamped to 1.5; y = u - 4u^3/27 reaches 1 at u = 1.5.
    let u = ((x as i64 * gain as i64) >> 8).clamp(-49152, 49152);
    let u3 = (((u * u) >> 15) * u) >> 15;
    (u - 4 * u3 / 27) as i32
}

/// A finished mix (sums of [`Synth::render`]) as 16-bit samples, `gain`
/// in Q8 (256: as mixed), softly limited.
pub fn finish(mix: &[i32], gain: u16, out: &mut [i16]) {
    for (o, &m) in out.iter_mut().zip(mix) {
        let x = ((m as i64 * i64::from(gain)) >> 8) as i32;
        // Straight up to 3/4, then a soft knee to full.
        let t = 24576;
        let a = x.abs();
        let y = if a <= t {
            a
        } else {
            let over = (a - t) as i64;
            let room = (32767 - t) as i64;
            // room * over / (room + over): reaches `room` only far away.
            t + (room * over / (room + over)) as i32
        };
        *o = (if x < 0 { -y } else { y }) as i16;
    }
}

/// An instrument, read from its 16 bytes.
#[derive(Clone, Copy, Default)]
struct Inst {
    wave: u8,
    duty: u8,
    attack: u32,
    decay: i32,
    sustain: i32,
    release: i32,
    cutoff: u8,
    res: u8,
    sweep: i8,
    sweep_fall: i32,
    drop: i8,
    drop_fall: i32,
    vib_depth: u8,
    vib_rate: u8,
    volume: u8,
    drive: u8,
    unison: u8,
}

impl Inst {
    fn read(b: &[u8], n: u8) -> Inst {
        let count = byte(b, 5);
        if n >= count {
            return Inst::default();
        }
        let o = bank::HEADER + usize::from(n) * bank::INST_BYTES;
        let g = |i| byte(b, o + i);
        Inst {
            wave: g(0),
            duty: g(1),
            attack: code_blocks(g(2)),
            decay: fall(code_blocks(g(3))),
            sustain: i32::from(g(4)) * 257,
            release: fall(code_blocks(g(5))),
            cutoff: g(6),
            res: g(7),
            sweep: g(8) as i8,
            sweep_fall: fall(code_blocks(g(9))),
            drop: g(10) as i8,
            drop_fall: fall(code_blocks(g(11))),
            vib_depth: g(12),
            vib_rate: g(13),
            volume: g(14),
            drive: g(15) >> 4,
            unison: g(15) & 15,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Off,
    Attack,
    Decay,
    Release,
}

/// A straight move of a number over some blocks.
#[derive(Clone, Copy, Default)]
struct Ramp {
    now: i32,
    to: i32,
    left: u32,
}

impl Ramp {
    fn set(&mut self, to: i32, blocks: u32) {
        self.to = to;
        self.left = blocks;
        if blocks == 0 {
            self.now = to;
        }
    }
    fn tick(&mut self) {
        if self.left > 0 {
            self.now += (self.to - self.now) / self.left as i32;
            self.left -= 1;
        }
    }
}

/// An effect running on a voice.
#[derive(Clone, Copy, Default)]
struct Prog {
    /// Bank offset of the next step; 0: none.
    at: usize,
    /// Offset of the first step (for LOOP).
    start: usize,
    wait: u32,
    loops: u8,
    shift: i32,
    vol: i32,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    inst: Inst,
    stage: Stage,
    env: i32,
    fenv: i32,
    drop: i32,
    /// Pitch without vibrato or drop, moved by `pitch.now`.
    pitch: Ramp,
    /// Note volume, Q8 (0..255 << 8).
    vol: Ramp,
    /// SET VOLUME, Q8.
    gain: Ramp,
    /// Cutoff, as the byte times 256.
    cut: Ramp,
    vib: u32,
    phase: u32,
    phase2: u32,
    phase3: u32,
    nacc: u32,
    lfsr: u16,
    low: i32,
    band: i32,
    amp: i32,
    age: u32,
    prog: Prog,
    phase_inc: u32,
    phase2_inc: u32,
    phase3_inc: u32,
    /// Held by TONE until a STOP: taken by ANY only when nothing else is.
    tone: bool,
}

impl Voice {
    fn start(&mut self, inst: Inst, pitch: i32, vol: u8, glide: Option<u32>) {
        let was = self.stage != Stage::Off;
        self.inst = inst;
        self.stage = Stage::Attack;
        if !was {
            self.env = 0;
            self.low = 0;
            self.band = 0;
            self.amp = 0;
            self.gain.set(255 << 8, 0);
        }
        self.fenv = ONE;
        self.drop = ONE;
        match glide {
            Some(b) if was => self.pitch.set(pitch, b),
            _ => self.pitch.set(pitch, 0),
        }
        self.vol
            .set(i32::from(if vol == 0 { 255 } else { vol }) << 8, 0);
        self.cut.set(i32::from(inst.cutoff) << 8, 0);
        if self.lfsr == 0 {
            self.lfsr = 0x4A3B;
        }
        self.age = 0;
    }

    fn release(&mut self, cut: bool) {
        self.tone = false;
        if cut {
            self.stage = Stage::Off;
            self.env = 0;
            self.prog.at = 0;
        } else if self.stage != Stage::Off {
            self.stage = Stage::Release;
        }
    }

    /// The block's control work; returns the amplitude to reach (Q15).
    fn control(&mut self, extra: i32) -> i32 {
        let i = self.inst;
        match self.stage {
            Stage::Off => {}
            Stage::Attack => {
                if i.attack == 0 {
                    self.env = ONE;
                } else {
                    self.env += ONE / i.attack as i32;
                }
                if self.env >= ONE {
                    self.env = ONE;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let s = i.sustain;
                self.env = s + (((self.env - s) as i64 * i.decay as i64) >> 16) as i32;
                if i.sustain == 0 && self.env < 64 {
                    self.stage = Stage::Off;
                    self.env = 0;
                }
            }
            Stage::Release => {
                self.env = ((self.env as i64 * i.release as i64) >> 16) as i32;
                if self.env < 64 {
                    self.stage = Stage::Off;
                    self.env = 0;
                }
            }
        }
        self.fenv = ((self.fenv as i64 * i.sweep_fall as i64) >> 16) as i32;
        self.drop = ((self.drop as i64 * i.drop_fall as i64) >> 16) as i32;
        self.pitch.tick();
        self.vol.tick();
        self.gain.tick();
        self.cut.tick();
        self.age = self.age.saturating_add(1);
        // Vibrato: rate in 1/8 Hz; a block is 32/22050 s.
        self.vib = self
            .vib
            .wrapping_add(u32::from(i.vib_rate) * (((1u64 << 32) * 32 / 22050 / 8) as u32));
        let vib = (sine(self.vib) * i32::from(i.vib_depth) * 16) >> 15;
        let drop = (i32::from(i.drop) * 256 * self.drop) >> 16;
        let p = self.pitch.now + vib + drop + extra;
        let inc = pitch_inc(p);
        self.phase_inc = inc;
        // Unison: the second oscillator 4 cents a step higher; SUPER's
        // side saws as far above and below.
        if i.wave == wave::SUPER {
            let d = i32::from(if i.unison == 0 { 6 } else { i.unison }) * 10;
            self.phase2_inc = pitch_inc(p + d);
            self.phase3_inc = pitch_inc(p - d);
        } else {
            self.phase2_inc = if i.unison > 0 {
                pitch_inc(p + i32::from(i.unison) * 10)
            } else {
                0
            };
        }
        // Amplitude: envelope x note volume x set volume x instrument.
        let a = (((self.env as i64 * self.vol.now as i64) >> 16) * self.gain.now as i64) >> 16;
        ((a * i64::from(i.volume)) >> 8) as i32 >> 1 // Q15
    }
}

/// A voice's two oscillator steps for one block.
#[derive(Clone, Copy, Default)]
struct Steps {
    inc: u32,
    inc2: u32,
    inc3: u32,
}

/// The music player.
#[derive(Clone, Copy)]
struct Player {
    /// Bank offset of the song; 0: none.
    song: usize,
    chans: usize,
    rows: usize,
    order_len: usize,
    loop_at: usize,
    row_len: u32,
    pats: usize,
    order: usize,
    row: usize,
    acc: u32,
    inst: [u8; MUSIC_CHANNELS],
    chan_vol: [u8; MUSIC_CHANNELS],
    send: [u8; MUSIC_CHANNELS],
    vol: Ramp,
    stopping: bool,
    echo_len: usize,
    echo_fb: i32,
    /// How far a kick pushes the other channels down (Q16), and the
    /// push now.
    duck_depth: i32,
    duck_fall: i32,
    duck: i32,
    /// Per channel: its filter cutoff byte from an `fx::FILTER` (0: the
    /// instrument's), its last note and volume, and what is left of
    /// its roll (notes still to play, the next one's place in the row
    /// and the distance between them, both in the row's 1/16 samples).
    cut: [u8; MUSIC_CHANNELS],
    note: [u8; MUSIC_CHANNELS],
    nvol: [u8; MUSIC_CHANNELS],
    roll: [u8; MUSIC_CHANNELS],
    roll_next: [u32; MUSIC_CHANNELS],
    roll_every: [u32; MUSIC_CHANNELS],
}

impl Player {
    const fn new() -> Player {
        Player {
            song: 0,
            chans: 0,
            rows: 0,
            order_len: 0,
            loop_at: 0,
            row_len: 0,
            pats: 0,
            order: 0,
            row: 0,
            acc: 0,
            inst: [0; MUSIC_CHANNELS],
            chan_vol: [0; MUSIC_CHANNELS],
            send: [0; MUSIC_CHANNELS],
            vol: Ramp {
                now: 0,
                to: 0,
                left: 0,
            },
            stopping: false,
            echo_len: 0,
            echo_fb: 0,
            duck_depth: 0,
            duck_fall: 0,
            duck: 0,
            cut: [0; MUSIC_CHANNELS],
            note: [0; MUSIC_CHANNELS],
            nvol: [0; MUSIC_CHANNELS],
            roll: [0; MUSIC_CHANNELS],
            roll_next: [0; MUSIC_CHANNELS],
            roll_every: [0; MUSIC_CHANNELS],
        }
    }
}

/// A command waiting for its sample.
#[derive(Clone, Copy, Default)]
struct Waiting {
    at: u64,
    cmd: SoundCmd,
}

/// The synthesiser. `ECHO` is the music echo's length in samples (0:
/// no echo).
pub struct Synth<const ECHO: usize> {
    voices: [Voice; VOICES],
    player: Player,
    queue: [Waiting; QUEUE],
    queued: usize,
    pos: u64,
    echo: [i16; ECHO],
    echo_at: usize,
    dropped: u32,
}

impl<const ECHO: usize> Default for Synth<ECHO> {
    fn default() -> Self {
        Self::new()
    }
}

const VOICE0: Voice = Voice {
    inst: Inst {
        wave: 0,
        duty: 0,
        attack: 0,
        decay: 0,
        sustain: 0,
        release: 0,
        cutoff: 0,
        res: 0,
        sweep: 0,
        sweep_fall: 0,
        drop: 0,
        drop_fall: 0,
        vib_depth: 0,
        vib_rate: 0,
        volume: 0,
        drive: 0,
        unison: 0,
    },
    stage: Stage::Off,
    env: 0,
    fenv: 0,
    drop: 0,
    pitch: Ramp {
        now: 0,
        to: 0,
        left: 0,
    },
    vol: Ramp {
        now: 0,
        to: 0,
        left: 0,
    },
    gain: Ramp {
        now: 0,
        to: 0,
        left: 0,
    },
    cut: Ramp {
        now: 0,
        to: 0,
        left: 0,
    },
    vib: 0,
    phase: 0,
    phase2: 0,
    phase3: 0,
    nacc: 0,
    lfsr: 0,
    low: 0,
    band: 0,
    amp: 0,
    age: 0,
    prog: Prog {
        at: 0,
        start: 0,
        wait: 0,
        loops: 0,
        shift: 0,
        vol: 0,
    },
    phase_inc: 0,
    phase2_inc: 0,
    phase3_inc: 0,
    tone: false,
};

impl<const ECHO: usize> Synth<ECHO> {
    /// A silent synth at sample 0. All zero bytes (it may live in a
    /// zeroed static).
    pub const fn new() -> Self {
        Synth {
            voices: [VOICE0; VOICES],
            player: Player::new(),
            queue: [Waiting {
                at: 0,
                cmd: SoundCmd {
                    op: 0,
                    voice: 0,
                    a: 0,
                    b: 0,
                    c: 0,
                    d: 0,
                },
            }; QUEUE],
            queued: 0,
            pos: 0,
            echo: [0; ECHO],
            echo_at: 0,
            dropped: 0,
        }
    }

    /// Samples rendered so far: the synth's clock.
    pub fn pos(&self) -> u64 {
        self.pos
    }

    /// Commands dropped because the queue was full.
    pub fn dropped(&self) -> u32 {
        self.dropped
    }

    /// Whether any voice still sounds or a song plays.
    pub fn busy(&self) -> bool {
        self.player.song != 0 || self.voices.iter().any(|v| v.stage != Stage::Off)
    }

    /// Commands waiting for their sample.
    pub fn queued(&self) -> usize {
        self.queued
    }

    /// Where the song is: `order << 16 | row`, or [`NO_MUSIC`].
    pub fn music_pos(&self) -> u32 {
        let p = &self.player;
        if p.song == 0 {
            NO_MUSIC
        } else {
            ((p.order as u32) << 16) | p.row as u32
        }
    }

    /// Back to silence at sample 0, the queue emptied.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Queues `cmd` for sample `at` (a sample already past plays at the
    /// next block). Returns false when the queue is full.
    pub fn push(&mut self, at: u64, cmd: SoundCmd) -> bool {
        if self.queued == QUEUE {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        self.queue[self.queued] = Waiting { at, cmd };
        self.queued += 1;
        true
    }

    /// Mixes `out.len()` samples (a multiple of [`BLOCK`]) of `bank`'s
    /// sound ADDED to `out`, at Q15 per voice divided by four.
    pub fn render(&mut self, bank: &[u8], out: &mut [i32]) {
        debug_assert!(out.len().is_multiple_of(BLOCK));
        for chunk in out.as_chunks_mut::<BLOCK>().0 {
            self.block(bank, chunk);
        }
    }

    fn block(&mut self, bank: &[u8], out: &mut [i32; BLOCK]) {
        let end = self.pos + BLOCK as u64;
        // Commands due before this block ends, in their order of time
        // (and of arrival for equal times).
        loop {
            let mut best: Option<usize> = None;
            for i in 0..self.queued {
                if self.queue[i].at < end
                    && best.is_none_or(|b| self.queue[i].at < self.queue[b].at)
                {
                    best = Some(i);
                }
            }
            let Some(i) = best else { break };
            let w = self.queue[i];
            self.queue.copy_within(i + 1..self.queued, i);
            self.queued -= 1;
            self.apply(bank, w.cmd);
        }
        self.music(bank);
        for v in 0..VOICES {
            self.program(bank, v);
        }
        let mut send = [0i32; BLOCK];
        let mvol = self.player.vol.now;
        for v in 0..VOICES {
            if self.voices[v].stage == Stage::Off && self.voices[v].amp == 0 {
                continue;
            }
            let music = v >= GAME_VOICES as usize;
            let ch = v.wrapping_sub(GAME_VOICES as usize);
            let mut target = self.voices[v].control(0);
            let s = Steps {
                inc: self.voices[v].phase_inc,
                inc2: self.voices[v].phase2_inc,
                inc3: self.voices[v].phase3_inc,
            };
            let mut send_lvl = 0;
            if music {
                target = ((target as i64 * mvol as i64) >> 16) as i32;
                if ch > 0 {
                    target = ((target as i64 * (ONE - self.player.duck) as i64) >> 16) as i32;
                }
                target = (target * i32::from(self.player.chan_vol[ch])) >> 8;
                send_lvl = i32::from(self.player.send[ch]);
            }
            let mut buf = [0i32; BLOCK];
            render_voice(&mut self.voices[v], s, target, &mut buf);
            for k in 0..BLOCK {
                out[k] += buf[k] >> 2;
                if send_lvl != 0 {
                    send[k] += (buf[k] * send_lvl) >> 10;
                }
            }
        }
        self.player.vol.tick();
        self.player.duck = ((self.player.duck as i64 * self.player.duck_fall as i64) >> 16) as i32;
        if self.player.stopping && self.player.vol.left == 0 {
            self.stop_music(true);
        }
        let len = self.player.echo_len.min(ECHO);
        if len > 0 {
            let fb = self.player.echo_fb;
            for k in 0..BLOCK {
                let i = (self.echo_at + k) % len;
                let e = i32::from(self.echo[i]);
                out[k] += e;
                let w = send[k] + ((e * fb) >> 8);
                self.echo[i] = w.clamp(-32767, 32767) as i16;
            }
            self.echo_at = (self.echo_at + BLOCK) % len;
        }
        self.pos = end;
    }

    fn free_voice(&self) -> usize {
        let game = &self.voices[..GAME_VOICES as usize];
        if let Some(i) = game.iter().position(|v| v.stage == Stage::Off) {
            return i;
        }
        // Released first, then effects, then held tones; the oldest of
        // the first kind there is.
        let rank = |v: &Voice| match (v.stage, v.tone) {
            (Stage::Release, _) => 0,
            (_, false) => 1,
            _ => 2,
        };
        let mut best = 0;
        for (i, v) in game.iter().enumerate() {
            let b = &game[best];
            if rank(v) < rank(b) || (rank(v) == rank(b) && v.age > b.age) {
                best = i;
            }
        }
        best
    }

    fn voice_of(&self, cmd: &SoundCmd) -> Option<usize> {
        if cmd.voice == ANY_VOICE {
            Some(self.free_voice())
        } else if cmd.voice < GAME_VOICES {
            Some(usize::from(cmd.voice))
        } else {
            None
        }
    }

    fn apply(&mut self, bank: &[u8], c: SoundCmd) {
        match c.op {
            op::SFX => {
                let Some(v) = self.voice_of(&c) else { return };
                if c.a >= byte(bank, 6) {
                    return;
                }
                let at = word(bank, word(bank, 10) + 2 * usize::from(c.a));
                self.voices[v].tone = false;
                let p = &mut self.voices[v].prog;
                *p = Prog {
                    at,
                    start: at,
                    wait: 0,
                    loops: 0,
                    shift: i32::from(c.c),
                    vol: i32::from(if c.b == 0 { 255 } else { c.b }),
                };
            }
            op::TONE => {
                let Some(v) = self.voice_of(&c) else { return };
                let inst = Inst::read(bank, c.a);
                self.voices[v].prog.at = 0;
                self.voices[v].start(inst, i32::from(c.c), c.b, None);
                self.voices[v].tone = true;
            }
            op::SET => {
                let Some(v) = self.voice_of(&c) else { return };
                let blocks = ms_blocks(u32::from(c.d));
                let voice = &mut self.voices[v];
                match c.a {
                    set::PITCH => voice.pitch.set(i32::from(c.c), blocks),
                    set::VOLUME => voice.gain.set(i32::from(c.b) << 8, blocks),
                    set::CUTOFF => voice.cut.set(i32::from(c.b) << 8, blocks),
                    _ => {}
                }
            }
            op::STOP => {
                if c.voice == ANY_VOICE {
                    for v in &mut self.voices[..GAME_VOICES as usize] {
                        v.prog.at = 0;
                        v.release(c.a == 1);
                    }
                } else if c.voice < GAME_VOICES {
                    let v = &mut self.voices[usize::from(c.voice)];
                    v.prog.at = 0;
                    v.release(c.a == 1);
                }
            }
            op::MUSIC => self.start_music(bank, c.a, c.b, usize::from(c.d)),
            op::MUSIC_STOP => {
                if self.player.song != 0 {
                    self.player.vol.set(0, ms_blocks(u32::from(c.d)));
                    self.player.stopping = true;
                }
            }
            op::MUSIC_VOL => {
                self.player
                    .vol
                    .set(i32::from(c.b) << 8, ms_blocks(u32::from(c.d)));
                self.player.stopping = false;
            }
            _ => {}
        }
    }

    fn start_music(&mut self, bank: &[u8], n: u8, vol: u8, order: usize) {
        self.stop_music(true);
        if n >= byte(bank, 7) {
            return;
        }
        let s = word(bank, word(bank, 12) + 2 * usize::from(n));
        let chans = usize::from(byte(bank, s + 2)).min(MUSIC_CHANNELS);
        let rows = usize::from(byte(bank, s + 3));
        let order_len = usize::from(byte(bank, s + 4));
        let row_len = word(bank, s) as u32;
        if s == 0 || chans == 0 || rows == 0 || order_len == 0 || row_len < 16 * BLOCK as u32 {
            return;
        }
        let p = &mut self.player;
        p.song = s;
        p.chans = chans;
        p.rows = rows;
        p.order_len = order_len;
        p.loop_at = usize::from(byte(bank, s + 5)) % order_len;
        p.row_len = row_len;
        let echo_rows = u32::from(byte(bank, s + 6));
        p.echo_len = ((echo_rows * row_len / 16) as usize).min(ECHO);
        p.echo_fb = i32::from(byte(bank, s + 7));
        let duck = byte(bank, s + 9);
        p.duck_depth = i32::from(duck >> 4) * 17 * 257;
        p.duck_fall = fall(u32::from(duck & 15).max(1) * row_len / 16 / BLOCK as u32);
        p.duck = 0;
        p.cut = [0; MUSIC_CHANNELS];
        p.roll = [0; MUSIC_CHANNELS];
        p.pats = s + word(bank, s + 10);
        for c in 0..chans {
            p.chan_vol[c] = byte(bank, s + bank::SONG_HEAD + 2 * c);
            p.send[c] = byte(bank, s + bank::SONG_HEAD + 2 * c + 1);
        }
        p.inst = [0; MUSIC_CHANNELS];
        p.order = order % order_len;
        p.row = 0;
        p.acc = 0;
        p.vol
            .set(i32::from(if vol == 0 { 255 } else { vol }) << 8, 0);
        p.stopping = false;
        self.echo = [0; ECHO];
        self.echo_at = 0;
        self.row(bank);
    }

    fn stop_music(&mut self, cut: bool) {
        self.player.song = 0;
        self.player.stopping = false;
        for v in &mut self.voices[GAME_VOICES as usize..] {
            v.release(cut);
        }
    }

    fn music(&mut self, bank: &[u8]) {
        let p = &mut self.player;
        if p.song == 0 {
            return;
        }
        p.acc += 16 * BLOCK as u32;
        if p.acc >= p.row_len {
            p.acc -= p.row_len;
            p.row += 1;
            if p.row >= p.rows {
                p.row = 0;
                p.order += 1;
                if p.order >= p.order_len {
                    p.order = p.loop_at;
                }
            }
            self.row(bank);
        }
        // Rolls: the row's note again at its evenly spaced places.
        for c in 0..self.player.chans {
            let p = &mut self.player;
            if p.roll[c] > 0 && p.acc >= p.roll_next[c] {
                p.roll[c] -= 1;
                p.roll_next[c] += p.roll_every[c];
                let (note, vol) = (p.note[c], p.nvol[c]);
                self.chan_note(bank, c, note, vol, None);
            }
        }
    }

    /// Starts `note` on music channel `c` with the channel's instrument
    /// and filter; a note on the first channel ducks the others.
    fn chan_note(&mut self, bank: &[u8], c: usize, note: u8, vol: u8, glide: Option<u32>) {
        let p = &mut self.player;
        p.note[c] = note;
        p.nvol[c] = vol;
        if c == 0 && p.chans > 1 {
            p.duck = p.duck_depth;
        }
        let cut = p.cut[c];
        let inst = Inst::read(bank, p.inst[c]);
        let v = &mut self.voices[GAME_VOICES as usize + c];
        v.start(inst, i32::from(note) * 256, vol, glide);
        if cut != 0 {
            v.cut.set(i32::from(cut) << 8, 0);
        }
    }

    /// Plays the notes of the player's current row.
    fn row(&mut self, bank: &[u8]) {
        let p = self.player;
        let order_at = p.song + bank::SONG_HEAD + 2 * p.chans + p.order * p.chans;
        for c in 0..p.chans {
            let pat = byte(bank, order_at + c);
            if pat == 0xFF {
                continue;
            }
            let r = p.pats + (usize::from(pat) * p.rows + p.row) * bank::ROW_BYTES;
            let (note, inst, f) = (byte(bank, r), byte(bank, r + 1), byte(bank, r + 2));
            if inst != 0 {
                self.player.inst[c] = inst - 1;
            }
            self.player.roll[c] = 0;
            if f & 0xF0 == fx::FILTER {
                self.player.cut[c] = (f & 15) * 17;
            }
            let v = &mut self.voices[GAME_VOICES as usize + c];
            if note == NOTE_OFF {
                v.release(false);
            } else if (1..=127).contains(&note) {
                let vol = if f & 0xF0 == fx::VOLUME {
                    (f & 15) * 17
                } else {
                    255
                };
                let glide = if f & 0xF0 == fx::GLIDE {
                    let n = u32::from(f & 15).max(1);
                    Some(((p.row_len / 16) * n / 16 / BLOCK as u32).max(1))
                } else {
                    None
                };
                self.chan_note(bank, c, note, vol, glide);
                let n = u32::from(f & 15);
                if f & 0xF0 == fx::ROLL && n >= 2 {
                    let every = p.row_len / n;
                    self.player.roll[c] = (n - 1) as u8;
                    self.player.roll_every[c] = every;
                    self.player.roll_next[c] = every;
                }
            } else if f & 0xF0 == fx::FILTER && v.stage != Stage::Off {
                // A held note's filter moves over the row.
                let to = if f & 15 == 0 {
                    v.inst.cutoff
                } else {
                    (f & 15) * 17
                };
                v.cut
                    .set(i32::from(to) << 8, (p.row_len / 16 / BLOCK as u32).max(1));
            }
        }
    }

    /// Runs the effect steps due on voice `v`.
    fn program(&mut self, bank: &[u8], v: usize) {
        let voice = &mut self.voices[v];
        if voice.prog.at == 0 {
            return;
        }
        if voice.prog.wait > 0 {
            voice.prog.wait -= 1;
            return;
        }
        // At most 16 steps a block, so a loop with no wait cannot hang.
        for _ in 0..16 {
            let at = voice.prog.at;
            let (s, a, b, c) = (
                byte(bank, at),
                byte(bank, at + 1),
                byte(bank, at + 2),
                byte(bank, at + 3),
            );
            voice.prog.at = at + 4;
            let shift = voice.prog.shift;
            match s {
                step::NOTE => {
                    let vol = ((i32::from(if c == 0 { 255 } else { c }) * voice.prog.vol) >> 8)
                        .clamp(1, 255) as u8;
                    let prog = voice.prog;
                    voice.start(Inst::read(bank, a), i32::from(b) * 256 + shift, vol, None);
                    voice.prog = prog;
                }
                step::WAIT => {
                    let blocks = ms_blocks(u32::from(a) | u32::from(b) << 8);
                    if blocks > 0 {
                        voice.prog.wait = blocks - 1;
                        return;
                    }
                }
                step::SLIDE => voice.pitch.set(i32::from(a) * 256 + shift, code_blocks(b)),
                step::OFF => voice.release(false),
                step::VOL => {
                    let to = (i32::from(a) * voice.prog.vol) >> 8;
                    voice.vol.set(to << 8, code_blocks(b));
                }
                step::LOOP => {
                    if b == 0 || voice.prog.loops < b {
                        voice.prog.loops = voice.prog.loops.saturating_add(1);
                        voice.prog.at = voice.prog.start + 4 * usize::from(a);
                    }
                }
                _ => {
                    // END, or anything unknown: let the note go.
                    voice.prog.at = 0;
                    voice.release(false);
                    return;
                }
            }
        }
    }
}

/// One block of one voice into `buf`.
fn render_voice(v: &mut Voice, s: Steps, target: i32, buf: &mut [i32; BLOCK]) {
    let i = v.inst;
    // Filter for this block.
    let cut = (v.cut.now >> 8) + ((i32::from(i.sweep) * 2 * v.fenv) >> 16);
    let filtered = i.cutoff != 255 || v.cut.now >> 8 != 255;
    // Trapezoidal (zero-delay) state-variable filter: stable at every
    // cutoff and damping, so a bright, barely resonant filter never
    // rings at the top of the band. `g` = tan(pi fc / rate) and the
    // damping `k` (2.0 = no resonance) are Q15; one division a block.
    let g = i64::from(tables::CUTOFF[cut.clamp(0, 255) as usize]);
    let k = i64::from(ONE - i32::from(i.res) * 243);
    let a1 = if filtered {
        (1i64 << 30) / ((1 << 15) + ((g * (g + k)) >> 15))
    } else {
        0
    };
    let a2 = (g * a1) >> 15;
    let a3 = (g * a2) >> 15;
    let mode = if i.wave == wave::PULSE { 0 } else { i.duty };
    let step = (target - v.amp) / BLOCK as i32;
    let dt = (s.inc >> 16) as i32;
    let dt2 = (s.inc2 >> 16) as i32;
    let dt3 = (s.inc3 >> 16) as i32;
    for out in buf.iter_mut() {
        let mut x = osc(v, &i, s.inc, dt, 0);
        if i.wave == wave::SUPER {
            let sum = x + osc(v, &i, s.inc2, dt2, 1) + osc(v, &i, s.inc3, dt3, 2);
            x = sum * 3 / 8;
        } else if i.unison > 0 && (i.wave == wave::SAW || i.wave == wave::PULSE) {
            x = (x + osc(v, &i, s.inc2, dt2, 1)) >> 1;
        }
        if filtered {
            // `band` and `low` hold the two integrators' states.
            let ic1 = i64::from(v.band);
            let ic2 = i64::from(v.low);
            let v3 = i64::from(x) - ic2;
            let v1 = (a1 * ic1 + a2 * v3) >> 15;
            let v2 = ic2 + ((a2 * ic1 + a3 * v3) >> 15);
            v.band = (2 * v1 - ic1).clamp(-196_608, 196_608) as i32;
            v.low = (2 * v2 - ic2).clamp(-196_608, 196_608) as i32;
            let y = match mode {
                1 => i64::from(x) - ((k * v1) >> 15) - v2,
                2 => v1,
                _ => v2,
            };
            x = y.clamp(-98_304, 98_304) as i32;
        }
        if i.drive > 0 {
            x = soft(x, 256 + 96 * i32::from(i.drive));
        }
        v.amp += step;
        *out = ((x as i64 * v.amp as i64) >> 15) as i32;
    }
    v.amp = target;
}

/// One oscillator sample (Q15), moving its phase.
fn osc(v: &mut Voice, i: &Inst, inc: u32, dt: i32, which: u8) -> i32 {
    let phase = match which {
        0 => &mut v.phase,
        1 => &mut v.phase2,
        _ => &mut v.phase3,
    };
    let p = *phase;
    *phase = p.wrapping_add(inc);
    let t = (p >> 16) as i32;
    match i.wave {
        wave::SAW | wave::SUPER => ((t << 1) - ONE) / 2 - blep(t, dt),
        wave::PULSE => {
            let duty = if i.duty == 0 { 128 } else { i32::from(i.duty) };
            let d = duty << 8;
            let naive = if t < d { 32767 } else { -32767 };
            naive + blep(t, dt) - blep((t + ONE - d) & 0xFFFF, dt)
        }
        wave::TRIANGLE => {
            let x = (t << 2) - 2 * ONE; // -2..2 in Q16
            ((if x < 0 { -x } else { x }) - ONE) / 2
        }
        wave::SINE => sine(p),
        _ => {
            // Noise: the shift register steps 8 times per cycle of the
            // pitch's frequency.
            let total = u64::from(v.nacc) + u64::from(inc) * 8;
            v.nacc = total as u32;
            for _ in 0..(total >> 32) {
                let l = v.lfsr;
                let bit = (l ^ (l >> 1)) & 1;
                let mut n = (l >> 1) | (bit << 14);
                if i.wave == wave::METAL {
                    n = (n & !(1 << 6)) | (bit << 6);
                }
                v.lfsr = n;
            }
            if v.lfsr & 1 != 0 { 24000 } else { -24000 }
        }
    }
}
