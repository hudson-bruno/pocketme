//! A measurement, not a check (`-- --ignored`): how much room the road
//! leaves at today's speeds, for choosing `track::WIDEN`. Every track,
//! the WILD class, several grids: the eight ships by the rivals' pilot,
//! and once more with the player's ship by a late pilot (the rivals'
//! pilot seen `LATE` ticks late, like a person's reaction), counting
//! hard wall hits, falls, the chain levels reached and the times. Writes
//! `.local/camber/width-<WIDEN>.txt`.

use camber::race::{Class, Ctl, Ev, Mode, Race, SHIPS};
use camber::track::{TRACKS, WIDEN};

const SEEDS: u32 = 4;
const LATE: usize = 10;

#[derive(Default)]
struct Count {
    races: u32,
    walls: u32,
    falls: u32,
    laps_time: u64,
    finished: u32,
    chain_ticks: [u32; 7],
}

fn run(track: u8, seed: u32, late: bool) -> (Count, Count) {
    let mut r = Race::new();
    r.setup(track, Class::Wild, Mode::Race, seed);
    let (mut me, mut rivals) = (Count::default(), Count::default());
    me.races = 1;
    rivals.races = 1;
    let mut seen = [Ctl::default(); LATE];
    for t in 0..60 * 400usize {
        let now = r.drive(0);
        let c = seen[t % LATE];
        seen[t % LATE] = now;
        r.step(late.then_some(if t < LATE { now } else { c }));
        while let Some(e) = r.take_ev() {
            match e {
                Ev::Wall { ship: 0 } => me.walls += 1,
                Ev::Wall { .. } => rivals.walls += 1,
                Ev::Fell { ship: 0 } | Ev::Out { ship: 0 } => me.falls += 1,
                Ev::Fell { .. } | Ev::Out { .. } => rivals.falls += 1,
                _ => {}
            }
        }
        for (i, sh) in r.ships.iter().enumerate() {
            if sh.finished() {
                continue;
            }
            let k = usize::from(sh.chain.min(6));
            if i == 0 {
                me.chain_ticks[k] += 1;
            } else {
                rivals.chain_ticks[k] += 1;
            }
        }
        if r.ships.iter().all(|s| s.finished()) {
            break;
        }
    }
    for (i, sh) in r.ships.iter().enumerate().take(SHIPS) {
        if sh.finished() {
            let c = if i == 0 { &mut me } else { &mut rivals };
            c.finished += 1;
            c.laps_time += u64::from(sh.finish);
        }
    }
    (me, rivals)
}

fn line(name: &str, c: &Count, ships: u32) -> String {
    let all: u32 = c.chain_ticks.iter().sum::<u32>().max(1);
    let chain4 = c.chain_ticks[4..].iter().sum::<u32>();
    format!(
        "{name:<22} hard wall hits {:>6.2} per race-ship  falls {:>5.2}  finished {:>3}/{:<3}  mean finish {:>6.1} s  time in a sling {:>4.1} %  at level 4+ {:>4.1} %\n",
        f64::from(c.walls) / f64::from(c.races * ships),
        f64::from(c.falls) / f64::from(c.races * ships),
        c.finished,
        c.races * ships,
        c.laps_time as f64 / f64::from(c.finished.max(1)) / 60.0,
        f64::from(all - c.chain_ticks[0]) * 100.0 / f64::from(all),
        f64::from(chain4) * 100.0 / f64::from(all),
    )
}

fn add(a: &mut Count, b: &Count) {
    a.races += b.races;
    a.walls += b.walls;
    a.falls += b.falls;
    a.laps_time += b.laps_time;
    a.finished += b.finished;
    for k in 0..7 {
        a.chain_ticks[k] += b.chain_ticks[k];
    }
}

#[test]
#[ignore]
fn room_on_the_road() {
    let mut out = format!(
        "WIDEN {WIDEN}: WILD class, {SEEDS} grids a track; the late pilot sees {LATE} ticks late\n"
    );
    for track in 0..TRACKS.len() as u8 {
        let name = TRACKS[usize::from(track)].name;
        let (mut me, mut rv, mut late) = (Count::default(), Count::default(), Count::default());
        for seed in 0..SEEDS {
            let (a, b) = run(track, seed, false);
            add(&mut me, &a);
            add(&mut rv, &b);
            let (c, _) = run(track, seed, true);
            add(&mut late, &c);
        }
        out.push_str(&line(&format!("{name} player pilot"), &me, 1));
        out.push_str(&line(&format!("{name} rivals"), &rv, SHIPS as u32 - 1));
        out.push_str(&line(&format!("{name} late pilot"), &late, 1));
    }
    eprintln!("{out}");
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../.local/camber/width-{WIDEN}.txt"));
    std::fs::write(p, out).unwrap();
}

/// Where the pilot's hard wall hits are: per track, the segment, the
/// speed, the height, the carve and the sling (`-- --ignored --nocapture`).
#[test]
#[ignore]
fn where_walls_are_hit() {
    use camber::track::{FM, SEG_BITS};
    for track in 0..TRACKS.len() as u8 {
        let tr = &TRACKS[usize::from(track)];
        let mut hits: Vec<String> = Vec::new();
        for seed in 0..SEEDS {
            let mut r = Race::new();
            r.setup(track, Class::Wild, Mode::Race, seed);
            for _ in 0..60 * 400 {
                let before = r.ships[0];
                r.step(None);
                while let Some(e) = r.take_ev() {
                    if let Ev::Wall { ship: 0 } = e {
                        let sh = &before;
                        let seg = (sh.s >> SEG_BITS) as usize % tr.segs.len();
                        let (vs, vx) = sh.v_track();
                        let half = tr.at(sh.s).half * 256;
                        hits.push(format!(
                            "  seg {seg:>3} yaw step {:>5} v {:>3} m/s across {:>3} m/s  x {:>5.1}/{:.1} m  h {:>4.1} m  carve {:>2} heat {:>2} sling {:>3} chain {} vh {}",
                            i32::from(tr.seg(seg + 1).yaw.wrapping_sub(tr.seg(seg).yaw) as i16),
                            vs * 60 / FM,
                            vx * 60 / FM,
                            f64::from(sh.x) / f64::from(FM),
                            f64::from(half) / f64::from(FM),
                            f64::from(sh.h) / f64::from(FM),
                            sh.carve,
                            sh.heat,
                            sh.sling,
                            sh.chain,
                            sh.vh * 60 / FM,
                        ));
                    }
                }
                if r.ships[0].finished() {
                    break;
                }
            }
        }
        hits.sort();
        eprintln!("{} ({} hits)\n{}", tr.name, hits.len(), hits.join("\n"));
    }
}

/// Where a rival leaves the road (`-- --ignored --nocapture`).
#[test]
#[ignore]
fn where_rivals_leave_the_road() {
    use camber::track::{FM, SEG_BITS};
    let tr = &TRACKS[2];
    for (seed, light) in (0..7).flat_map(|s| [(s, false), (s, true)]) {
        let mut r = Race::new();
        r.setup(2, Class::Wild, Mode::Race, seed);
        if light {
            r.catchup = camber::race::CatchUp::Light;
        }
        eprintln!("seed {seed} light {light}");
        let mut out = [false; SHIPS];
        let mut far = [0i32; SHIPS];
        for t in 0..60 * 400 {
            r.step(None);
            for (i, sh) in r.ships.iter().enumerate() {
                let half = tr.at(sh.s).half * 256;
                let o = sh.x.abs() > half && sh.fall == 0;
                if o {
                    far[i] = far[i].max(sh.x.abs() - half);
                }
                if o != out[i] && (o || far[i] > FM * 3 / 2) {
                    eprintln!(
                        "  (furthest out {:.1} m)",
                        f64::from(far[i]) / f64::from(FM)
                    );
                    let seg = (sh.s >> SEG_BITS) as usize % tr.segs.len();
                    let (vs, vx) = sh.v_track();
                    eprintln!(
                        "t {t} ship {i} {} seg {seg} kind {:#x} x {:.1}/{:.1} h {:.1} v {} across {} carve {} sling {} chain {}",
                        if o { "OUT" } else { "back" },
                        tr.seg(seg).kind,
                        f64::from(sh.x) / f64::from(FM),
                        f64::from(half) / f64::from(FM),
                        f64::from(sh.h) / f64::from(FM),
                        vs * 60 / FM,
                        vx * 60 / FM,
                        sh.carve,
                        sh.sling,
                        sh.chain
                    );
                    out[i] = o;
                }
                if o != out[i] {
                    out[i] = o;
                    far[i] = 0;
                }
            }
            while r.take_ev().is_some() {}
            if r.ships.iter().all(|s| s.finished()) {
                break;
            }
        }
    }
}
