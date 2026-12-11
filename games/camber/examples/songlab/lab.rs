//! The song lab: builds a CAMBER bank around a song and its own music
//! instruments (the game's two songs, or a trial), renders it with the console's synthesiser, and
//! prints what an ear cannot be asked for every time (size, levels,
//! clipping, each channel alone).
//!
//! A trial is an example file beside this folder (`examples/song_*.rs`)
//! that includes this module:
//!
//! ```text
//! #[path = "songlab/lab.rs"]
//! mod lab;
//! const B: BankMaker<4096> = lab::bank(&MUSIC, &SONG);
//! static BANK: [u8; B.len()] = B.bytes();
//! fn main() { lab::run("name", &BANK, &SONG, HOOK) }
//! ```
//!
//! and runs with
//! `cargo +1.99.0 run --offline --release -p camber --example song_<x> -- [folder]`
//! (folder: `.local/sound/songlab` by default). It writes `<name>.wav`
//! (the song from the count-in, through the whole order and 4 bars past
//! the loop point, then a 2 s fade) and `<name>-title.wav` (20 s from
//! the hook, as the title screen plays it).

#![allow(dead_code)]

use camber::bank::make;
use console_sound::{BLOCK, Synth, finish};
use game_kit::api::sound::{RATE, SoundCmd, bank, op};
use game_kit::sound::{BankMaker, Instrument, Song};
use std::path::{Path, PathBuf};

/// The console's echo length (`console_core::sound::ECHO`): a song's
/// echo is cut to it (3 rows at 160 beats a minute fit, 4 do not).
pub const ECHO: usize = 8192;

/// CAMBER's game instruments (the effects' sounds, 0..MUSIC_FIRST)
/// and then `music` from number [`camber::bank::MUSIC_FIRST`] (11)
/// on.
pub const fn bank(music: &[Instrument], song: &Song) -> BankMaker<4096> {
    make(music, song)
}

fn cmd(op: u8, a: u8, b: u8, d: u16) -> SoundCmd {
    SoundCmd {
        op,
        voice: 0,
        a,
        b,
        c: 0,
        d,
    }
}

/// Samples of one order entry.
fn bar_samples(song: &Song) -> usize {
    song.rows as usize * song.row_len as usize / 16
}

/// `secs` seconds of song 0 from order `from`, with a fade over the
/// last `fade` seconds.
fn render(bank: &[u8], from: u16, secs: f32, fade: f32) -> Vec<i16> {
    let mut s = Box::new(Synth::<ECHO>::new());
    let total = ((secs * RATE as f32) as usize).div_ceil(BLOCK) * BLOCK;
    let fade_at = (((secs - fade) * RATE as f32) as usize) / BLOCK * BLOCK;
    s.push(0, cmd(op::MUSIC, 0, 0, from));
    if fade > 0.0 {
        s.push(
            fade_at as u64,
            cmd(op::MUSIC_STOP, 0, 0, (fade * 1000.0) as u16),
        );
    }
    let mut mix = vec![0i32; total];
    for c in mix.chunks_mut(512) {
        s.render(bank, c);
    }
    let mut out = vec![0i16; total];
    finish(&mix, 256, &mut out);
    out
}

/// A copy of the bank with every music channel but `keep` at volume 0.
fn solo(bank_bytes: &[u8], chans: usize, keep: usize) -> Vec<u8> {
    let mut b = bank_bytes.to_vec();
    let songs = u16::from_le_bytes([b[12], b[13]]) as usize;
    let s = u16::from_le_bytes([b[songs], b[songs + 1]]) as usize;
    for c in 0..chans {
        if c != keep {
            b[s + bank::SONG_HEAD + 2 * c] = 0;
        }
    }
    b
}

fn rms(x: &[i16]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / x.len() as f64).sqrt()
}

fn wav(path: &Path, x: &[i16]) {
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

/// Renders the trial and prints its report.
pub fn run(name: &str, bank_bytes: &[u8], song: &Song, hook: u16) {
    let dir: PathBuf = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".local/sound/songlab"));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(
        bank_bytes.len() <= 4096,
        "the console lends 4 KB for a bank"
    );
    assert!(game_kit::api::sound::bank_ok(bank_bytes));
    let bar = bar_samples(song);
    let bar_s = bar as f32 / RATE as f32;
    let orders = song.order.len();
    let secs = (orders + 4 - song.loop_at as usize) as f32 * bar_s + song.loop_at as f32 * bar_s;
    let secs = secs + 2.0;
    println!("== {name}");
    println!(
        "bank {} of 4096 bytes ({} left); {} orders, {} patterns, {:.1} beats a minute, {:.2} s a bar",
        bank_bytes.len(),
        4096 - bank_bytes.len() as i32,
        orders,
        song.patterns.len(),
        22050.0 * 16.0 * 60.0 / (f64::from(song.row_len) * 4.0),
        bar_s
    );
    let x = render(bank_bytes, 0, secs, 2.0);
    let path = dir.join(format!("{name}.wav"));
    wav(&path, &x);
    let peak = x.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    let knee = x.iter().filter(|v| v.unsigned_abs() > 24_576).count();
    let clip = x.iter().filter(|v| v.unsigned_abs() >= 32_000).count();
    println!(
        "{}: {:.1} s, peak {peak}, rms {:.0}, {:.2} % past the limiter's knee, {clip} samples at the top",
        path.display(),
        x.len() as f32 / RATE as f32,
        rms(&x),
        100.0 * knee as f64 / x.len() as f64
    );
    // Level by order entry (one bar each), whole mix.
    let mut line = String::from("rms by bar:");
    for o in 0..orders {
        let a = o * bar;
        let b = ((o + 1) * bar).min(x.len());
        if a < b {
            line += &format!(" {}:{:.0}", o, rms(&x[a..b]));
        }
    }
    println!("{line}");
    // Each channel alone, over the whole song.
    let chans = song.channels.len();
    for c in 0..chans {
        let b = solo(bank_bytes, chans, c);
        let y = render(&b, 0, secs, 2.0);
        let peak = y.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
        let mut by = String::new();
        for o in 0..orders {
            let a = o * bar;
            let e = ((o + 1) * bar).min(y.len());
            if a < e {
                by += &format!(" {:.0}", rms(&y[a..e]));
            }
        }
        println!(
            "channel {c} alone: rms {:.0}, peak {peak}; by bar:{by}",
            rms(&y)
        );
        if std::env::var_os("SONGLAB_SOLO").is_some() {
            wav(&dir.join(format!("{name}-ch{c}.wav")), &y);
        }
    }
    let t = render(bank_bytes, hook, 20.0, 2.0);
    let path = dir.join(format!("{name}-title.wav"));
    wav(&path, &t);
    println!(
        "{}: from order {hook}, peak {}",
        path.display(),
        t.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0)
    );
}
