//! SPEED FX: the speed's feel only changes the picture. The race is the
//! same race at every setting, OFF leaves the camera as it always was,
//! and FULL widens the lens with the speed and brings it back.
//! `cargo test --test speed_fx -- --ignored` also writes pictures of a
//! boost and a sling to `.local/camber/shots/fx_*.png`.

mod common;

use camber::race::{Class, Mode};
use camber::scene::{Detail, FOCAL, FOCAL_MIN, SpeedFx, ViewKind};
use common::{Driver, check_palette, save_frame, shots};

/// A race on `track` driven by the computer's pilot at `fx`, 60 a
/// second; `each` sees the driver after every call.
fn drive(track: u8, fx: SpeedFx, calls: u32, mut each: impl FnMut(&Driver)) -> Driver {
    let mut d = Driver::new();
    d.set(Detail::High, ViewKind::Chase, true);
    d.app.opts.fx = fx;
    d.race(track, Class::Wild, Mode::Trial);
    for _ in 0..calls {
        d.auto();
        each(&d);
    }
    d
}

#[test]
fn the_race_is_the_same_race_at_every_setting() {
    for track in 0..3 {
        let [off, light, full] = SpeedFx::ALL.map(|fx| drive(track, fx, 900, |_| {}).app.race);
        assert_eq!(off, light, "track {track}: LIGHT changed the race");
        assert_eq!(off, full, "track {track}: FULL changed the race");
    }
}

#[test]
fn off_never_moves_the_lens_or_shakes() {
    drive(0, SpeedFx::Off, 900, |d| {
        let c = &d.app.cam;
        assert_eq!((c.focal(), c.pull, c.shake, c.jolt), (FOCAL, 0, 0, (0, 0)));
        assert_eq!(d.app.flash, 0);
    });
}

#[test]
fn full_widens_the_lens_with_the_speed_and_brings_it_back() {
    let (mut widest, mut slings, mut flashes) = (FOCAL, 0, 0);
    let d = drive(0, SpeedFx::Full, 1_800, |d| {
        let c = &d.app.cam;
        assert!((FOCAL_MIN..=FOCAL).contains(&c.focal()));
        widest = widest.min(c.focal());
        let sh = &d.app.race.ships[0];
        if sh.sling > 0 {
            slings += 1;
        }
        if d.app.flash > 0 {
            flashes += 1;
        }
        check_palette(&d.frame, "speed fx");
    });
    assert!(slings > 0, "the pilot never slung");
    assert!(flashes > 0, "no edge flash");
    assert!(widest <= 84, "the lens only reached {widest}");
    // Stopped: the lens comes back to rest.
    let mut d = d;
    for _ in 0..240 {
        d.hold(game_kit::button::B, (0, 0));
    }
    assert!(d.app.cam.focal() >= FOCAL - 2, "{}", d.app.cam.focal());
}

#[test]
#[ignore]
fn take_fx_shots() {
    for track in 0..3u8 {
        let mut d = Driver::new();
        d.set(Detail::High, ViewKind::Chase, true);
        d.app.opts.fx = SpeedFx::Full;
        d.race(track, Class::Wild, Mode::Trial);
        let mut taken: Vec<String> = Vec::new();
        let mut last = 0u32;
        for call in 0..3_000u32 {
            // Late in the run, a long chain forced on (a picture only).
            if track == 0 && (call == 2_000 || call == 2_300 || call == 2_600) {
                let sh = &mut d.app.race.ships[0];
                sh.sling = 400;
                sh.sling_full = 480;
                sh.sling_step = 3;
                sh.chain = 4 + ((call - 2_000) / 300) as u8;
            }
            d.auto();
            let sh = &d.app.race.ships[0];
            let (vs, _) = sh.v_track();
            let r = vs * 1024 / Class::Wild.top();
            let what = if sh.sling > 0 {
                format!("chain{}", sh.chain)
            } else if sh.carve != 0 && camber::race::heat_step(sh.heat) >= 1 {
                format!("carve{}", camber::race::heat_step(sh.heat))
            } else if sh.boost > 0 {
                "boost".into()
            } else if d.app.flash > 0 {
                "flash".into()
            } else if (800..1000).contains(&r) {
                "cruise".into()
            } else {
                continue;
            };
            let t = d.app.race.tick;
            if taken.iter().filter(|w| **w == what).count() < 2 && t > last + 40 {
                last = t;
                let name = format!(
                    "fx_{track}_{what}_{}_f{}_r{r}.png",
                    taken.len(),
                    d.app.cam.focal()
                );
                save_frame(&shots().join(name), &d.frame, d.app.theme(), 3);
                taken.push(what);
            }
        }
    }
}
