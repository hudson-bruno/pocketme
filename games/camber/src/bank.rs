//! CAMBER's sound banks, built at compile time ([`game_kit::sound`]):
//! its instruments and effects, and one song in each bank.
//!
//! The two songs, ZENITH ([`crate::zenith`], on LAGOON and GLACIER) and
//! ACID THRONE ([`crate::throne`], on FURNACE), do not fit the
//! console's 4 KB bank together, so there are two banks, kept as
//! constants in the game: [`ZENITH`] and [`THRONE`] ([`Tune::bank`]).
//! Both hold the same game instruments (0 to 10: [`INSTRUMENTS`]) and
//! the same effects (the `S_` numbers) first, then the song's own
//! instruments from number [`MUSIC_FIRST`] on, and the song as song 0.
//! The finish effect plays instrument [`LEAD`] (16), each song's lead.
//!
//! [`crate::sfx`] hands the console the bank of the song wanted (the
//! race's track, or on the title the track the menu shows:
//! [`Tune::of_track`]), only when that changes. A new bank stops all
//! the old one played.

use game_kit::api::sound::wave;
use game_kit::sound::{BankMaker, Instrument, Song, Step};

use crate::{throne, zenith};

// ---- Instruments ------------------------------------------------------

pub const ENGINE: u8 = 0;
pub const WHINE: u8 = 1;
pub const WIND: u8 = 2;
pub const CHARGE: u8 = 3;
pub const BLIP: u8 = 4;
pub const BELL: u8 = 5;
pub const ZAP: u8 = 6;
pub const THUMP: u8 = 7;
pub const CRASH: u8 = 8;
pub const CRACKLE: u8 = 9;
pub const WHOOSH: u8 = 10;
/// The first of a song's own instruments.
pub const MUSIC_FIRST: u8 = 11;
/// The punch of a boost and of the sling's top levels: each song's own
/// kick (number 11 in both), so the hit is the music's.
pub const KICK: u8 = 11;
/// The finish effect's instrument: each song's lead.
pub const LEAD: u8 = 16;

const I: Instrument = Instrument::NONE;

/// The game's instruments, in number order (their numbers above).
pub const INSTRUMENTS: [Instrument; MUSIC_FIRST as usize] = [
    // ENGINE: the growl the game moves with the speed (pitch, filter,
    // volume): three detuned saws, low and closed, so it hums under the
    // music instead of buzzing.
    Instrument {
        wave: wave::SUPER,
        attack: 22,
        release: 49,
        cutoff: 100,
        resonance: 30,
        drive: 1,
        unison: 2,
        volume: 110,
        ..I
    },
    // WHINE: the turbine, a band of noise the game moves up with the
    // speed (its filter): it sings without a held tone.
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        attack: 30,
        release: 49,
        cutoff: 150,
        resonance: 230,
        volume: 44,
        ..I
    },
    // WIND: the air rushing past, a low-passed noise.
    Instrument {
        wave: wave::NOISE,
        attack: 57,
        release: 70,
        cutoff: 150,
        volume: 70,
        ..I
    },
    // CHARGE: a dive's riser.
    Instrument {
        wave: wave::SAW,
        attack: 36,
        release: 44,
        cutoff: 172,
        resonance: 150,
        vibrato: 4,
        vibrato_rate: 60,
        unison: 4,
        volume: 120,
        ..I
    },
    // BLIP: menus.
    Instrument {
        wave: wave::PULSE,
        duty: 64,
        decay: 31,
        sustain: 0,
        release: 22,
        volume: 190,
        ..I
    },
    // BELL: countdown, laps.
    Instrument {
        wave: wave::SINE,
        decay: 120,
        sustain: 0,
        release: 70,
        drive: 3,
        volume: 200,
        ..I
    },
    // ZAP: boosts and dive pay-outs.
    Instrument {
        wave: wave::SAW,
        decay: 57,
        sustain: 90,
        release: 44,
        cutoff: 150,
        resonance: 160,
        sweep: 50,
        sweep_time: 57,
        unison: 3,
        volume: 230,
        ..I
    },
    // THUMP: walls and landings.
    Instrument {
        wave: wave::SINE,
        decay: 49,
        sustain: 0,
        release: 20,
        drop: 12,
        drop_time: 28,
        drive: 6,
        volume: 255,
        ..I
    },
    // CRASH: an explosion.
    Instrument {
        wave: wave::NOISE,
        decay: 120,
        sustain: 0,
        release: 70,
        cutoff: 150,
        sweep: 50,
        sweep_time: 63,
        drive: 4,
        volume: 230,
        ..I
    },
    // CRACKLE: the catch fence, scrapes.
    Instrument {
        wave: wave::METAL,
        duty: 1,
        decay: 25,
        sustain: 0,
        release: 16,
        cutoff: 200,
        volume: 150,
        ..I
    },
    // WHOOSH: the sling.
    Instrument {
        wave: wave::NOISE,
        duty: 2,
        attack: 31,
        decay: 80,
        sustain: 0,
        release: 40,
        cutoff: 170,
        resonance: 120,
        sweep: 30,
        sweep_time: 80,
        volume: 255,
        ..I
    },
];

// ---- Effects ----------------------------------------------------------

pub const S_MOVE: u8 = 0;
pub const S_OK: u8 = 1;
pub const S_BACK: u8 = 2;
pub const S_COUNT: u8 = 3;
pub const S_GO: u8 = 4;
pub const S_BOOST: u8 = 5;
pub const S_SLING: u8 = 6;
pub const S_WALL: u8 = 7;
pub const S_SCRAPE: u8 = 8;
pub const S_LAND: u8 = 9;
pub const S_LAP: u8 = 10;
pub const S_FINAL: u8 = 11;
pub const S_FINISH: u8 = 12;
pub const S_FENCE: u8 = 13;
pub const S_EXPLODE: u8 = 14;
pub const S_RESPAWN: u8 = 15;
pub const S_DIVE_EARLY: u8 = 16;
pub const S_DIVE_GOOD: u8 = 17;
pub const S_DIVE_PERFECT: u8 = 18;
pub const S_DIVE_LATE: u8 = 19;
/// A low hit: the song's kick, dropping from high.
pub const S_PUNCH: u8 = 20;
/// The song's lead jumping an octave: a sling at level 4 and 5.
pub const S_STAB: u8 = 21;
/// The song's lead climbing a fifth and an octave and screaming up: a
/// sling at level 6.
pub const S_CLIMAX: u8 = 22;

/// Every effect's name, in number order (for the sample sheet).
pub const EFFECTS: [&str; 23] = [
    "menu move",
    "menu ok",
    "menu back",
    "count",
    "go",
    "boost",
    "sling",
    "wall",
    "scrape",
    "land",
    "lap",
    "final lap",
    "finish",
    "fence",
    "explode",
    "respawn",
    "dive early",
    "dive good",
    "dive perfect",
    "dive late",
    "punch",
    "stab",
    "climax",
];

/// What a boost pad plays, each effect on its own voice with its pitch
/// (1/256 semitones): the kick's punch under it, the zap climbing, and
/// a bright rush of air (the sling's whoosh, a fourth higher).
pub fn boost_sounds() -> &'static [(u8, i16)] {
    &[(S_PUNCH, 0), (S_BOOST, 0), (S_SLING, 5 * 256)]
}

/// What a sling let go at chain level `chain` (1..=6) plays. The
/// whoosh climbs a whole tone a level. Level 3 adds a landing's thump;
/// from level 4 the punch is the full kick and the song's lead joins
/// in: one stab at 4, a stab in fifths at 5, and at 6 the climax, the
/// lead climbing in fifths over the deepest punch.
pub fn sling_sounds(chain: u8) -> &'static [(u8, i16)] {
    const T: i16 = 256;
    const SLING: [&[(u8, i16)]; 6] = [
        &[(S_SLING, 0)],
        &[(S_SLING, 2 * T)],
        &[(S_SLING, 4 * T), (S_LAND, 0)],
        &[(S_PUNCH, 0), (S_SLING, 6 * T), (S_STAB, 0)],
        &[
            (S_PUNCH, -2 * T),
            (S_SLING, 8 * T),
            (S_STAB, 0),
            (S_STAB, 7 * T),
        ],
        &[
            (S_PUNCH, -5 * T),
            (S_SLING, 10 * T),
            (S_CLIMAX, 0),
            (S_CLIMAX, 7 * T),
        ],
    ];
    SLING[usize::from(chain.clamp(1, 6) - 1)]
}

const fn n(i: u8, note: u8) -> Step {
    Step::note(i, note, 0)
}
const fn w(ms: u16) -> Step {
    Step::wait(ms)
}

// ---- The banks ----------------------------------------------------------

/// A bank: the game's instruments, then `music` from [`MUSIC_FIRST`]
/// on, the effects, and `song` as song 0. (The song lab builds its
/// trial songs with it too.)
pub const fn make(music: &[Instrument], song: &Song) -> BankMaker<4096> {
    assert!(
        INSTRUMENTS.len() + music.len() > LEAD as usize,
        "the finish effect plays LEAD"
    );
    let game = &INSTRUMENTS;
    let mut b = BankMaker::new();
    let mut i = 0;
    while i < game.len() {
        b.inst(game[i]);
        i += 1;
    }
    let mut i = 0;
    while i < music.len() {
        b.inst(music[i]);
        i += 1;
    }
    // In the order of the S_ numbers.
    b.sfx(&[Step::note(BLIP, 88, 220), w(40)]);
    b.sfx(&[n(BLIP, 84), w(45), n(BLIP, 91), w(70)]);
    b.sfx(&[n(BLIP, 84), w(45), n(BLIP, 77), w(60)]);
    b.sfx(&[n(BELL, 81), w(260)]);
    b.sfx(&[n(BELL, 93), w(60), n(ZAP, 69), Step::slide(81, 40), w(420)]);
    b.sfx(&[
        n(ZAP, 57),
        Step::slide(81, 50),
        w(300),
        Step::vol(0, 60),
        w(200),
    ]);
    b.sfx(&[n(WHOOSH, 70), Step::slide(110, 70), w(450)]);
    b.sfx(&[n(THUMP, 52), w(60), Step::note(CRACKLE, 100, 200), w(80)]);
    b.sfx(&[Step::note(CRACKLE, 96, 90), w(40)]);
    b.sfx(&[Step::note(THUMP, 45, 220), w(120)]);
    b.sfx(&[n(BELL, 76), w(90), n(BELL, 81), w(90), n(BELL, 88), w(500)]);
    b.sfx(&[
        n(BELL, 76),
        w(70),
        n(BELL, 80),
        w(70),
        n(BELL, 83),
        w(70),
        n(BELL, 88),
        w(600),
    ]);
    b.sfx(&[
        n(LEAD, 78),
        w(120),
        n(LEAD, 81),
        w(120),
        n(LEAD, 85),
        w(120),
        n(LEAD, 90),
        w(900),
    ]);
    b.sfx(&[
        n(CRACKLE, 110),
        w(30),
        Step::note(CRACKLE, 100, 180),
        w(30),
        Step::again(0, 6),
    ]);
    b.sfx(&[n(CRASH, 40), w(1200)]);
    b.sfx(&[
        Step::note(CHARGE, 60, 160),
        Step::slide(84, 90),
        w(500),
        Step::off(),
        w(200),
    ]);
    b.sfx(&[Step::note(ZAP, 62, 210), Step::slide(74, 40), w(250)]);
    b.sfx(&[n(ZAP, 64), Step::slide(88, 44), w(200), n(BELL, 88), w(400)]);
    b.sfx(&[
        n(BELL, 95),
        w(60),
        n(ZAP, 69),
        Step::slide(100, 50),
        w(250),
        n(BELL, 100),
        w(500),
    ]);
    b.sfx(&[Step::note(ZAP, 60, 200), Step::slide(72, 40), w(250)]);
    b.sfx(&[Step::note(KICK, 29, 210), w(150)]);
    b.sfx(&[
        Step::note(LEAD, 72, 200),
        w(50),
        Step::note(LEAD, 84, 200),
        w(220),
        Step::vol(0, 40),
        w(120),
    ]);
    b.sfx(&[
        Step::note(LEAD, 72, 210),
        w(60),
        Step::note(LEAD, 79, 210),
        w(60),
        Step::note(LEAD, 84, 210),
        Step::slide(96, 70),
        w(480),
        Step::vol(0, 50),
        w(160),
    ]);
    b.song(song);
    b
}

/// CAMBER's songs: one per track, each in its own bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tune {
    /// ZENITH ([`crate::zenith`]): LAGOON and GLACIER.
    Zenith,
    /// ACID THRONE ([`crate::throne`]): FURNACE.
    Throne,
}

/// Each track's song, in [`crate::track::TRACKS`] order.
pub const TRACK_TUNES: [Tune; 3] = [Tune::Zenith, Tune::Throne, Tune::Zenith];

impl Tune {
    pub const ALL: [Tune; 2] = [Tune::Zenith, Tune::Throne];

    /// The song of track `track`.
    pub const fn of_track(track: u8) -> Tune {
        TRACK_TUNES[track as usize % TRACK_TUNES.len()]
    }

    /// Its bank, as handed to the console.
    pub fn bank(self) -> &'static [u8] {
        match self {
            Tune::Zenith => &ZENITH,
            Tune::Throne => &THRONE,
        }
    }

    /// The order entry the title starts it at (a race starts it at 0,
    /// its count-in).
    pub const fn hook(self) -> u16 {
        match self {
            Tune::Zenith => zenith::HOOK,
            Tune::Throne => throne::HOOK,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Tune::Zenith => "ZENITH",
            Tune::Throne => "ACID THRONE",
        }
    }
}

const ZENITH_MADE: BankMaker<4096> = make(&zenith::MUSIC, &zenith::SONG);
const THRONE_MADE: BankMaker<4096> = make(&throne::MUSIC, &throne::SONG);

/// ZENITH's bank.
pub static ZENITH: [u8; ZENITH_MADE.len()] = ZENITH_MADE.bytes();
/// ACID THRONE's bank.
pub static THRONE: [u8; THRONE_MADE.len()] = THRONE_MADE.bytes();

const _: () = assert!(
    ZENITH_MADE.len() <= 4096 && THRONE_MADE.len() <= 4096,
    "the console lends 4 KB for a bank"
);
const _: () = assert!(
    zenith::LEAD == LEAD && throne::LEAD == LEAD,
    "the finish effect plays each song's lead"
);
const _: () = assert!(
    zenith::KICK == KICK && throne::KICK == KICK,
    "the punch plays each song's kick"
);
