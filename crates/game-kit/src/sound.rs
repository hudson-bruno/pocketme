//! Sound: [`Sound`] writes this call's sound commands, and [`BankMaker`]
//! builds a sound bank at compile time.
//!
//! The console plays everything ([`game_api::sound`] explains the
//! contract). A game makes its bank once, as a constant:
//!
//! ```
//! use game_kit::sound::{BankMaker, Instrument, Step, Song, REST};
//! use game_kit::api::sound::wave;
//!
//! const fn make() -> BankMaker<1024> {
//!     let mut b = BankMaker::new();
//!     let beep = b.inst(Instrument { wave: wave::PULSE, release: 20, ..Instrument::NONE });
//!     b.sfx(&[Step::note(beep, 72, 0), Step::wait(60), Step::slide(84, 12), Step::wait(80)]);
//!     b.song(&Song {
//!         row_len: 33_075,
//!         rows: 4,
//!         channels: &[(255, 0)],
//!         order: &[&[0]],
//!         patterns: &[(beep, "C4 . E4 G4")],
//!         ..Song::NONE
//!     });
//!     b
//! }
//! const MADE: BankMaker<1024> = make();
//! static BANK: [u8; MADE.len()] = MADE.bytes();
//! assert!(game_kit::api::sound::bank_ok(&BANK));
//! ```
//!
//! and in `update` hands it over with [`Sound::bank`] (only copied when
//! the console does not hold it yet), then plays: `ctx.sound().sfx(0, 0,
//! 0)`.

use game_api::sound::{
    ANY_VOICE, GAME_VOICES, NO_MUSIC, NOTE_OFF, SoundCmd, bank, flag, fx, op, set, step,
};
use game_api::{file::crc32, request};

use crate::Ctx;

/// A pattern row with no note (in [`Song::order`]: a channel at rest).
pub const REST: u8 = 0xFF;

/// The commands of one call. Get it with [`Ctx::sound`].
///
/// Every method returns whether the command fitted in this call's list;
/// when the console makes no sound nothing fits and nothing happens.
pub struct Sound<'a> {
    pub(crate) ctx: &'a mut Ctx,
}

impl Sound<'_> {
    /// Whether the console plays sound at all.
    pub fn on(&self) -> bool {
        self.ctx.f.sound_flags & flag::ON != 0 && !self.ctx.f.sound.is_null()
    }

    /// Hands the console `bytes` as this game's bank, unless it holds a
    /// bank of that length already. Call it in every `update`: it costs
    /// nothing once the console has it. Returns whether the console has
    /// (or is being handed) it. A game with more than one bank changes
    /// to another with [`Sound::bank_switch`] (this one tells banks
    /// apart only by their length).
    pub fn bank(&mut self, bytes: &[u8]) -> bool {
        let f = &mut self.ctx.f;
        if f.bank.is_null() || bytes.len() > usize::from(f.bank_cap) {
            return false;
        }
        if usize::from(f.bank_len) == bytes.len() {
            return true;
        }
        // SAFETY: `bank` has `bank_cap` bytes for this call, and `bytes`
        // fits in it (checked above).
        unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), f.bank, bytes.len()) };
        f.bank_len = bytes.len() as u16;
        f.requests |= request::SOUND_BANK;
        true
    }

    /// Hands the console `bytes` as this game's bank even when it holds
    /// a bank of that length already: for a game with more than one
    /// bank, to change to another. Everything the old bank played stops
    /// (the song and every game voice); this call's commands play with
    /// the new one, whatever their order. It copies the whole bank, so
    /// call it once per change and [`Sound::bank`] in the other calls.
    /// Returns whether the console is being handed it.
    pub fn bank_switch(&mut self, bytes: &[u8]) -> bool {
        let f = &mut self.ctx.f;
        if f.bank.is_null() || bytes.len() > usize::from(f.bank_cap) {
            return false;
        }
        // SAFETY: as in `bank`.
        unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), f.bank, bytes.len()) };
        f.bank_len = bytes.len() as u16;
        f.requests |= request::SOUND_BANK;
        true
    }

    /// Where the song is: `(order, row)`, or `None` when none plays.
    pub fn music_pos(&self) -> Option<(u16, u16)> {
        let p = self.ctx.f.music_pos;
        (p != NO_MUSIC).then_some(((p >> 16) as u16, p as u16))
    }

    /// Adds one command. False when the list is full or missing.
    pub fn cmd(&mut self, c: SoundCmd) -> bool {
        let f = &mut self.ctx.f;
        if f.sound.is_null() || f.sound_len >= f.sound_cap {
            return false;
        }
        // SAFETY: `sound` has `sound_cap` commands; `sound_len` is below.
        unsafe { f.sound.add(usize::from(f.sound_len)).write(c) };
        f.sound_len += 1;
        true
    }

    /// The commands after this one sound `us` microseconds after this
    /// call's game time (negative: before it). For an event that
    /// happened between two calls.
    pub fn at_us(&mut self, us: i32) -> bool {
        self.cmd(SoundCmd {
            op: op::AT,
            c: (us >> 16) as i16,
            d: us as u16,
            ..SoundCmd::default()
        })
    }

    /// Plays effect `n` on any free voice: volume `vol` (0: full), moved
    /// by `pitch` (in 1/256 semitones).
    pub fn sfx(&mut self, n: u8, vol: u8, pitch: i16) -> bool {
        self.sfx_on(ANY_VOICE, n, vol, pitch)
    }

    /// [`Sound::sfx`] on one voice (`0..GAME_VOICES`): it replaces what
    /// that voice played.
    pub fn sfx_on(&mut self, voice: u8, n: u8, vol: u8, pitch: i16) -> bool {
        self.cmd(SoundCmd {
            op: op::SFX,
            voice,
            a: n,
            b: vol,
            c: pitch,
            d: 0,
        })
    }

    /// Holds instrument `inst` on `voice` at `pitch`, volume `vol` (0:
    /// full), until [`Sound::stop`].
    pub fn tone(&mut self, voice: u8, inst: u8, pitch: i16, vol: u8) -> bool {
        self.cmd(SoundCmd {
            op: op::TONE,
            voice,
            a: inst,
            b: vol,
            c: pitch,
            d: 0,
        })
    }

    /// Moves `voice`'s pitch to `pitch` over `ms`.
    pub fn pitch(&mut self, voice: u8, pitch: i16, ms: u16) -> bool {
        self.set(voice, set::PITCH, 0, pitch, ms)
    }

    /// Moves `voice`'s volume to `vol` (0: silent) over `ms`.
    pub fn volume(&mut self, voice: u8, vol: u8, ms: u16) -> bool {
        self.set(voice, set::VOLUME, vol, 0, ms)
    }

    /// Moves `voice`'s filter cutoff to `cut` over `ms`.
    pub fn cutoff(&mut self, voice: u8, cut: u8, ms: u16) -> bool {
        self.set(voice, set::CUTOFF, cut, 0, ms)
    }

    fn set(&mut self, voice: u8, what: u8, b: u8, c: i16, ms: u16) -> bool {
        self.cmd(SoundCmd {
            op: op::SET,
            voice,
            a: what,
            b,
            c,
            d: ms,
        })
    }

    /// Lets `voice` go (its release). [`ANY_VOICE`] lets every game voice
    /// go.
    pub fn stop(&mut self, voice: u8) -> bool {
        self.cmd(SoundCmd {
            op: op::STOP,
            voice,
            ..SoundCmd::default()
        })
    }

    /// Cuts `voice` at once.
    pub fn cut(&mut self, voice: u8) -> bool {
        self.cmd(SoundCmd {
            op: op::STOP,
            voice,
            a: 1,
            ..SoundCmd::default()
        })
    }

    /// Plays song `n` from order `order`, volume `vol` (0: full).
    pub fn music(&mut self, n: u8, vol: u8, order: u16) -> bool {
        self.cmd(SoundCmd {
            op: op::MUSIC,
            a: n,
            b: vol,
            d: order,
            ..SoundCmd::default()
        })
    }

    /// Fades the song out over `ms`.
    pub fn music_stop(&mut self, ms: u16) -> bool {
        self.cmd(SoundCmd {
            op: op::MUSIC_STOP,
            d: ms,
            ..SoundCmd::default()
        })
    }

    /// Moves the music volume to `vol` (0: silent) over `ms`.
    pub fn music_volume(&mut self, vol: u8, ms: u16) -> bool {
        self.cmd(SoundCmd {
            op: op::MUSIC_VOL,
            b: vol,
            d: ms,
            ..SoundCmd::default()
        })
    }
}

const _: () = assert!(GAME_VOICES <= 8);

// ---- The bank, built at compile time --------------------------------

/// An instrument ([`game_api::sound::bank`] says what each byte does).
/// Times are codes: `t * t / 16` milliseconds.
#[derive(Clone, Copy)]
pub struct Instrument {
    pub wave: u8,
    /// Pulse width (128: square); for other waves the filter kind: 0
    /// low-pass, 1 high-pass, 2 band-pass.
    pub duty: u8,
    pub attack: u8,
    pub decay: u8,
    pub sustain: u8,
    pub release: u8,
    /// 255: no filter.
    pub cutoff: u8,
    pub resonance: u8,
    /// Added to the cutoff (times 2) at the note's start, falling away.
    pub sweep: i8,
    pub sweep_time: u8,
    /// Semitones added at the note's start, falling away.
    pub drop: i8,
    pub drop_time: u8,
    /// In 1/16 semitone.
    pub vibrato: u8,
    /// In 1/8 Hz.
    pub vibrato_rate: u8,
    pub volume: u8,
    /// 0..=15.
    pub drive: u8,
    /// 0..=15: a second oscillator this many 4-cent steps higher (for
    /// `wave::SUPER`: the two side saws' distance, 0 meaning 6).
    pub unison: u8,
}

impl Instrument {
    /// Silence's settings: a square at full volume with no filter, held
    /// while the note is.
    pub const NONE: Instrument = Instrument {
        wave: 0,
        duty: 128,
        attack: 0,
        decay: 0,
        sustain: 255,
        release: 0,
        cutoff: 255,
        resonance: 0,
        sweep: 0,
        sweep_time: 0,
        drop: 0,
        drop_time: 0,
        vibrato: 0,
        vibrato_rate: 0,
        volume: 255,
        drive: 0,
        unison: 0,
    };

    const fn bytes(&self) -> [u8; bank::INST_BYTES] {
        [
            self.wave,
            self.duty,
            self.attack,
            self.decay,
            self.sustain,
            self.release,
            self.cutoff,
            self.resonance,
            self.sweep as u8,
            self.sweep_time,
            self.drop as u8,
            self.drop_time,
            self.vibrato,
            self.vibrato_rate,
            self.volume,
            (self.drive & 15) << 4 | (self.unison & 15),
        ]
    }
}

/// One step of an effect.
#[derive(Clone, Copy)]
pub struct Step(pub [u8; 4]);

impl Step {
    /// Note `n` on instrument `inst`, volume `vol` (0: full).
    pub const fn note(inst: u8, n: u8, vol: u8) -> Step {
        Step([step::NOTE, inst, n, vol])
    }
    /// Waits `ms` milliseconds.
    pub const fn wait(ms: u16) -> Step {
        Step([step::WAIT, ms as u8, (ms >> 8) as u8, 0])
    }
    /// Slides to note `n` in time code `t`.
    pub const fn slide(n: u8, t: u8) -> Step {
        Step([step::SLIDE, n, t, 0])
    }
    /// Lets the note go.
    pub const fn off() -> Step {
        Step([step::OFF, 0, 0, 0])
    }
    /// Moves the volume to `v` in time code `t`.
    pub const fn vol(v: u8, t: u8) -> Step {
        Step([step::VOL, v, t, 0])
    }
    /// Goes back to step `to`, `times` times (0: until stopped).
    pub const fn again(to: u8, times: u8) -> Step {
        Step([step::LOOP, to, times, 0])
    }
}

/// A song for [`BankMaker::song`].
#[derive(Clone, Copy)]
pub struct Song<'a> {
    /// One row's length in 1/16ths of a sample: `22050 * 16 * 60 / (BPM
    /// * rows a beat)`. 33,075 is 160 beats a minute in sixteenths.
    pub row_len: u16,
    /// Rows in each pattern.
    pub rows: u8,
    /// The order entry played after the last.
    pub loop_at: u8,
    /// The music echo's delay, in rows (0: no echo).
    pub echo_rows: u8,
    /// How much of the echo comes back (0..=255).
    pub echo_feedback: u8,
    /// The first channel's notes push the others down:
    /// [`game_api::sound::duck::byte`] (0: never).
    pub duck: u8,
    /// Per channel: `(volume, echo send)`.
    pub channels: &'a [(u8, u8)],
    /// Per order entry: one pattern number per channel ([`REST`]: rest).
    pub order: &'a [&'a [u8]],
    /// Per pattern: its instrument and its rows as text, one token a
    /// row: `.` nothing, `-` let go, or a note such as `C4`, `F#2`
    /// (octave -1 to 9; C4 is 60), with any of `vN` (volume `N * 17`,
    /// `N` a hex digit), `gN` (glide over `N` sixteenths of a row),
    /// `fN` (filter cutoff `N * 17` from here on, 0: the instrument's),
    /// `rN` (played `N` times in the row) and `iN` (instrument `N`
    /// instead of the pattern's). One of `v`, `g`, `f`, `r` a row; `.fN`
    /// moves a held note's filter.
    pub patterns: &'a [(u8, &'a str)],
}

impl Song<'_> {
    /// No channels, no patterns.
    pub const NONE: Song<'static> = Song {
        row_len: 33_075,
        rows: 16,
        loop_at: 0,
        echo_rows: 0,
        echo_feedback: 0,
        duck: 0,
        channels: &[],
        order: &[],
        patterns: &[],
    };
}

/// The MIDI number of a note name such as `"C4"` or `"F#2"`. Stops the
/// build on anything else.
pub const fn note(name: &str) -> u8 {
    let b = name.as_bytes();
    match parse_note(b, 0) {
        Some((n, end)) if end == b.len() => n,
        _ => panic!("not a note name"),
    }
}

/// A note at `b[i..]`: its number and where it ends.
const fn parse_note(b: &[u8], mut i: usize) -> Option<(u8, usize)> {
    if i >= b.len() {
        return None;
    }
    let semis: i32 = match b[i] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    i += 1;
    let mut s = semis;
    if i < b.len() && b[i] == b'#' {
        s += 1;
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && b[i] == b'-' {
        neg = true;
        i += 1;
    }
    if i >= b.len() || !b[i].is_ascii_digit() {
        return None;
    }
    let oct = (b[i] - b'0') as i32 * if neg { -1 } else { 1 };
    i += 1;
    let n = 12 * (oct + 1) + s;
    if n < 1 || n > 127 {
        return None;
    }
    Some((n as u8, i))
}

const fn hex(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => panic!("not a hex digit in a pattern"),
    }
}

/// Builds a bank of at most `N` bytes in a `const`. Add instruments
/// first, then effects and songs, then take [`BankMaker::bytes`].
pub struct BankMaker<const N: usize> {
    insts: [[u8; bank::INST_BYTES]; 64],
    ninst: usize,
    /// Effect and song bytes, placed after the tables by `bytes`.
    data: [u8; N],
    used: usize,
    sfx: [u16; 64],
    nsfx: usize,
    songs: [u16; 8],
    nsongs: usize,
}

impl<const N: usize> Default for BankMaker<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> BankMaker<N> {
    /// An empty bank.
    pub const fn new() -> Self {
        BankMaker {
            insts: [[0; bank::INST_BYTES]; 64],
            ninst: 0,
            data: [0; N],
            used: 0,
            sfx: [0; 64],
            nsfx: 0,
            songs: [0; 8],
            nsongs: 0,
        }
    }

    /// Adds an instrument; returns its number.
    pub const fn inst(&mut self, i: Instrument) -> u8 {
        assert!(self.nsfx == 0 && self.nsongs == 0, "instruments come first");
        assert!(self.ninst < 64, "64 instruments at most");
        self.insts[self.ninst] = i.bytes();
        self.ninst += 1;
        (self.ninst - 1) as u8
    }

    const fn put(&mut self, b: u8) {
        assert!(self.used < N, "the bank is too big for its BankMaker");
        self.data[self.used] = b;
        self.used += 1;
    }

    const fn put16(&mut self, v: usize) {
        assert!(v <= 0xFFFF, "a number too big for 16 bits");
        self.put(v as u8);
        self.put((v >> 8) as u8);
    }

    /// Adds an effect (its end is added); returns its number.
    pub const fn sfx(&mut self, steps: &[Step]) -> u8 {
        assert!(self.nsfx < 64, "64 effects at most");
        self.sfx[self.nsfx] = self.used as u16;
        self.nsfx += 1;
        let mut i = 0;
        while i < steps.len() {
            let s = steps[i].0;
            if s[0] == step::NOTE {
                assert!(
                    (s[1] as usize) < self.ninst,
                    "an effect plays a missing instrument"
                );
            }
            self.put(s[0]);
            self.put(s[1]);
            self.put(s[2]);
            self.put(s[3]);
            i += 1;
        }
        self.put(step::END);
        self.put(0);
        self.put(0);
        self.put(0);
        (self.nsfx - 1) as u8
    }

    /// Adds a song; returns its number.
    pub const fn song(&mut self, s: &Song<'_>) -> u8 {
        assert!(self.nsongs < 8, "8 songs at most");
        let chans = s.channels.len();
        assert!(
            chans >= 1 && chans <= game_api::sound::MUSIC_CHANNELS,
            "1 to 6 channels"
        );
        assert!(s.rows > 0 && !s.order.is_empty() && !s.patterns.is_empty());
        assert!(s.order.len() <= 255 && s.patterns.len() <= 255);
        assert!(
            (s.loop_at as usize) < s.order.len(),
            "loop_at past the order"
        );
        let start = self.used;
        self.songs[self.nsongs] = start as u16;
        self.nsongs += 1;
        let pats_rel = bank::SONG_HEAD + 2 * chans + s.order.len() * chans;
        self.put16(s.row_len as usize);
        self.put(chans as u8);
        self.put(s.rows);
        self.put(s.order.len() as u8);
        self.put(s.loop_at);
        self.put(s.echo_rows);
        self.put(s.echo_feedback);
        self.put(s.patterns.len() as u8);
        self.put(s.duck);
        self.put16(pats_rel);
        let mut c = 0;
        while c < chans {
            self.put(s.channels[c].0);
            self.put(s.channels[c].1);
            c += 1;
        }
        let mut o = 0;
        while o < s.order.len() {
            assert!(
                s.order[o].len() == chans,
                "an order entry needs one pattern per channel"
            );
            let mut c = 0;
            while c < chans {
                let p = s.order[o][c];
                assert!(
                    p == REST || (p as usize) < s.patterns.len(),
                    "a missing pattern"
                );
                self.put(p);
                c += 1;
            }
            o += 1;
        }
        let mut p = 0;
        while p < s.patterns.len() {
            self.pattern(s.patterns[p].0, s.patterns[p].1, s.rows);
            p += 1;
        }
        (self.nsongs - 1) as u8
    }

    const fn pattern(&mut self, inst: u8, text: &str, rows: u8) {
        assert!(
            (inst as usize) < self.ninst,
            "a pattern plays a missing instrument"
        );
        let b = text.as_bytes();
        let mut i = 0;
        let mut n = 0;
        loop {
            while i < b.len() && (b[i] == b' ' || b[i] == b'\n' || b[i] == b'|') {
                i += 1;
            }
            if i >= b.len() {
                break;
            }
            let (mut note, mut ins, mut f) = (0u8, 0u8, 0u8);
            if b[i] == b'.' {
                i += 1;
            } else if b[i] == b'-' {
                note = NOTE_OFF;
                i += 1;
            } else {
                match parse_note(b, i) {
                    Some((nn, end)) => {
                        note = nn;
                        i = end;
                    }
                    None => panic!("a bad note in a pattern"),
                }
                ins = inst + 1;
            }
            while i < b.len() && b[i] != b' ' && b[i] != b'\n' && b[i] != b'|' {
                let k = b[i];
                i += 1;
                assert!(i < b.len(), "a pattern ends inside a note");
                match k {
                    b'v' => {
                        f = fx::VOLUME | hex(b[i]);
                        i += 1;
                    }
                    b'g' => {
                        f = fx::GLIDE | hex(b[i]);
                        i += 1;
                    }
                    b'f' => {
                        f = fx::FILTER | hex(b[i]);
                        i += 1;
                    }
                    b'r' => {
                        f = fx::ROLL | hex(b[i]);
                        i += 1;
                    }
                    b'i' => {
                        let mut v = 0u8;
                        while i < b.len() && b[i].is_ascii_digit() {
                            v = v * 10 + (b[i] - b'0');
                            i += 1;
                        }
                        assert!(
                            (v as usize) < self.ninst,
                            "a pattern plays a missing instrument"
                        );
                        ins = v + 1;
                    }
                    _ => panic!("a bad sign after a note in a pattern"),
                }
            }
            self.put(note);
            self.put(ins);
            self.put(f);
            n += 1;
        }
        assert!(
            n == rows as usize,
            "a pattern with the wrong number of rows"
        );
    }

    /// The bank's length in bytes.
    pub const fn len(&self) -> usize {
        self.base() + self.used + 4
    }

    /// Whether nothing was added.
    pub const fn is_empty(&self) -> bool {
        self.ninst == 0 && self.nsfx == 0 && self.nsongs == 0
    }

    const fn base(&self) -> usize {
        bank::HEADER + bank::INST_BYTES * self.ninst + 2 * self.nsfx + 2 * self.nsongs
    }

    /// The bank: `M` must be [`BankMaker::len`].
    pub const fn bytes<const M: usize>(&self) -> [u8; M] {
        assert!(M == self.len(), "the array must be len() bytes");
        assert!(M <= 0xFFFF, "a bank is at most 65,535 bytes");
        let mut out = [0u8; M];
        out[0] = bank::MAGIC[0];
        out[1] = bank::MAGIC[1];
        out[2] = bank::MAGIC[2];
        out[3] = bank::MAGIC[3];
        out[4] = bank::FORMAT;
        out[5] = self.ninst as u8;
        out[6] = self.nsfx as u8;
        out[7] = self.nsongs as u8;
        out[8] = M as u8;
        out[9] = (M >> 8) as u8;
        let sfx_table = bank::HEADER + bank::INST_BYTES * self.ninst;
        let song_table = sfx_table + 2 * self.nsfx;
        out[10] = sfx_table as u8;
        out[11] = (sfx_table >> 8) as u8;
        out[12] = song_table as u8;
        out[13] = (song_table >> 8) as u8;
        let mut i = 0;
        while i < self.ninst {
            let mut k = 0;
            while k < bank::INST_BYTES {
                out[bank::HEADER + i * bank::INST_BYTES + k] = self.insts[i][k];
                k += 1;
            }
            i += 1;
        }
        let base = self.base();
        let mut i = 0;
        while i < self.nsfx {
            let at = base + self.sfx[i] as usize;
            out[sfx_table + 2 * i] = at as u8;
            out[sfx_table + 2 * i + 1] = (at >> 8) as u8;
            i += 1;
        }
        let mut i = 0;
        while i < self.nsongs {
            let at = base + self.songs[i] as usize;
            out[song_table + 2 * i] = at as u8;
            out[song_table + 2 * i + 1] = (at >> 8) as u8;
            i += 1;
        }
        let mut i = 0;
        while i < self.used {
            out[base + i] = self.data[i];
            i += 1;
        }
        let (body, _) = out.split_at(M - 4);
        let crc = crc32(body);
        out[M - 4] = crc as u8;
        out[M - 3] = (crc >> 8) as u8;
        out[M - 2] = (crc >> 16) as u8;
        out[M - 1] = (crc >> 24) as u8;
        out
    }
}
