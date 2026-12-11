//! The catch fence and the dive (2026-12-11): a ship higher than the
//! fence flies out over it, explodes and is put back on the road, one
//! lower is held as by any wall, a tunnel's wall holds at any height. A
//! dive (L and R together in the air) falls faster and charges by its
//! fall (2026-12-12): the charge is never lost on the road (held to the
//! ground, it is paid at the let-go there), a let-go just before
//! touchdown adds a bonus (GOOD, PERFECT), and a bigger flight charges
//! more; the look ahead the dive's cues show says beforehand what a
//! let-go earns.

use camber::race::{
    COUNT, Carve, Class, Ctl, DIVE_BONUS, DIVE_EARLY, DIVE_EXTRA_MAX, DIVE_GOOD, DIVE_HIGH,
    DIVE_KEEP, DIVE_LATE, DIVE_MIN, DIVE_PAY, DIVE_PERFECT, DIVE_TICKS_M, Ev, HOVER, Mode, Phase,
    REWARD, Race, SHIP_HW, SHIPS, WALL_TOP, mps,
};
use camber::track::{FM, ROOF, SEG_BITS, WALL_R};

/// A time trial on `track`, past the count, the ship put on segment `j`.
fn trial_at(track: u8, j: usize) -> Race {
    let mut r = Race::new();
    r.setup(track, Class::Wild, Mode::Trial, 0);
    for _ in 0..COUNT {
        r.step(Some(Ctl::default()));
    }
    assert_eq!(r.phase, Phase::Run);
    r.ships[0].s = ((j as i32) << SEG_BITS) + FM * 4;
    let at = r.tr().at(r.ships[0].s);
    r.ships[0].pitch = at.pitch;
    r
}

/// The first segment of `track` whose next 6 all have `want` and none
/// of `not`.
fn find(r: &Race, want: u8, not: u8) -> usize {
    let tr = r.tr();
    (0..tr.n())
        .find(|&j| {
            (0..6).all(|d| tr.seg(j + d).kind & want == want && tr.seg(j + d).kind & not == 0)
        })
        .expect("a segment of that kind")
}

fn ctl(carve: Carve) -> Ctl {
    Ctl {
        carve,
        ..Ctl::default()
    }
}

/// What one drop did ([`drop`]).
#[derive(Debug)]
struct Drop {
    /// The pay's grade (None: no dive paid).
    grade: Option<u8>,
    /// The sling step it paid (0: none), the charge it told (metres) and
    /// the sling's ticks after.
    step: u8,
    metres: u8,
    sling: u16,
    /// Ticks to touchdown, and from touchdown to the pay.
    t: u32,
    paid_after: u32,
    /// What the look ahead said a let-go would earn, the tick before it.
    said: Option<u8>,
}

/// A fresh ship 0 `high` above a plain road, standing still.
fn up(high: i32) -> Race {
    let r = trial_at(0, 0);
    let j = find(&r, 0, ROOF);
    let mut r = trial_at(0, j);
    r.ships[0].h = HOVER + high;
    r.ships[0].vh = 0;
    r.ships[0].vf = 0;
    r.step(Some(ctl(Carve::Off)));
    while r.take_ev().is_some() {}
    r
}

/// The dive's pay told by `r` this tick, if any.
fn told(r: &mut Race, d: &mut Drop) -> bool {
    let mut any = false;
    while let Some(e) = r.take_ev() {
        if let Ev::Dive {
            ship: 0,
            grade,
            step,
            metres,
        } = e
        {
            assert!(d.grade.is_none(), "one pay a dive: {d:?}");
            d.grade = Some(grade);
            d.step = step;
            d.metres = metres;
            any = true;
        }
    }
    any
}

/// The sling a pay gave a ship that had none: its step's push and
/// `DIVE_TICKS_M` a metre of the charge after the bonus, at most
/// `DIVE_EXTRA_MAX` (the told metres are whole, so a metre either way;
/// one tick of the sling may have run).
fn paid_ticks(d: &Drop) {
    let pct = match d.grade {
        Some(DIVE_PERFECT) => DIVE_BONUS[1],
        Some(DIVE_GOOD) => DIVE_BONUS[0],
        _ => 100,
    };
    let m = i32::from(d.metres);
    let extra = |m: i32| (m * DIVE_TICKS_M).clamp(0, DIVE_EXTRA_MAX);
    let base = i32::from(REWARD.ticks[usize::from(d.step - 1)]);
    let lo = base + extra(m * pct / 100 - 1) - 1;
    let hi = base + extra((m + 1) * pct / 100);
    let got = i32::from(d.sling);
    assert!(
        (lo..=hi).contains(&got),
        "{d:?}: {got} ticks, not {lo}..={hi}"
    );
}

/// Drops ship 0 from `high` above the road, diving from the first tick
/// and letting go at tick `off`; never: held to the ground and `keep`
/// ticks more on the road.
fn drop(high: i32, off: Option<u32>, keep: u32) -> Drop {
    let mut r = up(high);
    let mut d = Drop {
        grade: None,
        step: 0,
        metres: 0,
        sling: 0,
        t: 0,
        paid_after: 0,
        said: None,
    };
    for t in 0..600 {
        if off == Some(t) {
            d.said = r.ships[0].land_in(r.tr()).map(|l| l.grade());
        }
        let c = if off.is_some_and(|o| t >= o) {
            Carve::Off
        } else {
            Carve::Both
        };
        r.step(Some(ctl(c)));
        told(&mut r, &mut d);
        if r.ships[0].h < HOVER + FM * 3 / 10 {
            // Touched down this tick; a pay comes the next, or at the
            // let-go on the road.
            d.t = t;
            for k in 1..=keep + 2 {
                let c = if off.is_none() && k <= keep {
                    Carve::Both
                } else {
                    Carve::Off
                };
                r.step(Some(ctl(c)));
                if told(&mut r, &mut d) {
                    d.paid_after = k;
                    assert!(r.ships[0].sling > 0, "a paid dive starts a sling");
                    assert_eq!(r.ships[0].sling_step, d.step);
                    d.sling = r.ships[0].sling;
                    paid_ticks(&d);
                }
            }
            return d;
        }
    }
    panic!("never touched down");
}

#[test]
fn a_dive_charges_by_its_fall_and_pays_by_how_late_it_is_let_go() {
    let high = FM * 12;
    // Falling alone, and diving to the ground.
    let fall = drop(high, Some(0), 0);
    let held = drop(high, None, 0);
    assert_eq!(fall.grade, None, "no dive, nothing told");
    assert_eq!(held.grade, Some(DIVE_LATE), "held to the ground");
    assert!(held.step > 0, "the charge is kept and paid: {held:?}");
    assert!(
        (11..=13).contains(&held.metres),
        "charged by the 12 m fall: {held:?}"
    );
    assert!(
        held.t * 10 < fall.t * 7,
        "diving lands much sooner: {} against {} ticks",
        held.t,
        fall.t
    );
    // Let go at every tick of the dive: too early (only what was
    // charged until then), then GOOD, then PERFECT the later it is let
    // go, and never back; GOOD and PERFECT pay more than holding it to
    // the ground; the look ahead the gauge and the target show says the
    // same a tick before.
    let mut seen = [0u32; 3];
    let (mut last, mut early) = (0, 0);
    for off in 1..held.t {
        let d = drop(high, Some(off), 0);
        if off < u32::from(DIVE_MIN) {
            assert_eq!(
                d.grade, None,
                "a dive shorter than DIVE_MIN (let go at {off})"
            );
            continue;
        }
        let g = d.grade.expect("a dive pay");
        assert!(d.step > 0, "every dive pays: {d:?}");
        assert_eq!(d.said, Some(g), "the look ahead at {off}: {d:?}");
        assert!(g >= last, "let go at {off}: {g} after {last}");
        last = g;
        seen[usize::from(g)] += 1;
        match g {
            DIVE_EARLY => {
                assert!(d.sling >= early, "let go later, charged more: {d:?}");
                assert!(d.sling <= held.sling, "{d:?} against {held:?}");
                early = d.sling;
            }
            _ => assert!(
                d.sling > held.sling && d.metres + 1 >= held.metres,
                "a bonus over holding it down: {d:?} against {held:?}"
            ),
        }
    }
    let good = (1..held.t)
        .map(|off| drop(high, Some(off), 0))
        .find(|d| d.grade == Some(DIVE_GOOD))
        .expect("a GOOD let-go");
    let best = drop(high, Some(held.t - 1), 0);
    eprintln!(
        "dive from 12 m: falls {} ticks, dives {}; let-gos too early/GOOD/PERFECT {seen:?}; \
         sling ticks: held {} (step {}), GOOD {} (step {}), PERFECT {} (step {})",
        fall.t, held.t, held.sling, held.step, good.sling, good.step, best.sling, best.step
    );
    assert_eq!(best.grade, Some(DIVE_PERFECT));
    assert!(best.sling >= good.sling);
    assert!(
        seen.iter().all(|&n| n > 0),
        "every grade is reached: {seen:?}"
    );
    // PERFECT is a window of a few ticks only.
    assert!(seen[2] <= u32::from(DIVE_PAY[0]) + 1, "{seen:?}");
}

#[test]
fn the_charge_is_kept_on_the_road_until_let_go() {
    // Held 30 ticks on the road: paid only at the let-go there.
    let d = drop(FM * 8, None, 30);
    assert_eq!(d.grade, Some(DIVE_LATE));
    assert_eq!(d.paid_after, 31, "paid the tick it is let go: {d:?}");
    assert!(d.step > 0 && d.metres >= 7, "{d:?}");
    // Held on and on: paid after DIVE_KEEP ticks all the same.
    let d = drop(FM * 8, None, 400);
    assert_eq!(d.grade, Some(DIVE_LATE));
    assert_eq!(u32::from(DIVE_KEEP) + 1, d.paid_after, "{d:?}");
}

#[test]
fn a_dive_pressed_again_goes_on_charging() {
    let mut r = up(FM * 14);
    let mut d = Drop {
        grade: None,
        step: 0,
        metres: 0,
        sling: 0,
        t: 0,
        paid_after: 0,
        said: None,
    };
    let mut at_let_go = 0;
    for t in 0..600u32 {
        let c = if (16..22).contains(&t) {
            Carve::Off
        } else {
            Carve::Both
        };
        if t == 16 {
            at_let_go = r.ships[0].charge;
        }
        r.step(Some(ctl(c)));
        told(&mut r, &mut d);
        if t == 22 {
            assert!(r.ships[0].diving(), "diving again");
            assert!(r.ships[0].charge >= at_let_go, "the charge kept");
        }
        if r.ships[0].h < HOVER + FM * 3 / 10 {
            for _ in 0..3 {
                r.step(Some(ctl(Carve::Off)));
                told(&mut r, &mut d);
            }
            break;
        }
    }
    assert!(at_let_go > 0);
    assert_eq!(d.grade, Some(DIVE_LATE), "{d:?}");
    assert!(d.step > 0, "{d:?}");
}

/// The PERFECT let-go of a drop from `high`.
fn perfect(high: i32) -> Drop {
    let held = drop(high, None, 0);
    (1..held.t)
        .map(|off| drop(high, Some(off), 0))
        .find(|d| d.grade == Some(DIVE_PERFECT))
        .expect("a PERFECT let-go")
}

#[test]
fn a_bigger_flight_pays_more() {
    let mut last = (0, 0);
    for m in [2, 4, 7, 12, 20] {
        let p = perfect(FM * m);
        let h = drop(FM * m, None, 0);
        // A short dive has no GOOD let-go: it is not held DIVE_MIN yet.
        if let Some(g) = (1..h.t)
            .map(|off| drop(FM * m, Some(off), 0))
            .find(|d| d.grade == Some(DIVE_GOOD))
        {
            eprintln!(
                "from {m} m: GOOD {} m step {} {} ticks",
                g.metres, g.step, g.sling
            );
            assert!(
                h.sling < g.sling && g.sling <= p.sling,
                "the bonus at {m} m"
            );
        }
        eprintln!(
            "from {m} m: held {} m step {} {} ticks; PERFECT {} m step {} {}",
            h.metres, h.step, h.sling, p.metres, p.step, p.sling
        );
        assert!(h.sling < p.sling, "the bonus at {m} m");
        assert!(
            h.sling > last.0 && p.sling > last.1,
            "a bigger flight pays more at {m} m"
        );
        last = (h.sling, p.sling);
    }
}

#[test]
fn a_low_hop_pays_no_dive() {
    // A flight under a metre above the hover height tells and pays
    // nothing, however the dive is let go.
    const { assert!(FM * 8 / 10 < DIVE_HIGH) };
    for off in 0..30 {
        let d = drop(FM * 8 / 10, Some(off), 0);
        assert_eq!((d.grade, d.step), (None, 0), "let go at {off}");
    }
    let d = drop(FM * 8 / 10, None, 20);
    assert_eq!((d.grade, d.step), (None, 0), "held");
}

/// Ship 0 moving right into the right wall at `high` above the road.
/// Returns whether it flew out, and the race after `ticks`.
fn at_the_wall(high: i32, roof: bool, ticks: u32) -> (bool, Race) {
    // FURNACE has a tunnel.
    let track = if roof { 1 } else { 0 };
    let r0 = trial_at(track, 0);
    let j = if roof {
        find(&r0, WALL_R | ROOF, 0)
    } else {
        find(&r0, WALL_R, ROOF)
    };
    let mut r = trial_at(track, j);
    let half = r.tr().at(r.ships[0].s).half * 256;
    let sh = &mut r.ships[0];
    sh.x = half - SHIP_HW - FM / 2;
    sh.h = HOVER + high;
    sh.vh = 0;
    sh.vf = mps(20);
    sh.vl = 0;
    sh.psi = 40 * 65_536 / 360;
    let mut out = false;
    for _ in 0..ticks {
        r.step(Some(Ctl::default()));
        while let Some(e) = r.take_ev() {
            if let Ev::Out { ship: 0 } = e {
                out = true;
            }
        }
    }
    (out, r)
}

#[test]
fn above_the_fence_a_ship_flies_out_explodes_and_is_put_back() {
    let (out, r) = at_the_wall(WALL_TOP + FM, false, 20);
    let sh = &r.ships[0];
    assert!(
        !out && sh.out == 1 && sh.fall == 0,
        "over the fence, still flying: {sh:?}"
    );
    let half = r.tr().at(sh.s).half * 256;
    assert!(
        sh.x > half - SHIP_HW,
        "past the wall's hold: {} of {}",
        sh.x,
        half
    );
    let (out, r) = at_the_wall(WALL_TOP + FM, false, 60);
    assert!(out, "exploded");
    assert!(r.ships[0].fall > 0);
    let (_, r) = at_the_wall(WALL_TOP + FM, false, 120);
    let sh = &r.ships[0];
    let half = r.tr().at(sh.s).half * 256;
    assert_eq!((sh.out, sh.fall), (0, 0), "put back");
    assert!(sh.x.abs() < half, "on the road again");
}

#[test]
fn below_the_fence_and_in_a_tunnel_the_wall_holds() {
    for (high, roof) in [
        (FM * 6 / 10, false),
        (WALL_TOP - HOVER - FM / 4, false),
        (FM * 3, true),
    ] {
        let (out, r) = at_the_wall(high, roof, 60);
        let sh = &r.ships[0];
        let half = r.tr().at(sh.s).half * 256;
        assert!(!out, "held at {high} (tunnel {roof})");
        assert_eq!(sh.out, 0);
        assert!(
            sh.x <= half - SHIP_HW,
            "inside: {} of {}",
            sh.x,
            half - SHIP_HW
        );
    }
}

#[test]
fn the_look_ahead_holds_on_real_flights() {
    // The rivals' own dives on every track: what the look ahead
    // said the tick before each let-go against the grade it got. The
    // look ahead leaves out the steering, so it may miss now and then.
    let (mut same, mut all) = (0u32, 0u32);
    for track in 0..3u8 {
        for class in [Class::Brisk, Class::Wild] {
            let mut r = Race::new();
            r.setup(track, class, Mode::Race, 1);
            let mut said = [None; SHIPS];
            for _ in 0..12_000 {
                let was = r.ships;
                r.step(None);
                for (i, sh) in was.iter().enumerate() {
                    if sh.diving() && r.ships[i].dove == 1 {
                        said[i] = sh.land_in(r.tr()).map(|l| l.grade());
                    }
                }
                while let Some(e) = r.take_ev() {
                    if let Ev::Dive { ship, grade, .. } = e
                        && grade != DIVE_LATE
                    {
                        let i = usize::from(ship);
                        all += 1;
                        same += u32::from(said[i] == Some(grade));
                        said[i] = None;
                    }
                }
            }
        }
    }
    eprintln!("look ahead: {same} of {all} let-gos graded as it said");
    assert!(all >= 10, "flights to check: {all}");
    assert!(same * 10 >= all * 9, "{same} of {all}");
}

/// A dive pressed too near the ground to be held `DIVE_MIN` ticks pays
/// nothing, and the cues never say a let-go would: no GOOD or PERFECT
/// for it (`Land::hold_pays`), and before the press no `L+R` once the
/// ground is that near.
#[test]
fn the_cues_promise_no_pay_a_young_dive_cannot_earn() {
    for late in [4u8, 8, 11] {
        let mut r = up(FM * 6);
        let mut d = Drop {
            grade: None,
            step: 0,
            metres: 0,
            sling: 0,
            t: 0,
            paid_after: 0,
            said: None,
        };
        let mut pressed = false;
        let mut said_pay = false;
        for _ in 0..300 {
            let sh = r.ships[0];
            let l = sh.land_in(r.tr());
            if !pressed && l.is_some_and(|l| l.k <= late) {
                assert_eq!(l.unwrap().hold_pays(&sh), None, "too near to start a dive");
                pressed = true;
            }
            if let Some(l) = l
                && pressed
            {
                said_pay |= l.hold_pays(&sh) == Some(true);
            }
            let c = if pressed && sh.dive < late {
                Carve::Both
            } else {
                Carve::Off
            };
            r.step(Some(ctl(c)));
            told(&mut r, &mut d);
            if r.ships[0].h < HOVER + FM * 3 / 10 && r.ships[0].fly == 0 {
                break;
            }
        }
        for _ in 0..3 {
            r.step(Some(ctl(Carve::Off)));
            told(&mut r, &mut d);
        }
        assert!(pressed);
        assert!(
            !said_pay,
            "pressed {late} ticks out: the cues said a let-go pays"
        );
        assert_eq!(d.grade, None, "pressed {late} ticks out: {d:?}");
    }
}
