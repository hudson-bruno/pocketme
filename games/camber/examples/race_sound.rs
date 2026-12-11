//! A whole race as it sounds: CAMBER's own menus, race and sound driver
//! ([`camber::sfx`]) with the computer's pilot at the keys, run by the
//! kit's stand-in console; every sound command it wrote is played by
//! the console's synthesiser at its call's time into a WAV file:
//!
//! ```text
//! cargo run --offline --release --example race_sound -- <file.wav> [track] [class] [race seconds]
//! ```
//!
//! Track 0..2 (LAGOON, FURNACE, GLACIER), class 0..2 (STEADY, BRISK,
//! WILD). The title runs 5 s with a few menu moves (down to TRACK, one
//! track on and back, which swaps the bank and the song when the next
//! track has the other one), then PLAY; the file ends 4 s after the
//! player's finish, or `race seconds` after PLAY.
//!
//! The console's bank swaps are played as the console plays them: the
//! synthesiser starts again with the new bank, before that call's
//! commands. To show which song plays without listening, it renders
//! the music alone too and compares each stretch of song (from each
//! song command to the next change) with each song rendered alone from
//! the same order entry: the correlation of their loudness in 20 ms
//! steps (near 1: that song; the waveforms themselves differ once the
//! synthesiser carries noise and echo from before).

use camber::app::{App, DEAD_ZONE, Keys, Scene};
use camber::bank::Tune;
use camber::race::{Carve, Class, Phase};
use camber::sfx::Mixer;
use console_sound::{BLOCK, Synth, finish};
use game_kit::api::sound::{RATE, SoundCmd, op};
use game_kit::testing::Heard;
use game_kit::{Ctx, Flow, Game, button};
use std::cell::{Cell, RefCell};
use std::path::Path;

thread_local! {
    static TRACK: Cell<u8> = const { Cell::new(0) };
    static CLASS: Cell<usize> = const { Cell::new(1) };
    /// Game time when the player finished (0: not yet).
    static DONE_US: Cell<u64> = const { Cell::new(0) };
    /// Game time of PLAY (0: not yet).
    static RACE_US: Cell<u64> = const { Cell::new(0) };
    /// Each call that handed the console a bank: its game time, the song.
    static SWAPS: RefCell<Vec<(u64, Tune)>> = const { RefCell::new(Vec::new()) };
}

struct Auto {
    app: App,
    mixer: Mixer,
    us: u64,
    held: u32,
    tune: Option<Tune>,
}

impl Game for Auto {
    fn start(_: &mut Ctx) -> Self {
        let mut app = App::new();
        app.opts.track = TRACK.with(Cell::get);
        app.opts.class = Class::ALL[CLASS.with(Cell::get) % 3];
        Auto {
            app,
            mixer: Mixer::new(),
            us: 0,
            held: 0,
            tune: None,
        }
    }

    fn update(&mut self, ctx: &mut Ctx) -> Flow {
        let dt = ctx.delta_us();
        self.us += u64::from(dt);
        let s = self.us / 100_000;
        let held = if self.app.scene == Scene::Title {
            // A few menu moves (a click each), then PLAY.
            match s {
                15 => button::DOWN,
                23 => button::RIGHT,
                31 => button::LEFT,
                39 => button::UP,
                50 => button::A,
                _ => 0,
            }
        } else {
            pilot(&self.app)
        };
        let k = Keys {
            held,
            pressed: held & !self.held,
            stick: (stick(&self.app), 0),
            delta_us: dt,
            ..Keys::default()
        };
        self.held = held;
        self.app.update(&k);
        self.mixer.update(ctx, &mut self.app);
        if self.mixer.tune() != self.tune {
            self.tune = self.mixer.tune();
            if let Some(t) = self.tune {
                SWAPS.with(|s| s.borrow_mut().push((ctx.time_us(), t)));
            }
        }
        if self.app.scene == Scene::Race && RACE_US.with(Cell::get) == 0 {
            RACE_US.with(|r| r.set(ctx.time_us()));
        }
        if self.app.race.phase == Phase::Done && DONE_US.with(Cell::get) == 0 {
            DONE_US.with(|d| d.set(self.us));
        }
        Flow::Run
    }
}

/// The pilot's buttons (thrust also through the count).
fn pilot(app: &App) -> u32 {
    let c = app.race.drive(0);
    let mut held = 0;
    if c.thrust || app.race.phase == Phase::Count {
        held |= button::A;
    }
    if c.brake_l && c.brake_r {
        held |= button::B;
    }
    held | match c.carve {
        Carve::Left => button::L,
        Carve::Right => button::R,
        Carve::Both => button::L | button::R,
        Carve::Off | Carve::Keep => 0,
    }
}

fn stick(app: &App) -> i16 {
    if app.scene != Scene::Race {
        return 0;
    }
    let c = app.race.drive(0);
    if c.steer == 0 {
        return 0;
    }
    let x = c.steer.signum() * DEAD_ZONE + c.steer * (32_767 - DEAD_ZONE) / 256;
    x.clamp(-32_767, 32_767) as i16
}

mod entry {
    game_kit::game!(super::Auto);
}

/// Samples of game time `us`.
fn sample(us: u64) -> u64 {
    us * u64::from(RATE) / 1_000_000
}

/// `n` samples of the commands `keep` lets through, with the console's
/// bank swaps; also when each song command took effect (its block).
fn render(
    heard: &[Heard],
    swaps: &[(u64, Tune)],
    n: usize,
    keep: impl Fn(&SoundCmd) -> bool,
) -> (Vec<i32>, Vec<(usize, SoundCmd, Tune)>) {
    let mut synth = Box::new(Synth::<8192>::new());
    let mut mix = vec![0i32; n];
    let mut songs = Vec::new();
    let (mut i, mut k, mut pos) = (0, 0, 0usize);
    // The synthesiser's clock starts at 0 with each bank.
    let mut off = 0u64;
    let mut tune = None;
    while pos < n {
        // A swap due: the synthesiser starts again, at a block's start.
        if k < swaps.len()
            && (sample(swaps[k].0).div_ceil(BLOCK as u64) * BLOCK as u64) as usize <= pos
        {
            synth.reset();
            off = pos as u64;
            tune = Some(swaps[k].1);
            k += 1;
            continue;
        }
        let mut end = (pos + 512).min(n);
        let next_swap = swaps.get(k).map(|s| s.0);
        if let Some(t) = next_swap {
            let at = (sample(t).div_ceil(BLOCK as u64) * BLOCK as u64) as usize;
            end = end.min(at);
        }
        while i < heard.len() {
            // The swap's call and the ones after it wait for the swap.
            if next_swap.is_some_and(|t| heard[i].game_us >= t) {
                break;
            }
            let t = sample(heard[i].game_us);
            if t as usize > end {
                break;
            }
            if keep(&heard[i].cmd) {
                let at = t.max(pos as u64);
                assert!(synth.push(at - off, heard[i].cmd));
                if matches!(heard[i].cmd.op, op::MUSIC | op::MUSIC_STOP) {
                    let block = (at as usize) / BLOCK * BLOCK;
                    songs.push((block, heard[i].cmd, tune.expect("a bank first")));
                }
            }
            i += 1;
        }
        if let Some(b) = tune {
            synth.render(b.bank(), &mut mix[pos..end]);
        }
        pos = end;
    }
    (mix, songs)
}

/// `len` samples of `tune`'s song alone from order `order`, volume `vol`.
fn alone(tune: Tune, order: u16, vol: u8, len: usize) -> Vec<i32> {
    let mut synth = Box::new(Synth::<8192>::new());
    let cmd = SoundCmd {
        op: op::MUSIC,
        b: vol,
        d: order,
        ..SoundCmd::default()
    };
    assert!(synth.push(0, cmd));
    let mut mix = vec![0i32; len.div_ceil(BLOCK) * BLOCK];
    synth.render(tune.bank(), &mut mix);
    mix.truncate(len);
    mix
}

/// Loudness in 20 ms steps.
fn envelope(x: &[i32]) -> Vec<i32> {
    x.chunks(RATE as usize / 50)
        .map(|c| rms(c) as i32)
        .collect()
}

fn correlation(a: &[i32], b: &[i32]) -> f64 {
    let n = a.len().min(b.len());
    let (a, b) = (&a[..n], &b[..n]);
    let mean = |x: &[i32]| x.iter().map(|&v| f64::from(v)).sum::<f64>() / n as f64;
    let (ma, mb) = (mean(a), mean(b));
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (&x, &y) in a.iter().zip(b) {
        let (x, y) = (f64::from(x) - ma, f64::from(y) - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    if aa == 0.0 || bb == 0.0 {
        0.0
    } else {
        ab / (aa * bb).sqrt()
    }
}

fn rms(x: &[i32]) -> f64 {
    (x.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args
        .get(1)
        .expect("usage: race_sound <file.wav> [track] [class] [race seconds]");
    if let Some(t) = args.get(2) {
        TRACK.with(|c| c.set(t.parse().expect("track 0..2")));
    }
    if let Some(k) = args.get(3) {
        CLASS.with(|c| c.set(k.parse().expect("class 0..2")));
    }
    let race_secs: Option<u64> = args.get(4).map(|s| s.parse().expect("whole seconds"));
    // SAFETY: the entry function made by `game_kit::game!` above.
    let mut c = unsafe { game_kit::testing::TestConsole::new(entry::game_entry) };
    let mut limit = 0;
    let end_us = loop {
        c.run_ms(500);
        limit += 1;
        let done = DONE_US.with(Cell::get);
        let race = RACE_US.with(Cell::get);
        let now = c.game_us();
        if let Some(secs) = race_secs
            && race > 0
            && now > race + secs * 1_000_000
        {
            break race + secs * 1_000_000;
        }
        if (done > 0 && now > done + 4_000_000) || limit > 2 * 60 * 8 {
            break done + 4_000_000;
        }
    };
    let n = sample(end_us) as usize / BLOCK * BLOCK;
    let heard = c.heard();
    let swaps = SWAPS.with(|s| s.borrow().clone());
    assert!(!swaps.is_empty(), "the game handed a bank");
    assert_eq!(
        c.banks_handed() as usize,
        swaps.len(),
        "one bank handed per change"
    );
    let (mix, _) = render(heard, &swaps, n, |_| true);
    let mut pcm = vec![0i16; n];
    finish(&mix, 256, &mut pcm);
    save_wav(Path::new(out), &pcm);
    let peak = pcm.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    // How often each effect played.
    let mut times = [0u32; 32];
    for h in heard.iter().filter(|h| h.cmd.op == op::SFX) {
        times[usize::from(h.cmd.a) % 32] += 1;
    }
    for (k, t) in times.iter().enumerate().filter(|(_, t)| **t > 0) {
        println!("  effect {k:2} {:<12} {t}", camber::bank::EFFECTS[k]);
    }
    println!(
        "{out}: {:.1} s, {} commands, peak {peak}, PLAY at {:.2} s",
        n as f64 / f64::from(RATE),
        heard.len(),
        RACE_US.with(Cell::get) as f64 / 1e6
    );
    for (t, tune) in &swaps {
        println!(
            "  bank {:<11} handed at {:6.2} s",
            tune.name(),
            *t as f64 / 1e6
        );
    }
    // Which song plays: the music alone against each song alone.
    let music = |c: &SoundCmd| matches!(c.op, op::MUSIC | op::MUSIC_STOP | op::MUSIC_VOL);
    let (alone_mix, songs) = render(heard, &swaps, n, music);
    let mut stretch_ends: Vec<usize> = songs.iter().map(|s| s.0).collect();
    stretch_ends.extend(swaps.iter().map(|s| sample(s.0) as usize));
    stretch_ends.push(n);
    for (at, cmd, tune) in songs.iter().filter(|s| s.1.op == op::MUSIC) {
        let end = stretch_ends
            .iter()
            .copied()
            .filter(|&e| e > *at)
            .min()
            .unwrap_or(n);
        let got = &alone_mix[*at..end];
        let line: Vec<String> = Tune::ALL
            .iter()
            .map(|&t| {
                let want = alone(t, cmd.d, cmd.b, got.len());
                let r = correlation(&envelope(got), &envelope(&want));
                format!("{} r={r:.3}", t.name())
            })
            .collect();
        println!(
            "  song {:<11} from order {:2} at {:6.2} s for {:5.2} s (rms {:5.0}): {}",
            tune.name(),
            cmd.d,
            *at as f64 / f64::from(RATE),
            got.len() as f64 / f64::from(RATE),
            rms(got),
            line.join(", ")
        );
    }
}

fn save_wav(path: &Path, x: &[i16]) {
    let data = (x.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for v in x {
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b).unwrap();
}
