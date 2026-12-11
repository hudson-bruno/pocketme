//! "HEAT LINE" (original, 160 beats a minute, F sharp minor with a
//! Dorian lift): CAMBER's first song, judged off-style and replaced by
//! ZENITH and ACID THRONE on 2026-12-11 ([`camber::bank`]). Kept here
//! as a trial for the song lab, with its own eight music instruments
//! (numbers 11 to 18, as the game had them).
//!
//! The song is 40 bars, one order entry a bar: a 2-bar count-in that
//! lines up with the race's 3-second countdown, A (8), B (the hook,
//! 8), a break (4), A' and B' with a driving kick (8 each) and a 2-bar
//! turn, then back to A ([`SONG_LOOP`]).

#[path = "songlab/lab.rs"]
mod lab;

use game_kit::api::sound::wave;
use game_kit::sound::{BankMaker, Instrument, REST, Song};

const KICK: u8 = 11;
const CLAP: u8 = 12;
const HAT: u8 = 13;
#[allow(dead_code)]
const OHAT: u8 = 14;
const BASS: u8 = 15;
const LEAD: u8 = 16;
const PLUCK: u8 = 17;
const PAD: u8 = 18;

const I: Instrument = Instrument::NONE;

/// Instruments 11 to 18.
const MUSIC: [Instrument; 8] = [
    // KICK.
    Instrument {
        wave: wave::SINE,
        decay: 63,
        sustain: 0,
        release: 20,
        drop: 36,
        drop_time: 25,
        drive: 7,
        volume: 255,
        ..I
    },
    // CLAP.
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        decay: 44,
        sustain: 0,
        release: 22,
        cutoff: 205,
        resonance: 40,
        drive: 2,
        volume: 220,
        ..I
    },
    // HAT.
    Instrument {
        wave: wave::NOISE,
        duty: 1,
        decay: 22,
        sustain: 0,
        release: 12,
        cutoff: 236,
        volume: 110,
        ..I
    },
    // OHAT: the open hat.
    Instrument {
        wave: wave::NOISE,
        duty: 1,
        decay: 44,
        sustain: 0,
        release: 30,
        cutoff: 232,
        volume: 90,
        ..I
    },
    // BASS: an 808 that glides.
    Instrument {
        wave: wave::SINE,
        decay: 98,
        sustain: 110,
        release: 40,
        drop: 2,
        drop_time: 20,
        drive: 9,
        volume: 240,
        ..I
    },
    // LEAD: the hook.
    Instrument {
        wave: wave::PULSE,
        duty: 90,
        attack: 8,
        decay: 70,
        sustain: 190,
        release: 44,
        cutoff: 205,
        resonance: 60,
        sweep: 24,
        sweep_time: 49,
        vibrato: 3,
        vibrato_rate: 44,
        drive: 1,
        unison: 3,
        volume: 150,
        ..I
    },
    // PLUCK: the arpeggio.
    Instrument {
        wave: wave::SAW,
        decay: 54,
        sustain: 0,
        release: 22,
        cutoff: 140,
        resonance: 110,
        sweep: 55,
        sweep_time: 44,
        unison: 2,
        volume: 130,
        ..I
    },
    // PAD: the break.
    Instrument {
        wave: wave::SAW,
        attack: 80,
        decay: 89,
        sustain: 200,
        release: 106,
        cutoff: 130,
        resonance: 50,
        unison: 6,
        volume: 110,
        ..I
    },
];

// ---- The song -----------------------------------------------------------

/// The order entry the song goes back to: A.
const SONG_LOOP: u8 = 2;
/// The order entry where the hook (B) starts.
const SONG_HOOK: u16 = 10;

// Pattern numbers.
const K_IN: u8 = 0;
const K_A: u8 = 1;
const K_B: u8 = 2;
const K_FILL: u8 = 3;
const C_A: u8 = 4;
const C_B: u8 = 5;
const C_ROLL: u8 = 6;
const H_IN: u8 = 7;
const H_A: u8 = 8;
const H_B: u8 = 9;
const B_FS: u8 = 10;
const B_FS2: u8 = 11;
const B_D: u8 = 12;
const B_D2: u8 = 13;
const B_A: u8 = 14;
const B_A2: u8 = 15;
const B_E: u8 = 16;
const B_E2: u8 = 17;
const B_B: u8 = 18;
const B_B2: u8 = 19;
const B_HD: u8 = 20;
const B_HE: u8 = 21;
const L_A: u8 = 22; // 8 patterns, 22..30
const L_B: u8 = 30; // 8 patterns, 30..38
const R_FS: u8 = 38;
const R_D: u8 = 39;
const R_A: u8 = 40;
const R_E: u8 = 41;
const R_B: u8 = 42;
const R_IN1: u8 = 43;
const R_IN2: u8 = 44;
const P_FS: u8 = 45;
const P_A: u8 = 46;
const P_GS: u8 = 47;
const P_B: u8 = 48;

const PATTERNS: [(u8, &str); 49] = [
    // Kick.
    (KICK, "G1 . . . . . . . . . . . . . . ."),
    (KICK, "G1 . . . . . . G1 . . G1 . . . . ."),
    (KICK, "G1 . . . G1 . . . G1 . . . G1 . G1 ."),
    (KICK, "G1 . . G1 . . G1 . G1 . G1 . G1 G1 G1 G1"),
    // Clap.
    (CLAP, ". . . . C7 . . . . . . . C7 . . ."),
    (CLAP, ". . . . C7 . . . . . . C7v6 C7 . . C7v5"),
    (
        CLAP,
        "C7v4 . C7v5 . C7v6 . C7v7 . C7v8 C7v9 C7vA C7vB C7vC C7vD C7vE C7vF",
    ),
    // Hats.
    (
        HAT,
        "C8v6 . C8v3 . C8v6 . C8v3 . C8v7 . C8v4 . C8v8 C8v5 C8v9 C8vA",
    ),
    (
        HAT,
        "C8v9 C8v4 C8v6 C8v4 C8v9 C8v4 C8i14 C8v4 C8v9 C8v4 C8v6 C8v4 C8v9 C8v4 C8i14 C8v4",
    ),
    (
        HAT,
        "C8v9 C8v5 C8v7 C8v5 C8v9 C8v5 C8i14 . C8v9 C8v5 C8v7 C8v5 C8v9 C8v6 C8v8 C8vA",
    ),
    // Bass.
    (BASS, "F#1 . . F#1v9 . . F#1 . . . F#2g6 . F#1g6 . . ."),
    (BASS, "F#1 . . F#1v9 . . F#1 . . . A1g6 . C#2g6 . E2g4 ."),
    (BASS, "D2 . . D2v9 . . D2 . . . D3g6 . D2g6 . . ."),
    (BASS, "D2 . . D2v9 . . D2 . . . C#2g6 . A1g6 . . ."),
    (BASS, "A1 . . A1v9 . . A1 . . . A2g6 . A1g6 . . ."),
    (BASS, "A1 . . A1v9 . . A1 . . . B1g6 . C#2g6 . . ."),
    (BASS, "E2 . . E2v9 . . E2 . . . E3g6 . E2g6 . . ."),
    (BASS, "E2 . . E2v9 . . E2 . . . D#2g6 . C#2g6 . . ."),
    (BASS, "B1 . . B1v9 . . B1 . . . B2g6 . B1g6 . . ."),
    (BASS, "B1 . . B1v9 . . B1 . . . D#2g6 . F#2g6 . . ."),
    (BASS, "D2 . . . . . . . . . . . . . . ."),
    (BASS, "E2 . . . . . . . . . . . . . . ."),
    // Lead, A.
    (LEAD, "F#4 . . . . . A4 . . . C#5 . . . . ."),
    (LEAD, "B4 . . A4 . . F#4 . . . - . . . . ."),
    (LEAD, "F#4 . . . . . A4 . . . D5 . . . . ."),
    (LEAD, "C#5 . . B4 . . A4 . . . - . . . . ."),
    (LEAD, "E4 . . . . . A4 . . . C#5 . . . . ."),
    (LEAD, "E5 . . D5 . . C#5 . . . - . . . . ."),
    (LEAD, "E4 . . . . . G#4 . . . B4 . . . . ."),
    (LEAD, "C#5 . . B4 . . G#4 . A4 . B4 . C#5 . E5 ."),
    // Lead, B: the hook.
    (LEAD, "F#5 . . A5 . . C#6 . B5 . A5 . F#5 . E5 ."),
    (LEAD, "G#5 . . F#5 . . E5 . F#5 . . . . . - ."),
    (LEAD, "F#5 . . B5 . . D#6 . C#6 . B5 . A5 . G#5 ."),
    (LEAD, "F#5 . . E5 . . F#5 . . . - . C#5 . E5 ."),
    (LEAD, "F#5 . . A5 . . D6 . C#6 . A5 . F#5 . A5 ."),
    (LEAD, "C#6 . . B5 . . A5 . B5 . . . . . - ."),
    (LEAD, "G#5 . . B5 . . E6 . D#6 . E6 . F#6 . . ."),
    (LEAD, "E6 . . . C#6 . . . B5 . G#5 . - . . ."),
    // Arpeggios.
    (
        PLUCK,
        "F#4 A4 C#5 F#5 C#5 A4 F#4 A4 F#4 A4 C#5 F#5 C#5 A4 C#5 E5",
    ),
    (
        PLUCK,
        "D4 F#4 A4 D5 A4 F#4 D4 F#4 D4 F#4 A4 D5 A4 F#4 A4 C#5",
    ),
    (
        PLUCK,
        "A3 C#4 E4 A4 E4 C#4 A3 C#4 A3 C#4 E4 A4 E4 C#4 E4 G#4",
    ),
    (
        PLUCK,
        "E4 G#4 B4 E5 B4 G#4 E4 G#4 E4 G#4 B4 E5 B4 G#4 B4 D#5",
    ),
    (
        PLUCK,
        "B3 D#4 F#4 B4 F#4 D#4 B3 D#4 B3 D#4 F#4 B4 F#4 D#4 F#4 A4",
    ),
    (
        PLUCK,
        "F#4v4 A4v4 C#5v4 F#5v4 C#5v5 A4v5 F#4v5 A4v5 F#4v6 A4v6 C#5v6 F#5v6 C#5v7 A4v7 F#4v7 A4v7",
    ),
    (
        PLUCK,
        "F#4v8 A4v8 C#5v8 F#5v8 C#5v9 A4v9 F#4v9 A4v9 F#4vA A4vA C#5vB F#5vB C#5vC A4vD F#5vE C#6vF",
    ),
    // Pads.
    (PAD, "F#4 . . . . . . . . . . . . . . ."),
    (PAD, "A4 . . . . . . . . . . . . . . ."),
    (PAD, "G#4 . . . . . . . . . . . . . . ."),
    (PAD, "B4 . . . . . . . . . . . . . . ."),
];

const fn la(i: u8) -> u8 {
    L_A + i
}
const fn lb(i: u8) -> u8 {
    L_B + i
}

/// One bar each: kick, clap, hats, bass, lead, arpeggio.
const ORDER: [&[u8]; 40] = [
    // Count-in (the countdown).
    &[K_IN, REST, H_IN, REST, REST, R_IN1],
    &[REST, C_ROLL, H_IN, REST, REST, R_IN2],
    // A.
    &[K_A, C_A, H_A, B_FS, la(0), R_FS],
    &[K_A, C_A, H_A, B_FS2, la(1), R_FS],
    &[K_A, C_A, H_A, B_D, la(2), R_D],
    &[K_A, C_A, H_A, B_D2, la(3), R_D],
    &[K_A, C_A, H_A, B_A, la(4), R_A],
    &[K_A, C_A, H_A, B_A2, la(5), R_A],
    &[K_A, C_A, H_A, B_E, la(6), R_E],
    &[K_FILL, C_ROLL, H_B, B_E2, la(7), R_E],
    // B: the hook.
    &[K_B, C_B, H_B, B_FS, lb(0), R_FS],
    &[K_B, C_B, H_B, B_FS2, lb(1), R_FS],
    &[K_B, C_B, H_B, B_B, lb(2), R_B],
    &[K_B, C_B, H_B, B_B2, lb(3), R_B],
    &[K_B, C_B, H_B, B_D, lb(4), R_D],
    &[K_B, C_B, H_B, B_D2, lb(5), R_D],
    &[K_B, C_B, H_B, B_E, lb(6), R_E],
    &[K_FILL, C_ROLL, H_B, B_E2, lb(7), R_E],
    // Break.
    &[K_IN, REST, REST, B_HD, P_FS, P_A],
    &[REST, REST, H_IN, B_HD, P_FS, P_A],
    &[K_IN, REST, H_IN, B_HE, P_GS, P_B],
    &[REST, C_ROLL, H_IN, B_HE, P_GS, R_E],
    // A': the kick drives.
    &[K_B, C_A, H_B, B_FS, la(0), R_FS],
    &[K_B, C_A, H_B, B_FS2, la(1), R_FS],
    &[K_B, C_A, H_B, B_D, la(2), R_D],
    &[K_B, C_A, H_B, B_D2, la(3), R_D],
    &[K_B, C_A, H_B, B_A, la(4), R_A],
    &[K_B, C_A, H_B, B_A2, la(5), R_A],
    &[K_B, C_A, H_B, B_E, la(6), R_E],
    &[K_FILL, C_ROLL, H_B, B_E2, la(7), R_E],
    // B'.
    &[K_B, C_B, H_B, B_FS, lb(0), R_FS],
    &[K_B, C_B, H_B, B_FS2, lb(1), R_FS],
    &[K_B, C_B, H_B, B_B, lb(2), R_B],
    &[K_B, C_B, H_B, B_B2, lb(3), R_B],
    &[K_B, C_B, H_B, B_D, lb(4), R_D],
    &[K_B, C_B, H_B, B_D2, lb(5), R_D],
    &[K_B, C_B, H_B, B_E, lb(6), R_E],
    &[K_FILL, C_ROLL, H_B, B_E2, lb(7), R_E],
    // Turn.
    &[K_A, C_A, H_B, B_E, REST, R_E],
    &[K_FILL, C_ROLL, H_B, B_E2, la(7), R_E],
];

/// The song: 160 beats a minute in sixteenths.
const HEAT_LINE: Song<'static> = Song {
    row_len: 33_075,
    rows: 16,
    loop_at: SONG_LOOP,
    echo_rows: 3,
    echo_feedback: 110,
    duck: 0,
    channels: &[
        (230, 0),
        (170, 60),
        (120, 20),
        (220, 0),
        (170, 110),
        (120, 90),
    ],
    order: &ORDER,
    patterns: &PATTERNS,
};

const B: BankMaker<4096> = lab::bank(&MUSIC, &HEAT_LINE);
static BANK: [u8; B.len()] = B.bytes();

fn main() {
    lab::run("heat-line", &BANK, &HEAT_LINE, SONG_HOOK);
}
