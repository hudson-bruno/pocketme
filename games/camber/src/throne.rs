//! "ACID THRONE" (original), version B: CAMBER's song on FURNACE (chosen
//! by the owner on 2026-12-11; [`crate::bank`] builds it into its
//! bank). The raw screech and the structured glitch build. Acid hard techno and
//! rawstyle first, with a euphoric release held back for the end.
//! F minor (the release lifts through Db, Ab and Eb and turns on C
//! major back to Fm), 160 beats a minute in sixteenths, one order entry
//! a bar (1.5 s), 48 bars. The kick is channel 0, so every kick ducks
//! the other channels (depth 7, back in 2 rows): hardstyle pumping.
//!
//! Channels: 0 kick (rawstyle: a sine with a 40-semitone punch that
//! falls in about 35 ms, then driven almost square into a held tail on
//! F1, gated by a note-off one sixteenth before the next kick), 1 clap
//! (three quick bursts a hit) and snare rolls, 2 hats (and in the
//! breakdowns the lowest stab or pad voice, or a riser), 3 the acid
//! line (a saw through a very resonant low-pass whose cutoff jumps at
//! every note and falls back, driven after the filter; accents by
//! volume, slides, the filter moved per bar), 4 lead, stabs and the
//! raw screech, 5 the second stab voice, a pad voice or a noise riser.
//!
//! * 0-1 count-in (the countdown): the acid riff with its filter nearly
//!   shut, opening note by note; one kick on each bar's "one"; a noise
//!   riser over both bars; in bar 1 a soft snare crescendo and the raw
//!   screech's build (F4, F4, G#4, G#4, C5, C5, D#5, ever closer). The
//!   noise riser and the build cut on the last sixteenth, and the full
//!   kick lands on bar 2.
//! * 2-9 drop 1: four-on-the-floor rawstyle kick, clap on 2 and 4,
//!   off-beat open hats over closed sixteenths, and the acid riff (the
//!   motif: a quiet F2 pedal with accents on F3, D#3 sliding, C3, G#3
//!   sliding up, C#3, C3 sliding down). Bars 5 and 9 turn the riff
//!   upwards (G#3, A#3, C4); bars 6-9 open the filter and add the raw
//!   screech on the off-beats between the kicks: its call in bar 6 (F4
//!   F4, G#4 C5, rising) and its answer in bar 8 (C#5 C#5, C5 F4,
//!   falling home). The screech is rawstyle's, not a theremin: a
//!   low, driven, band-passed saw whose pitch drops a fourth into each
//!   hit and whose formant falls with it, short hits, no vibrato. Bar 9
//!   rolls the snare and lifts a riser.
//! * 10-13 stomp: a half-time stomping kick, brass stabs (three SUPER
//!   voices: Fm, then Db and Eb with a suspended fourth) between the
//!   kicks, the acid as a growling drone whose filter walks; bar 13 is
//!   the build (kick roll, snare roll, the screech's build, noise
//!   riser).
//! * 14-21 drop 2, the hook: the acid riff wide open with two stab
//!   voices punching on its accents, over the full kick.
//! * 22-25 glitch, a build in steps, every roll on the grid (two or
//!   four hits a sixteenth) and never more than two channels rolling
//!   in one row: bar 22 the drop-2 groove with the hats stuttering on
//!   beat 4; bar 23 the clap answering on its beat 4 and one stab
//!   voice out; bar 24 both stab voices out, the kick steady and the
//!   acid riff's accents gated into 1/32 stutters with silence
//!   between; bar 25 everything chopped tighter and tighter (kick
//!   quarters, eighths, then 32nds and 64ths; the clap a sixteenth
//!   behind it; the acid shortening and opening), cut dead on the last
//!   sixteenth for the breakdown.
//! * 26-31 the atmospheric breakdown: no kick, lush detuned pads that
//!   swell (Fm, Db, Ab, Eb, then Eb and C) and the euphoric melody's
//!   first statement (its bars 1-4, then 7-8); bar 30 a snare
//!   crescendo and a riser, bar 31 the snare roll and a kick roll into
//!   the climax.
//! * 32-43 finale: the soaring supersaw melody over the pounding kick
//!   (Fm Db Ab Eb, Fm Db Eb C, then the second half again), the acid
//!   turned into a rolling bass on the chord roots, a pad voice under
//!   the lead.
//! * 44-47 outro: the acid hook and the stabs once more, then a kick
//!   roll and a riser, and back to the stomp (bar 10).
//!
//! The title screen starts at drop 2 (14, [`HOOK`]).
//! `examples/song_acid.rs` renders it through the song lab.

use game_kit::api::sound::{duck, wave};
use game_kit::sound::{Instrument, REST, Song};

const I: Instrument = Instrument::NONE;

// Instrument numbers (CAMBER's effects use 0..=10).
pub const KICK: u8 = 11;
const CLAP: u8 = 12;
const HAT: u8 = 13;
// 14: the open hat, played with `i14` inside the hat patterns.
const ACID: u8 = 15;
/// Also the finish fanfare's instrument (number 16).
pub const LEAD: u8 = 16;
const STAB: u8 = 17;
const PAD: u8 = 18;
const SCREECH: u8 = 19;
const RISER: u8 = 20;

/// Its instruments, numbers 11 to 20 of the bank.
pub const MUSIC: [Instrument; 10] = [
    // 11 KICK: rawstyle. A sine with a 40-semitone punch that falls in
    // a few tens of milliseconds, then driven almost square: a long,
    // distorted tail on the played note (F1).
    Instrument {
        wave: wave::SINE,
        decay: 50,
        sustain: 120,
        release: 24,
        drop: 40,
        drop_time: 24,
        drive: 15,
        volume: 255,
        ..I
    },
    // 12 CLAP: band-passed noise, a little driven.
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        decay: 46,
        sustain: 0,
        release: 24,
        cutoff: 200,
        resonance: 50,
        drive: 9,
        volume: 255,
        ..I
    },
    // 13 HAT: closed, noise band-passed around 7 kHz (crisp, no hiss
    // at the top of the band).
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        decay: 20,
        sustain: 0,
        release: 12,
        cutoff: 254,
        resonance: 110,
        volume: 255,
        ..I
    },
    // 14 OHAT: open, on the off-beats, band-passed a little lower.
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        decay: 46,
        sustain: 0,
        release: 30,
        cutoff: 250,
        resonance: 90,
        volume: 240,
        ..I
    },
    // 15 ACID: a saw through a very resonant low-pass whose cutoff
    // jumps up at every note and falls back (the squelch), driven
    // after the filter so the resonance screams.
    Instrument {
        wave: wave::SAW,
        decay: 42,
        sustain: 90,
        release: 20,
        cutoff: 80,
        resonance: 225,
        sweep: 50,
        sweep_time: 34,
        drive: 7,
        volume: 255,
        ..I
    },
    // 16 LEAD: the euphoric supersaw (also the finish fanfare).
    Instrument {
        wave: wave::SUPER,
        attack: 6,
        decay: 64,
        sustain: 200,
        release: 44,
        cutoff: 212,
        resonance: 40,
        sweep: 22,
        sweep_time: 44,
        vibrato: 3,
        vibrato_rate: 44,
        drive: 2,
        unison: 7,
        volume: 210,
        ..I
    },
    // 17 STAB: brass-like: three saws, a quick filter blare that
    // closes, a short body.
    Instrument {
        wave: wave::SUPER,
        attack: 10,
        decay: 50,
        sustain: 90,
        release: 34,
        cutoff: 115,
        resonance: 70,
        sweep: 48,
        sweep_time: 46,
        drive: 5,
        unison: 5,
        volume: 240,
        ..I
    },
    // 18 PAD: wide, slow, swelling.
    Instrument {
        wave: wave::SUPER,
        attack: 95,
        decay: 100,
        sustain: 210,
        release: 110,
        cutoff: 140,
        resonance: 50,
        vibrato: 2,
        vibrato_rate: 20,
        unison: 9,
        volume: 170,
        ..I
    },
    // 19 SCREECH: rawstyle's. A saw band-passed around 1.8 kHz (well
    // above the notes, so a nasal, buzzing formant, never a whistle),
    // its pitch dropping a fourth into each hit and its formant falling
    // with it, driven hard; no vibrato, short hits.
    Instrument {
        wave: wave::SAW,
        duty: 2,
        decay: 40,
        sustain: 150,
        release: 24,
        cutoff: 190,
        resonance: 150,
        sweep: 24,
        sweep_time: 40,
        drop: 5,
        drop_time: 24,
        drive: 13,
        unison: 2,
        volume: 175,
        ..I
    },
    // 20 RISER: noise through a low-pass the patterns open row by row.
    Instrument {
        wave: wave::NOISE,
        attack: 110,
        sustain: 255,
        release: 30,
        cutoff: 60,
        resonance: 140,
        volume: 100,
        ..I
    },
];

// Pattern numbers.
const K_ONE: u8 = 0;
const K_4: u8 = 1;
const K_FILL: u8 = 2;
const K_STOMP: u8 = 3;
const K_CHOP: u8 = 4;
const K_BUILD: u8 = 5;
const C_24: u8 = 6;
const C_FILL: u8 = 7;
const C_ROLL: u8 = 8;
const C_HALF: u8 = 9;
const C_CHOP: u8 = 10;
const H_OFF: u8 = 11;
const H_ST: u8 = 12;
const R_UP1: u8 = 13;
const R_UP2: u8 = 14;
const R_SCR: u8 = 15;
const A_IN1: u8 = 16;
const A_IN2: u8 = 17;
const A_MAIN: u8 = 18;
const A_MAIN2: u8 = 19;
const A_OPEN: u8 = 20;
const A_OPEN2: u8 = 21;
const A_HOT: u8 = 22;
const A_HOT2: u8 = 23;
const A_DRONE: u8 = 24;
const A_GATE: u8 = 25;
const B_F: u8 = 26;
const B_DB: u8 = 27;
const B_AB: u8 = 28;
const B_EB: u8 = 29;
const B_C: u8 = 30;
const S1A: u8 = 31;
const S1B: u8 = 32;
const S2A: u8 = 33;
const S3A: u8 = 34;
const S3B: u8 = 35;
const P_F3: u8 = 36;
const P_DS3: u8 = 37;
const P_E3: u8 = 38;
const P_GS3: u8 = 39;
const P_G3: u8 = 40;
const P_C4: u8 = 41;
const P_CS4: u8 = 42;
const P_AS3: u8 = 43;
const L1: u8 = 44;
const L2: u8 = 45;
const L3: u8 = 46;
const L4: u8 = 47;
const L5: u8 = 48;
const L6: u8 = 49;
const L7: u8 = 50;
const L8: u8 = 51;
const SC1: u8 = 52;
const SC2: u8 = 53;
const C_ST: u8 = 54;
const A_CHOP: u8 = 55;

const PATTERNS: [(u8, &str); 56] = [
    // Kick.
    (KICK, "F1 . . . . . - . . . . . . . . ."),
    (KICK, "F1 . . - F1 . . - F1 . . - F1 . . -"),
    (KICK, "F1 . . - F1 . . - F1 . F1 - F1 F1 F1 F1"),
    (KICK, "F1 . . . - . F1 - F1 . . . . - . ."),
    // Bar 25: quarters, eighths, then 32nds and 64ths, cut at the end.
    (KICK, "F1 . . - F1 . . - F1 - F1 - F1r2 F1r2 F1r4 -"),
    (
        KICK,
        "F1v8 - F1v8 - F1v9 - F1v9 - F1vA F1vA F1vB F1vB F1vC F1vD F1vE F1vF",
    ),
    // Clap.
    (CLAP, ". . . . C7r3 . . . . . . . C7r3 . . ."),
    (CLAP, ". . . . C7r3 . . . . . . . C7r3 . C7v9 C7"),
    (
        CLAP,
        "C7v6 . C7v6 . C7v7 . C7v8 . C7v9 C7v9 C7vA C7vB C7r2 C7r2 C7r3 C7r4",
    ),
    (
        CLAP,
        "C7v3 . C7v3 . C7v4 . C7v4 . C7v5 . C7v5 . C7v6 . C7v6 C7v7",
    ),
    // Bar 25: a sixteenth behind the kick, its last two rows rolled.
    (CLAP, ". . . . C7r3 . . . C7v8 . C7v9 . C7vA C7vB C7r2 -"),
    // Hats.
    (
        HAT,
        "C8f0 C8v3 C8i14 C8v3 C8v6 C8v3 C8i14 C8v3 C8v6 C8v3 C8i14 C8v3 C8v6 C8v4 C8i14 C8v5",
    ),
    // Bar 22: the off-beat hats, stuttering on beat 4.
    (
        HAT,
        "C8f0 C8v3 C8i14 C8v3 C8v6 C8v3 C8i14 C8v3 C8v6 C8v3 C8i14 C8v3 C8r2 C8r2 C8r4 C8r4",
    ),
    // Risers.
    (RISER, "C6f2 . .f3 . .f4 . .f5 . .f6 . .f7 . .f8 . . ."),
    (
        RISER,
        "C6f8 .f9 .f9 .fA .fA .fB .fB .fC .fC .fD .fD .fE .fE .fF .fF -",
    ),
    // The screech's build: quarters, eighths, sixteenths.
    (SCREECH, "F4f0 . . - F4 . . - G#4 . G#4 . C5 C5 D#5 -"),
    // Acid: the count-in, its filter opening.
    (
        ACID,
        "F2f2 F2v6 F3 F2v6 F2v8 D#3 F2v6 C3f3 F2v8 F2v6 G#3 F3v9 F2v8 C#3f4 C3 F2v6",
    ),
    (
        ACID,
        "F2f3 F2v6 F3 F2v6 F2v8 D#3 F2v6 C3f4 F2v8 F2v6 G#3g6 F3v9 F2v8 C#3f5 C3g4 F2v6",
    ),
    // Acid: the riff and its turn, three filter settings.
    (
        ACID,
        "F2f5 F2v6 F3 F2v6 F2v8 D#3g6 F2v6 C3 F2v8 F2v6 G#3g6 F3v9 F2v8 C#3 C3g4 F2v6",
    ),
    (
        ACID,
        "F2f5 F2v6 F3 F2v6 F2v8 D#3g6 F2v6 C3 F2v8 F3 F2v6 G#3g6 F2v8 A#3g6 C4g4 G3v9",
    ),
    (
        ACID,
        "F2f7 F2v6 F3 F2v6 F2v8 D#3g6 F2v6 C3 F2v8 F2v6 G#3g6 F3v9 F2v8 C#3 C3g4 F2v6",
    ),
    (
        ACID,
        "F2f8 F2v6 F3 F2v6 F2v8 D#3g6 F2v6 C3 F2v8 F3 F2v6 G#3g6 F2v8 A#3g6 C4g4 G3v9",
    ),
    (
        ACID,
        "F2f9 F2v6 F3 F2v6 F2v8 D#3g6 F2v6 C3 F2v8 F2v6 G#3g6 F3v9 F2v8 C#3 C3g4 F2v6",
    ),
    (
        ACID,
        "F2fA F2v6 F3 F2v6 F2v8 D#3g6 F2v6 C3 F2v8 F3 F2v6 G#3g6 F2v8 A#3g6 C4g4 -",
    ),
    // Acid: the stomp's drone, its filter walking.
    (ACID, "F2f2 . . .f4 . . . .f2 F2 . . .f6 . . .f3 ."),
    // Acid: bar 24, the riff's accents in 1/32 stutters, gated.
    (
        ACID,
        "F2f9 - F3r2 - F2v8 D#3r2 - C3r2 F2v8 - G#3r2 F3r2 - C#3r2 C3r2 -",
    ),
    // Acid as the finale's rolling bass, on each chord's root.
    (
        ACID,
        "F2f7 F2v6 F3 F2v6 F2v8 C3v9 F2v6 F3 F2v8 F2v6 G#3g6 F2v6 F2v8 C3 F2v6 F3v9",
    ),
    (
        ACID,
        "C#2f7 C#2v6 C#3 C#2v6 C#2v8 G#2v9 C#2v6 C#3 C#2v8 C#2v6 F3g6 C#2v6 C#2v8 G#2 C#2v6 C#3v9",
    ),
    (
        ACID,
        "G#1f7 G#1v6 G#2 G#1v6 G#1v8 D#2v9 G#1v6 G#2 G#1v8 G#1v6 C3g6 G#1v6 G#1v8 D#2 G#1v6 G#2v9",
    ),
    (
        ACID,
        "D#2f7 D#2v6 D#3 D#2v6 D#2v8 A#2v9 D#2v6 D#3 D#2v8 D#2v6 G3g6 D#2v6 D#2v8 A#2 D#2v6 D#3v9",
    ),
    (
        ACID,
        "C2f7 C2v6 C3 C2v6 C2v8 G2v9 C2v6 C3 C2v8 C2v6 E3g6 C2v6 C2v8 G2 C2v6 C3v9",
    ),
    // Stabs: three voices, A = Fm, B = Db then Eb with a suspended
    // fourth (D#4 G#4 A#4: the middle voice keeps G#, as the acid does).
    (STAB, ". . F4f0 . - F4 . - . . F4 . - F4 . -"),
    (STAB, ". . F4f0 . - F4 . - . . D#4 . - D#4 . -"),
    (STAB, ". . G#4f0 . - G#4 . - . . G#4 . - G#4 . -"),
    (STAB, ". . C5f0 . - C5 . - . . C5 . - C5 . -"),
    (STAB, ". . C#5f0 . - C#5 . - . . A#4 . - A#4 . -"),
    // Pads: one held voice each, swelling.
    (PAD, "F3f7 . . . .f9 . . . .fA . . . .f8 . . ."),
    (PAD, "D#3f7 . . . .f9 . . . .fA . . . .f8 . . ."),
    (PAD, "E3f7 . . . .f9 . . . .fA . . . .f8 . . ."),
    (PAD, "G#3f7 . . . .f9 . . . .fA . . . .f8 . . ."),
    (PAD, "G3f7 . . . .f9 . . . .fA . . . .f8 . . ."),
    (PAD, "C4f7 . . . .f9 . . . .fA . . . .f8 . . ."),
    (PAD, "C#4f7 . . . .f9 . . . .fA . . . .f8 . . ."),
    (PAD, "A#3f7 . . . .f9 . . . .fA . . . .f8 . . ."),
    // Lead: the release, 8 bars (Fm Db Ab Eb Fm Db Eb C).
    (LEAD, "C5 . . F5 . . G#5 . C6 . . . A#5 . G#5 ."),
    (LEAD, "G#5 . . F5 . . C#5 . F5 . . . G#5 . C#6 ."),
    (LEAD, "C6 . . . . . D#6 . C6 . . . G#5 . A#5 ."),
    (LEAD, "G5 . . . . . . . A#5 . . . D#6 . . ."),
    (LEAD, "C6 . . F6 . . D#6 . C6 . . . G#5 . A#5 ."),
    (LEAD, "C#6 . . C6 . . G#5 . F5 . . . G#5 . C#6 ."),
    (LEAD, "D#6 . . . . . A#5 . G5 . A#5 . D#6 . F6 ."),
    (LEAD, "E6 . . . . . C6 . G5 . . . E5 . G5 -"),
    // The raw screech on the off-beats: the call (bar 6), the answer
    // (bar 8).
    (SCREECH, ". . F4f0 . - F4 . - . . G#4 . - C5 . -"),
    (SCREECH, ". . C#5f0 . - C#5 . - . . C5 . - F4 . -"),
    // Clap: bar 23, answering the hats' stutter on its beat 4.
    (CLAP, ". . . . C7r3 . . . . . . . C7r3 C7v8 C7r2 -"),
    // Acid: bar 25, shorter and shorter, opening, cut.
    (ACID, "F2f9 . . - F3fA . - C3 F2fB - F3 - C4r2 C4r2 F3fD -"),
];

/// One bar each: kick, clap, hats (pads, stab), acid, lead (stab,
/// screech), stab, pad or riser.
const ORDER: [&[u8]; 48] = [
    // 0-1 count-in.
    &[K_ONE, REST, REST, A_IN1, REST, R_UP1],
    &[K_ONE, C_HALF, REST, A_IN2, R_SCR, R_UP2],
    // 2-9 drop 1.
    &[K_4, C_24, H_OFF, A_MAIN, REST, REST],
    &[K_4, C_24, H_OFF, A_MAIN, REST, REST],
    &[K_4, C_24, H_OFF, A_MAIN, REST, REST],
    &[K_FILL, C_FILL, H_OFF, A_MAIN2, REST, REST],
    &[K_4, C_24, H_OFF, A_OPEN, SC1, REST],
    &[K_4, C_24, H_OFF, A_OPEN, REST, REST],
    &[K_4, C_24, H_OFF, A_OPEN, SC2, REST],
    &[K_FILL, C_ROLL, H_OFF, A_OPEN2, REST, R_UP2],
    // 10-13 stomp.
    &[K_STOMP, C_24, S1A, A_DRONE, S3A, S2A],
    &[K_STOMP, C_24, S1B, A_DRONE, S3B, S2A],
    &[K_STOMP, C_24, S1A, A_DRONE, S3A, S2A],
    &[K_BUILD, C_ROLL, S1B, A_DRONE, R_SCR, R_UP2],
    // 14-21 drop 2: the hook.
    &[K_4, C_24, H_OFF, A_HOT, S3A, S2A],
    &[K_4, C_24, H_OFF, A_HOT, S3B, S2A],
    &[K_4, C_24, H_OFF, A_HOT, S3A, S2A],
    &[K_FILL, C_FILL, H_OFF, A_HOT2, S3B, S2A],
    &[K_4, C_24, H_OFF, A_HOT, S3A, S2A],
    &[K_4, C_24, H_OFF, A_HOT, S3B, S2A],
    &[K_4, C_24, H_OFF, A_HOT, S3A, S2A],
    &[K_FILL, C_ROLL, H_OFF, A_HOT2, S3B, S2A],
    // 22-25 glitch: a build in steps.
    &[K_4, C_24, H_ST, A_HOT, S3A, S2A],
    &[K_4, C_ST, H_OFF, A_HOT, S3B, REST],
    &[K_4, C_24, H_OFF, A_GATE, REST, REST],
    &[K_CHOP, C_CHOP, H_OFF, A_CHOP, REST, REST],
    // 26-31 atmospheric breakdown.
    &[REST, REST, P_F3, P_GS3, L1, P_C4],
    &[REST, REST, P_F3, P_GS3, L2, P_CS4],
    &[REST, REST, P_DS3, P_GS3, L3, P_C4],
    &[REST, REST, P_DS3, P_G3, L4, P_AS3],
    &[REST, C_HALF, P_DS3, P_G3, L7, R_UP1],
    &[K_BUILD, C_ROLL, P_E3, P_G3, L8, R_UP2],
    // 32-43 finale.
    &[K_4, C_24, H_OFF, B_F, L1, P_C4],
    &[K_4, C_24, H_OFF, B_DB, L2, P_CS4],
    &[K_4, C_24, H_OFF, B_AB, L3, P_C4],
    &[K_FILL, C_FILL, H_OFF, B_EB, L4, P_AS3],
    &[K_4, C_24, H_OFF, B_F, L5, P_C4],
    &[K_4, C_24, H_OFF, B_DB, L6, P_CS4],
    &[K_4, C_24, H_OFF, B_EB, L7, P_AS3],
    &[K_FILL, C_FILL, H_OFF, B_C, L8, P_C4],
    &[K_4, C_24, H_OFF, B_F, L5, P_C4],
    &[K_4, C_24, H_OFF, B_DB, L6, P_CS4],
    &[K_4, C_24, H_OFF, B_EB, L7, P_AS3],
    &[K_FILL, C_FILL, H_OFF, B_C, L8, P_C4],
    // 44-47 outro: the hook again.
    &[K_4, C_24, H_OFF, A_HOT, S3A, S2A],
    &[K_4, C_24, H_OFF, A_HOT, S3B, S2A],
    &[K_4, C_24, H_OFF, A_HOT, S3A, S2A],
    &[K_BUILD, C_ROLL, H_OFF, A_HOT2, REST, R_UP2],
];

/// The song: 160 beats a minute in sixteenths.
pub const SONG: Song<'static> = Song {
    row_len: 33_075,
    rows: 16,
    loop_at: 10,
    echo_rows: 3,
    echo_feedback: 100,
    duck: duck::byte(7, 2),
    channels: &[
        (255, 0),
        (255, 50),
        (170, 40),
        (235, 30),
        (230, 110),
        (185, 80),
    ],
    order: &ORDER,
    patterns: &PATTERNS,
};

/// The order entry the title screen starts at: drop 2, the acid riff
/// with the stabs.
pub const HOOK: u16 = 14;
