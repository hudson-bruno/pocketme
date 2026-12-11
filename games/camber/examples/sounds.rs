//! Renders CAMBER's sounds to WAV files with the console's own
//! synthesiser, so they can be heard without the simulator:
//!
//! ```text
//! cargo run --offline --release --example sounds -- <folder>
//! ```
//!
//! Writes, for each of the game's two banks (`<tune>`: `zenith` for
//! LAGOON and GLACIER, `throne` for FURNACE), `1-effects-<tune>.wav`
//! (every effect, half a second apart; the names and times go to
//! `1-effects.txt`; only the finish, played on the song's lead, differs
//! between the two), `2-race-moment-<tune>.wav` (the engine, a boost,
//! the sling, a dive and a lap over the song) and `3-song-<tune>.wav`
//! (35 s of the song from its count-in); and `4-rich-zenith.wav`
//! (ZENITH with the stereo room the console cannot afford, to hear
//! what richer sound would add).

use camber::bank::*;
use console_sound::{BLOCK, Synth, finish};
use game_kit::api::sound::{ANY_VOICE, RATE, SoundCmd, op, set};
use std::path::{Path, PathBuf};

type S = Synth<8192>;

fn cmd(op: u8, voice: u8, a: u8, b: u8, c: i16, d: u16) -> SoundCmd {
    SoundCmd {
        op,
        voice,
        a,
        b,
        c,
        d,
    }
}

/// Seconds to samples, rounded to blocks.
fn at(sec: f32) -> u64 {
    ((sec * RATE as f32) as u64 / BLOCK as u64) * BLOCK as u64
}

struct Tape {
    synth: Box<S>,
    bank: Vec<u8>,
    events: Vec<(u64, SoundCmd)>,
}

impl Tape {
    fn new(bank: &[u8]) -> Self {
        Tape {
            synth: Box::new(S::new()),
            bank: bank.to_vec(),
            events: Vec::new(),
        }
    }
    fn put(&mut self, sec: f32, c: SoundCmd) {
        self.events.push((at(sec), c));
    }
    fn sfx(&mut self, sec: f32, e: u8) {
        self.put(sec, cmd(op::SFX, ANY_VOICE, e, 0, 0, 0));
    }
    /// The whole tape, mono.
    fn render(mut self, secs: f32) -> Vec<i16> {
        self.events.sort_by_key(|e| e.0);
        let n = at(secs) as usize;
        let mut mix = vec![0i32; n];
        let mut i = 0;
        let mut pos = 0usize;
        while pos < n {
            while i < self.events.len() && self.events[i].0 as usize <= pos + 1024 {
                let (t, c) = self.events[i];
                assert!(self.synth.push(t, c));
                i += 1;
            }
            let end = (pos + 1024).min(n);
            self.synth.render(&self.bank, &mut mix[pos..end]);
            pos = end;
        }
        let mut out = vec![0i16; n];
        finish(&mix, 256, &mut out);
        out
    }
}

fn wav(path: &Path, ch: u16, x: &[i16]) {
    let data = (x.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&ch.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2 * u32::from(ch)).to_le_bytes());
    b.extend_from_slice(&(2 * ch).to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for v in x {
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b).unwrap();
    let peak = x.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    println!(
        "{}: {:.1} s, peak {}",
        path.display(),
        x.len() as f32 / f32::from(ch) / RATE as f32,
        peak
    );
}

fn effects(dir: &Path, tune: Tune) {
    let mut t = Tape::new(tune.bank());
    let mut list = String::new();
    let mut sec = 0.3;
    for (i, name) in EFFECTS.iter().enumerate() {
        t.sfx(sec, i as u8);
        list += &format!("{sec:5.1} s  {name}\n");
        sec += match i as u8 {
            S_FINISH | S_EXPLODE | S_FINAL => 1.6,
            S_DIVE_PERFECT | S_RESPAWN | S_GO | S_LAP => 1.1,
            _ => 0.7,
        };
    }
    wav(
        &dir.join(format!("1-effects-{}.wav", slug(tune))),
        1,
        &t.render(sec + 0.5),
    );
    std::fs::write(dir.join("1-effects.txt"), list).unwrap();
}

/// The engine at `f` of top speed (0..=1): growl, turbine and wind.
fn engine(t: &mut Tape, sec: f32, f: f32, ms: u16) {
    let p = |n: f32| (n * 256.0) as i16;
    t.put(sec, cmd(op::SET, 0, set::PITCH, 0, p(28.0 + 22.0 * f), ms));
    t.put(
        sec,
        cmd(op::SET, 0, set::CUTOFF, (110.0 + 70.0 * f) as u8, 0, ms),
    );
    t.put(sec, cmd(op::SET, 1, set::PITCH, 0, p(66.0 + 26.0 * f), ms));
    t.put(
        sec,
        cmd(op::SET, 1, set::VOLUME, (60.0 + 160.0 * f) as u8, 0, ms),
    );
    t.put(
        sec,
        cmd(op::SET, 2, set::VOLUME, (255.0 * f * f) as u8, 0, ms),
    );
    t.put(
        sec,
        cmd(op::SET, 2, set::CUTOFF, (120.0 + 100.0 * f) as u8, 0, ms),
    );
}

fn race_moment(dir: &Path, tune: Tune) {
    let mut t = Tape::new(tune.bank());
    // The song from the count-in, under the engine.
    t.put(0.0, cmd(op::MUSIC, 0, 0, 150, 0, 0));
    t.put(0.0, cmd(op::TONE, 0, ENGINE, 0, 28 * 256, 0));
    t.put(0.0, cmd(op::TONE, 1, WHINE, 60, 66 * 256, 0));
    t.put(0.0, cmd(op::TONE, 2, WIND, 1, 60 * 256, 0));
    for (i, s) in [0.0, 0.75, 1.5, 2.25].iter().enumerate() {
        t.sfx(*s + 0.1, if i == 3 { S_GO } else { S_COUNT });
    }
    let mut speed = 0.0f32;
    let mut sec = 3.0f32;
    // 1/30 s steps; the race: speed up, boost at 6, sling at 8.5,
    // a jump at 10.5 with the dive charging, a perfect landing at 11.8,
    // a wall at 14, the lap at 15.5.
    while sec < 18.0 {
        let target = match sec {
            s if s < 6.0 => 0.8,
            s if s < 7.0 => 1.0,
            s if s < 14.0 => 0.9,
            s if s < 14.4 => 0.55,
            _ => 0.88,
        };
        speed += (target - speed) * 0.04;
        engine(&mut t, sec, speed, 33);
        sec += 1.0 / 30.0;
    }
    t.sfx(6.0, S_BOOST);
    t.sfx(8.5, S_SLING);
    t.sfx(9.6, S_SCRAPE);
    t.sfx(9.8, S_SCRAPE);
    // The dive's riser on its own voice, from take-off to touchdown.
    t.put(10.5, cmd(op::TONE, 3, CHARGE, 120, 55 * 256, 0));
    t.put(10.5, cmd(op::SET, 3, set::PITCH, 0, 79 * 256, 1300));
    t.put(11.8, cmd(op::STOP, 3, 1, 0, 0, 0));
    t.sfx(11.8, S_LAND);
    t.sfx(11.8, S_DIVE_PERFECT);
    t.sfx(14.0, S_WALL);
    t.sfx(15.5, S_LAP);
    t.put(17.0, cmd(op::MUSIC_STOP, 0, 0, 0, 0, 1000));
    t.put(17.5, cmd(op::STOP, ANY_VOICE, 0, 0, 0, 0));
    wav(
        &dir.join(format!("2-race-moment-{}.wav", slug(tune))),
        1,
        &t.render(19.0),
    );
}

fn song(bank: &[u8], secs: f32) -> Vec<i16> {
    let mut t = Tape::new(bank);
    t.put(0.0, cmd(op::MUSIC, 0, 0, 0, 0, 0));
    t.put(secs - 2.0, cmd(op::MUSIC_STOP, 0, 0, 0, 0, 1800));
    t.render(secs)
}

/// A file name's part for `tune`.
fn slug(tune: Tune) -> &'static str {
    match tune {
        Tune::Zenith => "zenith",
        Tune::Throne => "throne",
    }
}

/// A stereo room for the "rich" render: two detuned delay lines as a
/// chorus and a small Schroeder reverb, in floats (only on the PC).
fn rich(x: &[i16]) -> Vec<i16> {
    let r = RATE as f32;
    let comb = |d: f32| vec![0f32; (d * r) as usize];
    let mut combs = [comb(0.0297), comb(0.0371), comb(0.0411), comb(0.0437)];
    let mut combs_r = [comb(0.0301), comb(0.0367), comb(0.0419), comb(0.0443)];
    let mut ci = [0usize; 4];
    let mut ci_r = [0usize; 4];
    let mut ap = [comb(0.005), comb(0.0017)];
    let mut ai = [0usize; 2];
    let mut chorus = vec![0f32; 2048];
    let mut out = Vec::with_capacity(x.len() * 2);
    for (n, &v) in x.iter().enumerate() {
        let s = f32::from(v) / 32768.0;
        let w = n % chorus.len();
        chorus[w] = s;
        let tap = |d: f32| {
            let p = (n as f32 - d * r).max(0.0) as usize % chorus.len();
            chorus[p]
        };
        let ph = n as f32 / r * std::f32::consts::TAU;
        let cl = tap(0.012 + 0.002 * (ph * 0.6).sin());
        let cr = tap(0.014 + 0.002 * (ph * 0.5).cos());
        let mut wet = [0f32; 2];
        for (k, (c, i)) in combs.iter_mut().zip(ci.iter_mut()).enumerate() {
            let y = c[*i];
            c[*i] = s + y * (0.78 - 0.02 * k as f32);
            *i = (*i + 1) % c.len();
            wet[0] += y;
        }
        for (k, (c, i)) in combs_r.iter_mut().zip(ci_r.iter_mut()).enumerate() {
            let y = c[*i];
            c[*i] = s + y * (0.78 - 0.02 * k as f32);
            *i = (*i + 1) % c.len();
            wet[1] += y;
        }
        let mut m = (wet[0] + wet[1]) * 0.125;
        for (a, i) in ap.iter_mut().zip(ai.iter_mut()) {
            let y = a[*i];
            let z = m + y * 0.5;
            a[*i] = z;
            m = y - z * 0.5;
            *i = (*i + 1) % a.len();
        }
        let l = s * 0.8 + cl * 0.35 + m * 0.35 + (wet[0] - wet[1]) * 0.04;
        let rr = s * 0.8 + cr * 0.35 + m * 0.35 + (wet[1] - wet[0]) * 0.04;
        for y in [l, rr] {
            let y = y.tanh() * 0.95;
            out.push((y * 32767.0) as i16);
        }
    }
    out
}

fn main() {
    let dir: PathBuf = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "../../.local/sound".into())
        .into();
    std::fs::create_dir_all(&dir).unwrap();
    println!(
        "banks: ZENITH {} bytes, ACID THRONE {} bytes",
        ZENITH.len(),
        THRONE.len()
    );
    // Count-in and the first 21 bars: 35 s.
    let len = 35.0;
    for tune in Tune::ALL {
        effects(&dir, tune);
        race_moment(&dir, tune);
        let x = song(tune.bank(), len);
        wav(&dir.join(format!("3-song-{}.wav", slug(tune))), 1, &x);
        if tune == Tune::Zenith {
            wav(&dir.join("4-rich-zenith.wav"), 2, &rich(&x));
        }
    }
}
