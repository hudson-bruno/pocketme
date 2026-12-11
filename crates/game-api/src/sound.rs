//! Sound, from version 4: what a game hands the console to be heard.
//!
//! The console has a small synthesiser and a music player. A game never
//! makes samples itself. It does two things:
//!
//! * Once, it copies its **sound bank** into the console's `bank` buffer
//!   ([`crate::request::SOUND_BANK`]). The bank holds its instruments,
//!   its sound effects (short programs of notes and slides) and its songs
//!   (patterns of notes, played by the console on its own voices). The
//!   format is below; `game-kit` builds one at compile time.
//! * In every call it may write up to `sound_cap` [`SoundCmd`]s: play
//!   effect 3, hold a tone on voice 1 and move its pitch, start song 0,
//!   and so on ([`op`]).
//!
//! Timing: a command takes effect [`LEAD`] samples after the game time
//! of its call (plus any [`op::AT`] offset), on the console's sample
//! clock. So the sound of a run does not depend on how often the game is
//! called, and a command written for an event that happened between two
//! calls can say when it happened.
//!
//! Every number a game writes keeps the contract's rule: 0 is "nothing"
//! or "the default". A volume of 0 in [`op::SFX`], [`op::TONE`] and
//! [`op::MUSIC`] means full volume (255); only [`op::SET`] with
//! [`set::VOLUME`] can set a voice silent.

/// Samples a second.
pub const RATE: u32 = 22_050;

/// Samples between a call's game time and the moment its commands sound
/// (about 46 ms): room for the console to mix ahead, and for
/// [`op::AT`] offsets back to the start of the call's time step.
pub const LEAD: u32 = 1024;

/// Voices a game may use for effects and tones, numbered from 0. The
/// music player has its own [`MUSIC_CHANNELS`] voices.
pub const GAME_VOICES: u8 = 8;

/// "Any free game voice" in [`SoundCmd::voice`] for [`op::SFX`] and
/// [`op::TONE`]: the console takes a silent voice, or the one that has
/// played longest.
pub const ANY_VOICE: u8 = 0xFF;

/// Most channels (voices) one song may have.
pub const MUSIC_CHANNELS: usize = 6;

/// [`crate::GameFrame::music_pos`] when no song plays.
pub const NO_MUSIC: u32 = u32::MAX;

/// Pitch: a note number times 256, plus 1/256ths of a semitone. Note 69
/// is A at 440 Hz, as in MIDI; 60 is middle C.
pub const SEMITONE: i16 = 256;

/// Bits of [`crate::GameFrame::sound_flags`].
pub mod flag {
    /// The console makes sound: commands are played. Without it the
    /// game may still write commands; they are dropped.
    pub const ON: u32 = 1 << 0;
}

/// One sound command: 8 bytes in both worlds.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundCmd {
    /// What to do: [`op`].
    pub op: u8,
    /// The game voice, `0..GAME_VOICES`, or [`ANY_VOICE`].
    pub voice: u8,
    /// First small argument (see each [`op`]).
    pub a: u8,
    /// Second small argument: usually a volume.
    pub b: u8,
    /// A signed argument: usually a pitch.
    pub c: i16,
    /// An unsigned argument: usually a time in milliseconds.
    pub d: u16,
}

/// What a [`SoundCmd`] does.
pub mod op {
    /// Nothing.
    pub const NOP: u8 = 0;
    /// The commands after this one in the same call happen `c << 16 | d`
    /// (an `i32`) microseconds after the call's game time; negative is
    /// before it. The console plays at once what is too late to play on
    /// time.
    pub const AT: u8 = 1;
    /// Plays effect `a` from the bank on `voice`: volume `b` (0: full),
    /// every note of it moved by pitch `c`.
    pub const SFX: u8 = 2;
    /// Starts instrument `a` on `voice` at pitch `c`, volume `b` (0:
    /// full), and holds it until [`STOP`]. A tone for an engine or a
    /// wind: move it with [`SET`].
    pub const TONE: u8 = 3;
    /// Changes one thing on a playing `voice`: `a` is a [`super::set`]
    /// value. The change takes `d` milliseconds.
    pub const SET: u8 = 4;
    /// Lets `voice` go (its instrument's release); `a` = 1 cuts it at
    /// once. [`super::ANY_VOICE`] stops every game voice.
    pub const STOP: u8 = 5;
    /// Plays song `a` from the bank from order `d`, volume `b` (0:
    /// full). A song already playing is replaced.
    pub const MUSIC: u8 = 6;
    /// Fades the song out over `d` milliseconds, then stops it.
    pub const MUSIC_STOP: u8 = 7;
    /// Moves the music volume to `b` (0 is silent here) over `d`
    /// milliseconds.
    pub const MUSIC_VOL: u8 = 8;
}

/// What [`op::SET`] changes (its `a`).
pub mod set {
    /// The pitch, to `c`.
    pub const PITCH: u8 = 0;
    /// The volume, to `b` (0 is silent).
    pub const VOLUME: u8 = 1;
    /// The filter, to cutoff `b` (as an instrument's byte 6).
    pub const CUTOFF: u8 = 2;
}

/// The sound bank's layout. All numbers little-endian; offsets count
/// from the start of the bank.
///
/// ```text
///  0  "PMSB"
///  4  format (FORMAT)            5  instruments    6  effects   7  songs
///  8  u16 length, CRC included
/// 10  u16 offset of the effect table (u16 offset per effect)
/// 12  u16 offset of the song table (u16 offset per song)
/// 14  u16 0
/// 16  instruments, INST_BYTES each
///  …  effects, songs
/// end-4  CRC-32 of everything before it
/// ```
///
/// An **instrument** (16 bytes): `wave`, `duty`, attack, decay, sustain
/// level, release, cutoff, resonance, filter sweep (`i8`), its time,
/// pitch drop (`i8` semitones), its time, vibrato depth (1/16
/// semitone), vibrato rate (1/8 Hz), volume, `drive << 4 | unison`.
/// Times are codes: `t * t / 16` milliseconds (0 to about 4 s). Cutoff
/// 255 is no filter.
///
/// An **effect** is a list of 4-byte steps `[step, a, b, c]` ([`step`]),
/// ending with [`step::END`]; its notes are moved by the command's pitch.
///
/// A **song**: `u16` row length in 1/16ths of a sample, channels, rows
/// per pattern, order length, loop order, echo rows, echo feedback,
/// patterns, the duck byte ([`duck`]), `u16` offset of the patterns; then per channel
/// `[volume, echo send]`; then the order: per entry one pattern number
/// per channel (`0xFF`: rest); then the patterns, 3 bytes a row:
/// `[note, instrument + 1 (0: keep), fx]`. A note is `1..=127`, or
/// [`NOTE_OFF`], or 0 for nothing. `fx`: `0x1v` volume `v * 17`, `0x2n`
/// glide from the last note over `n` sixteenths of a row… see [`fx`].
pub mod bank {
    /// The first four bytes.
    pub const MAGIC: [u8; 4] = *b"PMSB";
    /// This layout.
    pub const FORMAT: u8 = 1;
    /// Bytes before the first instrument.
    pub const HEADER: usize = 16;
    /// Bytes per instrument.
    pub const INST_BYTES: usize = 16;
    /// Bytes per pattern row.
    pub const ROW_BYTES: usize = 3;
    /// Bytes of a song's head, before its channel list.
    pub const SONG_HEAD: usize = 12;
}

/// Instrument waves (byte 0).
pub mod wave {
    /// A pulse; byte 1 is its width (128: square).
    pub const PULSE: u8 = 0;
    /// A saw.
    pub const SAW: u8 = 1;
    /// A triangle.
    pub const TRIANGLE: u8 = 2;
    /// A sine.
    pub const SINE: u8 = 3;
    /// Noise; its pitch sets how bright it is.
    pub const NOISE: u8 = 4;
    /// Short-loop noise: a metal ring.
    pub const METAL: u8 = 5;
    /// Three saws, one on the note and one each side of it, `unison`
    /// 4-cent steps away (0: 6 steps): a wide lead, a stab, a pad. The
    /// filter kind is byte 1 as for the other waves.
    pub const SUPER: u8 = 6;
}

/// A song's duck byte (head byte 9): `depth << 4 | rows`. Each note
/// that starts on the song's first channel (its kick) pushes every
/// other channel down by `depth * 17 / 255` of its level; they come
/// back over `rows` rows (95 % of the way). 0: no ducking.
pub mod duck {
    /// Depth `d` (0..=15) and recovery `rows` (1..=15) as the byte.
    pub const fn byte(d: u8, rows: u8) -> u8 {
        (d & 15) << 4 | (rows & 15)
    }
}

/// The steps of an effect.
pub mod step {
    /// The end.
    pub const END: u8 = 0;
    /// Note `b` on instrument `a`, volume `c` (0: full).
    pub const NOTE: u8 = 1;
    /// Waits `a | b << 8` milliseconds.
    pub const WAIT: u8 = 2;
    /// Slides to note `a` in time code `b`.
    pub const SLIDE: u8 = 3;
    /// Lets the note go (release).
    pub const OFF: u8 = 4;
    /// Moves the volume to `a` in time code `b`.
    pub const VOL: u8 = 5;
    /// Goes back to step `a`, `b` times (0: until stopped).
    pub const LOOP: u8 = 6;
}

/// A pattern note that lets the channel's note go.
pub const NOTE_OFF: u8 = 0x80;

/// Pattern effects (the high half of `fx`).
pub mod fx {
    /// `0x1v`: this note's volume is `v * 17`.
    pub const VOLUME: u8 = 0x10;
    /// `0x2n`: the note glides from the channel's last pitch over `n`
    /// sixteenths of a row (`n` = 0: a sixteenth).
    pub const GLIDE: u8 = 0x20;
    /// `0x3n`: the channel's filter cutoff becomes `n * 17` (`n` = 0:
    /// each instrument's own) for this note and the ones after it. On a
    /// row with no note, the playing note's cutoff moves there over the
    /// row.
    pub const FILTER: u8 = 0x30;
    /// `0x4n`: the row's note plays `n` times, evenly over the row (a
    /// roll; `n` below 2: once).
    pub const ROLL: u8 = 0x40;
}

/// Milliseconds of a time code.
pub const fn code_ms(t: u8) -> u32 {
    (t as u32 * t as u32) / 16
}

/// Whether `bytes` is a bank this console can read: magic, format,
/// length and CRC-32 (its own tables are checked again as they are
/// read).
pub fn bank_ok(bytes: &[u8]) -> bool {
    if bytes.len() < bank::HEADER + 4 || bytes[..4] != bank::MAGIC || bytes[4] != bank::FORMAT {
        return false;
    }
    let len = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    if len != bytes.len() {
        return false;
    }
    let (body, crc) = bytes.split_at(len - 4);
    crate::file::crc32(body) == u32::from_le_bytes([crc[0], crc[1], crc[2], crc[3]])
}
