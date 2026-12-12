//! "ZENITH": CAMBER's song on LAGOON and GLACIER (chosen by the owner
//! on 2026-12-11; [`crate::bank`] builds it into their bank). Euphoric
//! hardstyle first, with acid hard techno underneath. Original. 160 beats a minute, A minor
//! (the anthem walks Am F C G | Am F Dm E), one order entry a bar.
//!
//! Channels: 0 the kick (a distorted sine on A1 whose tail is the key's
//! root; every kick ducks the rest, the hardstyle pump), 1 the reverse
//! bass (a saw that swells up between the kicks and dies before the
//! next one) or a pad voice, 2 the lead (three detuned saws) or a stab
//! voice or a riser, 3 a pad / stab / harmony voice or the high acid
//! screech, 4 drums (clap, hats, metal glitches, snare rolls), 5 the
//! acid line (a resonant saw that slides) or a pad / stab / harmony
//! voice.
//!
//! * 0-1, count-in (the race's countdown): the acid riff alone, its
//!   filter opening step by step, a rising screech and a noise riser,
//!   a snare that goes from eighths to rolls; one sparse kick bar.
//! * 2-9, drop 1, "acid drive" (Am Am F E, twice): the full kick lands
//!   on 2 with the reverse bass, clap and off-beat hats; the acid riff
//!   drives and follows the chords; a noise riser at 4, the high acid
//!   screech from 6, a screeching riser and brass stabs into the anthem
//!   at 8-9, a kick fill at 9.
//! * 10-17, the anthem (Am F C G | Am F Dm E): the lead melody over the
//!   kick, bass following the chords, a pad tone and the acid riff
//!   underneath, moved onto each chord.
//! * 18-21, stomp: no bass; the kick stomps under three-voice brass
//!   stabs (Am F Am E) and claps; a noise riser and a snare roll.
//! * 22-25, drop 2: stabs, acid, bass and kick together.
//! * 26-29, glitch: rolled kicks, metal and hat rolls, the acid screech
//!   on top, a screeching riser at 28; kick and snare rolls at 29.
//! * 30-37, atmospheric breakdown: no kick; three pad voices on the
//!   anthem's chords and the melody alone above them; from 34 a snare
//!   build (quarters, eighths, sixteenths, rolls), a noise riser on the
//!   kick channel at 36 and a kick roll at 37 (on channel 1, so the
//!   riser runs on under it).
//! * 38-45, finale: the anthem with a harmony a third under it, the pad
//!   tone and sixteenth hats.
//! * 46-53, finale 2: the anthem, harmony and the acid riff together;
//!   then back to drop 1 (order 2).
//!
//! The title screen starts at the finale (38, [`HOOK`]).
//!
//! `examples/song_euphoric.rs` renders it through the song lab.

use game_kit::api::sound::{duck, wave};
use game_kit::sound::{Instrument, REST, Song};

const I: Instrument = Instrument::NONE;

// Instrument numbers: CAMBER's effects use 0..=10.
pub const KICK: u8 = 11;
const BASS: u8 = 12;
const CLAP: u8 = 13;
const HAT: u8 = 14;
const ACID: u8 = 15;
/// Also the finish fanfare's instrument (number 16).
pub const LEAD: u8 = 16;
const PAD: u8 = 17;
const STAB: u8 = 18;
const RISE: u8 = 19;
const NOISE: u8 = 20;
const METAL: u8 = 21;

/// Its instruments, numbers 11 to 21 of the bank.
pub const MUSIC: [Instrument; 11] = [
    // KICK: a sine dropping four octaves in a blink, driven into a
    // square-ish rawstyle body; its tail sits on A1, the key's root.
    Instrument {
        wave: wave::SINE,
        decay: 96,
        sustain: 0,
        release: 16,
        drop: 44,
        drop_time: 24,
        drive: 13,
        volume: 255,
        ..I
    },
    // BASS: the reverse bass, swelling up after each kick and gone
    // before the next one (no note-off needed).
    Instrument {
        wave: wave::SAW,
        attack: 56,
        decay: 26,
        sustain: 0,
        release: 12,
        cutoff: 120,
        resonance: 70,
        sweep: -20,
        sweep_time: 56,
        drive: 7,
        unison: 3,
        volume: 230,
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
        drive: 3,
        volume: 230,
        ..I
    },
    // HAT: noise through a wide band-pass around 6.5 kHz, so it
    // sits in 4-9 kHz and falls away at the top of the band.
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        decay: 24,
        sustain: 0,
        release: 12,
        cutoff: 248,
        resonance: 60,
        volume: 255,
        ..I
    },
    // ACID: a resonant saw whose filter snaps open on every note.
    Instrument {
        wave: wave::SAW,
        decay: 45,
        sustain: 110,
        release: 14,
        cutoff: 120,
        resonance: 215,
        sweep: 45,
        sweep_time: 34,
        drive: 9,
        volume: 190,
        ..I
    },
    // LEAD: the anthem, three detuned saws; also the finish fanfare.
    Instrument {
        wave: wave::SUPER,
        attack: 6,
        decay: 64,
        sustain: 200,
        release: 44,
        cutoff: 232,
        resonance: 80,
        sweep: 20,
        sweep_time: 40,
        vibrato: 3,
        vibrato_rate: 44,
        drive: 2,
        volume: 240,
        ..I
    },
    // PAD: slow, wide, its filter opening on every chord.
    Instrument {
        wave: wave::SUPER,
        attack: 85,
        decay: 60,
        sustain: 230,
        release: 110,
        cutoff: 160,
        resonance: 50,
        sweep: -35,
        sweep_time: 130,
        vibrato: 2,
        vibrato_rate: 20,
        volume: 220,
        ..I
    },
    // STAB: a brassy hit, bright at the start and closing at once.
    Instrument {
        wave: wave::SUPER,
        attack: 2,
        decay: 52,
        sustain: 0,
        release: 24,
        cutoff: 140,
        resonance: 100,
        sweep: 48,
        sweep_time: 40,
        drive: 5,
        unison: 4,
        volume: 245,
        ..I
    },
    // RISE: a screech two octaves under its note, rising to it and
    // swelling over two bars, then gone.
    Instrument {
        wave: wave::SUPER,
        attack: 219,
        decay: 30,
        sustain: 0,
        release: 20,
        cutoff: 210,
        resonance: 170,
        sweep: -60,
        sweep_time: 219,
        drop: -24,
        drop_time: 219,
        drive: 3,
        volume: 150,
        ..I
    },
    // NOISE: a noise riser whose band climbs over two bars.
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        attack: 219,
        decay: 30,
        sustain: 0,
        release: 20,
        cutoff: 220,
        resonance: 150,
        sweep: -75,
        sweep_time: 219,
        volume: 160,
        ..I
    },
    // METAL: glitch ticks, band-passed around 5.4 kHz.
    Instrument {
        wave: wave::METAL,
        duty: 2,
        decay: 22,
        sustain: 0,
        release: 10,
        cutoff: 240,
        resonance: 40,
        volume: 240,
        ..I
    },
];

// Pattern numbers.
const K4: u8 = 0;
const K_FILL: u8 = 1;
const K_IN: u8 = 2;
const K_GLITCH: u8 = 3;
const K_ROLL: u8 = 4;
const B_A: u8 = 5;
const B_F: u8 = 6;
const B_C: u8 = 7;
const B_G: u8 = 8;
const B_D: u8 = 9;
const B_E: u8 = 10;
const D_MAIN: u8 = 11;
const D_MAIN2: u8 = 12;
const D_FILL: u8 = 13;
const D_Q: u8 = 14;
const D_8: u8 = 15;
const D_16: u8 = 16;
const D_ROLL: u8 = 17;
const D_STOMP: u8 = 18;
const D_GLITCH: u8 = 19;
const AC_IN0: u8 = 20;
const AC_IN1: u8 = 21;
const AC1: u8 = 22;
const AC2: u8 = 23;
const AC_HI: u8 = 24;
const M1: u8 = 25;
const M2: u8 = 26;
const M3: u8 = 27;
const M4: u8 = 28;
const M7: u8 = 29;
const M8: u8 = 30;
const H1: u8 = 31;
const H2: u8 = 32;
const H3: u8 = 33;
const H4: u8 = 34;
const H7: u8 = 35;
const H8: u8 = 36;
const P_A3: u8 = 37;
const P_G3: u8 = 38;
// Written but not in the order yet (a spare pad voice).
#[allow(dead_code)]
const P_GS3: u8 = 39;
const P_C4: u8 = 40;
const P_B3: u8 = 41;
const P_D4: u8 = 42;
const P_E4: u8 = 43;
const P_F4: u8 = 44;
const S_A3: u8 = 45;
const S_GS3: u8 = 46;
const S_C4: u8 = 47;
const S_B3: u8 = 48;
const S_E4: u8 = 49;
const S_F4: u8 = 50;
const R_RISE: u8 = 51;
const R_NOISE: u8 = 52;
const AC_F: u8 = 53;
const AC_C: u8 = 54;
const AC_G: u8 = 55;
const AC_D: u8 = 56;
const AC_E: u8 = 57;

const PATTERNS: [(u8, &str); 58] = [
    // Kick.
    (KICK, "A1 . . . A1 . . . A1 . . . A1 . . ."),
    (KICK, "A1 . . . A1 . . . A1 . . A1 A1 . A1r2 A1r3"),
    (KICK, "A1 . . . . . . . A1 . . . A1 . A1 A1"),
    (KICK, "A1 . . . A1 . . A1r2 A1 . . . A1 . A1r3 A1r2"),
    (KICK, "A1 . A1 . A1 . A1 . A1 A1 A1 A1 A1r2 A1r2 A1r3 A1r4"),
    // Reverse bass, one chord a bar.
    (BASS, ". A1 . . . A1 . . . A1 . . . A1 . ."),
    (BASS, ". F1 . . . F1 . . . F1 . . . F1 . ."),
    (BASS, ". C2 . . . C2 . . . C2 . . . C2 . ."),
    (BASS, ". G1 . . . G1 . . . G1 . . . G1 . ."),
    (BASS, ". D2 . . . D2 . . . D2 . . . D2 . ."),
    (BASS, ". E2 . . . E2 . . . E2 . . . E2 . ."),
    // Drums.
    (HAT, ". . C8 . C7i13 . C8 . . . C8 . C7i13 . C8 C8v6"),
    (
        HAT,
        "C8v5 C8v3 C8 C8v3 C7i13 C8v3 C8 C8v3 C8v5 C8v3 C8 C8v3 C7i13 C8v3 C8 C8v7",
    ),
    (
        HAT,
        ". . C8 . C7i13 . C8 . C7i13 . C7i13 . C7r2i13 C7r2i13 C7r3i13 C7r4i13",
    ),
    (CLAP, "C7v5 . . . C7v5 . . . C7v6 . . . C7v7 . C7v8 C7v8"),
    (
        CLAP,
        "C7v6 . C7v6 . C7v7 . C7v7 . C7v8 . C7v8 . C7v9 . C7vA .",
    ),
    (
        CLAP,
        "C7vA C7vA C7vB C7vB C7vB C7vC C7vC C7vC C7vD C7vD C7vD C7vE C7vE C7vF C7vF C7vF",
    ),
    (
        CLAP,
        "C7r2 . C7r2 . C7r2 . C7r2 . C7r2 C7r2 C7r2 C7r2 C7r3 C7r3 C7r4 C7r4",
    ),
    (CLAP, ". . . . C7 . . . . . . C7v8 C7 . . ."),
    (
        METAL,
        "C8r3 . C6 C8r4 C7i13 . C8r2 C6r3 . C8r4 C6 . C7r2i13 C8r3 C6r4 C8r2",
    ),
    // Acid: the count-in's two bars open the filter step by step.
    (
        ACID,
        "A2f2 . A2v8 A3g4 A2f3 C3 . A2v8 G3g4 A2f4 A2v8 D#3 A2f5 E3g3 C3 A2v8",
    ),
    (
        ACID,
        "A2f6 . A2v8 A3g4 A2f7 C3 . A2v8 G3g4 A2f8 A2v8 D#3 A2f9 E3g3 C3 A2v8",
    ),
    (
        ACID,
        "A2fA . A2v8 A3g4 A2 C3 . A2v8 G3g4 A2 A2v8 D#3 A2 E3g3 C3 A2v8",
    ),
    (
        ACID,
        "A2fC . A2v8 A3g4 A2 C3 . A2v8 G3g4 A2 C4g6 A3 D#3g4 E3 G3g3 A3",
    ),
    (
        ACID,
        "A4fE . A5g3 A4 G5g4 A4 D#5 A4 A5g2 . C6g4 A5 G5g3 D#5g2 A4 E5",
    ),
    // The anthem's melody (bars 5 and 6 repeat 1 and 2).
    (LEAD, "E5f0 . . A5 . . B5 . C6 . . B5 . . A5 ."),
    (LEAD, "C6f0 . . . . . A5 . . . F5 . G5 . A5 ."),
    (LEAD, "G5f0 . . . . . E5 . G5 . . C6 . . B5 ."),
    (LEAD, "B5f0 . . . . . A5 . G5 . . . D5 . . ."),
    (LEAD, "F5f0 . . A5 . . D6 . E6 . . D6 . . C6 ."),
    (LEAD, "B5f0 . . . . . C6 . B5 . A5 . G#5 . . -"),
    // Its harmony, a third (or a chord tone) under it.
    (LEAD, "C5f0 . . E5 . . G5 . A5 . . G5 . . E5 ."),
    (LEAD, "A5f0 . . . . . F5 . . . C5 . E5 . F5 ."),
    (LEAD, "E5f0 . . . . . C5 . E5 . . G5 . . . ."),
    (LEAD, "G5f0 . . . . . F5 . D5 . . . B4 . . ."),
    (LEAD, "D5f0 . . F5 . . A5 . C6 . . A5 . . . ."),
    (LEAD, "G#5f0 . . . . . A5 . G#5 . E5 . B4 . . -"),
    // Pad voices, one note a bar.
    (PAD, "A3f0 . . . . . . . . . . . . . . ."),
    (PAD, "G3f0 . . . . . . . . . . . . . . ."),
    (PAD, "G#3f0 . . . . . . . . . . . . . . ."),
    (PAD, "C4f0 . . . . . . . . . . . . . . ."),
    (PAD, "B3f0 . . . . . . . . . . . . . . ."),
    (PAD, "D4f0 . . . . . . . . . . . . . . ."),
    (PAD, "E4f0 . . . . . . . . . . . . . . ."),
    (PAD, "F4f0 . . . . . . . . . . . . . . ."),
    // Stab voices, all on one rhythm.
    (STAB, "A3f0 . . A3 . . A3 . . . A3 . . A3 . ."),
    (STAB, "G#3f0 . . G#3 . . G#3 . . . G#3 . . G#3 . ."),
    (STAB, "C4f0 . . C4 . . C4 . . . C4 . . C4 . ."),
    (STAB, "B3f0 . . B3 . . B3 . . . B3 . . B3 . ."),
    (STAB, "E4f0 . . E4 . . E4 . . . E4 . . E4 . ."),
    (STAB, "F4f0 . . F4 . . F4 . . . F4 . . F4 . ."),
    // Risers: two bars each.
    (RISE, "A5f0 . . . . . . . . . . . . . . ."),
    (NOISE, "C8f0 . . . . . . . . . . . . . . ."),
    // The acid riff moved onto the other chords, in the key.
    (
        ACID,
        "F2fA . F2v8 F3g4 F2 A2 . F2v8 E3g4 F2 F2v8 B2 F2 C3g3 A2 F2v8",
    ),
    (
        ACID,
        "C3fA . C3v8 C4g4 C3 E3 . C3v8 B3g4 C3 C3v8 F3 C3 G3g3 E3 C3v8",
    ),
    (
        ACID,
        "G2fA . G2v8 G3g4 G2 B2 . G2v8 F3g4 G2 G2v8 C3 G2 D3g3 B2 G2v8",
    ),
    (
        ACID,
        "D3fA . D3v8 D4g4 D3 F3 . D3v8 C4g4 D3 D3v8 G#3 D3 A3g3 F3 D3v8",
    ),
    (
        ACID,
        "E2fA . E2v8 E3g4 E2 G#2 . E2v8 D3g4 E2 E2v8 C3 E2 B2g3 G#2 E2v8",
    ),
];

/// One bar each: kick, bass, lead, pad/stab, drums, acid.
const ORDER: [&[u8]; 54] = [
    // Count-in.
    &[REST, R_NOISE, REST, R_RISE, D_8, AC_IN0],
    &[K_IN, REST, REST, REST, D_ROLL, AC_IN1],
    // Drop 1: acid drive.
    &[K4, B_A, REST, REST, D_MAIN, AC1],
    &[K4, B_A, REST, REST, D_MAIN, AC2],
    &[K4, B_F, R_NOISE, REST, D_MAIN, AC_F],
    &[K4, B_E, REST, REST, D_MAIN, AC_E],
    &[K4, B_A, REST, AC_HI, D_MAIN, AC1],
    &[K4, B_A, REST, AC_HI, D_MAIN, AC2],
    &[K4, B_F, R_RISE, S_F4, D_MAIN, AC_F],
    &[K_FILL, B_E, REST, S_E4, D_FILL, AC_E],
    // The anthem.
    &[K4, B_A, M1, P_E4, D_MAIN, AC1],
    &[K4, B_F, M2, P_F4, D_MAIN, AC_F],
    &[K4, B_C, M3, P_E4, D_MAIN, AC_C],
    &[K4, B_G, M4, P_D4, D_MAIN, AC_G],
    &[K4, B_A, M1, P_E4, D_MAIN, AC1],
    &[K4, B_F, M2, P_F4, D_MAIN, AC_F],
    &[K4, B_D, M7, P_F4, D_MAIN, AC_D],
    &[K_FILL, B_E, M8, P_E4, D_FILL, AC_E],
    // Stomp.
    &[K4, REST, S_E4, S_C4, D_STOMP, S_A3],
    &[K4, REST, S_F4, S_C4, D_STOMP, S_A3],
    &[K4, R_NOISE, S_E4, S_C4, D_STOMP, S_A3],
    &[K_FILL, REST, S_E4, S_B3, D_ROLL, S_GS3],
    // Drop 2.
    &[K4, B_A, S_E4, S_C4, D_MAIN2, AC1],
    &[K4, B_F, S_F4, S_C4, D_MAIN2, AC_F],
    &[K4, B_A, S_E4, S_C4, D_MAIN2, AC2],
    &[K_FILL, B_E, S_E4, S_B3, D_FILL, AC_E],
    // Glitch.
    &[K_GLITCH, B_A, REST, AC_HI, D_GLITCH, AC1],
    &[K_GLITCH, B_A, REST, AC_HI, D_GLITCH, AC2],
    &[K_GLITCH, B_F, R_RISE, AC_HI, D_GLITCH, AC_F],
    &[K_ROLL, B_E, REST, AC_HI, D_ROLL, AC_E],
    // Atmospheric breakdown.
    &[REST, P_A3, M1, P_C4, REST, P_E4],
    &[REST, P_A3, M2, P_C4, REST, P_F4],
    &[REST, P_G3, M3, P_C4, REST, P_E4],
    &[REST, P_G3, M4, P_B3, REST, P_D4],
    &[REST, P_A3, M1, P_C4, D_Q, P_E4],
    &[REST, P_A3, M2, P_C4, D_8, P_F4],
    &[R_NOISE, P_A3, M7, P_D4, D_16, P_F4],
    &[REST, K_ROLL, M8, P_B3, D_ROLL, P_E4],
    // Finale.
    &[K4, B_A, M1, P_E4, D_MAIN2, H1],
    &[K4, B_F, M2, P_F4, D_MAIN2, H2],
    &[K4, B_C, M3, P_E4, D_MAIN2, H3],
    &[K4, B_G, M4, P_D4, D_MAIN2, H4],
    &[K4, B_A, M1, P_E4, D_MAIN2, H1],
    &[K4, B_F, M2, P_F4, D_MAIN2, H2],
    &[K4, B_D, M7, P_F4, D_MAIN2, H7],
    &[K_FILL, B_E, M8, P_E4, D_FILL, H8],
    // Finale 2: anthem, harmony and acid.
    &[K4, B_A, M1, H1, D_MAIN2, AC1],
    &[K4, B_F, M2, H2, D_MAIN2, AC_F],
    &[K4, B_C, M3, H3, D_MAIN2, AC_C],
    &[K4, B_G, M4, H4, D_MAIN2, AC_G],
    &[K4, B_A, M1, H1, D_MAIN2, AC2],
    &[K4, B_F, M2, H2, D_MAIN2, AC_F],
    &[K4, B_D, M7, H7, D_MAIN2, AC_D],
    &[K_FILL, B_E, M8, H8, D_FILL, AC_E],
];

/// The song: 160 beats a minute in sixteenths.
pub const SONG: Song<'static> = Song {
    row_len: 33_075,
    rows: 16,
    loop_at: 2,
    echo_rows: 3,
    echo_feedback: 90,
    duck: duck::byte(9, 3),
    channels: &[
        (255, 0),
        (215, 0),
        (215, 70),
        (140, 60),
        (220, 20),
        (160, 30),
    ],
    order: &ORDER,
    patterns: &PATTERNS,
};

/// The order entry the title screen starts at: the finale.
pub const HOOK: u16 = 38;
