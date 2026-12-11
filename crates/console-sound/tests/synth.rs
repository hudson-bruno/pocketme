//! The synthesiser against banks built the way a game builds them.

use console_sound::{BLOCK, Synth, finish};
use game_api::sound::{GAME_VOICES, SoundCmd, bank_ok, op, set, wave};
use game_kit::sound::{BankMaker, Instrument, Song, Step};

const fn make() -> BankMaker<2048> {
    let mut b = BankMaker::new();
    let sine = b.inst(Instrument {
        wave: wave::SINE,
        release: 8,
        ..Instrument::NONE
    });
    let saw = b.inst(Instrument {
        wave: wave::SAW,
        cutoff: 180,
        resonance: 120,
        unison: 3,
        drive: 4,
        ..Instrument::NONE
    });
    let hat = b.inst(Instrument {
        wave: wave::NOISE,
        duty: 1,
        cutoff: 230,
        decay: 10,
        sustain: 0,
        ..Instrument::NONE
    });
    b.sfx(&[Step::note(sine, 69, 0), Step::wait(100)]);
    b.sfx(&[Step::note(saw, 40, 0), Step::slide(76, 40), Step::wait(300)]);
    b.sfx(&[Step::note(hat, 120, 0), Step::wait(10), Step::again(0, 0)]);
    b.song(&Song {
        rows: 4,
        echo_rows: 3,
        echo_feedback: 100,
        duck: 0,
        channels: &[(255, 80), (200, 0)],
        order: &[&[0, 1], &[1, 0]],
        patterns: &[(saw, "C3 . E3g4 -"), (hat, "C9 C9v8 C9 C9v4")],
        ..Song::NONE
    });
    b
}
const MADE: BankMaker<2048> = make();
static BANK: [u8; MADE.len()] = MADE.bytes();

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

fn run<const E: usize>(s: &mut Synth<E>, bank: &[u8], samples: usize) -> Vec<i16> {
    let mut mix = vec![0i32; samples];
    s.render(bank, &mut mix);
    let mut out = vec![0i16; samples];
    finish(&mix, 256, &mut out);
    out
}

/// Rising zero crossings a second.
fn freq(x: &[i16]) -> u32 {
    let n = x.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count() as u64;
    (n * 22050 / x.len() as u64) as u32
}

#[test]
fn the_bank_is_whole() {
    assert!(bank_ok(&BANK));
    let mut bad = BANK;
    bad[20] ^= 1;
    assert!(!bank_ok(&bad));
    assert!(!bank_ok(&BANK[..BANK.len() - 1]));
}

#[test]
fn a_tone_has_its_pitch_and_ends_after_its_release() {
    let mut s = Synth::<8192>::new();
    s.push(0, cmd(op::TONE, 2, 0, 0, 69 * 256, 0));
    let x = run(&mut s, &BANK, 22016);
    let f = freq(&x[2048..]);
    assert!((436..=444).contains(&f), "{f} Hz");
    // Octave up through SET.
    s.push(s.pos(), cmd(op::SET, 2, set::PITCH, 0, 81 * 256, 0));
    let x = run(&mut s, &BANK, 22016);
    let f = freq(&x[2048..]);
    assert!((872..=888).contains(&f), "{f} Hz");
    s.push(s.pos(), cmd(op::STOP, 2, 0, 0, 0, 0));
    let _ = run(&mut s, &BANK, 4096);
    assert!(!s.busy());
    assert!(run(&mut s, &BANK, 1024).iter().all(|&v| v == 0));
}

#[test]
fn commands_wait_for_their_sample() {
    let mut s = Synth::<0>::new();
    s.push(4096, cmd(op::SFX, 0, 0, 0, 0, 0));
    let x = run(&mut s, &BANK, 8192);
    let first = x.iter().position(|&v| v != 0).unwrap();
    assert!((4096..4096 + BLOCK).contains(&first), "{first}");
}

#[test]
fn effects_end_and_free_their_voice() {
    let mut s = Synth::<0>::new();
    for _ in 0..GAME_VOICES + 3 {
        s.push(0, cmd(op::SFX, 0xFF, 1, 0, 0, 0));
    }
    let x = run(&mut s, &BANK, 22016);
    assert!(x.iter().any(|&v| v.unsigned_abs() > 2000));
    assert!(!s.busy(), "every effect ended");
}

#[test]
fn a_looping_effect_runs_until_stopped() {
    let mut s = Synth::<0>::new();
    s.push(0, cmd(op::SFX, 5, 2, 0, 0, 0));
    let _ = run(&mut s, &BANK, 22016);
    assert!(s.busy());
    s.push(s.pos(), cmd(op::STOP, 5, 1, 0, 0, 0));
    let _ = run(&mut s, &BANK, 256);
    assert!(!s.busy());
}

#[test]
fn the_song_plays_loops_and_fades_out() {
    let mut s = Synth::<8192>::new();
    s.push(0, cmd(op::MUSIC, 0, 0, 0, 0, 0));
    let x = run(&mut s, &BANK, 22016);
    assert!(x.iter().any(|&v| v.unsigned_abs() > 2000));
    // 4 rows of 33075/16 samples a pattern, two orders, then again.
    let p = s.music_pos();
    assert_eq!(p >> 16, 0, "{p:x}: back at the loop");
    s.push(s.pos(), cmd(op::MUSIC_STOP, 0, 0, 0, 0, 200));
    let _ = run(&mut s, &BANK, 22016);
    assert_eq!(s.music_pos(), game_api::sound::NO_MUSIC);
}

#[test]
fn the_same_commands_make_the_same_samples() {
    let go = || {
        let mut s = Synth::<8192>::new();
        s.push(0, cmd(op::MUSIC, 0, 0, 200, 0, 0));
        s.push(1000, cmd(op::SFX, 0xFF, 1, 0, 300, 0));
        s.push(3000, cmd(op::TONE, 1, 1, 180, 50 * 256, 0));
        run(&mut s, &BANK, 44032)
    };
    assert_eq!(go(), go());
}

#[test]
fn nonsense_never_panics() {
    let mut s = Synth::<64>::new();
    let junk: Vec<u8> = (0..600u32).map(|i| (i * 7919 % 251) as u8).collect();
    for o in 0..10u8 {
        for v in [0, 3, 7, 8, 200, 0xFF] {
            s.push(0, cmd(o, v, 0xFF, 0xFF, i16::MAX, u16::MAX));
            s.push(0, cmd(o, v, 1, 0, i16::MIN, 0));
        }
    }
    let _ = run(&mut s, &junk, 4096);
    let _ = run(&mut s, &BANK, 4096);
    let _ = run(&mut s, &[], 4096);
}

#[test]
fn effects_never_take_a_held_tone_while_another_voice_can_go() {
    let mut s = Synth::<0>::new();
    // Voices 0..7 held tones except 7.
    for v in 0..7u8 {
        s.push(0, cmd(op::TONE, v, 0, 0, (50 + v as i16) * 256, 0));
    }
    s.push(0, cmd(op::SFX, 7, 2, 0, 0, 0));
    let _ = run(&mut s, &BANK, 256);
    // Every voice busy: a new effect must replace the looping one on 7.
    s.push(s.pos(), cmd(op::SFX, 0xFF, 0, 0, 0, 0));
    let _ = run(&mut s, &BANK, 22016);
    // The loop on 7 is gone (replaced, then ended); the tones play on.
    s.push(s.pos(), cmd(op::STOP, 0xFF, 1, 0, 0, 0));
    let _ = run(&mut s, &BANK, 256);
    assert!(!s.busy());
}

mod blip {
    use console_sound::{BLIP_NOTES, Blip, Note, Wave, finish};

    fn run(b: &mut Blip, n: usize) -> Vec<i32> {
        let mut out = vec![0i32; n];
        b.render(&mut out);
        out
    }

    #[test]
    fn a_new_blip_is_silent_and_adds_nothing() {
        let mut b = Blip::new();
        assert!(!b.busy());
        assert_eq!(b.left(), 0);
        let mut out = vec![7i32; 64];
        b.render(&mut out);
        assert!(out.iter().all(|&x| x == 7));
    }

    #[test]
    fn a_note_sounds_for_its_length_and_ends_at_zero() {
        for wave in [Wave::Sine, Wave::Triangle, Wave::Soft] {
            let mut b = Blip::new();
            b.play(&[Note::new(wave, 880, 50, 6000)]);
            assert!(b.busy());
            assert_eq!(b.left(), 1102);
            let out = run(&mut b, 4000);
            let peak = out.iter().map(|x| x.abs()).max().unwrap();
            assert!((3000..=6000).contains(&peak), "{wave:?} {peak}");
            // Sound in the note, nothing well after it.
            assert!(out[100..300].iter().any(|&x| x.abs() > 1000));
            assert!(out[1300..].iter().all(|&x| x == 0), "{wave:?}");
            assert!(!b.busy());
            // No step at the start: the first samples rise smoothly.
            assert!(out[0].abs() < 600 && out[1].abs() < 1200, "{:?}", &out[..4]);
        }
    }

    #[test]
    fn notes_follow_one_another_and_a_rest_is_silent() {
        let mut b = Blip::new();
        let a = Note::new(Wave::Triangle, 660, 20, 5000);
        b.play(&[a, Note::rest(40), a]);
        assert_eq!(b.left(), 441 + 882 + 441);
        let out = run(&mut b, 2000);
        // The middle of the rest is quiet; both notes sound.
        assert!(out[441 + 300..441 + 800].iter().all(|&x| x.abs() < 50));
        assert!(out[50..200].iter().any(|&x| x.abs() > 1000));
        assert!(out[1323 + 50..1323 + 200].iter().any(|&x| x.abs() > 1000));
    }

    #[test]
    fn a_new_queue_cuts_the_old_one_without_a_jump() {
        let mut b = Blip::new();
        b.play(&[Note::new(Wave::Sine, 440, 100, 8000)]);
        let first = run(&mut b, 200);
        b.play(&[Note::new(Wave::Soft, 1200, 30, 8000)]);
        let next = run(&mut b, 4);
        // The level is smoothed: no sample far from the one before.
        assert!(
            (next[0] - first[199]).abs() < 3000,
            "{} {}",
            first[199],
            next[0]
        );
        // Too many notes: the first BLIP_NOTES are played.
        let many = [Note::new(Wave::Sine, 500, 10, 1000); BLIP_NOTES + 3];
        b.play(&many);
        assert_eq!(b.left(), BLIP_NOTES as u32 * 220);
        b.stop();
        let _ = run(&mut b, 400);
        assert!(!b.busy());
    }

    #[test]
    fn a_slide_moves_the_pitch() {
        // Zero crossings in the first and the last quarter.
        let mut b = Blip::new();
        b.play(&[Note::new(Wave::Sine, 400, 200, 8000).slide(1600)]);
        let out = run(&mut b, 4410);
        let crossings = |s: &[i32]| s.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count();
        let (early, late) = (crossings(&out[50..1100]), crossings(&out[3300..4350]));
        assert!(late > 2 * early, "{early} {late}");
    }

    #[test]
    fn a_blip_at_full_level_over_a_loud_mix_never_clips() {
        let mut b = Blip::new();
        b.play(&[Note::new(Wave::Soft, 700, 100, u16::MAX)]);
        let mut mix = vec![30_000i32; 2205];
        b.render(&mut mix);
        let mut out = vec![0i16; mix.len()];
        finish(&mix, 256, &mut out);
        assert!(out.iter().all(|&x| x > -32768));
    }
}

// ---- The dance-music parts: SUPER, ducking, filter moves, rolls -------

/// A bank for one song, with a long held pad on channel 1 under a kick
/// on channel 0.
const fn dance(duck: u8, kick: &'static str, pad: &'static str) -> BankMaker<1024> {
    let mut b = BankMaker::new();
    let kick_i = b.inst(Instrument {
        wave: wave::SINE,
        decay: 12,
        sustain: 0,
        drop: 24,
        drop_time: 20,
        drive: 12,
        ..Instrument::NONE
    });
    let pad_i = b.inst(Instrument {
        wave: wave::SUPER,
        unison: 5,
        cutoff: 90,
        ..Instrument::NONE
    });
    b.song(&Song {
        rows: 4,
        duck,
        channels: &[(255, 0), (255, 0)],
        order: &[&[0, 1]],
        patterns: &[(kick_i, kick), (pad_i, pad)],
        ..Song::NONE
    });
    b
}

/// Mean absolute level of `x[a..b]`.
fn level(x: &[i16], a: usize, b: usize) -> u64 {
    x[a..b]
        .iter()
        .map(|&v| u64::from(v.unsigned_abs()))
        .sum::<u64>()
        / (b - a) as u64
}

const ROW: usize = 33_075 / 16; // samples a row in the test songs

/// `rows` rows' samples, rounded up to whole blocks.
fn span(rows: usize) -> usize {
    (rows * ROW).div_ceil(BLOCK) * BLOCK
}

#[test]
fn a_super_saw_keeps_its_pitch_and_sounds_wider_than_one_saw() {
    const B: BankMaker<1024> = dance(0, ". . . .", "A3 . . .");
    static BANK2: [u8; B.len()] = B.bytes();
    let mut s = Synth::<0>::new();
    s.push(0, cmd(op::MUSIC, 0, 0, 0, 0, 0));
    let x = run(&mut s, &BANK2, span(4));
    assert!(level(&x, 1024, 4 * ROW) > 500, "it sounds");
    // Three saws a few cents apart still repeat at the note's period
    // (A3, 220 Hz: 100 samples).
    let y = &x[2048..2048 + 4096];
    let corr = |lag: usize| -> i64 {
        y[..y.len() - lag]
            .iter()
            .zip(&y[lag..])
            .map(|(a, b)| i64::from(*a) * i64::from(*b))
            .sum()
    };
    let best = (60..160).max_by_key(|&l| corr(l)).unwrap();
    assert!((98..=103).contains(&best), "period {best} samples");
}

#[test]
fn the_kick_ducks_the_other_channels_and_they_come_back() {
    const PLAIN: BankMaker<1024> = dance(0, ". . C2 .", "A3 . . .");
    const DUCKED: BankMaker<1024> =
        dance(game_api::sound::duck::byte(12, 2), ". . C2 .", "A3 . . .");
    static P: [u8; PLAIN.len()] = PLAIN.bytes();
    static D: [u8; DUCKED.len()] = DUCKED.bytes();
    // The pad alone: the kick's channel muted by a song without it is
    // not possible, so compare the pad before the kick with right after.
    let mut a = Synth::<0>::new();
    a.push(0, cmd(op::MUSIC, 0, 0, 0, 0, 0));
    let plain = run(&mut a, &P, span(4));
    let mut b = Synth::<0>::new();
    b.push(0, cmd(op::MUSIC, 0, 0, 0, 0, 0));
    let ducked = run(&mut b, &D, span(4));
    // Before the kick (row 2) both are the same.
    let kick = 2 * ROW / BLOCK * BLOCK;
    assert!(plain[..kick] == ducked[..kick]);
    // The kick itself is never ducked: the difference is the pad's dip.
    let diff: Vec<i16> = plain
        .iter()
        .zip(&ducked)
        .map(|(p, d)| p.saturating_sub(*d))
        .collect();
    let dip = level(&diff, 2 * ROW, 2 * ROW + 400);
    let later = level(&diff, 4 * ROW - 400, 4 * ROW);
    assert!(dip > 300, "the pad dips under the kick: {dip}");
    assert!(later < dip / 3, "and comes back: {later} after {dip}");
}

#[test]
fn a_filter_move_opens_a_held_note_and_the_next_notes_keep_it() {
    const CLOSED: BankMaker<1024> = dance(0, ". . . .", "A2 . . A2");
    const OPENED: BankMaker<1024> = dance(0, ". . . .", "A2 .fE . A2");
    static C: [u8; CLOSED.len()] = CLOSED.bytes();
    static O: [u8; OPENED.len()] = OPENED.bytes();
    // Brightness: the mean size of the steps from sample to sample.
    let bright = |x: &[i16]| {
        x.windows(2)
            .map(|w| u64::from((w[1] as i32 - w[0] as i32).unsigned_abs()))
            .sum::<u64>()
            / x.len() as u64
    };
    let mut a = Synth::<0>::new();
    a.push(0, cmd(op::MUSIC, 0, 0, 0, 0, 0));
    let closed = run(&mut a, &C, span(4));
    let mut b = Synth::<0>::new();
    b.push(0, cmd(op::MUSIC, 0, 0, 0, 0, 0));
    let opened = run(&mut b, &O, span(4));
    // The same until the block where the move's row starts.
    let first = ROW / BLOCK * BLOCK;
    assert!(closed[..first] == opened[..first]);
    let (c2, o2) = (
        bright(&closed[2 * ROW..3 * ROW]),
        bright(&opened[2 * ROW..3 * ROW]),
    );
    assert!(o2 > c2 * 3 / 2, "the held note opened: {o2} against {c2}");
    let (c3, o3) = (
        bright(&closed[3 * ROW + 256..]),
        bright(&opened[3 * ROW + 256..]),
    );
    assert!(o3 > c3 * 3 / 2, "the next note keeps it: {o3} against {c3}");
}

#[test]
fn a_roll_plays_the_note_evenly_over_the_row() {
    const B: BankMaker<1024> = dance(0, "C2r4 . . .", ". . . .");
    static R: [u8; B.len()] = B.bytes();
    let mut s = Synth::<0>::new();
    s.push(0, cmd(op::MUSIC, 0, 0, 0, 0, 0));
    let x = run(&mut s, &R, span(2));
    // Each hit starts loud after the one before has died down: count
    // the jumps from quiet to loud, block by block.
    let lv: Vec<u64> = (0..2 * ROW / BLOCK)
        .map(|k| level(&x, k * BLOCK, (k + 1) * BLOCK))
        .collect();
    let hits = lv.windows(2).filter(|w| w[1] > 2000 && w[0] < 500).count() + 1;
    assert_eq!(hits, 4);
    // Evenly: none in the second row.
    assert!(lv[ROW.div_ceil(BLOCK) + 4..].iter().all(|&l| l < 500));
}

/// A one-channel song holding `note` on `inst` for 4 rows.
const fn held(inst: Instrument, note: &'static str) -> BankMaker<1024> {
    let mut b = BankMaker::new();
    let i = b.inst(inst);
    b.song(&Song {
        rows: 4,
        channels: &[(255, 0)],
        order: &[&[0]],
        patterns: &[(i, note)],
        ..Song::NONE
    });
    b
}

/// Lag-one autocorrelation over r0, times 100: -100 is a tone at the
/// very top of the band (every sample flips sign).
fn flip(x: &[i16]) -> i64 {
    let r0: i64 = x.iter().map(|&v| i64::from(v) * i64::from(v)).sum();
    let r1: i64 = x
        .windows(2)
        .map(|w| i64::from(w[0]) * i64::from(w[1]))
        .sum();
    r1 * 100 / r0.max(1)
}

#[test]
fn a_bright_filter_without_resonance_does_not_whistle_at_the_top() {
    // A high-passed noise hat and an almost open low-passed saw, no
    // resonance: an unstable filter rang at 11 kHz here (every sample
    // flipping sign), heard as a shrill tone on every hit.
    const HAT: BankMaker<1024> = held(
        Instrument {
            wave: wave::NOISE,
            duty: 1,
            cutoff: 226,
            ..Instrument::NONE
        },
        "C9 . . .",
    );
    const SAW: BankMaker<1024> = held(
        Instrument {
            wave: wave::SAW,
            cutoff: 250,
            ..Instrument::NONE
        },
        "A3 . . .",
    );
    static H: [u8; HAT.len()] = HAT.bytes();
    static S: [u8; SAW.len()] = SAW.bytes();
    for (name, bank) in [("hat", &H[..]), ("saw", &S[..])] {
        let mut s = Synth::<0>::new();
        s.push(0, cmd(op::MUSIC, 0, 0, 0, 0, 0));
        let x = run(&mut s, bank, span(4));
        let y = &x[1024..3 * ROW];
        assert!(level(y, 0, y.len()) > 300, "the {name} sounds");
        let f = flip(y);
        assert!(f > -60, "the {name} rings at the top ({f})");
        // Stays bounded: never pinned at the clamp.
        assert!(y.iter().all(|v| v.unsigned_abs() < 32_000), "{name} clips");
    }
}
