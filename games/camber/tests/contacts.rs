//! The rivals' contacts: hard wall hits ([`Ev::Wall`]) and the times two
//! rivals ran into each other's bump box, in races of the rivals alone
//! (the player's ship held out at the grid, the catch-up OFF) on every
//! track and class, seeds 0 to 6 (every grid order).
//!
//! `contacts_table` prints the table. The same file, run on the rivals
//! before the rebuild (2026-11-22), gave the `BEFORE` numbers below; it
//! uses only what both versions of the game have.

use camber::race::{Class, Ev, Mode, Race, SHIPS};
use camber::track::{FM, TRACKS};

/// The bump box (`race.rs`): 4.2 m along the road, 2.4 m across, 2 m high.
const BOX_S: i32 = FM * 42 / 10;
const BOX_X: i32 = FM * 24 / 10;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Count {
    /// Hard wall hits of the rivals.
    walls: u32,
    /// Entries of two rivals into each other's bump box.
    rr: u32,
    /// The slowest rival's finish (ticks).
    last: u32,
}

/// The distance from `a` to `b` along a lap of `len`, the short way.
fn gap(a: i32, b: i32, len: i32) -> i32 {
    let d = (b - a).rem_euclid(len);
    if d > len / 2 { d - len } else { d }
}

fn count(track: u8, class: Class, seed: u32) -> Count {
    let mut r = Race::new();
    r.setup(track, class, Mode::Race, seed);
    let len = TRACKS[usize::from(track)].len();
    let mut c = Count::default();
    let mut was = [[false; SHIPS]; SHIPS];
    // The long LAGOON's slowest STEADY rival takes about 410 s.
    for _ in 0..60 * 480 {
        {
            let p = &mut r.ships[0];
            p.fall = 1;
            p.vf = 0;
            p.vl = 0;
            p.vh = 0;
        }
        r.step(None);
        while let Some(e) = r.take_ev() {
            if let Ev::Wall { ship } = e
                && ship > 0
            {
                c.walls += 1;
            }
        }
        for a in 1..SHIPS {
            for (b, was) in was[a].iter_mut().enumerate().skip(a + 1) {
                let (sa, sb) = (&r.ships[a], &r.ships[b]);
                let on = !sa.finished()
                    && !sb.finished()
                    && sa.fall == 0
                    && sb.fall == 0
                    && gap(sa.s, sb.s, len).abs() < BOX_S
                    && (sa.x - sb.x).abs() < BOX_X
                    && (sa.h - sb.h).abs() <= FM * 2;
                if on && !*was {
                    c.rr += 1;
                }
                *was = on;
            }
        }
        if (1..SHIPS).all(|i| r.ships[i].finished()) {
            c.last = (1..SHIPS).map(|i| r.ships[i].finish).max().unwrap_or(0);
            return c;
        }
    }
    panic!("track {track} {class:?} seed {seed}: the rivals did not all finish");
}

/// Sums over seeds 0 to 6, per class (rows) and track (columns).
fn table() -> [[Count; 3]; 3] {
    let mut t = [[Count::default(); 3]; 3];
    for (ci, class) in Class::ALL.into_iter().enumerate() {
        for track in 0..TRACKS.len() as u8 {
            let cell = &mut t[ci][usize::from(track)];
            for seed in 0..7 {
                let c = count(track, class, seed);
                cell.walls += c.walls;
                cell.rr += c.rr;
                cell.last = cell.last.max(c.last);
            }
        }
    }
    t
}

/// The rivals before the rebuild, measured with this file on the PC
/// (2026-11-22): walls and rival contacts, seven races a cell, tracks
/// LAGOON, FURNACE, GLACIER.
const BEFORE: [[(u32, u32); 3]; 3] = [
    [(82, 14), (21, 5), (13, 39)],
    [(386, 10), (278, 4), (345, 10)],
    [(629, 9), (565, 10), (540, 11)],
];

#[test]
fn contacts_table() {
    let t = table();
    eprintln!("class  track    walls  rr  (seven races, rivals alone, catch-up OFF)");
    for (ci, class) in Class::ALL.into_iter().enumerate() {
        for (k, tr) in TRACKS.iter().enumerate() {
            let c = t[ci][k];
            eprintln!(
                "{:<6} {:<8} {:>5} {:>3}",
                class.name(),
                tr.name,
                c.walls,
                c.rr
            );
        }
    }
}

#[test]
fn the_rivals_hit_walls_and_each_other_less_than_before() {
    let t = table();
    let mut msg = String::new();
    let (mut w_now, mut w_before, mut rr_now, mut rr_before) = (0, 0, 0, 0);
    for (ci, class) in Class::ALL.into_iter().enumerate() {
        let walls = |row: &[u32; 3]| row.iter().sum::<u32>();
        let now = walls(&t[ci].map(|c| c.walls));
        let before = walls(&BEFORE[ci].map(|c| c.0));
        assert!(
            now < before,
            "{}: walls {now}, before {before}",
            class.name()
        );
        for (k, tr) in TRACKS.iter().enumerate() {
            let c = t[ci][k];
            let (bw, brr) = BEFORE[ci][k];
            msg += &format!(
                "{} {}: walls {} (before {bw}), rr {} (before {brr})\n",
                class.name(),
                tr.name,
                c.walls,
                c.rr
            );
            w_now += c.walls;
            w_before += bw;
            rr_now += c.rr;
            rr_before += brr;
        }
    }
    eprint!("{msg}");
    assert!(w_now < w_before, "walls {w_now}, before {w_before}\n{msg}");
    assert!(
        rr_now <= rr_before,
        "rival contacts {rr_now}, before {rr_before}\n{msg}"
    );
}

/// A faster ship right behind a slower one, nose to tail on a straight
/// (the player's, thrust on and its stick in the middle, behind a slow
/// rival): what happens in the next 3 s. Returns the tick of the last
/// contact, the ticks to get a ship's length ahead (None: not in 3 s)
/// and the contacts (a new touch after one that ended); None for a track
/// with no such straight.
fn rear_pass(track: u8, across: i32) -> Option<(u32, Option<u32>, u32)> {
    use camber::race::{Ctl, Phase, mps};
    let tr = &TRACKS[usize::from(track)];
    // A straight of 20 segments (160 m) with no pad or gap.
    let k = (0..tr.n()).find(|&k| {
        (k..k + 20).all(|j| {
            let a = tr.seg(j);
            a.kind & (camber::track::BOOST | camber::track::GAP) == 0
                && camber::fixed::turn(a.yaw, tr.seg(j + 1).yaw).abs() < 60
        })
    })?;
    let mut r = Race::new();
    r.setup(track, Class::Brisk, Mode::Race, 0);
    r.n = 2;
    while r.phase != Phase::Run {
        r.step(Some(Ctl::default()));
    }
    let s0 = (k as i32) << camber::track::SEG_BITS;
    let x = tr.line(s0 + FM * 20) + across;
    // The player's ship at 60 m/s, the rival a nose ahead at 36 m/s.
    for (i, ds, v) in [(0usize, 0, 60), (1, FM * 4, 36)] {
        let sh = &mut r.ships[i];
        sh.s = s0 + ds;
        sh.x = x;
        sh.psi = 0;
        sh.rate = 0;
        sh.vf = mps(v);
        sh.vl = 0;
        sh.vh = 0;
        sh.lap = 1;
        sh.counted = 1;
        sh.lane = 0;
    }
    // The rival ahead is slow (top 36 m/s).
    r.ships[1].pace = 512;
    let ctl = Ctl {
        thrust: true,
        ..Ctl::default()
    };
    let len = tr.len();
    let (mut last, mut contacts) = (0, 0);
    for t in 1..=180u32 {
        let was = r.ships[0].hit;
        r.step(Some(ctl));
        // Alone with the rival on a straight: a hit is the bump.
        if r.ships[0].hit == 8 {
            last = t;
            if was < 7 {
                contacts += 1;
            }
        }
        let (a, b) = (r.ships[0].prog(len), r.ships[1].prog(len));
        if a > b + i64::from(FM * 42 / 10) {
            return Some((last, Some(t), contacts));
        }
    }
    Some((last, None, contacts))
}

/// The sideways push of a nose-to-tail bump (2026-12-12): before it, the
/// ship behind stayed glued to the tail (a bump every tick, the speed
/// given away each time) and was not past after 3 s on any of these
/// starts. With the push alone the bumping ended within 0.5 to 1.2 s and
/// it was past after 1.5 to 2.2 s (the bumps gave away its speed). Since
/// the shove (later on 2026-12-12, the owner: "pushing to the side in a
/// single bump") it is one bump of 5 ticks, and a ship's length ahead
/// after 34 to 44 ticks.
#[test]
fn a_faster_ship_behind_slides_past() {
    let mut tried = 0;
    for track in 0..TRACKS.len() as u8 {
        for across in [0, FM / 8, -FM / 2] {
            let Some((last, past, contacts)) = rear_pass(track, across) else {
                continue;
            };
            tried += 1;
            eprintln!(
                "{} across {:+.2} m: last contact at tick {last}, past after {past:?} ticks, {contacts} contacts",
                TRACKS[usize::from(track)].name,
                f64::from(across) / f64::from(FM)
            );
            let at = format!("track {track} across {across}");
            assert!(last <= 15, "{at}: still bumping at tick {last}");
            assert!(contacts <= 1, "{at}: {contacts} bumps");
            let past = past.unwrap_or_else(|| panic!("{at}: never past"));
            assert!(past <= 60, "{at}: past after {past} ticks");
        }
    }
    assert!(tried >= 3, "no straight to try on");
}
