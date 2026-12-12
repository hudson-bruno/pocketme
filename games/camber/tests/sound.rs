//! CAMBER's sound: what the race queues ([`App::take_sound`]) and what
//! the game tells the console ([`camber::sfx`]), through the kit's
//! stand-in console.

mod common;

use camber::app::{App, Audio, Scene};
use camber::bank::{
    EFFECTS, ENGINE, INSTRUMENTS, LEAD, MUSIC_FIRST, S_BACK, S_COUNT, S_FINAL, S_FINISH, S_GO,
    S_LAP, S_MOVE, S_OK, THRONE, TRACK_TUNES, Tune, WHINE, WIND, ZENITH,
};
use camber::race::{Class, Phase};
use camber::track::TRACKS;
use common::Driver;
use game_kit::api::sound::{bank, bank_ok, op};
use game_kit::button;
use game_kit::testing::{Heard, SOUND_CAP, TestConsole};

/// The sounds of one call.
fn taken(app: &mut App) -> Vec<u8> {
    let mut v = Vec::new();
    while let Some((n, _)) = app.take_sound() {
        v.push(n);
    }
    v
}

#[test]
fn a_whole_race_sounds_its_count_laps_and_finish_in_order() {
    let mut d = Driver::new();
    d.draw = false;
    d.app.opts.class = Class::Brisk;
    d.app.page = camber::app::Page::Main;
    d.app.sel = 0;
    d.hold(button::A, (0, 0));
    assert_eq!(d.app.scene, Scene::Race);
    let mut all = taken(&mut d.app);
    assert_eq!(
        all,
        [S_COUNT, S_OK],
        "PLAY: the count's first number, the click"
    );
    let mut calls = 0;
    while d.app.race.phase != Phase::Done {
        d.auto();
        all.extend(taken(&mut d.app));
        calls += 1;
        assert!(calls < 30 * 60 * 6, "the race ends");
    }
    let n = |s: u8| all.iter().filter(|&&x| x == s).count();
    let first = |s: u8| all.iter().position(|&x| x == s);
    assert_eq!(n(S_COUNT), 3, "{all:?}");
    assert_eq!(n(S_GO), 1);
    assert!(first(S_COUNT) < first(S_GO));
    assert_eq!((n(S_LAP), n(S_FINAL), n(S_FINISH)), (1, 1, 1), "{all:?}");
    assert!(first(S_LAP) < first(S_FINAL) && first(S_FINAL) < first(S_FINISH));
    // No menu sound while racing: the pilot's keys are not the menus'.
    assert_eq!(n(S_MOVE) + n(S_BACK), 0, "{all:?}");
    if std::env::var_os("SOUND_COUNTS").is_some() {
        let mut k: Vec<u8> = all.clone();
        k.sort_unstable();
        k.dedup();
        for s in k {
            println!("effect {s:2}: {}", n(s));
        }
    }
}

#[test]
fn sounds_a_call_leaves_untaken_are_dropped() {
    let mut d = Driver::new();
    d.tap(button::DOWN);
    // `tap` is two calls: the second (the let-go) has no sound.
    assert_eq!(d.app.take_sound(), None);
    d.hold(button::DOWN, (0, 0));
    assert_eq!(d.app.take_sound().map(|s| s.0), Some(S_MOVE));
    assert_eq!(d.app.take_sound(), None);
}

/// Commands heard from `from` on.
fn heard_since(c: &TestConsole, from: usize) -> Vec<Heard> {
    c.heard()[from..].to_vec()
}

fn console() -> TestConsole {
    // SAFETY: the game's own entry function, made by `game_kit::game!`.
    unsafe { TestConsole::new(camber::game_entry) }
}

#[test]
fn the_game_hands_its_bank_once_and_plays_music_and_engine() {
    let mut c = console();
    c.run_ms(1000);
    assert_eq!(c.banks_handed(), 1);
    // The title on LAGOON: ZENITH from its hook.
    assert_eq!(c.sound_bank(), Some(&ZENITH[..]));
    let h = heard_since(&c, 0);
    let music: Vec<_> = h.iter().filter(|x| x.cmd.op == op::MUSIC).collect();
    assert_eq!(music.len(), 1);
    assert_eq!(music[0].cmd.d, Tune::Zenith.hook());
    let mark = c.heard().len();
    // PLAY: the song from its count-in, the engine's three tones.
    c.tap(button::A);
    c.hold(button::A);
    c.run_ms(6000);
    let h = heard_since(&c, mark);
    let music: Vec<_> = h.iter().filter(|x| x.cmd.op == op::MUSIC).collect();
    assert_eq!(music.len(), 1);
    assert_eq!(music[0].cmd.d, 0, "from the count-in");
    let tones: Vec<_> = h
        .iter()
        .filter(|x| x.cmd.op == op::TONE)
        .map(|x| (x.cmd.voice, x.cmd.a))
        .collect();
    assert_eq!(tones, [(0, ENGINE), (1, WHINE), (2, WIND)]);
    // The growl climbs with the speed.
    let pitches: Vec<i16> = h
        .iter()
        .filter(|x| x.cmd.op == op::SET && x.cmd.voice == 0 && x.cmd.a == 0)
        .map(|x| x.cmd.c)
        .collect();
    assert!(pitches.len() > 10);
    assert!(pitches.last() > pitches.first(), "{pitches:?}");
    // The race's pause menu: the engine lets go, the song goes quieter.
    let mark = c.heard().len();
    c.tap(button::START);
    let h = heard_since(&c, mark);
    let stops = h.iter().filter(|x| x.cmd.op == op::STOP).count();
    assert!(stops >= 3, "{h:?}");
    assert!(h.iter().any(|x| x.cmd.op == op::MUSIC_VOL));
    assert_eq!(c.banks_handed(), 1, "the race on the title's track");
    // No call filled its whole list (a full list drops commands).
    let mut per_call = std::collections::HashMap::new();
    for x in c.heard() {
        *per_call.entry(x.call).or_insert(0usize) += 1;
    }
    assert!(per_call.values().all(|&n| n < SOUND_CAP), "{per_call:?}");
}

#[test]
fn each_track_has_its_song() {
    let names: Vec<_> = TRACKS
        .iter()
        .enumerate()
        .map(|(i, t)| (t.name, Tune::of_track(i as u8).name()))
        .collect();
    assert_eq!(
        names,
        [
            ("LAGOON", "ZENITH"),
            ("FURNACE", "ACID THRONE"),
            ("GLACIER", "ZENITH")
        ]
    );
    assert_eq!(TRACK_TUNES.len(), TRACKS.len());
    assert_eq!(Tune::Zenith.bank(), &ZENITH[..]);
    assert_eq!(Tune::Throne.bank(), &THRONE[..]);
    assert_eq!((Tune::Zenith.hook(), Tune::Throne.hook()), (38, 14));
}

/// The effects' bytes in `b`, one slice per effect, up to its END step.
fn effects(b: &[u8]) -> Vec<&[u8]> {
    let word = |at: usize| usize::from(u16::from_le_bytes([b[at], b[at + 1]]));
    let table = word(10);
    (0..usize::from(b[6]))
        .map(|i| {
            let at = word(table + 2 * i);
            let mut end = at;
            while b[end] != 0 {
                end += 4;
            }
            &b[at..end + 4]
        })
        .collect()
}

#[test]
fn both_banks_are_whole_and_their_effects_the_same() {
    for (name, b) in [("ZENITH", &ZENITH[..]), ("ACID THRONE", &THRONE[..])] {
        assert!(bank_ok(b), "{name}");
        assert!(b.len() <= 4096, "{name}: {} bytes", b.len());
        assert_eq!(usize::from(b[6]), EFFECTS.len(), "{name}");
        assert_eq!(b[7], 1, "{name}: one song");
        assert!(usize::from(b[5]) > usize::from(LEAD), "{name}");
    }
    assert_ne!(&ZENITH[..], &THRONE[..]);
    // The game's instruments (the effects', the engine's) and every
    // effect are the same bytes in both; only the songs differ.
    let games = bank::HEADER..bank::HEADER + bank::INST_BYTES * INSTRUMENTS.len();
    assert_eq!(usize::from(MUSIC_FIRST), INSTRUMENTS.len());
    assert_eq!(ZENITH[games.clone()], THRONE[games]);
    assert_eq!(effects(&ZENITH), effects(&THRONE));
    // The finish plays on the song's lead, number LEAD in both.
    assert_eq!(camber::zenith::LEAD, LEAD);
    assert_eq!(camber::throne::LEAD, LEAD);
}

#[test]
fn the_title_swaps_the_song_with_the_track_once_per_change() {
    let mut c = console();
    c.run_ms(500);
    assert_eq!(c.banks_handed(), 1);
    assert_eq!(c.sound_bank(), Some(&ZENITH[..]));
    // Down to TRACK, then RIGHT: FURNACE, ACID THRONE from its hook.
    c.tap(button::DOWN);
    c.run_ms(200);
    let mark = c.heard().len();
    c.tap(button::RIGHT);
    assert_eq!(c.banks_handed(), 2);
    assert_eq!(c.sound_bank(), Some(&THRONE[..]));
    let h = heard_since(&c, mark);
    // In the very call that handed the bank: the click (a changed
    // option's, S_OK) and the song.
    let call = h[0].call;
    let first: Vec<_> = h.iter().filter(|x| x.call == call).map(|x| x.cmd).collect();
    assert!(
        first.iter().any(|x| x.op == op::SFX && x.a == S_OK),
        "{first:?}"
    );
    let song: Vec<_> = first.iter().filter(|x| x.op == op::MUSIC).collect();
    assert_eq!(song.len(), 1, "{first:?}");
    assert_eq!(song[0].d, Tune::Throne.hook());
    // Many calls on the same track: no bank again, no song again.
    let before = c.banks_handed();
    let mark = c.heard().len();
    c.run_ms(3000);
    assert_eq!(c.banks_handed(), before);
    assert!(heard_since(&c, mark).iter().all(|x| x.cmd.op != op::MUSIC));
    // On to GLACIER: ZENITH again, one more bank.
    c.tap(button::RIGHT);
    c.run_ms(500);
    assert_eq!(c.banks_handed(), 3);
    assert_eq!(c.sound_bank(), Some(&ZENITH[..]));
    // On to LAGOON: the same song, so no bank and no new start.
    let mark = c.heard().len();
    c.tap(button::RIGHT);
    c.run_ms(500);
    assert_eq!(c.banks_handed(), 3);
    let h = heard_since(&c, mark);
    assert!(h.iter().all(|x| x.cmd.op != op::MUSIC), "{h:?}");
    assert!(h.iter().any(|x| x.cmd.op == op::SFX), "the click");
}

#[test]
fn a_race_on_furnace_plays_acid_throne_from_its_count_in_and_again_on_restart() {
    let mut c = console();
    c.run_ms(500);
    c.tap(button::DOWN);
    c.tap(button::RIGHT);
    c.tap(button::UP);
    c.run_ms(500);
    assert_eq!(c.banks_handed(), 2);
    let mark = c.heard().len();
    c.tap(button::A);
    c.hold(button::A);
    c.run_ms(6000);
    assert_eq!(c.banks_handed(), 2, "the race keeps the title's bank");
    assert_eq!(c.sound_bank(), Some(&THRONE[..]));
    let h = heard_since(&c, mark);
    let music: Vec<_> = h.iter().filter(|x| x.cmd.op == op::MUSIC).collect();
    assert_eq!(music.len(), 1);
    assert_eq!(music[0].cmd.d, 0, "from the count-in");
    // The pause menu: quieter, then RESTART (three lines up from
    // RESUME): the song from its count-in again, the same bank.
    c.hold(0);
    let mark = c.heard().len();
    c.tap(button::START);
    let h = heard_since(&c, mark);
    assert!(h.iter().any(|x| x.cmd.op == op::MUSIC_VOL), "{h:?}");
    for _ in 0..3 {
        c.tap(button::UP);
    }
    let mark = c.heard().len();
    c.tap(button::A);
    c.run_ms(500);
    let h = heard_since(&c, mark);
    let music: Vec<_> = h.iter().filter(|x| x.cmd.op == op::MUSIC).collect();
    assert_eq!(music.len(), 1, "{h:?}");
    assert_eq!(music[0].cmd.d, 0);
    assert_eq!(c.banks_handed(), 2);
    // TITLE (two lines up from RESUME): back on FURNACE's title, the
    // same song from its hook, still no bank.
    c.tap(button::START);
    for _ in 0..2 {
        c.tap(button::UP);
    }
    let mark = c.heard().len();
    c.tap(button::A);
    c.run_ms(500);
    let h = heard_since(&c, mark);
    let music: Vec<_> = h.iter().filter(|x| x.cmd.op == op::MUSIC).collect();
    assert_eq!(music.len(), 1, "{h:?}");
    assert_eq!(music[0].cmd.d, Tune::Throne.hook());
    assert_eq!(c.banks_handed(), 2);
}

#[test]
fn audio_off_stops_the_music_and_plays_nothing_more() {
    let mut c = console();
    c.run_ms(500);
    // OPTIONS (four down, A), AUDIO (seven down), LEFT: OFF.
    for _ in 0..4 {
        c.tap(button::DOWN);
    }
    c.tap(button::A);
    for _ in 0..7 {
        c.tap(button::DOWN);
    }
    let mark = c.heard().len();
    c.tap(button::LEFT);
    c.run_ms(200);
    let h = heard_since(&c, mark);
    assert!(h.iter().any(|x| x.cmd.op == op::MUSIC_STOP), "{h:?}");
    // Back, up to PLAY, a race: silence.
    c.tap(button::B);
    for _ in 0..4 {
        c.tap(button::UP);
    }
    let mark = c.heard().len();
    c.tap(button::A);
    c.hold(button::A);
    c.run_ms(6000);
    let h = heard_since(&c, mark);
    assert!(h.is_empty(), "{h:?}");
}

#[test]
fn the_audio_line_goes_round() {
    let mut a = Audio::All;
    let mut seen = Vec::new();
    for _ in 0..4 {
        seen.push((a.name(), a.fx(), a.music()));
        let i = Audio::ALL.iter().position(|&x| x == a).unwrap();
        a = Audio::ALL[(i + 1) % 4];
    }
    assert_eq!(
        seen,
        [
            ("ALL", true, true),
            ("FX", true, false),
            ("MUSIC", false, true),
            ("OFF", false, false)
        ]
    );
}

#[test]
fn a_pad_hits_low_and_each_sling_level_hits_harder_than_the_last() {
    use camber::bank::{S_BOOST, S_CLIMAX, S_PUNCH, S_SLING, S_STAB, boost_sounds, sling_sounds};
    // At most one layer per effect voice (4 to 7).
    assert!(boost_sounds().len() <= 4);
    assert!(boost_sounds().iter().any(|&(n, _)| n == S_PUNCH));
    assert!(boost_sounds().iter().any(|&(n, _)| n == S_BOOST));
    let mut layers = 0;
    let mut whoosh = i16::MIN;
    for chain in 1..=6 {
        let l = sling_sounds(chain);
        assert!((1..=4).contains(&l.len()), "level {chain}");
        assert!(l.len() >= layers, "level {chain} has fewer layers");
        layers = l.len();
        // The whoosh climbs every level.
        let &(_, p) = l.iter().find(|&&(n, _)| n == S_SLING).unwrap();
        assert!(p > whoosh, "level {chain}");
        whoosh = p;
        // The kick and the song's lead only from level 4.
        let big = l
            .iter()
            .any(|&(n, _)| n == S_PUNCH || n == S_STAB || n == S_CLIMAX);
        assert_eq!(big, chain >= 4, "level {chain}");
    }
    assert!(sling_sounds(6).iter().any(|&(n, _)| n == S_CLIMAX));
    assert_eq!(sling_sounds(0), sling_sounds(1));
    assert_eq!(sling_sounds(9), sling_sounds(6));
}

#[test]
fn the_engine_rises_with_speed_past_the_top_and_surges_on_a_push() {
    use camber::sfx::{EngineIn, engine_mix};
    let at = |f, push| {
        engine_mix(EngineIn {
            f,
            push,
            ..EngineIn::default()
        })
    };
    let mut last = at(0, 0);
    for f in (32..=480).step_by(32) {
        let m = at(f, 0);
        assert!(m.growl > last.growl, "growl at {f}");
        assert!(m.growl_cut >= last.growl_cut, "growl cut at {f}");
        assert!(m.wind_vol >= last.wind_vol, "wind at {f}");
        last = m;
    }
    // Over the class's top (256) it still climbs.
    assert!(at(480, 0).growl > at(256, 0).growl);
    let (calm, push) = (at(256, 0), at(256, 256));
    assert!(push.growl > calm.growl);
    assert!(push.growl_vol > calm.growl_vol);
    assert!(push.turbine_vol > calm.turbine_vol);
    assert!(push.wind_vol > calm.wind_vol);
}
