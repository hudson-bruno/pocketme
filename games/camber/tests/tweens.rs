//! SPEED FX's squash and stretch: the player's ship's body ([`Body`])
//! only changes the picture. Each push fires on its trigger, holds its
//! peak for at least four ticks (so 30 a second never misses it, and it
//! reads at a glance) and springs back to rest through a bounce, never
//! past the draw's limits; the race is the same race with it; OFF draws
//! the ship as it always was; 30 and 60 a second give the same body.
//! `cargo test --test tweens -- --ignored` writes pictures of each to
//! `.local/camber/shots/tween_*.png`.

mod common;

use camber::app::Scene;
use camber::race::{COUNT, Carve, Class, Ctl, HEAT_1, HEAT_2, HEAT_3, Mode, Ship, heat_step};
use camber::scene::{
    BODY_MAX, BODY_MIN, Body, COIL, Detail, SHIVER, SPIN_TICKS, SQUEEZE, SpeedFx, Spring, ViewKind,
    WOB_WALL,
};
use camber::track::FM;
use common::{CALL_60, Driver, keys_of_ctl, save_frame, save_strip, shots};
use game_kit::Frame;

fn driver(fx: SpeedFx) -> Driver {
    let mut d = Driver::new();
    d.set(Detail::High, ViewKind::Chase, true);
    d.app.opts.fx = fx;
    d.race(0, Class::Wild, Mode::Trial);
    d
}

/// One tick of the race straight through the app (no picture).
fn tick(d: &mut Driver, ctl: Ctl) {
    d.app.tick(ctl);
}

fn thrust() -> Ctl {
    Ctl {
        thrust: true,
        ..Ctl::default()
    }
}

#[test]
fn a_spring_holds_its_peak_then_settles_without_running_away() {
    // (jelly, its swing past rest at most, settled by)
    for (jelly, most, by) in [(false, 150, 30), (true, 400, 40)] {
        let mut s = Spring::REST;
        s.hit(1_000, 4, jelly);
        let mut seen = Vec::new();
        for _ in 0..60 {
            s.step(0);
            seen.push(s.x);
        }
        assert_eq!(&seen[..4], &[1_000; 4], "held four ticks");
        let under = *seen.iter().min().unwrap();
        assert!(under < 0, "it swings past rest ({jelly})");
        assert!(under > -most, "but not far: {under} ({jelly})");
        // Above half its peak at least six ticks, the hold counted.
        let high = seen.iter().take_while(|&&x| x > 500).count();
        assert!(high >= 6, "{high} ticks above half ({jelly})");
        let settled = seen.iter().rposition(|&x| x != 0).unwrap() + 1;
        assert!(settled <= by, "settled after {settled} ticks ({jelly})");
        assert_eq!(s, Spring::REST);
    }
    // The jelly bounces: a quarter of its peak back, or more.
    let mut s = Spring::REST;
    s.hit(1_000, 4, true);
    let mut under = 0;
    for _ in 0..60 {
        s.step(0);
        under = under.min(s.x);
    }
    assert!(under <= -250, "a jelly bounce: {under}");
}

/// The body's sizes as drawn (1/256 of the ship's own) at FULL.
fn drawn(b: &Body) -> [i32; 3] {
    [b.wid, b.hgt, b.len].map(|q| (256 + q.x / 16).clamp(BODY_MIN, BODY_MAX))
}

#[test]
fn the_draws_limits_are_55_and_150_percent() {
    // 55 % rounded up (never thinner), 150 % exactly.
    assert_eq!((BODY_MIN, BODY_MAX), ((256 * 55 + 99) / 100, 256 * 3 / 2));
}

#[test]
fn the_body_never_changes_the_race_and_moves_at_full() {
    let run = |fx: SpeedFx| {
        let mut d = driver(fx);
        let mut moved = 0;
        for _ in 0..1_500 {
            d.auto();
            if !d.app.body.at_rest() {
                moved += 1;
            }
        }
        (d.app.race, d.logs, moved)
    };
    let (off, off_logs, _) = run(SpeedFx::Off);
    let (full, full_logs, moved) = run(SpeedFx::Full);
    assert_eq!(off, full, "the body changed the race");
    assert_eq!(off_logs, full_logs, "the body changed the log");
    assert!(moved > 100, "the body only moved {moved} calls");
}

#[test]
fn the_count_pops_and_the_go_punches() {
    for fx in SpeedFx::ALL {
        let mut d = driver(fx);
        let mut pops = 0;
        let mut punched = false;
        for _ in 0..COUNT + 10 {
            tick(&mut d, thrust());
            let b = d.app.body;
            if b.count_t == 0 {
                pops += 1;
            }
            if b.pitch.x == 768 && b.pitch.hold == 4 {
                punched = true;
                // 25 %: 30 % thinner, 19 % longer, 13 % taller.
                assert_eq!((b.wid.x, b.hgt.x, b.len.x), (-1_228, 512, 768));
                assert_eq!(d.app.cam.kick, fx.of(6 * 16), "{fx:?}");
            }
        }
        // 2, 1 and GO (the 3 showed at the start).
        assert_eq!(pops, 3, "{fx:?}");
        assert!(punched, "{fx:?}: no punch at the GO");
    }
}

#[test]
fn the_lens_kick_holds_two_ticks_and_fades() {
    let mut d = driver(SpeedFx::Full);
    while d.app.cam.kick == 0 {
        tick(&mut d, thrust());
    }
    let mut seen = vec![d.app.cam.kick];
    for _ in 0..40 {
        tick(&mut d, thrust());
        seen.push(d.app.cam.kick);
    }
    assert_eq!(seen[0], 96);
    assert_eq!(seen[1], 96);
    assert!(seen[2] < 96);
    assert!(seen.windows(2).skip(1).all(|w| w[1] <= w[0]), "{seen:?}");
    assert_eq!(*seen.last().unwrap(), 0);
}

/// Past the count, on the road, a sling started by hand.
fn sling(d: &mut Driver, step: u8, chain: u8) {
    while d.app.race.clock() < 60 {
        tick(d, thrust());
    }
    let sh = &mut d.app.race.ships[0];
    sh.sling = 400;
    sh.sling_full = 480;
    sh.sling_step = step;
    sh.chain = chain;
    tick(d, thrust());
}

#[test]
fn a_sling_snaps_longer_and_thinner_by_its_step_and_chain() {
    let mut last = 0;
    for (step, chain, pct) in [(1, 1, 12), (2, 2, 16), (3, 3, 20), (3, 6, 22)] {
        let mut d = driver(SpeedFx::Full);
        sling(&mut d, step, chain);
        let b = d.app.body;
        // Its pop: half as much again and a little more (21 % to 36 %).
        let p = pct * 41 * 3 / 2 + 123;
        assert!(p > last, "step {step} chain {chain}");
        last = p;
        assert_eq!(
            (b.wid.x, b.hgt.x, b.len.x, b.pitch.x),
            (-p * 6 / 5, p / 2, p * 3 / 4, p * 3 / 4),
            "step {step} chain {chain}"
        );
        assert!(b.dy.x > 0 && b.duck > 0);
        let [w, h, l] = drawn(&b);
        assert!((BODY_MIN..=256 * 3 / 4).contains(&w), "{w}");
        assert!(h > 256 && l > 256 && l <= BODY_MAX);
        let want = if step >= 3 || chain >= 4 { 160 } else { 128 };
        assert_eq!(d.app.cam.kick, want);
        for t in 1..5 {
            tick(&mut d, thrust());
            assert_eq!(d.app.body.len.x, p * 3 / 4, "held, tick {t}");
        }
        // Back to rest (a boost pad on the way may push it again).
        let mut rested = false;
        for _ in 0..120 {
            tick(&mut d, thrust());
            rested |= d.app.body.len == Spring::REST && d.app.body.wid == Spring::REST;
        }
        assert!(rested, "step {step} chain {chain}: never back to rest");
    }
}

#[test]
fn light_shows_half_and_off_nothing() {
    for fx in SpeedFx::ALL {
        let mut d = driver(fx);
        sling(&mut d, 3, 3);
        assert_eq!(d.app.cam.kick, fx.of(160), "{fx:?}");
    }
}

#[test]
fn a_touchdown_squashes_by_its_weight() {
    for (h0, q) in [(FM, 1_229), (FM * 4, 1_229)] {
        let mut d = driver(SpeedFx::Full);
        while d.app.race.clock() < 60 {
            tick(&mut d, thrust());
        }
        let sh = &mut d.app.race.ships[0];
        sh.h += h0;
        sh.vh = 0;
        let mut fell = 0;
        let mut squash = None;
        for _ in 0..200 {
            let before = d.app.race.ships[0].vh;
            tick(&mut d, thrust());
            if d.app.race.ships[0].fly > 0 {
                fell = -before;
            } else if fell > 0 {
                squash = Some((d.app.body, fell));
                break;
            }
        }
        let (b, fell) = squash.expect("it landed");
        assert!(b.hgt.x <= -q, "squashed 30 % or more: {:?}", b.hgt);
        let q = -b.hgt.x;
        assert_eq!(
            (b.wid.x, b.len.x, b.pitch.x),
            ((q * 3 / 2).min(2_048), -q * 3 / 5, -q * 4 / 5)
        );
        assert!(b.dy.x < 0 && b.mute == 4, "{b:?}");
        let [w, h, _] = drawn(&b);
        assert!((256 * 6 / 5..=BODY_MAX).contains(&w) && (BODY_MIN..=256 * 7 / 10).contains(&h));
        if h0 > FM {
            assert!(fell < 3_000 || q > 1_229, "a long fall squashes more: {q}");
        }
        for _ in 0..60 {
            tick(&mut d, thrust());
        }
        assert_eq!(
            (d.app.body.hgt, d.app.body.dy),
            (Spring::REST, Spring::REST)
        );
    }
}

#[test]
fn a_dive_tucks_and_a_kept_charge_throbs() {
    let mut b = Body::rest();
    let mut sh = Ship::new();
    sh.dive = 5;
    for _ in 0..40 {
        b.step(&sh, 0);
    }
    // Curled up: 27 % thinner, 10 % shorter and taller.
    assert_eq!((b.wid.x, b.hgt.x, b.len.x), (-1_106, 410, -410));
    sh.dive = 0;
    sh.hold = 3;
    let mut seen = Vec::new();
    for t in 0..64 {
        b.step(&sh, t);
        seen.push(b.wid.x);
    }
    assert!(seen.iter().any(|&w| w > 60) && seen.iter().any(|&w| w < -60));
}

/// A carving ship at `heat` (no dive, no kept charge).
fn carving(heat: i32) -> Ship {
    let mut sh = Ship::new();
    sh.carve = 1;
    sh.heat = heat;
    sh
}

/// The coil's pull at `heat`: width, height, length, drop and nose.
fn coil_at(heat: i32) -> [i32; 5] {
    COIL.map(|v| v * (heat.clamp(0, HEAT_3) * 4_096 / HEAT_3) / 4_096)
}

/// The sizes as drawn at FULL before the draw's limits (1/256 of the
/// ship's own): width and length with the shiver, height.
fn unclamped(b: &Body) -> [i32; 3] {
    let sv = b.shiver();
    [b.wid.x + sv, b.hgt.x, b.len.x - sv].map(|x| 256 + x / 16)
}

#[test]
fn a_carve_coils_with_its_heat_not_only_its_steps() {
    // Settled at each heat: wider, flatter, shorter, lower and nose down
    // the hotter, between the steps too.
    let mut last = [0; 5];
    for heat in (0..=HEAT_3).step_by(HEAT_3 as usize / 12) {
        let mut b = Body::rest();
        for _ in 0..80 {
            b.step(&carving(heat), 0);
        }
        let now = [b.wid.x, b.hgt.x, b.len.x, b.dy.x, b.pitch.x];
        assert_eq!(now, coil_at(heat), "heat {heat}");
        if heat > 0 {
            assert!(now[0] > last[0], "wider at {heat}: {now:?} {last:?}");
            assert!(
                now[2] < last[2] && now[4] < last[4],
                "shorter, nose down at {heat}"
            );
        }
        last = now;
    }
    // Halfway between two steps it is halfway between their coils.
    let mid = coil_at((HEAT_1 + HEAT_2) / 2)[0];
    assert!(coil_at(HEAT_1)[0] < mid && mid < coil_at(HEAT_2 - 1)[0]);
    // Full heat: 35 % wider, 22 % shorter, 6.6 degrees nose down; the
    // height a little flatter (it hardly shows from behind).
    assert_eq!(coil_at(HEAT_3), [1_434, -492, -900, -16, -1_200]);
    // A heat climbing as in a real carve: the springs follow it without
    // a jump between the steps' squeezes.
    let mut b = Body::rest();
    let mut prev = 0;
    for t in 0..200 {
        let heat = t * 90;
        b.step(&carving(heat), 0);
        if b.wid.hold == 0 && b.wid.x >= prev {
            assert!(
                b.wid.x - prev < 160,
                "tick {t}: a jump {prev} -> {}",
                b.wid.x
            );
        }
        prev = b.wid.x;
    }
}

#[test]
fn each_heat_step_reached_squeezes_three_ticks() {
    let mut b = Body::rest();
    let mut squeezes = Vec::new();
    for t in 0..240 {
        let heat = t * 80;
        let s = heat_step(heat.min(HEAT_3));
        let before = b.heat_s;
        b.step(&carving(heat), 0);
        if s > before {
            let [w, _, l, _, p] = coil_at(heat);
            // Past the coil: wider, shorter, nose further down.
            assert_eq!(
                (b.wid.x, b.len.x, b.pitch.x),
                (w + SQUEEZE[0], l + SQUEEZE[1], p + SQUEEZE[2]),
                "step {s}"
            );
            // A tenth of the ship wider and an eighth shorter than the coil
            // (the old throb: 6 % and 5 %).
            assert!(SQUEEZE[0] >= 410 && SQUEEZE[1] <= -512);
            let held = (b.wid.x, b.len.x, b.pitch.x);
            for _ in 1..3 {
                b.step(&carving(heat), 0);
                assert_eq!((b.wid.x, b.len.x, b.pitch.x), held, "held, step {s}");
            }
            squeezes.push(s);
        }
    }
    assert_eq!(squeezes, [1, 2, 3]);
}

#[test]
fn full_heat_shivers_until_let_go() {
    let mut b = Body::rest();
    let mut sh = carving(HEAT_3 - 1);
    for _ in 0..40 {
        b.step(&sh, 0);
        assert_eq!(b.shiver(), 0, "below full heat");
    }
    sh.heat = HEAT_3;
    let mut seen = Vec::new();
    for _ in 0..48 {
        b.step(&sh, 0);
        seen.push(b.shiver());
    }
    // Two ticks one way, two the other: 15 a second at 60.
    let one = [SHIVER, SHIVER, -SHIVER, -SHIVER];
    assert!(seen.chunks(4).all(|c| c == one), "{seen:?}");
    // At 30 a second (every second tick, either one) each picture swings
    // the other way: never still.
    for first in 0..2 {
        let half: Vec<i32> = seen.iter().skip(first).step_by(2).copied().collect();
        assert!(half.windows(2).all(|w| w[0] == -w[1]), "{first}: {half:?}");
    }
    // About 3 % each way (1/4096 of the ship).
    assert!((100..=250).contains(&SHIVER));
    // A dive or a kept charge never shivers; a let-go stops it at once.
    for stop in 0..3 {
        let mut b2 = b;
        let mut sh2 = sh;
        match stop {
            0 => {
                sh2.carve = 0;
                sh2.heat = 0;
            }
            1 => sh2.dive = 5,
            _ => sh2.hold = 3,
        }
        b2.step(&sh2, 0);
        assert_eq!((b2.shiver(), b2.shiv), (0, 0), "{stop}");
    }
    sh.carve = 0;
    sh.heat = 0;
    for _ in 0..80 {
        b.step(&sh, 0);
    }
    assert!(b.at_rest(), "{b:?}");
}

#[test]
fn the_coil_its_squeezes_and_its_shiver_stay_inside_the_draws_limits() {
    // The largest sum, written out: 150 % at most, 55 % at least.
    assert!(256 + (COIL[0] + SQUEEZE[0] + SHIVER) / 16 <= BODY_MAX);
    assert!(256 + (COIL[2] + SQUEEZE[1] - SHIVER) / 16 >= BODY_MIN);
    // And as stepped: a slow climb, a jump straight to full heat, a heat
    // that drops below a step and climbs again (a wall's brush).
    let climbs: [&dyn Fn(i32) -> i32; 3] = [&|t| t * 60, &|_| HEAT_3, &|t| {
        if t % 50 < 25 { HEAT_3 } else { HEAT_2 }
    }];
    for (i, heat) in climbs.iter().enumerate() {
        let mut b = Body::rest();
        for t in 0..400 {
            b.step(&carving(heat(t)), 0);
            for (k, v) in unclamped(&b).into_iter().enumerate() {
                assert!(
                    (BODY_MIN..=BODY_MAX).contains(&v),
                    "climb {i} tick {t} axis {k}: {v}"
                );
            }
        }
    }
}

/// One call of the pilot's race with its carves held to full heat: a
/// carve is let go once it has shivered `full` calls in a row (`*run`
/// counts them), or when it ends by itself. Keys only (the ones held
/// are handed back).
fn carve_call(d: &mut Driver, full: u32, run: &mut u32) -> (u32, (i16, i16)) {
    let sh = &d.app.race.ships[0];
    let mut c = d.app.race.drive(0);
    if sh.carve != 0 {
        c.carve = if *run >= full {
            Carve::Off
        } else if sh.carve < 0 {
            Carve::Left
        } else {
            Carve::Right
        };
    }
    let (held, stick) = keys_of_ctl(c);
    d.hold(held, stick);
    *run = if d.app.body.shiv > 0 { *run + 1 } else { 0 };
    (held, stick)
}

/// That race for `calls` calls at `call_us`: the app and how many calls
/// ended shivering.
fn long_carves(fx: SpeedFx, call_us: u32, calls: u32) -> (Driver, u32) {
    let mut d = driver(fx);
    d.call_us = call_us;
    let (mut run, mut shivered) = (0, 0);
    for _ in 0..calls {
        carve_call(&mut d, 20, &mut run);
        shivered += u32::from(run > 0);
    }
    (d, shivered)
}

#[test]
fn a_long_carve_to_full_heat_changes_nothing_but_the_picture() {
    // 2,500 calls: on the flowing LAGOON (2026-12-11) one of the pilot's
    // carves reaches full heat in them (20 calls of shiver); the lap has
    // no hairpin left to hold a carve that long more often.
    let (off, _) = long_carves(SpeedFx::Off, 2 * CALL_60, 2_500);
    let (full, shivered) = long_carves(SpeedFx::Full, 2 * CALL_60, 2_500);
    assert!(
        shivered >= 20,
        "no long carve reached full heat: {shivered}"
    );
    assert_eq!(off.app.race, full.app.race, "the body changed the race");
    assert_eq!(off.logs, full.logs, "the body changed the log");
}

#[test]
fn off_draws_a_coiled_shivering_ship_as_it_always_was() {
    let mut d = driver(SpeedFx::Off);
    d.call_us = 2 * CALL_60;
    let (mut run, mut checked, mut shivering) = (0, 0, 0);
    for _ in 0..1_500 {
        carve_call(&mut d, 20, &mut run);
        if d.app.body.wid.x > 0 {
            let f = redraw(&mut d, Body::rest());
            assert!(f == *d.frame, "OFF drew the coil");
            checked += 1;
            shivering += u32::from(run > 0);
        }
    }
    assert!(checked > 20 && shivering > 10, "{checked} {shivering}");
}

#[test]
fn a_long_carve_is_the_same_body_at_30_and_60() {
    let mut d30 = driver(SpeedFx::Full);
    d30.call_us = 2 * CALL_60;
    let mut d60 = driver(SpeedFx::Full);
    d60.call_us = CALL_60;
    let (mut run, mut shivered) = (0, 0);
    for call in 0..2_500 {
        let (held, stick) = carve_call(&mut d30, 20, &mut run);
        d60.hold(held, stick);
        d60.hold(held, stick);
        assert_eq!(d30.app.race.tick, d60.app.race.tick);
        assert_eq!(d30.app.body, d60.app.body, "call {call}");
        shivered += u32::from(run > 0);
    }
    assert!(shivered >= 20, "{shivered}");
}

#[test]
fn a_sling_pops_from_the_coil_at_full_size() {
    // Let go after 12 ticks at full heat (one tick a call): the pop is
    // the pop from rest, at once and held, with no coil or shiver left in
    // it, so the coil's squash and the pop's stretch add up.
    let mut d = driver(SpeedFx::Full);
    d.call_us = CALL_60;
    let mut run = 0;
    for _ in 0..4_000 {
        let before = d.app.body;
        carve_call(&mut d, 12, &mut run);
        let b = d.app.body;
        if before.shiv == 0 || b.duck == 0 || b.shiv != 0 {
            continue;
        }
        let sh = &d.app.race.ships[0];
        let (step, chain) = (i32::from(sh.sling_step), i32::from(sh.chain));
        assert_eq!(step, 3);
        let p = (8 + 4 * step + (chain - step).max(0)).min(22) * 41 * 3 / 2 + 123;
        assert_eq!(
            (b.wid.x, b.len.x, b.pitch.x),
            (-p * 6 / 5, p * 3 / 4, p * 3 / 4)
        );
        assert_eq!(b.wid.hold, 4, "held 5 ticks from the let-go");
        // From the coil to the pop: a third of the ship narrower and a
        // quarter longer, as drawn.
        let [w0, _, l0] = unclamped(&before);
        let [w1, _, l1] = unclamped(&b);
        assert!(
            w0 - w1 > 256 / 3 && l1 - l0 > 256 / 4,
            "{w0}->{w1}, {l0}->{l1}"
        );
        return;
    }
    panic!("no sling let go at full heat");
}

#[test]
fn the_victory_roll_turns_once_and_lands_level() {
    let mut b = Body::rest();
    b.spin = 1;
    let sh = Ship::new();
    let mut most = 0;
    for _ in 0..SPIN_TICKS {
        b.step(&sh, 0);
        let a = b.bank(SpeedFx::Full) as u16;
        most = most.max(a.min(a.wrapping_neg()));
    }
    assert_eq!(b.spin, SPIN_TICKS);
    assert!(most > 30_000, "a whole turn passes upside down: {most}");
    // Every setting but OFF rolls it whole; OFF never.
    assert_eq!(
        Body {
            spin: 20,
            ..Body::rest()
        }
        .bank(SpeedFx::Off),
        0
    );
    assert_eq!(
        Body {
            spin: 20,
            ..Body::rest()
        }
        .bank(SpeedFx::Light),
        Body {
            spin: 20,
            ..Body::rest()
        }
        .bank(SpeedFx::Full)
    );
    for _ in 0..60 {
        b.step(&sh, 0);
    }
    assert!(b.at_rest());
    assert_eq!(b.bank(SpeedFx::Full) as u16, 0);
}

#[test]
fn a_wall_wobbles_and_fades() {
    let mut b = Body::rest();
    b.wob = 1;
    b.wob_a = WOB_WALL;
    let sh = Ship::new();
    let mut seen = Vec::new();
    while b.wob > 0 {
        b.step(&sh, 0);
        seen.push(b.bank(SpeedFx::Full));
    }
    let top = *seen.iter().max().unwrap();
    let a = i32::from(WOB_WALL);
    assert!(top > a * 4 / 5 && top <= a, "{seen:?}");
    let near = seen.iter().filter(|&&a| a >= top * 9 / 10).count();
    assert!(near >= 2, "its top lasts two ticks: {seen:?}");
    assert!(
        seen.iter().any(|&b| b < -a * 2 / 5),
        "it swings back: {seen:?}"
    );
    assert!(b.at_rest());
}

#[test]
fn a_hard_wall_hit_wobbles_the_ship() {
    let mut d = driver(SpeedFx::Full);
    let mut hit = false;
    for _ in 0..900 {
        tick(
            &mut d,
            Ctl {
                steer: -256,
                ..thrust()
            },
        );
        if d.app.body.wob > 0 && d.app.body.wob_a.abs() == WOB_WALL {
            hit = true;
            break;
        }
    }
    assert!(hit, "no wall hit wobbled the ship");
}

/// The last picture again, drawn with `body` (the app as it was after).
fn redraw(d: &mut Driver, body: Body) -> Frame {
    let (was, n, st) = (d.app.body, d.app.frames, d.app.stats);
    d.app.body = body;
    d.app.frames = n.wrapping_sub(1);
    let mut f = Frame::new();
    d.app.draw(&mut f, d.time);
    (d.app.body, d.app.frames, d.app.stats) = (was, n, st);
    f
}

#[test]
fn off_draws_the_ship_as_it_always_was() {
    let mut d = driver(SpeedFx::Off);
    let mut moved = 0;
    for call in 0..1_200 {
        d.auto();
        if call % 7 != 0 {
            continue;
        }
        if !d.app.body.at_rest() {
            moved += 1;
        }
        let f = redraw(&mut d, Body::rest());
        assert!(f == *d.frame, "call {call}: OFF drew the body");
    }
    assert!(moved > 0, "the body was never away from rest to test");
}

#[test]
fn thirty_and_sixty_a_second_give_the_same_body() {
    // Exactly two ticks a call at 30 (CALL_30 is a microsecond short).
    let mut d30 = driver(SpeedFx::Full);
    d30.call_us = 2 * CALL_60;
    let mut d60 = driver(SpeedFx::Full);
    d60.call_us = CALL_60;
    for call in 0..900 {
        let (held, stick) = keys_of_ctl(d30.app.race.drive(0));
        d30.hold(held, stick);
        d60.hold(held, stick);
        d60.hold(held, stick);
        assert_eq!(d30.app.race.tick, d60.app.race.tick);
        assert_eq!(d30.app.body, d60.app.body, "call {call}");
        assert_eq!(d30.app.cam.kick, d60.app.cam.kick, "call {call}");
    }
}

#[test]
fn the_title_draws_the_ship_at_rest() {
    let mut d = driver(SpeedFx::Full);
    sling(&mut d, 3, 3);
    assert!(!d.app.body.at_rest());
    d.app.scene = Scene::Title;
    let body = d.app.body;
    assert!(redraw(&mut d, body) == redraw(&mut d, Body::rest()));
}

#[test]
#[ignore]
fn take_tween_shots() {
    let save = |d: &Driver, name: &str| {
        save_frame(
            &shots().join(format!("tween_{name}.png")),
            &d.frame,
            d.app.theme(),
            3,
        );
    };
    // The GO's punch and the count's pop.
    let mut d = driver(SpeedFx::Full);
    while d.app.race.phase == camber::race::Phase::Count {
        d.hold(game_kit::button::A, (0, 0));
        if d.app.body.count_t <= 1 {
            save(&d, &format!("count_{}", d.app.race.tick));
        }
    }
    save(&d, "go_punch");
    // A sling at step 3, chain 4: its first picture and three after.
    let mut d = driver(SpeedFx::Full);
    sling(&mut d, 3, 4);
    for i in 0..4 {
        d.hold(game_kit::button::A, (0, 0));
        save(&d, &format!("sling_{i}"));
    }
    // Strips, a picture every second tick (as at 30 a second), from the
    // trigger on: `frames` calls at 60 a second after `go` says so.
    let strip = |name: &str, d: &mut Driver, stick: (i16, i16), go: &dyn Fn(&Driver) -> bool| {
        let mut n = 0;
        while !go(d) {
            d.hold(game_kit::button::A, stick);
            n += 1;
            assert!(n < 3_000, "{name}: never triggered");
        }
        let mut frames = vec![(*d.frame).clone()];
        for i in 1..24 {
            d.hold(game_kit::button::A, stick);
            if i % 2 == 0 {
                frames.push((*d.frame).clone());
            }
        }
        save_strip(
            &shots().join(format!("tween_strip_{name}.png")),
            &frames,
            d.app.theme(),
            2,
        );
    };
    // A touchdown from 4 m up.
    let mut d = driver(SpeedFx::Full);
    while d.app.race.clock() < 60 {
        d.hold(game_kit::button::A, (0, 0));
    }
    d.app.race.ships[0].h += FM * 4;
    strip("touchdown", &mut d, (0, 0), &|d| d.app.body.mute == 4);
    // A hard wall hit, steering full left.
    let mut d = driver(SpeedFx::Full);
    strip("wall", &mut d, (-32_767, 0), &|d| {
        d.app.body.wob == 2 && d.app.body.wob_a.abs() == WOB_WALL
    });
    // The victory roll (started by hand on the road).
    let mut d = driver(SpeedFx::Full);
    while d.app.race.clock() < 60 {
        d.hold(game_kit::button::A, (0, 0));
    }
    d.app.body.spin = 1;
    d.app.body.mute = SPIN_TICKS;
    strip("victory_roll", &mut d, (0, 0), &|_| true);
    let mut d2 = d;
    strip("victory_roll_end", &mut d2, (0, 0), &|_| true);
}
