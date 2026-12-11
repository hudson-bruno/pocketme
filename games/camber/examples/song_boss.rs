//! A trial song for CAMBER: "BOSS RUSH" (original, 160 beats a minute,
//! A minor; the dark parts lean on A Phrygian, B flat and the tritone
//! E flat; the anthem runs F G Em Am | F G E E, with the E major
//! chord's G sharp as the cinematic pull back to F).
//!
//! A hard techno / hardstyle mashup in five parts, each kept short so
//! that a 60 to 75 second race hears all of them. One order entry is
//! one bar (1.5 s). Channel 0 is the rawstyle kick (a sine thrown down
//! four octaves and driven into a square, its tail on A and gated
//! after three sixteenths); every kick ducks the other channels.
//!
//! * Count-in (0-1, the countdown): one kick slam with a crash, then a
//!   dark acid line whose filter climbs bar by bar, a noise riser
//!   swelling for two bars, offbeat hats, a snare build, and in bar 1
//!   a screech that glides up two octaves, whole tone by whole tone.
//! * Drop 1, ACID (2-7): four on the floor lands with a crash; the
//!   acid riff (sixteenths, octave slides, the Phrygian B flat) opens
//!   its filter in bars 4-5; from bar 4 a resonant screech answers it
//!   (a tritone wail, then a falling line); bar 6 starts a riser.
//! * STOMP (8-11): half-time kick with a crash on every bar and
//!   flammed claps; two SUPER brass stabs over the kick's A: Am, Am to
//!   B flat, Am, then G to E; bar 11 is a kick and snare roll.
//! * Drop 2 (12-19): the kick returns; the acid follows the anthem's
//!   chords while the anthem's melody is heard for the first time,
//!   darkened by a closed filter (a teaser); bar 18 starts a riser.
//! * GLITCH (20-23): kick stutters, snares and metal in rolls of 3 to
//!   8 hits a sixteenth, hats in rolls, a screaming acid whose filter
//!   jumps, a screech in rolls and tritone glides.
//! * Breakdown (24-29): no kick; a crash, then lush pads (root and
//!   third, their filters swelling) under the melody, still muffled;
//!   bar 28 brings a half-time kick, a snare build and the last riser;
//!   bar 29 a kick roll, a pitch-rising snare roll and an E major
//!   arpeggio that opens its filter.
//! * Finale (30-45, the HOOK): the soaring melody bright and wide over
//!   the pounding kick, a galloping reverse bass and the pads; the
//!   second pass (38-45) swaps the bass for the acid line under the
//!   melody (the mashup) with sixteenth hats.
//! * Turn (46-47): the count-in again, then back to drop 1
//!   ([`SONG`]'s `loop_at` 2).
//!
//! Channels: 0 kick, 1 claps / snares / crash / glitch snares, 2 hats,
//! 3 acid / reverse bass / low pad, 4 screech / stabs / melody, 5
//! riser / stabs / pads / metal glitch.
//!
//! Instrument 16 (the lead) also plays the finish fanfare.

#[path = "songlab/lab.rs"]
mod lab;

use game_kit::api::sound::{duck, wave};
use game_kit::sound::{BankMaker, Instrument, REST, Song};

const KICK: u8 = 11;
const CLAP: u8 = 12;
const HAT: u8 = 13;
const ACID: u8 = 14;
const SCREECH: u8 = 15;
const LEAD: u8 = 16;
const STAB: u8 = 17;
const PAD: u8 = 18;
const RISER: u8 = 19;
const GLITCH: u8 = 20;
// CRASH (21) is played through `i21` on channel 1.
const BASS: u8 = 22;

const I: Instrument = Instrument::NONE;

/// The music instruments, numbered from 11 (the constants above).
const MUSIC: [Instrument; 12] = [
    // KICK: rawstyle; a sine dropped four octaves into its tail, driven
    // into a square; the tail is held, then gated by the pattern.
    Instrument {
        wave: wave::SINE,
        decay: 36,
        sustain: 175,
        release: 10,
        drop: 48,
        drop_time: 24,
        drive: 13,
        volume: 255,
        ..I
    },
    // CLAP: band-passed noise; also the snare of the rolls.
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        decay: 42,
        sustain: 0,
        release: 20,
        cutoff: 200,
        resonance: 50,
        drive: 7,
        volume: 255,
        ..I
    },
    // HAT: noise band-passed around 7 kHz, so it is crisp but has
    // little left near the top of the band.
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        decay: 22,
        sustain: 0,
        release: 10,
        cutoff: 254,
        resonance: 40,
        volume: 255,
        ..I
    },
    // ACID: a resonant low-passed saw with a filter snap, driven.
    Instrument {
        wave: wave::SAW,
        decay: 72,
        sustain: 0,
        release: 20,
        cutoff: 92,
        resonance: 225,
        sweep: 56,
        sweep_time: 40,
        drive: 8,
        volume: 210,
        ..I
    },
    // SCREECH: a band-passed, driven saw pair with a fast vibrato.
    Instrument {
        wave: wave::SAW,
        duty: 2,
        attack: 8,
        decay: 60,
        sustain: 200,
        release: 36,
        cutoff: 205,
        resonance: 210,
        vibrato: 5,
        vibrato_rate: 60,
        drive: 9,
        unison: 3,
        volume: 125,
        ..I
    },
    // LEAD (16): the anthem's supersaw; also the finish fanfare.
    Instrument {
        wave: wave::SUPER,
        attack: 6,
        decay: 64,
        sustain: 210,
        release: 52,
        cutoff: 222,
        resonance: 40,
        sweep: 18,
        sweep_time: 44,
        vibrato: 3,
        vibrato_rate: 44,
        drive: 1,
        unison: 5,
        volume: 235,
        ..I
    },
    // STAB: brass-like; the filter blares open and closes fast.
    Instrument {
        wave: wave::SUPER,
        attack: 4,
        decay: 56,
        sustain: 0,
        release: 24,
        cutoff: 128,
        resonance: 80,
        sweep: 60,
        sweep_time: 42,
        drive: 5,
        unison: 4,
        volume: 240,
        ..I
    },
    // PAD: slow, wide supersaw; the patterns swell its filter.
    Instrument {
        wave: wave::SUPER,
        attack: 110,
        decay: 100,
        sustain: 220,
        release: 110,
        cutoff: 140,
        resonance: 50,
        vibrato: 2,
        vibrato_rate: 36,
        unison: 7,
        volume: 240,
        ..I
    },
    // RISER: noise that swells for two bars while its pitch climbs
    // three octaves and its filter opens, then stops at the drop.
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        attack: 216,
        decay: 40,
        sustain: 0,
        release: 30,
        cutoff: 235,
        resonance: 150,
        sweep: -100,
        sweep_time: 216,
        drop: -36,
        drop_time: 216,
        volume: 160,
        ..I
    },
    // GLITCH: short metal clicks for the rolls.
    Instrument {
        wave: wave::METAL,
        duty: 1,
        decay: 24,
        sustain: 0,
        release: 10,
        cutoff: 170,
        resonance: 120,
        drive: 3,
        volume: 140,
        ..I
    },
    // CRASH: a long noise, band-passed broadly around 5 kHz.
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        decay: 110,
        sustain: 0,
        release: 80,
        cutoff: 236,
        volume: 210,
        ..I
    },
    // BASS: the reverse bass, a short driven sine with a small punch.
    Instrument {
        wave: wave::SINE,
        decay: 44,
        sustain: 0,
        release: 16,
        drop: 12,
        drop_time: 18,
        drive: 10,
        volume: 230,
        ..I
    },
];

// Pattern numbers. Kick.
const K_IN: u8 = 0;
const K4: u8 = 1;
const K_STOMP: u8 = 2;
const K_GL: u8 = 3;
const K_BUILD: u8 = 4;
// Claps, snares, crash.
const D_CRASH: u8 = 5;
const D_ROLL1: u8 = 6;
const D_ROLL2: u8 = 7;
const D_CL: u8 = 8;
const D_CLX: u8 = 9;
const D_STOMP: u8 = 10;
const D_GL1: u8 = 11;
const D_GL2: u8 = 12;
// Hats.
const H_OFF: u8 = 13;
const H_16: u8 = 14;
const H_GL: u8 = 15;
// Acid.
const A_IN: u8 = 16;
const A_1: u8 = 17;
const A_2: u8 = 18;
const A_3: u8 = 19;
const A_4: u8 = 20;
const A_F: u8 = 21;
const A_G: u8 = 22;
const A_EM: u8 = 23;
const A_AM: u8 = 24;
const A_E: u8 = 25;
const A_GL: u8 = 26;
// Low pads.
const PR_F: u8 = 27;
const PR_G: u8 = 28;
const PR_E: u8 = 29;
const PR_A: u8 = 30;
// Reverse bass.
const RB_F: u8 = 31;
const RB_G: u8 = 32;
const RB_E: u8 = 33;
const RB_A: u8 = 34;
// Screech.
const SC_RISE: u8 = 35;
const SC_1: u8 = 36;
const SC_2: u8 = 37;
const SC_3: u8 = 38;
// Stabs, upper and lower voice.
const SA4A: u8 = 39;
const SA4B: u8 = 40;
const SA4C: u8 = 41;
const SA5A: u8 = 42;
const SA5B: u8 = 43;
const SA5C: u8 = 44;
// The anthem.
const L0: u8 = 45;
const L1: u8 = 46;
const L2: u8 = 47;
const L3: u8 = 48;
const L6: u8 = 49;
const L7: u8 = 50;
const LB: u8 = 51;
// Riser, pads, metal.
const RIS: u8 = 52;
const P_F: u8 = 53;
const P_G: u8 = 54;
const P_EM: u8 = 55;
const P_AM: u8 = 56;
const P_E: u8 = 57;
const G_M: u8 = 58;

const PATTERNS: [(u8, &str); 59] = [
    // Kick: the tail is gated three sixteenths after each hit.
    (KICK, "A1 . . . . . . - . . . . . . . ."),
    (KICK, "A1 . . - A1 . . - A1 . . - A1 . . -"),
    (KICK, "A1 . . - . . . . A1 . . - . . A1 -"),
    (KICK, "A1 . . - A1 . . - A1 . . - A1r3 . A1r4 -"),
    (KICK, "A1 . A1 . A1 . A1 . A1 A1 A1 A1 A1r2 A1r3 A1r4 -"),
    // Claps, snares, crash (i21).
    (CLAP, "C8i21 . . . . . . . . . . . . . . ."),
    (
        CLAP,
        "C7v4 . C7v5 . C7v6 . C7v7 . C7v8 C7v8 C7v9 C7v9 C7vA C7vB C7vC C7vD",
    ),
    (
        CLAP,
        "E6r2 F6r2 G6r2 A6r2 B6r3 C7r3 D7r3 E7r3 F7r4 G7r4 A7r4 B7r4 C8r6 D8r6 E8r8 -",
    ),
    (CLAP, ". . . . C7 . . . . . . . C7 . . ."),
    (CLAP, "C8i21 . . . C7 . . . . . . . C7 . . ."),
    (CLAP, "C8i21 . . . C7r2 . . . . . . C7v7 C7r2 . . ."),
    (CLAP, ". . C7r3 . C7 . . C6r4 . G7i20r6 . . C7 . C7r8 G7r8"),
    (
        CLAP,
        "C8i21 . D7r4 . C7 . C7r3 . . C7 E7r6 . C7r2 G7r4 C8r8 -",
    ),
    // Hats.
    (HAT, ". . C9 . . . C9 . . . C9 . . . C9 C9v6"),
    (
        HAT,
        "C9v5 C9v4 C9 C9v4 C9v5 C9v4 C9 C9v4 C9v5 C9v4 C9 C9v4 C9v5 C9v4 C9 C9v7",
    ),
    (
        HAT,
        "C9r4 . C9v6 C9v4 C9r3 . C9v6 C9 C9r8 . G8r4 C9v5 C9v6 C9r3 C9v5 C9r8",
    ),
    // Acid.
    (
        ACID,
        "A2f2 . A3g4 A2 .f3 A2 C3 A2 .f4 A2 A#2g3 A2 .f5 A2 E3g4 A2",
    ),
    (
        ACID,
        "A2f0 A2v8 A3g4 A2 . A2v8 C3 A2 . A2v8 A#2g3 A2 E3g4 A2v8 D3 C3g3",
    ),
    (
        ACID,
        "A2 A2v8 A3g4 A2 . A2v8 C3 A2 . A2v8 G3g4 F3g3 E3 D3v9 C3g3 A#2g3",
    ),
    (
        ACID,
        "A2f8 A2v8 A3g4 A2 . A2v8 C3 A2 .fB A2v8 A#2g3 A2 E3g4 A2v8 D3 C3g3",
    ),
    (
        ACID,
        "A2fB A2v8 A3g4 A2 . A2v8 C3 A2 .fE A2v8 G3g4 F3g3 E3 D3v9 C3g3 A#2g3",
    ),
    (
        ACID,
        "F2f0 F2v8 F3g4 F2 . F2v8 A2 F2 . F2v8 C3g3 F2 E3g4 F2v8 C3 A2g3",
    ),
    (
        ACID,
        "G2 G2v8 G3g4 G2 . G2v8 B2 G2 . G2v8 D3g3 G2 F3g4 G2v8 D3 B2g3",
    ),
    (
        ACID,
        "E2 E2v8 E3g4 E2 . E2v8 G2 E2 . E2v8 B2g3 E2 D3g4 E2v8 B2 G2g3",
    ),
    (
        ACID,
        "A2 A2v8 A3g4 A2 . A2v8 C3 A2 . A2v8 E3g3 A2 G3g4 A2v8 E3 C3g3",
    ),
    (
        ACID,
        "E2 E2v8 E3g4 E2 . E2v8 G#2 E2 . E2v8 B2g3 E2 D3g4 E2v8 B2 G#2g3",
    ),
    (
        ACID,
        "A2r3 . A3g4 A#2r4 .fE A2 D#3gF . A2r6 .f6 A3 A#2r8 .fF A2 D#3g8 .f0",
    ),
    // Low pads.
    (PAD, "F3f7 . . . . . . . .f9 . . . . . . ."),
    (PAD, "G3f7 . . . . . . . .f9 . . . . . . ."),
    (PAD, "E3f8 . . . . . . . .fA . . . . . . ."),
    (PAD, "A3f8 . . . . . . . .fA . . . . . . ."),
    // Reverse bass.
    (BASS, "- . F2f0 F2v9 . . F2 F2v9 . . F2 F2v9 . . F2 F2v9"),
    (BASS, "- . G2f0 G2v9 . . G2 G2v9 . . G2 G2v9 . . G2 G2v9"),
    (BASS, "- . E2f0 E2v9 . . E2 E2v9 . . E2 E2v9 . . E2 E2v9"),
    (BASS, "- . A2f0 A2v9 . . A2 A2v9 . . A2 A2v9 . . A2 A2v9"),
    // Screech.
    (
        SCREECH,
        "A4fB B4gF C#5gF D#5gF F5gF G5gF A5gF B5gF C#6gF D#6gF F6gF G6gF A6gF B6gF C#7gF -",
    ),
    (SCREECH, "A5f0 . . . . . . . D#6gF . . . . . - ."),
    (SCREECH, "A#5 . . . A5g8 . . . G5g8 . . . E5gF . - ."),
    (
        SCREECH,
        "A5f0 . D#6r4 . A6gF . A5r6 . E6 . A#6r8 . A6g4 D#6r3 . .fA",
    ),
    // Stabs: the upper voice's last row darkens channel 4 for drop 2.
    (STAB, "E4 . . E4 . . E4 . . . E4 . . E4 . ."),
    (STAB, "E4 . . E4 . . E4 . . . F4 . . F4 . ."),
    (STAB, "D4 . . D4 . . D4 . . . B3 . B3 . B3 .fB"),
    (STAB, "C5 . . C5 . . C5 . . . C5 . . C5 . ."),
    (STAB, "C5 . . C5 . . C5 . . . D5 . . D5 . ."),
    (STAB, "B4 . . B4 . . B4 . . . G#4 . G#4 . G#4 ."),
    // The anthem: F G Em Am F G E E.
    (LEAD, "C6 . . A5 . . C6 . . . F6 . E6 . C6 ."),
    (LEAD, "D6 . . B5 . . D6 . . . G6 . F6 . D6 ."),
    (LEAD, "E6 . . B5 . . E6 . . . G6 . A6 . B6 ."),
    (LEAD, "C7 . . . . . B6 . A6 . . . E6 . . ."),
    (LEAD, "E6 . . B5 . . E6 . . . G#6 . A6 . B6 ."),
    (LEAD, "B6 . . . . . G#6 . . . E6 . . D6 . -"),
    (
        LEAD,
        "E5fA G#5 B5 E6 G#5fC B5 E6 G#6 B5fE E6 G#6 B6 E6f0 G#6 B6 -",
    ),
    // Riser, pads, metal.
    (RISER, "C6f0 . . . . . . . . . . . . . . ."),
    (PAD, "A4f7 . . . .f8 . . . .f9 . . . .fA . . ."),
    (PAD, "B4f7 . . . .f8 . . . .f9 . . . .fA . . ."),
    (PAD, "G4f7 . . . .f8 . . . .f9 . . . .fA . . ."),
    (PAD, "C5f8 . . . .f9 . . . .fA . . . .fB . . ."),
    (PAD, "G#4f8 . . . .f9 . . . .fA . . . .fB . . ."),
    (
        GLITCH,
        "C6f0 . G6r8 . C5r3 . D#6r4 . A6r8 . . C6r6 . G5r4 D#6r8 .",
    ),
];

const R: u8 = REST;

/// One bar each: kick, claps, hats, acid / bass, screech / lead, pads.
const ORDER: [&[u8]; 48] = [
    // Count-in.
    &[K_IN, D_CRASH, H_OFF, A_IN, R, RIS],
    &[R, D_ROLL1, H_16, A_3, SC_RISE, R],
    // Drop 1: acid.
    &[K4, D_CLX, H_OFF, A_1, R, R],
    &[K4, D_CL, H_OFF, A_2, R, R],
    &[K4, D_CL, H_16, A_3, SC_1, R],
    &[K4, D_CL, H_16, A_4, SC_2, R],
    &[K4, D_CL, H_16, A_1, SC_1, RIS],
    &[K_GL, D_ROLL1, H_16, A_2, SC_2, R],
    // Stomp.
    &[K_STOMP, D_STOMP, H_OFF, R, SA4A, SA5A],
    &[K_STOMP, D_STOMP, H_OFF, R, SA4B, SA5B],
    &[K_STOMP, D_STOMP, H_OFF, R, SA4A, SA5A],
    &[K_BUILD, D_ROLL2, H_16, R, SA4C, SA5C],
    // Drop 2: the anthem, dark.
    &[K4, D_CLX, H_16, A_F, L0, R],
    &[K4, D_CL, H_16, A_G, L1, R],
    &[K4, D_CL, H_16, A_EM, L2, R],
    &[K4, D_CL, H_16, A_AM, L3, R],
    &[K4, D_CL, H_16, A_F, L0, R],
    &[K4, D_CL, H_16, A_G, L1, R],
    &[K4, D_CL, H_16, A_E, L6, RIS],
    &[K_GL, D_ROLL1, H_16, A_E, L7, R],
    // Glitch.
    &[K_GL, D_GL2, H_GL, A_GL, SC_3, G_M],
    &[K_GL, D_GL1, H_GL, A_GL, SC_3, G_M],
    &[K_GL, D_GL2, H_GL, A_GL, SC_3, G_M],
    &[K_GL, D_GL1, H_GL, A_GL, SC_3, G_M],
    // Breakdown.
    &[R, D_CRASH, R, PR_F, L0, P_F],
    &[R, R, R, PR_G, L1, P_G],
    &[R, R, R, PR_E, L2, P_EM],
    &[R, R, R, PR_A, L3, P_AM],
    &[K_STOMP, D_ROLL1, R, PR_G, L1, RIS],
    &[K_BUILD, D_ROLL2, H_16, PR_E, LB, R],
    // Finale.
    &[K4, D_CLX, H_OFF, RB_F, L0, P_F],
    &[K4, D_CL, H_OFF, RB_G, L1, P_G],
    &[K4, D_CL, H_OFF, RB_E, L2, P_EM],
    &[K4, D_CL, H_OFF, RB_A, L3, P_AM],
    &[K4, D_CL, H_OFF, RB_F, L0, P_F],
    &[K4, D_CL, H_OFF, RB_G, L1, P_G],
    &[K4, D_CL, H_OFF, RB_E, L6, P_E],
    &[K_GL, D_ROLL1, H_16, RB_E, L7, P_E],
    // Finale, second pass: the acid under the anthem.
    &[K4, D_CLX, H_16, A_F, L0, P_F],
    &[K4, D_CL, H_16, A_G, L1, P_G],
    &[K4, D_CL, H_16, A_EM, L2, P_EM],
    &[K4, D_CL, H_16, A_AM, L3, P_AM],
    &[K4, D_CL, H_16, A_F, L0, P_F],
    &[K4, D_CL, H_16, A_G, L1, P_G],
    &[K4, D_CL, H_16, A_E, L6, P_E],
    &[K_GL, D_CL, H_16, A_E, L7, P_E],
    // Turn: the count-in again.
    &[K_IN, D_CRASH, H_OFF, A_IN, R, RIS],
    &[R, D_ROLL1, H_16, A_3, SC_RISE, R],
];

/// The order entry where the title screen starts: the finale.
const HOOK: u16 = 30;

const SONG: Song<'static> = Song {
    row_len: 33_075,
    rows: 16,
    loop_at: 2,
    echo_rows: 3,
    echo_feedback: 90,
    duck: duck::byte(9, 3),
    channels: &[
        (255, 0),
        (255, 30),
        (240, 0),
        (200, 15),
        (200, 90),
        (150, 70),
    ],
    order: &ORDER,
    patterns: &PATTERNS,
};

const B: BankMaker<4096> = lab::bank(&MUSIC, &SONG);
static BANK: [u8; B.len()] = B.bytes();

fn main() {
    lab::run("boss", &BANK, &SONG, HOOK)
}
