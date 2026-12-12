//! The race map: each track's plan fills its box, keeps its shape and
//! never leaves it.

use camber::track::{MAP_H, MAP_W, TRACKS};

#[test]
fn every_track_fits_its_map_box_and_fills_it() {
    for tr in &TRACKS {
        let m = &tr.map();
        // Inside the box, and as large as the shape allows: one side
        // (nearly) as long as the box's.
        assert!(
            i32::from(m.w) <= MAP_W && i32::from(m.h) <= MAP_H,
            "{}",
            tr.name
        );
        assert!(
            i32::from(m.w) >= MAP_W - 1 || i32::from(m.h) >= MAP_H - 1,
            "{}: {}x{}",
            tr.name,
            m.w,
            m.h
        );
        // Every point of the road's middle, and every point between two
        // segments, lands inside.
        for k in 0..tr.n() {
            for f in [0, 1, 2, 3] {
                let s = (k as i32 * 4 + f) * (camber::track::FM * 2);
                let (x, y) = m.at(tr.at(s).p);
                assert!(
                    (0..m.w).contains(&x) && (0..m.h).contains(&y),
                    "{} at {k}+{f}/4: ({x}, {y}) of {}x{}",
                    tr.name,
                    m.w,
                    m.h
                );
            }
        }
    }
}
