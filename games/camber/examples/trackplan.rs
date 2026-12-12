//! `trackplan`: a PC tool for shaping a track (never part of the game).
//!
//! ```text
//! cargo run --offline --example trackplan -- [TRACK] [--png DIR] [--race]
//! ```
//!
//! For one track's pieces (LAGOON when no name is given) it prints:
//!
//! * the segments and the lap's length;
//! * how far the pieces miss closing before the bake spreads the error
//!   over the loop (the end point, the sum of the turns, the end's
//!   climb, tilt and width against the start's);
//! * the closest two parts of the ribbon that are not neighbours, in the
//!   plan and in height. The renderer draws one ribbon far to near and
//!   cannot show the road crossing over or under itself, so every pair
//!   closer in the plan than both half widths plus the walls is flagged,
//!   whatever the height between them;
//! * the climbs: the steepest segment up and down, the sharpest change
//!   of climb from one segment to the next (crests and dips), the
//!   heights;
//! * each section (the track's list in `track::parts`, `src/track.rs`): its
//!   segments, length, turn, climb, the slowest speed the rivals plan
//!   there and its scenery;
//! * the scenery and kinds of road per 100 segments for the whole lap,
//!   the number to keep near a track's old one so a picture costs the
//!   same.
//!
//! `--png DIR` writes `DIR/<track>-plan.png`: the plan seen from above
//! (+z up), each section in its own colour, the start marked, tunnels
//! dark, gaps red, pads yellow, open edges as
//! thin lines; under it the heights along the lap.
//!
//! `--race` runs all-computer races (`Race::step(None)`, catch-up OFF)
//! in every class with seeds 0 and 3, and prints the leader's and the
//! last ship's times, the falls, flights out and dives, and the winner's
//! time and top chain level in each section (laps 2 and 3).

#[path = "../tests/common/mod.rs"]
mod common;

use std::path::PathBuf;

use camber::fixed::{cos, deg, sin};
use camber::race::{Class, Ev, LAPS, Mode, Race, SHIPS};
use camber::track::{
    ARCH, BOOST, GAP, LIGHTS, PILLAR, Piece, ROOF, SCEN_L, SCEN_R, SEG, SEG_BITS, TRACKS, Track,
    WALL_L, WALL_R, parts,
};

/// Room kept beside each road edge in the clearance check (metres): the
/// wall, its fence and the arches' legs stand up to 1.2 m out.
const EDGE: f64 = 1.5;
/// Pairs of segments fewer than this apart along the lap are neighbours
/// and not checked (64 m).
const NEAR: usize = 8;

fn main() {
    let mut name = String::from("LAGOON");
    let mut png: Option<PathBuf> = None;
    let mut race = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--png" => png = Some(args.next().expect("--png DIR").into()),
            "--race" => race = true,
            _ => name = a.to_uppercase(),
        }
    }
    let (k, tr) = TRACKS
        .iter()
        .enumerate()
        .find(|(_, t)| t.name == name)
        .unwrap_or_else(|| panic!("no track {name}"));
    let n = tr.n();
    let secs = sections(tr);
    println!("{}: {n} segments, lap {} m", tr.name, n * 8);
    closing(tr.pieces);
    clearance(tr);
    climbs(tr);
    section_table(tr, &secs);
    scenery(tr, 0, n, "whole lap");
    if let Some(dir) = png {
        let path = dir.join(format!("{}-plan.png", tr.name.to_lowercase()));
        draw(tr, &secs, &path);
        println!("plan: {}", path.display());
    }
    if race {
        races(k as u8, tr, &secs);
    }
}

/// A section: its name and its first and last segment (exclusive).
struct Sec {
    name: &'static str,
    a: usize,
    b: usize,
}

/// The track's sections from its parts table (one section when it has
/// none).
fn sections(tr: &Track) -> Vec<Sec> {
    let list = parts(tr.name);
    if list.is_empty() {
        return vec![Sec {
            name: tr.name,
            a: 0,
            b: tr.n(),
        }];
    }
    // Segment where each piece starts.
    let mut first = vec![0usize];
    for pc in tr.pieces {
        first.push(first.last().unwrap() + usize::from(pc.n));
    }
    list.iter()
        .enumerate()
        .map(|(i, &(name, p))| Sec {
            name,
            a: first[p],
            b: list.get(i + 1).map_or(tr.n(), |&(_, q)| first[q]),
        })
        .collect()
}

/// Follows the pieces as the bake's first step does and prints what is
/// left at the end before the error is spread.
fn closing(pieces: &[Piece]) {
    let (mut yaw, mut pitch, mut bank, mut half) = (0i32, 0i32, 0i32, 28i32);
    let (mut x, mut y, mut z) = (0i64, 0i64, 0i64);
    let mut turns = 0i32;
    for pc in pieces {
        let np = i32::from(pc.n);
        let p0 = pitch;
        let pe = deg(i32::from(pc.pitch));
        let tt = deg(i32::from(pc.turn));
        turns += i32::from(pc.turn);
        for k in 0..np {
            let dy = tt * (k + 1) / np - tt * k / np;
            let pk = p0 + (pe - p0) * k / np;
            let pk1 = p0 + (pe - p0) * (k + 1) / np;
            let ym = (yaw + dy / 2) as u16;
            let pm = ((pk + pk1) / 2) as u16;
            let (sy, cy, sp, cp) = (sin(ym), cos(ym), sin(pm), cos(pm));
            x += i64::from(sy * cp / ((1 << 28) / SEG));
            y += i64::from(sp / ((1 << 14) / SEG));
            z += i64::from(cy * cp / ((1 << 28) / SEG));
            yaw += dy;
        }
        pitch = pe;
        bank = deg(i32::from(pc.bank));
        half = i32::from(pc.half);
    }
    let m = |v: i64| v as f64 / 256.0;
    println!(
        "closing before the bake spreads it: x {:.1} m, height {:.1} m, z {:.1} m ({:.1} m in all)",
        m(x),
        m(y),
        m(z),
        (m(x).powi(2) + m(y).powi(2) + m(z).powi(2)).sqrt()
    );
    let end = |v: i32| v * 360 / 65_536;
    println!(
        "  turns add up to {turns} degrees (want 360); the end's climb {}, tilt {}, half width {} (want 0, 0, 28)",
        end(pitch),
        end(bank),
        half
    );
}

/// A segment's middle in metres: (x, height, z).
fn pos(tr: &Track, i: usize) -> [f64; 3] {
    tr.seg(i).p.map(|v| f64::from(v) / 256.0)
}

fn half_m(tr: &Track, i: usize) -> f64 {
    f64::from(tr.seg(i).half_world()) / 256.0
}

/// How far `p` is from the piece of line `a`-`b`, in the plan; and the
/// height of the line's nearest point.
fn to_line(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> (f64, f64) {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (qx, qz) = (a[0] + dx * t, a[2] + dz * t);
    (
        ((p[0] - qx).powi(2) + (p[2] - qz).powi(2)).sqrt(),
        a[1] + (b[1] - a[1]) * t,
    )
}

/// The closest two parts of the ribbon that are not neighbours.
fn clearance(tr: &Track) {
    let n = tr.n();
    let p: Vec<[f64; 3]> = (0..=n).map(|i| pos(tr, i)).collect();
    let h: Vec<f64> = (0..n).map(|i| half_m(tr, i)).collect();
    let mut worst = (f64::MAX, 0, 0, 0.0, 0.0);
    // Flagged pairs, one per run of neighbouring flagged pairs.
    let mut flagged: Vec<(usize, usize, f64, f64)> = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let d = i.abs_diff(j).min(n - i.abs_diff(j));
            if d < NEAR {
                continue;
            }
            let (dist, hy) = to_line(p[i], p[j], p[j + 1]);
            let need = h[i] + h[j] + 2.0 * EDGE;
            let room = dist - need;
            let up = p[i][1] - hy;
            if room < worst.0 {
                worst = (room, i, j, dist, up);
            }
            if room < 0.0 && i < j {
                let near_old = flagged
                    .iter()
                    .any(|&(a, b, _, _)| a.abs_diff(i) < NEAR * 2 && b.abs_diff(j) < NEAR * 2);
                if !near_old {
                    flagged.push((i, j, room, up));
                }
            }
        }
    }
    println!(
        "closest parts that are not neighbours: segments {} and {}, {:.1} m apart in the plan ({:+.1} m of room past both roads and {EDGE} m a side), {:+.1} m in height",
        worst.1, worst.2, worst.3, worst.0, worst.4
    );
    if flagged.is_empty() {
        println!("  no crossing or overlap");
    }
    for (i, j, room, up) in flagged {
        println!(
            "  FLAGGED: segments {i} and {j} overlap in the plan by {:.1} m ({:+.1} m in height)",
            -room, up
        );
    }
}

fn degs(a: i32) -> f64 {
    f64::from(a) * 360.0 / 65_536.0
}

/// The climbs and the heights.
fn climbs(tr: &Track) {
    let n = tr.n();
    let pitch: Vec<f64> = (0..n).map(|i| degs(tr.seg(i).pitch.into())).collect();
    let (mut up, mut down, mut bend) = ((0.0, 0), (0.0, 0), (0.0, 0));
    for i in 0..n {
        if pitch[i] > up.0 {
            up = (pitch[i], i);
        }
        if pitch[i] < down.0 {
            down = (pitch[i], i);
        }
        let c = pitch[(i + 1) % n] - pitch[i];
        if c.abs() > f64::abs(bend.0) {
            bend = (c, i);
        }
    }
    let ys: Vec<f64> = (0..n).map(|i| pos(tr, i)[1]).collect();
    let lo = ys.iter().copied().fold(f64::MAX, f64::min);
    let hi = ys.iter().copied().fold(f64::MIN, f64::max);
    println!(
        "climb: steepest up {:.1} deg (segment {}), down {:.1} deg (segment {}); sharpest change {:+.1} deg a segment (segment {}); heights {:.1} to {:.1} m",
        up.0, up.1, down.0, down.1, bend.0, bend.1, lo, hi
    );
}

/// The section table.
fn section_table(tr: &Track, secs: &[Sec]) {
    println!(
        "{:<16} {:>9} {:>5} {:>6} {:>6} {:>8} {:>6}  scenery per 100 segments",
        "section", "segments", "m", "turn", "climb", "height", "slow"
    );
    for s in secs {
        let mut turn = 0i32;
        for i in s.a..s.b {
            turn += camber::fixed::turn(tr.seg(i).yaw, tr.seg(i + 1).yaw);
        }
        let (y0, y1) = (pos(tr, s.a)[1], pos(tr, s.b)[1]);
        let slow = (s.a..s.b).map(|i| tr.seg(i).fast).min().unwrap_or(0);
        print!(
            "{:<16} {:>4}-{:<4} {:>5} {:>6.0} {:>6.1} {:>8.1} {:>6}  ",
            s.name,
            s.a,
            s.b - 1,
            (s.b - s.a) * 8,
            degs(turn),
            y1 - y0,
            y1,
            slow
        );
        println!("{}", density(tr, s.a, s.b));
    }
}

/// Scenery and kinds of road per 100 segments from `a` to `b`.
fn density(tr: &Track, a: usize, b: usize) -> String {
    let mut c = [0usize; 9];
    for i in a..b {
        let s = tr.seg(i);
        for (k, bit) in [LIGHTS, ARCH, PILLAR, SCEN_L, SCEN_R]
            .into_iter()
            .enumerate()
        {
            c[k] += usize::from(s.deco & bit != 0);
        }
        for (k, bit) in [ROOF, GAP, BOOST].into_iter().enumerate() {
            c[5 + k] += usize::from(s.kind & bit != 0);
        }
        c[8] += usize::from(s.kind & (WALL_L | WALL_R) != WALL_L | WALL_R && s.kind & GAP == 0);
    }
    let per = |v: usize| v as f64 * 100.0 / (b - a).max(1) as f64;
    format!(
        "lights {:.0} arches {:.1} pillars {:.0} things L {:.0} R {:.0} | roof {:.0} gap {:.1} pad {:.1} open {:.0}",
        per(c[0]),
        per(c[1]),
        per(c[2]),
        per(c[3]),
        per(c[4]),
        per(c[5]),
        per(c[6]),
        per(c[7]),
        per(c[8])
    )
}

fn scenery(tr: &Track, a: usize, b: usize, what: &str) {
    println!("{what}: {}", density(tr, a, b));
}

// ---- The picture ------------------------------------------------------------

const COLOURS: [[u8; 3]; 12] = [
    [80, 170, 255],
    [255, 140, 60],
    [120, 220, 120],
    [230, 90, 200],
    [250, 220, 80],
    [90, 220, 220],
    [200, 120, 255],
    [255, 100, 100],
    [160, 200, 60],
    [255, 180, 200],
    [120, 140, 255],
    [220, 220, 220],
];

struct Canvas {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
}

impl Canvas {
    fn dot(&mut self, x: f64, y: f64, r: f64, c: [u8; 3]) {
        let (x0, x1) = ((x - r).floor() as i64, (x + r).ceil() as i64);
        let (y0, y1) = ((y - r).floor() as i64, (y + r).ceil() as i64);
        for py in y0..=y1 {
            for px in x0..=x1 {
                if px < 0 || py < 0 || px as usize >= self.w || py as usize >= self.h {
                    continue;
                }
                let (dx, dy) = (px as f64 + 0.5 - x, py as f64 + 0.5 - y);
                if dx * dx + dy * dy <= r * r {
                    let o = (py as usize * self.w + px as usize) * 3;
                    self.rgb[o..o + 3].copy_from_slice(&c);
                }
            }
        }
    }

    fn line(&mut self, a: (f64, f64), b: (f64, f64), r: f64, c: [u8; 3]) {
        let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) * 2.0)
            .ceil()
            .max(1.0) as usize;
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            self.dot(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, r, c);
        }
    }
}

/// Draws the plan and, under it, the heights along the lap.
fn draw(tr: &Track, secs: &[Sec], path: &std::path::Path) {
    let n = tr.n();
    let p: Vec<[f64; 3]> = (0..=n).map(|i| pos(tr, i)).collect();
    let (mut x0, mut x1, mut z0, mut z1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for q in &p {
        x0 = x0.min(q[0]);
        x1 = x1.max(q[0]);
        z0 = z0.min(q[2]);
        z1 = z1.max(q[2]);
    }
    let margin = 40.0;
    let plan_w = 1000.0;
    let scale = (plan_w - 2.0 * margin) / (x1 - x0).max(z1 - z0);
    let plan_h = ((z1 - z0) * scale + 2.0 * margin).ceil();
    let prof_h = 220.0;
    let (w, h) = (plan_w as usize, (plan_h + prof_h) as usize);
    let mut cv = Canvas {
        w,
        h,
        rgb: vec![18; w * h * 3],
    };
    let at = |q: [f64; 3]| (margin + (q[0] - x0) * scale, margin + (z1 - q[2]) * scale);
    let sec_of = |i: usize| {
        secs.iter()
            .position(|s| (s.a..s.b).contains(&i))
            .unwrap_or(0)
    };
    let ys: Vec<f64> = p.iter().map(|q| q[1]).collect();
    let (lo, hi) = (
        ys.iter().copied().fold(f64::MAX, f64::min),
        ys.iter().copied().fold(f64::MIN, f64::max),
    );
    // The road, lower parts first so a part above shows on top.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| p[a][1].total_cmp(&p[b][1]));
    for &i in &order {
        let s = tr.seg(i);
        let mut c = COLOURS[sec_of(i) % COLOURS.len()];
        if s.kind & ROOF != 0 {
            c = c.map(|v| v / 2);
        }
        if s.kind & GAP != 0 {
            c = [255, 30, 30];
        }
        let r = (half_m(tr, i) * scale).max(1.5);
        cv.line(at(p[i]), at(p[i + 1]), r, c);
        // Open edges: a thin dark line down the middle.
        if s.kind & (WALL_L | WALL_R) != WALL_L | WALL_R && s.kind & GAP == 0 {
            cv.line(at(p[i]), at(p[i + 1]), 0.8, [30, 30, 30]);
        }
    }
    for (i, &pt) in p.iter().enumerate().take(n) {
        let s = tr.seg(i);
        if s.kind & BOOST != 0 {
            let (x, y) = at(pt);
            cv.dot(x, y, 2.5, [255, 255, 0]);
        }
    }
    // The start: a white bar across the road and an arrow along it.
    let (sx, sy) = at(p[0]);
    let yaw = f64::from(tr.seg(0).yaw) * std::f64::consts::TAU / 65_536.0;
    let (fx, fy) = (yaw.sin(), -yaw.cos());
    let r = half_m(tr, 0) * scale + 6.0;
    cv.line(
        (sx - fy * r, sy + fx * r),
        (sx + fy * r, sy - fx * r),
        2.0,
        [255, 255, 255],
    );
    cv.line(
        (sx, sy),
        (sx + fx * 30.0, sy + fy * 30.0),
        1.5,
        [255, 255, 255],
    );
    cv.dot(sx + fx * 30.0, sy + fy * 30.0, 4.0, [255, 255, 255]);
    // Section starts: a dot in the section's colour, larger.
    for (k, s) in secs.iter().enumerate() {
        let (x, y) = at(p[s.a]);
        cv.dot(x, y, 6.0, [255, 255, 255]);
        cv.dot(x, y, 4.5, COLOURS[k % COLOURS.len()]);
    }
    // The heights along the lap.
    let top = plan_h + 20.0;
    let span = (hi - lo).max(10.0);
    let ph = prof_h - 40.0;
    let px = |i: usize| margin + i as f64 * (plan_w - 2.0 * margin) / n as f64;
    let py = |y: f64| top + ph - (y - lo) / span * ph;
    cv.line(
        (margin, py(0.0)),
        (plan_w - margin, py(0.0)),
        0.5,
        [70, 70, 70],
    );
    for i in 0..n {
        let c = if tr.seg(i).kind & GAP != 0 {
            [255, 30, 30]
        } else {
            COLOURS[sec_of(i) % COLOURS.len()]
        };
        cv.line((px(i), py(ys[i])), (px(i + 1), py(ys[i + 1])), 1.5, c);
    }
    common::write_png(path, w, h, &cv.rgb);
    println!(
        "  picture: {w} x {h} px, {:.2} px a metre; heights {lo:.0} to {hi:.0} m in the strip below",
        scale
    );
}

// ---- Races --------------------------------------------------------------------

/// All-computer races in every class, seeds 0 and 3.
fn races(t: u8, tr: &Track, secs: &[Sec]) {
    let n = tr.n();
    for class in Class::ALL {
        for seed in [0u32, 3] {
            let mut r = Race::new();
            r.setup(t, class, Mode::Race, seed);
            // Per ship: the tick it entered each section on each lap, and
            // the top chain level there.
            let mut enter = vec![vec![[0u32; 8]; secs.len()]; SHIPS];
            let mut chain = vec![vec![0u8; secs.len()]; SHIPS];
            let (mut fell, mut out, mut walls) = (0, 0, 0);
            let mut wall_at = vec![0u32; secs.len()];
            // Rivals' carves picked (the thrust on, as in tests/rivals.rs)
            // and paid with a sling, by the section they started in.
            let mut picked = [usize::MAX; SHIPS];
            let mut carves = vec![[0u32; 2]; secs.len()];
            let mut dives = [0u32; 4];
            for _ in 0..60 * 900 {
                let before = r.ships;
                let thrust: [bool; SHIPS] = core::array::from_fn(|i| r.drive_plain(i).thrust);
                r.step(None);
                for i in 1..SHIPS {
                    let (a, b) = (&before[i], &r.ships[i]);
                    if b.carve != 0 && a.carve == 0 {
                        picked[i] = usize::MAX;
                        if thrust[i] {
                            let seg = (b.s.rem_euclid(tr.len()) >> SEG_BITS) as usize % n;
                            if let Some(k) = secs.iter().position(|s| (s.a..s.b).contains(&seg)) {
                                carves[k][0] += 1;
                                picked[i] = k;
                            }
                        }
                    }
                    if b.sling_step != 0 && b.sling > a.sling && picked[i] != usize::MAX {
                        carves[picked[i]][1] += 1;
                        picked[i] = usize::MAX;
                    }
                }
                while let Some(e) = r.take_ev() {
                    match e {
                        Ev::Fell { .. } => fell += 1,
                        Ev::Out { .. } => out += 1,
                        Ev::Wall { ship } => {
                            walls += 1;
                            let sh = &r.ships[usize::from(ship)];
                            let seg = (sh.s.rem_euclid(tr.len()) >> SEG_BITS) as usize % n;
                            if let Some(k) = secs.iter().position(|s| (s.a..s.b).contains(&seg)) {
                                wall_at[k] += 1;
                            }
                        }
                        Ev::Dive { grade, .. } => dives[usize::from(grade)] += 1,
                        _ => {}
                    }
                }
                for (k, sh) in r.ships.iter().enumerate() {
                    if sh.finished() || sh.lap < 1 {
                        continue;
                    }
                    let seg = (sh.s.rem_euclid(tr.len()) >> SEG_BITS) as usize % n;
                    let sec = secs
                        .iter()
                        .position(|s| (s.a..s.b).contains(&seg))
                        .unwrap_or(0);
                    let lap = sh.lap.clamp(0, 7) as usize;
                    if enter[k][sec][lap] == 0 {
                        enter[k][sec][lap] = r.clock().max(1);
                    }
                    if lap >= 2 {
                        chain[k][sec] = chain[k][sec].max(sh.chain);
                    }
                }
                if r.ships.iter().all(|s| s.finished()) {
                    break;
                }
            }
            let f: Vec<u32> = r.ships.iter().map(|s| s.finish).collect();
            let done: Vec<u32> = f.iter().copied().filter(|&x| x > 0).collect();
            let lead = done.iter().copied().min().unwrap_or(0);
            let last = done.iter().copied().max().unwrap_or(0);
            println!(
                "{:<6} seed {seed}: leader {:.1} s, last {:.1} s, finished {}/{SHIPS}; falls {fell}, out {out}, hard walls {walls}; dives early/good/perfect/late {:?}",
                class.name(),
                f64::from(lead) / 60.0,
                f64::from(last) / 60.0,
                done.len(),
                dives
            );
            let mut line = String::from("   rivals' carves paid/picked by section:");
            let (mut all_c, mut all_p) = (0, 0);
            for (k, sec) in secs.iter().enumerate() {
                if carves[k][0] > 0 {
                    line.push_str(&format!(" {} {}/{}", sec.name, carves[k][1], carves[k][0]));
                    all_c += carves[k][0];
                    all_p += carves[k][1];
                }
            }
            println!(
                "{line}; all {all_p}/{all_c} ({} %)",
                all_p * 100 / all_c.max(1)
            );
            if walls > 0 {
                let mut line = String::from("   hard walls by section:");
                for (k, sec) in secs.iter().enumerate() {
                    if wall_at[k] > 0 {
                        line.push_str(&format!(" {} {}", sec.name, wall_at[k]));
                    }
                }
                println!("{line}");
            }
            // The winner's sections on laps 2 and 3.
            let Some(w) = (0..SHIPS).filter(|&k| f[k] > 0).min_by_key(|&k| f[k]) else {
                continue;
            };
            let mut line = String::from("   winner's sections (s, laps 2-3 average; top chain):");
            for (s, sec) in secs.iter().enumerate() {
                let mut sum = 0f64;
                let mut cnt = 0;
                for lap in 2..=LAPS as usize {
                    let a = enter[w][s][lap];
                    let b = if s + 1 < secs.len() {
                        enter[w][s + 1][lap]
                    } else if lap < LAPS as usize {
                        enter[w][0][lap + 1]
                    } else {
                        f[w]
                    };
                    if a > 0 && b > a {
                        sum += f64::from(b - a) / 60.0;
                        cnt += 1;
                    }
                }
                if cnt > 0 {
                    let secs_t = sum / f64::from(cnt);
                    line.push_str(&format!(
                        " {} {:.1} ({:.0} m/s, c{})",
                        sec.name,
                        secs_t,
                        (sec.b - sec.a) as f64 * 8.0 / secs_t,
                        chain[w][s]
                    ));
                }
            }
            println!("{line}");
        }
    }
}
