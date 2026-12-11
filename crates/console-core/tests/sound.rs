//! A game's sound through the console (feature `sound`): the bank it
//! hands over, its commands, the pause menu's fade and the end; and the
//! console's own short sounds (menus, notices, the boot chime) at the
//! player's volume.
#![cfg(feature = "sound")]

mod common;

use std::cell::Cell;

use common::{DOWN, Ev, HOME, LEFT, RIGHT, SOUTH, Sim};
use console_core::game_api::{LinkedGame, sound::wave};
use game_kit::sound::{BankMaker, Instrument, Step};
use game_kit::{Ctx, Flow, Game};

const fn make(note: u8) -> BankMaker<512> {
    let mut b = BankMaker::new();
    let i = b.inst(Instrument {
        wave: wave::SAW,
        release: 20,
        ..Instrument::NONE
    });
    b.sfx(&[Step::note(i, note, 0), Step::wait(200)]);
    b
}
const MADE: BankMaker<512> = make(57);
static BANK: [u8; MADE.len()] = MADE.bytes();
/// Another bank of the same length (its effect a fifth higher).
const OTHER_MADE: BankMaker<512> = make(64);
static OTHER: [u8; OTHER_MADE.len()] = OTHER_MADE.bytes();

thread_local! {
    /// What the game does in its next call: 1 plays the effect, 2 holds
    /// a tone, 3 hands over a broken bank, 4 switches to the other bank
    /// and plays its effect.
    static DO: Cell<u8> = const { Cell::new(0) };
    static HEARD_ON: Cell<bool> = const { Cell::new(false) };
}

mod noisy {
    use super::*;

    pub struct Noisy;

    impl Game for Noisy {
        fn start(_: &mut Ctx) -> Self {
            Noisy
        }
        fn update(&mut self, ctx: &mut Ctx) -> Flow {
            let mut s = ctx.sound();
            HEARD_ON.with(|h| h.set(s.on()));
            match DO.with(|d| d.replace(0)) {
                3 => {
                    let mut bad = BANK;
                    bad[20] ^= 0x55;
                    s.bank(&bad);
                }
                4 => {
                    s.bank_switch(&OTHER);
                    s.sfx(0, 0, 0);
                }
                n => {
                    s.bank(&BANK);
                    if n == 1 {
                        s.sfx(0, 0, 0);
                    }
                    if n == 2 {
                        s.tone(1, 0, 45 * 256, 0);
                    }
                }
            }
            Flow::Run
        }
    }

    game_kit::game!(Noisy);
}

// SAFETY: made by `game_kit::game!`.
static NOISY: &[LinkedGame] = &[unsafe { LinkedGame::new("BLOCKS", noisy::game_entry) }];

/// A game started, its start sound over, the board's counts at zero.
fn start() -> Sim {
    let mut sim = Sim::with_games(Some(common::FOUR), NOISY);
    sim.boot();
    sim.idle(2);
    sim.tap_button(SOUTH);
    sim.idle(8);
    sim.board.audio = Default::default();
    sim
}

/// Home, after the boot (and its chime) is over, counts at zero.
fn home() -> Sim {
    let mut sim = Sim::new(Some(common::FOUR));
    sim.boot();
    sim.idle(30);
    sim.board.audio = Default::default();
    sim
}

fn log_has(sim: &Sim, text: &str) -> bool {
    sim.board.log.lines().iter().any(|l| l.contains(text))
}

#[test]
fn a_game_hands_over_its_bank_and_is_heard() {
    let mut sim = start();
    assert!(HEARD_ON.with(Cell::get), "the game is told sound is on");
    assert!(log_has(&sim, "console: sound bank taken"));
    assert_eq!(sim.board.audio.loud, 0, "silent until it plays");
    DO.with(|d| d.set(1));
    sim.idle(15);
    let a = sim.board.audio;
    assert!(a.loud > 2000 && a.peak > 5000, "{a:?}");
    // The effect ended: no more samples are made, the console sleeps.
    let taken = a.taken;
    sim.idle(10);
    assert_eq!(sim.board.audio.taken, taken);
}

#[test]
fn the_pause_menu_fades_the_sound_out_and_back_in() {
    let mut sim = start();
    DO.with(|d| d.set(2));
    sim.idle(4);
    assert!(sim.board.audio.loud > 0);
    sim.tap_button(HOME);
    assert!(sim.console.game().paused());
    sim.idle(2);
    let (taken, loud) = (sim.board.audio.taken, sim.board.audio.loud);
    sim.idle(20);
    assert_eq!(sim.board.audio.taken, taken, "frozen while paused");
    assert_eq!(sim.board.audio.loud, loud);
    // Resume (the menu's first item): the held tone comes back.
    sim.tap_button(SOUTH);
    assert!(!sim.console.game().paused());
    sim.idle(4);
    assert!(sim.board.audio.loud > loud);
}

#[test]
fn a_broken_bank_is_refused_and_the_next_whole_one_taken() {
    // The first call hands over a broken bank.
    DO.with(|d| d.set(3));
    let mut sim = start();
    assert!(log_has(&sim, "console: sound bank refused"));
    // The calls after it hand over the whole one (the console said it
    // holds none).
    assert!(log_has(&sim, "console: sound bank taken"));
    DO.with(|d| d.set(1));
    sim.idle(6);
    assert!(sim.board.audio.loud > 0);
}

#[test]
fn a_switch_to_a_bank_of_the_same_length_is_taken_and_its_call_heard() {
    assert_eq!(BANK.len(), OTHER.len());
    assert_ne!(BANK, OTHER);
    let mut sim = start();
    DO.with(|d| d.set(2));
    sim.idle(4);
    let taken_lines = |sim: &Sim| {
        sim.board
            .log
            .lines()
            .iter()
            .filter(|l| l.contains("console: sound bank taken"))
            .count()
    };
    assert_eq!(taken_lines(&sim), 1);
    // The switch stops the held tone; the effect written in the same
    // call plays with the new bank, then everything is quiet.
    sim.board.audio = Default::default();
    DO.with(|d| d.set(4));
    sim.idle(15);
    assert_eq!(taken_lines(&sim), 2);
    let a = sim.board.audio;
    assert!(a.loud > 2000 && a.peak > 5000, "{a:?}");
    let taken = a.taken;
    sim.idle(10);
    assert_eq!(sim.board.audio.taken, taken, "the old bank's tone stopped");
}

#[test]
fn a_board_with_a_full_buffer_never_makes_the_console_spin() {
    let mut sim = start();
    sim.board.audio.full = true;
    DO.with(|d| d.set(2));
    sim.idle(30);
    assert_eq!(sim.board.audio.taken, 0);
    sim.board.audio.full = false;
    sim.idle(3);
    assert!(sim.board.audio.loud > 0);
}

// ---- The console's own sounds ----------------------------------------------

#[test]
fn nothing_sounds_on_home_without_input() {
    let mut sim = home();
    sim.idle(60);
    assert_eq!(sim.board.audio.taken, 0, "no samples made at all");
}

#[test]
fn a_move_on_home_is_a_short_sound_then_silence() {
    let mut sim = home();
    sim.tap_button(RIGHT);
    sim.idle(4);
    let a = sim.board.audio;
    assert!(a.peak > 500, "{a:?}");
    // Short: under 0.2 s of samples (with the lead), then nothing.
    assert!(a.taken < 22_050 / 5, "{a:?}");
    sim.idle(20);
    assert_eq!(sim.board.audio.taken, a.taken, "nothing after it");
    assert!(a.peak < 16_000, "a quiet click, well under full: {a:?}");
}

#[test]
fn opening_and_closing_the_menu_sound() {
    let mut sim = home();
    sim.tap_button(HOME);
    assert!(sim.console.menu_open());
    sim.idle(4);
    assert!(sim.board.audio.peak > 500);
    sim.board.audio = Default::default();
    sim.tap_button(HOME);
    assert!(!sim.console.menu_open());
    sim.idle(4);
    assert!(sim.board.audio.peak > 500);
}

#[test]
fn a_notice_sounds_when_it_shows() {
    let mut sim = home();
    // The pad goes away: an orange notice, with its sound.
    sim.input(Ev::Pad(false));
    sim.idle(6);
    assert!(!sim.console.notices().is_empty());
    let a = sim.board.audio;
    assert!(a.peak > 500, "{a:?}");
    // Only once: not again while it shows or slides away.
    sim.board.audio = Default::default();
    sim.idle(150);
    assert!(sim.console.notices().is_empty());
    assert_eq!(sim.board.audio.taken, 0);
}

#[test]
fn at_volume_zero_the_console_makes_no_sound_at_all() {
    let mut sim = Sim::new(Some(common::FOUR));
    sim.console.set_volume(0);
    sim.boot();
    sim.idle(30);
    sim.tap_button(RIGHT);
    sim.tap_button(HOME);
    sim.tap_button(SOUTH);
    sim.input(Ev::Pad(false));
    sim.idle(20);
    assert_eq!(sim.board.audio.taken, 0, "{:?}", sim.board.audio);
}

#[test]
fn a_game_at_volume_zero_is_silent() {
    let mut sim = start();
    sim.console.set_volume(0);
    DO.with(|d| d.set(1));
    sim.idle(15);
    assert_eq!(sim.board.audio.peak, 0, "{:?}", sim.board.audio);
}

#[test]
fn a_lower_volume_is_quieter() {
    let peak = |v: u8| {
        let mut sim = home();
        sim.console.set_volume(v);
        sim.tap_button(RIGHT);
        sim.idle(4);
        sim.board.audio.peak
    };
    let p: Vec<u16> = (1..=5).map(peak).collect();
    assert!(p.windows(2).all(|w| w[0] < w[1]), "{p:?}");
    // Even steps of loudness: step 1 is about 7 % of full.
    assert!(p[0] * 8 < p[4], "{p:?}");
}

#[test]
fn the_volume_line_of_the_game_menu_changes_the_volume_at_once() {
    let mut sim = start();
    assert_eq!(sim.console.volume(), 4);
    let _ = sim.console.take_settings_changed();
    sim.tap_button(HOME);
    sim.tap_button(DOWN);
    sim.tap_button(DOWN);
    sim.board.audio = Default::default();
    sim.tap_button(LEFT);
    assert_eq!(sim.console.volume(), 3);
    assert!(sim.console.take_settings_changed());
    assert!(log_has(&sim, "console: volume 3"));
    sim.idle(3);
    assert!(sim.board.audio.loud > 0, "the new step is heard");
    // Down to off: silent from then on.
    for _ in 0..5 {
        sim.tap_button(LEFT);
    }
    assert_eq!(sim.console.volume(), 0);
    sim.idle(6);
    sim.board.audio = Default::default();
    sim.tap_button(RIGHT);
    sim.tap_button(LEFT);
    sim.idle(6);
    assert_eq!(sim.console.volume(), 0);
    assert_eq!(sim.board.audio.loud, 0);
}

#[test]
fn the_speaker_in_the_home_menu_mutes_and_unmutes() {
    use console_core::pause::{Item, Kind, item_y};
    let mut sim = home();
    // Not the default (4): the second touch must bring back this one.
    sim.console.set_volume(2);
    sim.tap_button(HOME);
    let kind = Kind::Home;
    let v = kind.index_of(Item::Volume).unwrap();
    let y = item_y(kind, v) as u16 + 5;
    let x = console_core::theme::MENU_X as u16 + 8;
    sim.input(Ev::Touch(x, y));
    sim.step_tick();
    sim.input(Ev::Lift);
    sim.idle(3);
    assert_eq!(sim.console.volume(), 0);
    sim.input(Ev::Touch(x, y));
    sim.step_tick();
    sim.input(Ev::Lift);
    sim.idle(3);
    assert_eq!(sim.console.volume(), 2, "back to the step it had");
}

#[test]
fn the_speaker_brings_back_the_step_after_left_turned_it_off() {
    use console_core::pause::{Item, Kind, item_y};
    let mut sim = home();
    sim.console.set_volume(2);
    sim.tap_button(HOME);
    let kind = Kind::Home;
    let v = kind.index_of(Item::Volume).unwrap();
    for _ in 0..v {
        sim.tap_button(DOWN);
    }
    sim.tap_button(LEFT);
    sim.tap_button(LEFT);
    sim.idle(3);
    assert_eq!(sim.console.volume(), 0);
    let y = item_y(kind, v) as u16 + 5;
    let x = console_core::theme::MENU_X as u16 + 8;
    sim.input(Ev::Touch(x, y));
    sim.step_tick();
    sim.input(Ev::Lift);
    sim.idle(3);
    assert_eq!(
        sim.console.volume(),
        1,
        "the step just before Left turned it off"
    );
}

#[cfg(feature = "boot-gather")]
#[test]
fn the_boot_animation_chimes_once() {
    let mut sim = Sim::new(Some(common::FOUR));
    sim.boot();
    sim.idle(30);
    let a = sim.board.audio;
    assert!(a.loud > 2000, "{a:?}");
    assert!(a.taken < 22_050, "under a second: {a:?}");
    let mut off = Sim::new(Some(common::FOUR));
    off.console.set_boot_anim(console_core::boot::Anim::Off);
    off.boot();
    off.idle(30);
    assert_eq!(off.board.audio.taken, 0, "OFF has no chime");
}
