//! The tracks: closed ribbons of road in 3D, written as a list of pieces
//! and worked out, for the track being raced, into one record per 8 m
//! segment in RAM.
//!
//! A piece says how many segments it has, how far the road turns over
//! it, and the climb (pitch), the tilt (bank) and the half width it has
//! at its end; pitch, bank and width change evenly along the piece. Its
//! kind says what the road is there (walls, a tunnel roof, a gap to jump,
//! a boost pad) and its scenery what stands beside it.
//!
//! The bake follows the pieces, adds up the positions, spreads the small
//! error that is left at the end over the whole loop (so the ribbon
//! closes exactly), then works out from the corrected points each
//! boundary's heading and climb, the racing line the rivals follow, the
//! speed they may take into each segment and the plan's fit in the
//! HUD's map. Only the pieces are constants (10 bytes a piece); the bake
//! runs when a track is first read after another one ([`Track::n`]),
//! into one RAM buffer sized for the longest track ([`MAX_SEGS`], 24
//! bytes a segment). The game then only reads the records.

use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering::Relaxed};

use crate::fixed::{atan2, cos, deg, hash, sin, turn};

/// One segment's length in world units (1/256 m): 8 m.
pub const SEG: i32 = 2048;
/// Bits of a segment's length in fine units (1/65536 m): 8 m = 2^19.
pub const SEG_BITS: u32 = 19;
/// One metre in fine units.
pub const FM: i32 = 65_536;

/// The road's width, in percent of what the pieces below say. Every
/// piece's half width is scaled by it once, in the bake: 110 made every track about 10 % wider (the owner's wish,
/// 2026-11-21), 140 about 40 % (2026-12-10, for the faster ships), 210
/// half as wide again as 140 (2026-12-12, the owner's wish for the long
/// tracks; the widest piece, 7 m written, is 14.7 m across a half, under
/// the 15.9 m a [`Seg::half`] holds). The
/// racing line and the rivals still see the road at 110 (`line_room`,
/// `crate::race::pilot_half`). 100 gives the widths as written (within
/// 3/16 m between pieces of different width; see `bake`). The scaled
/// half width is kept in 1/16 m ([`Seg::half`]), so the scale is exact
/// to 1/32 m.
pub const WIDEN: i32 = 210;
/// World units (1/256 m) in one unit of [`Seg::half`] (1/16 m).
pub const HALF_UNIT: i32 = 16;

// ---- Kinds of road (per segment) -------------------------------------------

/// A wall on the left edge.
pub const WALL_L: u8 = 1;
/// A wall on the right edge.
pub const WALL_R: u8 = 2;
/// Both walls.
pub const WALLS: u8 = WALL_L | WALL_R;
/// A tunnel: tall walls and a roof.
pub const ROOF: u8 = 4;
/// No road: the gap of a jump.
pub const GAP: u8 = 8;
/// A boost pad on this segment.
pub const BOOST: u8 = 16;

// ---- Scenery (asked per piece, placed per boundary) ------------------------

/// Light posts on both sides.
pub const LIGHTS: u8 = 1;
/// An arch over the road.
pub const ARCH: u8 = 2;
/// Things beside the road, left.
pub const SCEN_L: u8 = 4;
/// Things beside the road, right.
pub const SCEN_R: u8 = 8;
/// Pillars under the road.
pub const PILLAR: u8 = 16;
/// The start gantry (set by the bake at boundary 0).
pub const GANTRY: u8 = 32;
/// The mouth of a tunnel (set by the bake where a roof starts).
pub const PORTAL: u8 = 64;

/// One piece of a track as written.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub n: u8,
    /// Turn over the piece, degrees (positive: right).
    pub turn: i16,
    /// Climb at the end, degrees.
    pub pitch: i8,
    /// Bank at the end, degrees (positive: right side low).
    pub bank: i8,
    /// Half width at the end, 1/4 m, as written (the bake scales it by
    /// [`WIDEN`]).
    pub half: u8,
    pub kind: u8,
    pub deco: u8,
    /// Boost pad middle, 1/2 m right of the middle of the road.
    pub pad: i8,
}

/// A piece (no boost pad).
pub const fn p(n: u8, turn: i16, pitch: i8, bank: i8, half: u8, kind: u8, deco: u8) -> Piece {
    Piece {
        n,
        turn,
        pitch,
        bank,
        half,
        kind,
        deco,
        pad: 0,
    }
}

/// A piece with a boost pad on every segment, `pad` half metres right.
pub const fn b(n: u8, turn: i16, pitch: i8, bank: i8, half: u8, kind: u8, pad: i8) -> Piece {
    Piece {
        n,
        turn,
        pitch,
        bank,
        half,
        kind: kind | BOOST,
        deco: LIGHTS,
        pad,
    }
}

/// One boundary of the track and the segment that starts at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seg {
    /// The middle of the road, world units (1/256 m).
    pub p: [i32; 3],
    /// Heading (0 along +z, a quarter turn along +x).
    pub yaw: u16,
    /// Climb and bank, in angle units (65,536 a turn).
    pub pitch: i16,
    pub bank: i16,
    /// Half width, 1/16 m (the pieces' width scaled by [`WIDEN`]).
    pub half: u8,
    /// The segment from here to the next boundary: [`WALL_L`] etc.
    pub kind: u8,
    /// What stands at this boundary: [`LIGHTS`] etc.
    pub deco: u8,
    /// The racing line here, 1/4 m right of the middle.
    pub line: i8,
    /// The speed the rivals may carry here, m/s.
    pub fast: u8,
    /// Boost pad middle, 1/2 m right of the middle.
    pub pad: i8,
}

const ZERO: Seg = Seg {
    p: [0; 3],
    yaw: 0,
    pitch: 0,
    bank: 0,
    half: 0,
    kind: 0,
    deco: 0,
    line: 0,
    fast: 0,
    pad: 0,
};

/// The number of segments of a list of pieces.
pub const fn count(pieces: &[Piece]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < pieces.len() {
        n += pieces[i].n as usize;
        i += 1;
    }
    n
}

/// How far the racing line may go from the middle (1/4 m) where the
/// half width is `half` (1/16 m): 2.5 m from the edges of the road as it
/// was at WIDEN 110, so a wider road leaves its extra width as room on
/// both sides and the rivals keep their lines.
const fn line_room(half: u8) -> i32 {
    mx(half as i32 * 110 / WIDEN / 4 - 10, 0)
}

/// How far the racing line may move a segment (1/4 m units: 0.5 m in
/// 8 m), and how many segments either side the bake looks for a move.
const LINE_STEP: i32 = 2;
const LINE_REACH: usize = 10;

/// The sideways pull the rivals plan a turn for (m/s^2).
const GRIP_A: i32 = 45;

const fn mx(a: i32, b: i32) -> i32 {
    if a > b { a } else { b }
}

const fn mn(a: i32, b: i32) -> i32 {
    if a < b { a } else { b }
}

const fn abs(x: i32) -> i32 {
    if x < 0 { -x } else { x }
}

// ---- The three tracks -----------------------------------------------------------

const W: u8 = WALLS;
const L: u8 = LIGHTS;
const SL: u8 = SCEN_L | SCEN_R;
const SP: u8 = SCEN_L | SCEN_R | PILLAR;

/// LAGOON: a grand coastal circuit, about 7 km, nearly all of it in
/// curves: esses and sweepers a carving ship takes at full chain speed (no
/// bend sharper than 3.5 degrees a segment, no straight longer than 22
/// segments), with a cliff, a leap, a sea cave, a pier and a spiral down
/// to the line. From the lighthouse on, the bends are few and big (about
/// 110 degrees each, so a carve pays the top heat step), close together,
/// with one on each side of the leap: the chain built in the esses lasts
/// to the line. The section names are in `parts`.
const LAGOON_P: [Piece; 80] = [
    // MARINA: the start, a pad.
    p(14, 0, 0, 0, 28, W, L),
    b(2, 0, 0, 0, 28, W, -4),
    p(6, 0, 0, 0, 28, W, L),
    // HARBOUR ESSES: esses of 60 to 107 degrees back to back: carve, let go, carve.
    p(3, 9, 0, 10, 28, W, SL),
    p(17, 51, 0, 10, 28, W, SL),
    p(3, -9, 0, -10, 28, W, SP),
    p(33, -98, 0, -10, 28, W, SP),
    b(2, 0, 0, 0, 28, W, 4),
    p(3, 9, 0, 10, 28, W, SL),
    p(33, 98, 0, 10, 28, W, SL),
    p(3, -9, 0, -10, 28, W, SP),
    p(17, -51, 0, -10, 28, W, SP),
    p(10, 0, 0, 0, 28, W, SP),
    // CAUSEWAY: sweepers over the sea under arches and pillars, pads on the exits.
    b(2, 0, 0, 0, 28, W, 0),
    p(3, 8, 0, 9, 28, W, PILLAR | ARCH | L),
    p(17, 48, 1, 9, 28, W, PILLAR | ARCH | L),
    p(3, 3, 1, 5, 28, W, PILLAR | ARCH | L),
    p(3, 8, 1, 9, 28, W, PILLAR | ARCH | L),
    p(19, 53, 2, 9, 28, W, PILLAR | ARCH | L),
    p(3, -9, 2, -10, 28, W, SP | ARCH),
    p(22, -67, -2, -10, 28, W, SP | ARCH),
    b(2, 0, -2, 0, 28, W, 0),
    p(2, 0, -2, 0, 28, W, SP),
    p(3, 9, -2, 10, 28, W, SP),
    p(22, 67, 0, 10, 28, W, SP),
    p(3, -9, 0, -10, 28, W, PILLAR | ARCH | L),
    p(22, -67, 0, -10, 28, W, PILLAR | ARCH | L),
    p(3, 9, 0, 10, 28, W, SP),
    p(22, 67, 0, 10, 28, W, SP),
    p(3, -9, 0, -10, 28, W, PILLAR | ARCH | L),
    p(7, -21, 0, -10, 28, W, PILLAR | ARCH | L),
    p(6, 0, 0, 0, 28, W, SP | ARCH),
    // LIGHTHOUSE: a long sweeper round the light in two carves, then a swing the other way.
    p(3, 9, 0, 10, 28, W, SL | ARCH | L),
    p(15, 43, 0, 10, 28, W, SL | ARCH | L),
    p(6, 0, 0, 0, 28, W, SL | ARCH | L),
    p(3, 8, 0, 10, 28, W, SL | ARCH | L),
    p(31, 88, 0, 10, 28, W, SL | ARCH | L),
    // CLIFF CLIMB: up the cliff in two big swings, the wall on the outside.
    p(3, 0, 0, 0, 28, W, SCEN_R | L),
    p(3, -8, 0, -10, 28, W, SCEN_R | L),
    p(38, -108, 6, -10, 28, W, SCEN_R | L),
    p(4, 0, 6, 0, 28, W, SCEN_R | L),
    // SEA LEAP: a pad, the crest, a gap and a drop for the dive.
    b(2, 0, 3, 0, 28, W, 0),
    p(4, 0, 3, 0, 28, W, SP),
    p(2, 0, 0, 0, 28, W, PILLAR),
    p(1, 0, -4, 0, 28, W, 0),
    p(2, 0, -10, 0, 28, GAP, 0),
    p(3, 0, -10, 0, 28, W, SP),
    p(8, 0, 0, 0, 28, W, SP | ARCH),
    p(4, 0, 0, 0, 28, W, SP),
    // SEA CAVE: big swings in the tunnel, pads between.
    p(20, 0, 0, 0, 28, W | ROOF, 0),
    p(3, 8, 0, 10, 28, W | ROOF, 0),
    p(38, 108, 0, 10, 28, W | ROOF, 0),
    b(2, 0, 0, 0, 28, W | ROOF, 0),
    p(3, -8, 0, -10, 28, W | ROOF, 0),
    p(38, -108, 0, -10, 28, W | ROOF, 0),
    p(2, 0, 0, 0, 28, W, SL),
    // MANGROVE: the corner to the west in two carves, then narrow swings.
    p(3, 9, 0, 10, 24, W, SL),
    p(31, 90, 0, 10, 24, W, SL),
    p(2, 0, 0, 0, 24, W, SL),
    p(3, 9, 0, 10, 24, W, SL),
    p(34, 97, 0, 10, 24, W, SL),
    p(3, -9, 0, -10, 24, W, SL),
    p(36, -105, 0, -10, 24, W, SL),
    p(3, 9, 0, 10, 24, W, SL),
    p(36, 105, 0, 10, 24, W, SL),
    p(3, -9, 0, -10, 24, W, SL),
    p(36, -105, 0, -10, 24, W, SL),
    p(3, 9, 0, 10, 24, W, SL),
    p(36, 105, 0, 10, 24, W, SL),
    // PIER DASH: the pier, open on the inside of its swings, pads between.
    b(2, 0, 0, 0, 28, 0, 0),
    p(3, -9, 0, -10, 28, WALL_R, PILLAR | L),
    p(36, -105, 2, -10, 28, WALL_R, PILLAR | L),
    // SPIRAL: the corner to the north in two carves, down to the sea.
    p(3, 9, 2, 10, 28, W, SL | L),
    p(30, 86, -2, 10, 28, W, SL | L),
    p(2, 0, -2, 0, 28, W, SL | L),
    p(3, 9, -2, 10, 28, W, SL | L),
    p(30, 86, -5, 10, 28, W, SL | L),
    // HOME RUN: one last swing and a half, still bending at the line.
    p(1, 0, 0, 0, 28, W, SL | L),
    p(3, -9, 0, -10, 28, W, SL | L),
    p(12, -34, 0, 0, 28, W, SL | L),
];

/// FURNACE: narrow and twisting, two tunnels, a hairpin.
const FURNACE_P: [Piece; 21] = [
    p(8, 0, 0, 0, 22, W, L),
    b(2, 0, 0, 0, 22, W, 3),
    p(2, 0, 0, 0, 22, W, L),
    p(8, -45, 0, -10, 22, W, SL),
    p(6, 0, 3, 0, 22, W | ROOF, 0),
    p(8, 50, 3, 12, 22, W | ROOF, 0),
    p(8, -50, 0, -12, 22, W, SL),
    p(10, 0, -3, 0, 24, W, SP | ARCH),
    p(14, -150, 0, -16, 22, W, SL | L),
    p(6, 0, 4, 0, 22, W, SL),
    b(2, 0, 4, 0, 22, W, -3),
    p(4, 0, 4, 0, 22, W, SL),
    p(6, 40, 4, 8, 22, W, SL),
    p(6, -40, 0, -8, 22, W, SL),
    p(4, 0, -2, 0, 22, W | ROOF, 0),
    p(5, 35, -3, 10, 22, W | ROOF, 0),
    p(7, -70, -4, -12, 22, W | ROOF, 0),
    p(5, 35, -4, 8, 22, W, SL),
    p(12, -90, 0, -14, 22, W, SL | L),
    p(6, 0, 0, 0, 24, W, SP),
    p(10, -75, 0, -12, 22, W, L),
];

/// GLACIER: big climbs and drops, a jump, open edges on the high road.
const GLACIER_P: [Piece; 25] = [
    p(8, 0, 0, 0, 26, W, L),
    b(2, 0, 0, 0, 26, W, 0),
    p(2, 0, 0, 0, 26, W, L),
    p(10, 0, 10, 0, 26, W, SP),
    p(6, 0, 10, 0, 26, W, SP),
    p(6, 0, -2, 0, 26, 0, PILLAR),
    p(10, 0, -10, 0, 26, W, SP),
    p(6, 0, 0, 0, 26, W, SL | ARCH),
    p(14, 90, 0, 14, 26, W, SL | L),
    p(8, 0, 8, 0, 26, W, SP),
    p(4, 0, 4, 0, 26, W, SP),
    b(2, 0, 4, 0, 24, W, 0),
    p(4, 0, 5, 0, 24, W, PILLAR),
    p(1, 0, -1, 0, 24, W, PILLAR),
    p(3, 0, -3, 0, 24, GAP, 0),
    p(6, 0, 0, 0, 26, W, SP | ARCH),
    p(16, 120, 0, 14, 26, W, SL | L),
    p(10, 0, -8, 0, 26, W, SP),
    p(10, 0, 8, 0, 26, W, SP),
    p(8, 0, 0, 0, 26, 0, PILLAR),
    p(8, 0, -8, 0, 26, W, SP),
    p(10, 0, 6, 0, 26, W, SL),
    p(10, 0, 0, 0, 26, W, SL | ARCH),
    p(12, 60, -6, 10, 26, W, SL),
    p(10, 90, 0, 14, 26, W, L),
];

/// The sections of a track's lap: a name and the piece it starts at.
/// For the PC tools (`examples/trackplan.rs`) and the notes only; the
/// game never reads them. Empty: the lap is one section.
#[cfg(not(target_os = "none"))]
pub fn parts(name: &str) -> &'static [(&'static str, usize)] {
    match name {
        "LAGOON" => &[
            ("MARINA", 0),
            ("HARBOUR ESSES", 3),
            ("CAUSEWAY", 13),
            ("LIGHTHOUSE", 32),
            ("CLIFF CLIMB", 37),
            ("SEA LEAP", 41),
            ("SEA CAVE", 49),
            ("MANGROVE", 56),
            ("PIER DASH", 69),
            ("SPIRAL", 72),
            ("HOME RUN", 77),
        ],
        _ => &[],
    }
}

/// The most segments a track has: the size of the RAM the chosen track
/// is baked into ([`Track::n`]).
pub const MAX_SEGS: usize = mx_n(count(&LAGOON_P), mx_n(count(&FURNACE_P), count(&GLACIER_P)));

// A lap is `n << SEG_BITS` fine units in an i32 ([`Track::len`]), and a
// place a little past the line (`s` plus a look ahead) must still fit:
// so fewer than 4,096 segments (32.7 km) a track.
const _: () = assert!(MAX_SEGS < 4_096, "a track has too many segments");

const fn mx_n(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

/// The square root of `n` (0 or more), rounded down: the shared
/// `isqrt` in 32 bits (a quarter of its code), enough for the bake.
#[inline(never)]
fn root(n: i32) -> i32 {
    let (mut n, mut x, mut bit) = (n as u32, 0u32, 1u32 << 30);
    while bit > n {
        bit >>= 2;
    }
    while bit != 0 {
        if n >= x + bit {
            n -= x + bit;
            x = (x >> 1) + bit;
        } else {
            x >>= 1;
        }
        bit >>= 2;
    }
    x as i32
}

/// The HUD's map box, pixels: the largest a track's plan is drawn.
pub const MAP_W: i32 = 40;
pub const MAP_H: i32 = 40;

/// A track's plan (seen from above, +z up and +x right, the height left
/// out) fitted into [`MAP_W`] x [`MAP_H`] keeping its shape: a point's
/// pixel in the box is `(x - x0) * mul >> shift` across and
/// `(z1 - z) * mul >> shift` down; the plan is `w` x `h` pixels.
///
/// `shift` is 16 when that fills the box (to within a pixel), as it does
/// for FURNACE and GLACIER (2026-12-11); a wider plan gets more bits (up
/// to 24), since `mul` is then only a few units and with 16 bits a 2 km
/// wide plan came out a fifth smaller than the box. The long LAGOON
/// (1.6 km across, 2 km from north to south) takes 19. Every product
/// stays under `MAP_W << 24`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapFit {
    pub x0: i32,
    pub z1: i32,
    pub mul: i32,
    pub shift: u8,
    pub w: i16,
    pub h: i16,
}

impl MapFit {
    /// The fit of a plan from `x[0]` to `x[1]` across and `z[0]` to
    /// `z[1]` up (world units).
    pub fn new(x: [i32; 2], z: [i32; 2]) -> MapFit {
        let (sx, sz) = (mx(x[1] - x[0], 1), mx(z[1] - z[0], 1));
        let mut shift = 16;
        loop {
            let mul = mn(((MAP_W - 1) << shift) / sx, ((MAP_H - 1) << shift) / sz);
            let (w, h) = (((sx * mul) >> shift) + 1, ((sz * mul) >> shift) + 1);
            if w >= MAP_W - 1 || h >= MAP_H - 1 || shift == 24 {
                return MapFit {
                    x0: x[0],
                    z1: z[1],
                    mul,
                    shift: shift as u8,
                    w: w as i16,
                    h: h as i16,
                };
            }
            shift += 1;
        }
    }

    /// The pixel in the plan of the world point `p`.
    pub fn at(&self, p: [i32; 3]) -> (i16, i16) {
        (
            (((p[0] - self.x0) * self.mul) >> self.shift) as i16,
            (((self.z1 - p[2]) * self.mul) >> self.shift) as i16,
        )
    }
}

/// A track: its name and its pieces. Its segments are worked out from
/// the pieces when it is first read ([`Track::n`]).
pub struct Track {
    pub name: &'static str,
    pub pieces: &'static [Piece],
}

/// The tracks, in menu order.
pub static TRACKS: [Track; 3] = [
    Track {
        name: "LAGOON",
        pieces: &LAGOON_P,
    },
    Track {
        name: "FURNACE",
        pieces: &FURNACE_P,
    },
    Track {
        name: "GLACIER",
        pieces: &GLACIER_P,
    },
];

// ---- The baked track (RAM) --------------------------------------------------------

/// The chosen track's segments and map fit, worked out from its pieces.
/// One at a time: reading another track bakes that one over it.
///
/// Atomics only to have a mutable static without `unsafe`; on the chip
/// one game runs at a time on one core. On the PC each thread has its
/// own (tests run on many threads at once, each with its own races).
/// Not in the game's state: that is built on the stack when the game
/// starts (`game_kit::rt::restart`), and this is 24 bytes a segment.
struct Baked {
    /// Six words a segment (see [`Baked::put`]).
    words: [AtomicU32; MAX_SEGS * 6],
    /// The pieces the words were baked from (null: none yet).
    from: AtomicPtr<Piece>,
    /// Segments in the words.
    n: AtomicU32,
    /// The map fit: `x0`, `z1`, `mul`, then `w`, `h` and `shift` (8 bits
    /// each).
    map: [AtomicI32; 4],
}

#[cfg(target_os = "none")]
static BAKED: Baked = Baked::new();

#[cfg(not(target_os = "none"))]
std::thread_local! {
    static BAKED: Baked = const { Baked::new() };
}

/// Runs `f` with the baked track (this thread's on the PC).
fn with<R>(f: impl FnOnce(&Baked) -> R) -> R {
    #[cfg(target_os = "none")]
    {
        f(&BAKED)
    }
    #[cfg(not(target_os = "none"))]
    {
        BAKED.with(f)
    }
}

impl Baked {
    const fn new() -> Baked {
        Baked {
            words: [const { AtomicU32::new(0) }; MAX_SEGS * 6],
            from: AtomicPtr::new(core::ptr::null_mut()),
            n: AtomicU32::new(0),
            map: [const { AtomicI32::new(0) }; 4],
        }
    }

    /// The number of segments of `pieces`, baking them first when
    /// another track (or none) is here.
    fn load(&self, pieces: &'static [Piece]) -> usize {
        if self.from.load(Relaxed) != pieces.as_ptr().cast_mut() {
            self.bake(pieces);
        }
        self.n.load(Relaxed) as usize
    }

    /// Writes segment `i`: the position in three words, then yaw and
    /// pitch, then bank, half and kind, then deco, line, fast and pad.
    #[inline(never)]
    fn put(&self, i: usize, s: &Seg) {
        let w = &self.words[i * 6..i * 6 + 6];
        w[0].store(s.p[0] as u32, Relaxed);
        w[1].store(s.p[1] as u32, Relaxed);
        w[2].store(s.p[2] as u32, Relaxed);
        w[3].store(
            u32::from(s.yaw) | (u32::from(s.pitch as u16) << 16),
            Relaxed,
        );
        w[4].store(
            u32::from(s.bank as u16) | (u32::from(s.half) << 16) | (u32::from(s.kind) << 24),
            Relaxed,
        );
        w[5].store(
            u32::from(s.deco)
                | (u32::from(s.line as u8) << 8)
                | (u32::from(s.fast) << 16)
                | (u32::from(s.pad as u8) << 24),
            Relaxed,
        );
    }

    /// Segment `i`, as [`Baked::put`] wrote it.
    #[inline(never)]
    fn get(&self, i: usize) -> Seg {
        let w = &self.words[i * 6..i * 6 + 6];
        let (a, b, c) = (w[3].load(Relaxed), w[4].load(Relaxed), w[5].load(Relaxed));
        Seg {
            p: [
                w[0].load(Relaxed) as i32,
                w[1].load(Relaxed) as i32,
                w[2].load(Relaxed) as i32,
            ],
            yaw: a as u16,
            pitch: (a >> 16) as i16,
            bank: b as i16,
            half: (b >> 16) as u8,
            kind: (b >> 24) as u8,
            deco: c as u8,
            line: (c >> 8) as i8,
            fast: (c >> 16) as u8,
            pad: (c >> 24) as i8,
        }
    }

    /// Works `pieces` out into segment records (see the module notes),
    /// in place: each step reads and writes the records, so no array of
    /// the track's length is ever on the stack.
    #[inline(never)]
    fn bake(&self, pieces: &'static [Piece]) {
        let n = count(pieces);
        // 1. Follow the pieces.
        let (mut yaw, mut pitch, mut bank, mut half) = (0i32, 0i32, 0i32, 28i32);
        let (mut x, mut y, mut z) = (0i32, 0i32, 0i32);
        let mut i = 0;
        let mut roof_before = pieces[pieces.len() - 1].kind & ROOF != 0;
        for (pi, pc) in pieces.iter().enumerate() {
            let np = i32::from(pc.n);
            let (p0, b0, h0) = (pitch, bank, half);
            let (pe, be, he) = (
                deg(i32::from(pc.pitch)),
                deg(i32::from(pc.bank)),
                i32::from(pc.half),
            );
            let tt = deg(i32::from(pc.turn));
            for k in 0..np {
                let mut s = ZERO;
                s.p = [x, y, z];
                let pk = p0 + (pe - p0) * k / np;
                s.bank = (b0 + (be - b0) * k / np) as i16;
                // The width as written (1/4 m), then scaled by WIDEN into
                // 1/16 m, rounded.
                let q = h0 + (he - h0) * k / np;
                s.half = ((q * 4 * WIDEN + 50) / 100) as u8;
                s.kind = pc.kind;
                s.pad = pc.pad;
                // Scenery: asked per piece, placed by position.
                let mut d = 0u8;
                if pc.deco & LIGHTS != 0 && i % 2 == 0 {
                    d |= LIGHTS;
                }
                if pc.deco & ARCH != 0 && k % 6 == 3 {
                    d |= ARCH;
                }
                if pc.deco & PILLAR != 0 && i % 3 == 1 {
                    d |= PILLAR;
                }
                let h = hash(i as u32, pi as u32);
                if pc.deco & SCEN_L != 0 && h % 5 < 2 {
                    d |= SCEN_L;
                }
                if pc.deco & SCEN_R != 0 && (h >> 8) % 5 < 2 {
                    d |= SCEN_R;
                }
                let roof = pc.kind & ROOF != 0;
                if roof && !roof_before {
                    d |= PORTAL;
                }
                roof_before = roof;
                if i == 0 {
                    d |= GANTRY;
                }
                s.deco = d;
                self.put(i, &s);
                // To the next boundary, along the direction in the middle.
                let dy = tt * (k + 1) / np - tt * k / np;
                let pk1 = p0 + (pe - p0) * (k + 1) / np;
                let ym = (yaw + dy / 2) as u16;
                let pm = ((pk + pk1) / 2) as u16;
                let (sy, cy, sp, cp) = (sin(ym), cos(ym), sin(pm), cos(pm));
                // SEG * sy * cp / 2^28, whole numbers rounded towards 0
                // as always, without 64 bits (SEG is a power of two).
                x += sy * cp / ((1 << 28) / SEG);
                y += sp / ((1 << 14) / SEG);
                z += cy * cp / ((1 << 28) / SEG);
                yaw += dy;
                i += 1;
            }
            pitch = pe;
            bank = be;
            half = he;
        }
        // 2. Close the loop: spread what is left over every boundary.
        let e = [x, y, z];
        for j in 0..n {
            let mut s = self.get(j);
            // An index, not an iterator: 36 bytes less on the chip.
            #[allow(clippy::needless_range_loop)]
            for c in 0..3 {
                s.p[c] -= e[c] * j as i32 / n as i32;
            }
            self.put(j, &s);
        }
        // 3. Heading and climb from the neighbours; the plan's corners.
        let (mut x0, mut x1, mut z0, mut z1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for j in 0..n {
            let a = self.get((j + n - 1) % n).p;
            let c = self.get((j + 1) % n).p;
            let (dx, dy, dz) = (c[0] - a[0], c[1] - a[1], c[2] - a[2]);
            let mut s = self.get(j);
            s.yaw = atan2(dx.into(), dz.into());
            s.pitch = atan2(dy.into(), root(dx * dx + dz * dz).into()) as i16;
            self.put(j, &s);
            x0 = x0.min(s.p[0]);
            x1 = x1.max(s.p[0]);
            z0 = z0.min(s.p[2]);
            z1 = z1.max(s.p[2]);
        }
        let bend = |k: usize| self.bend(k, n);
        // 4. The racing line: towards the inside of the coming turns.
        for j in 0..n {
            let mut sum = 0i32;
            for w in 0..7 {
                sum += bend(j + w) * mx(4 - abs(w as i32 - 2), 1);
            }
            // About 1.2 m per degree a segment turns, at most 2.5 m from
            // the edges.
            let mut s = self.get(j);
            let room = line_room(s.half);
            s.line = mn(mx(sum / 18 * 48 / 1000, -room), room) as i8;
            self.put(j, &s);
        }
        // 4b. Let the line move at most LINE_STEP a segment on each side,
        // by starting each move earlier and ending it later (never by
        // cutting a peak short): a jump of the line is a jump of the
        // computer's aim, which starts the swing from side to side. Into
        // `fast` first (free until step 5), so every segment reads the
        // lines of step 4.
        for j in 0..n {
            let (mut pos, mut neg) = (0i32, 0i32);
            for d in 0..=2 * LINE_REACH {
                let line = i32::from(self.get((j + n + d - LINE_REACH) % n).line);
                let far = abs(d as i32 - LINE_REACH as i32) * LINE_STEP;
                pos = mx(pos, line - far);
                neg = mx(neg, -line - far);
            }
            let mut s = self.get(j);
            let room = line_room(s.half);
            s.fast = mn(mx(pos - neg, -room), room) as u8;
            self.put(j, &s);
        }
        // 5. The speed the rivals may carry: v = turn rate / curvature,
        // and never more than they can brake away before the next
        // segment.
        for j in 0..n {
            let mut s = self.get(j);
            s.line = s.fast as i8;
            let k = mx(mx(abs(bend(j)), abs(bend(j + 1))), abs(bend(j + 2)));
            // At most 1.5 rad/s through a turn of k angle units in 8 m,
            // and at most GRIP_A m/s^2 sideways: v = sqrt(a * 8 m *
            // 10430 / k).
            let v = if k == 0 {
                255
            } else {
                mn(125_163 / k, root(GRIP_A * 8 * 10_430 / k))
            };
            s.fast = mn(v, 255) as u8;
            self.put(j, &s);
        }
        for _ in 0..2 {
            for j in (0..n).rev() {
                let next = i32::from(self.get((j + 1) % n).fast) + 2;
                let mut s = self.get(j);
                if i32::from(s.fast) > next {
                    s.fast = next as u8;
                    self.put(j, &s);
                }
            }
        }
        // 6. The map fit: the plan as large as the box allows.
        let m = MapFit::new([x0, x1], [z0, z1]);
        let wh = i32::from(m.w) | (i32::from(m.h) << 8) | (i32::from(m.shift) << 16);
        for (word, v) in self.map.iter().zip([m.x0, m.z1, m.mul, wh]) {
            word.store(v, Relaxed);
        }
        self.n.store(n as u32, Relaxed);
        self.from.store(pieces.as_ptr().cast_mut(), Relaxed);
    }

    /// How far the heading turns from boundary `k` to the next (of `n`).
    #[inline(never)]
    fn bend(&self, k: usize, n: usize) -> i32 {
        turn(self.get(k % n).yaw, self.get((k + 1) % n).yaw)
    }

    fn map(&self) -> MapFit {
        let [x0, z1, mul, wh] = [0, 1, 2, 3].map(|k| self.map[k].load(Relaxed));
        MapFit {
            x0,
            z1,
            mul,
            shift: (wh >> 16) as u8,
            w: wh as u8 as i16,
            h: (wh >> 8) as u8 as i16,
        }
    }
}

/// A place on the track worked out between two boundaries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    /// The middle of the road, world units.
    pub p: [i32; 3],
    pub yaw: u16,
    pub pitch: i32,
    pub bank: i32,
    /// Half width, world units.
    pub half: i32,
    /// The segment and how far along it (0..65536).
    pub seg: usize,
    pub frac: i32,
}

impl Seg {
    /// Half width in world units (1/256 m).
    pub fn half_world(&self) -> i32 {
        i32::from(self.half) * HALF_UNIT
    }
}

impl Track {
    /// The number of segments. The first read of a track (in the game:
    /// when a race on it is set up, also the title's made-up race) bakes
    /// it into RAM, over the track that was there.
    #[inline(never)]
    pub fn n(&self) -> usize {
        with(|b| b.load(self.pieces))
    }

    /// The plan in the HUD's map.
    pub fn map(&self) -> MapFit {
        with(|b| {
            b.load(self.pieces);
            b.map()
        })
    }

    /// The length of a lap in fine units.
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> i32 {
        (self.n() as i32) << SEG_BITS
    }

    /// Segment `i`, counted round the loop.
    #[inline(never)]
    pub fn seg(&self, i: usize) -> Seg {
        with(|b| b.get(i % b.load(self.pieces)))
    }

    /// The segment `s` (fine units along the lap) is on.
    #[inline(never)]
    pub fn index(&self, s: i32) -> usize {
        (s.rem_euclid(self.len()) >> SEG_BITS) as usize
    }

    /// The track at `s` (fine units along the lap).
    pub fn at(&self, s: i32) -> Spot {
        let s = s.rem_euclid(self.len());
        let i = (s >> SEG_BITS) as usize;
        let f = (s & ((1 << SEG_BITS) - 1)) >> (SEG_BITS - 16);
        let a = self.seg(i);
        let b = self.seg(i + 1);
        let lerp = |x: i32, y: i32| x + (((y - x) as i64 * f as i64) >> 16) as i32;
        Spot {
            p: [
                lerp(a.p[0], b.p[0]),
                lerp(a.p[1], b.p[1]),
                lerp(a.p[2], b.p[2]),
            ],
            yaw: (i32::from(a.yaw) + ((turn(a.yaw, b.yaw) * f) >> 16)) as u16,
            pitch: lerp(i32::from(a.pitch), i32::from(b.pitch)),
            bank: lerp(i32::from(a.bank), i32::from(b.bank)),
            half: lerp(i32::from(a.half), i32::from(b.half)) * HALF_UNIT,
            seg: i,
            frac: f,
        }
    }

    /// The road's half width at `s` (world units): `at(s).half` without
    /// the rest of the spot.
    pub fn half(&self, s: i32) -> i32 {
        let s = s.rem_euclid(self.len());
        let i = (s >> SEG_BITS) as usize;
        let f = (s & ((1 << SEG_BITS) - 1)) >> (SEG_BITS - 16);
        let (x, y) = (i32::from(self.seg(i).half), i32::from(self.seg(i + 1).half));
        (x + (((y - x) as i64 * f as i64) >> 16) as i32) * HALF_UNIT
    }

    /// The racing line at `s`, fine units right of the middle.
    #[inline(never)]
    pub fn line(&self, s: i32) -> i32 {
        let sp = self.index(s);
        let f = (s.rem_euclid(self.len()) & ((1 << SEG_BITS) - 1)) >> (SEG_BITS - 16);
        let a = i32::from(self.seg(sp).line);
        let b = i32::from(self.seg(sp + 1).line);
        (a * (65_536 - f) + b * f) / 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_is_widened_by_widen() {
        // The road is the old one made 40 % wider.
        assert_eq!(WIDEN, 210);
        // Follow each track's pieces again here, with the widths as they
        // are written (1/4 m, eased from one piece to the next as the
        // bake does from 7 m at the start), and check every baked segment
        // is that width times WIDEN / 100 to within 1/32 m, in its own unit
        // (1/16 m) and as read in world units.
        let lists: [(&str, &[Piece]); 3] = [
            ("LAGOON", &LAGOON_P),
            ("FURNACE", &FURNACE_P),
            ("GLACIER", &GLACIER_P),
        ];
        for (t, (name, pieces)) in TRACKS.iter().zip(lists) {
            assert_eq!(t.name, name);
            let mut i = 0;
            let mut half = 28i64;
            for pc in pieces {
                let (h0, he, n) = (half, i64::from(pc.half), i64::from(pc.n));
                for k in 0..n {
                    let q = h0 + (he - h0) * k / n;
                    // 1/16 m times 100: q quarter metres times 4 times
                    // WIDEN / 100.
                    let want = q * 4 * i64::from(WIDEN);
                    let got = i64::from(t.seg(i).half) * 100;
                    assert!(
                        (got - want).abs() <= 50,
                        "{name} segment {i}: half {} sixteenths, want {q} x 4 x {WIDEN} / 100",
                        t.seg(i).half
                    );
                    // In world units (1/256 m): q * 64 * WIDEN / 100.
                    let w = i64::from(t.seg(i).half_world());
                    assert!(
                        (w * 100 - q * 64 * i64::from(WIDEN)).abs() <= 800,
                        "{name} segment {i}: {w}"
                    );
                    i += 1;
                }
                half = he;
            }
            assert_eq!(i, t.n(), "{name}: every segment checked");
        }
    }

    /// A hash of every field of every segment of a track.
    fn fnv(t: &Track) -> u32 {
        let mut h = 0x811c_9dc5u32;
        for i in 0..t.n() {
            let s = t.seg(i);
            let fields = [s.yaw as i32, s.pitch.into(), s.bank.into(), s.half.into()];
            let more = [s.kind.into(), s.deco.into(), s.line.into(), s.fast.into()];
            for v in
                s.p.into_iter()
                    .chain(fields)
                    .chain(more)
                    .chain([s.pad.into()])
            {
                for byte in v.to_le_bytes() {
                    h = (h ^ u32::from(byte)).wrapping_mul(0x0100_0193);
                }
            }
        }
        h
    }

    /// The tracks' records: segments, the hash of their records and the
    /// map fit. FURNACE and GLACIER are as the compile-time bake made them
    /// up to 2026-12-11 (commit 047a107; the bake at run time was checked
    /// against that bake record for record), with the road at WIDEN 210
    /// since 2026-12-12 (the hashes; the segments and maps are as at 140).
    /// LAGOON is the long lap of
    /// 2026-12-11 with the back half of 2026-12-12 (fewer, bigger bends),
    /// as the run-time bake makes it. A new piece list or a
    /// change to the bake changes these on purpose: then write the new
    /// numbers here.
    const TODAY: [(usize, u32, MapFit); 3] = [
        (
            905,
            0x1784_3659,
            MapFit {
                shift: 19,
                ..fit(-23_234, 342_435, 41, 39, 35)
            },
        ),
        (139, 0x83b0_6779, fit(-58_313, 94_745, 22, 20, 39)),
        (186, 0xb90f_cc20, fit(0, 120_647, 19, 27, 39)),
    ];

    const fn fit(x0: i32, z1: i32, mul: i32, w: i16, h: i16) -> MapFit {
        MapFit {
            x0,
            z1,
            mul,
            shift: 16,
            w,
            h,
        }
    }

    #[test]
    fn the_bake_gives_the_records_of_the_compile_time_bake() {
        assert_eq!(MAX_SEGS, 905);
        for (t, (n, hash, map)) in TRACKS.iter().zip(TODAY) {
            assert_eq!(t.n(), n, "{}", t.name);
            assert_eq!(fnv(t), hash, "{}", t.name);
            assert_eq!(t.map(), map, "{}", t.name);
        }
    }

    #[test]
    fn each_thread_has_its_own_baked_track() {
        // Two threads read two tracks at once, over and over: each always
        // sees its own.
        let read = |k: usize| {
            move || {
                for _ in 0..20 {
                    assert_eq!(fnv(&TRACKS[k]), TODAY[k].1);
                }
            }
        };
        let a = std::thread::spawn(read(0));
        let b = std::thread::spawn(read(2));
        a.join().unwrap();
        b.join().unwrap();
        // One thread taking turns between tracks bakes each anew.
        for k in [1, 0, 2, 1] {
            assert_eq!(fnv(&TRACKS[k]), TODAY[k].1);
        }
    }

    /// Measurements only (`-- --ignored --nocapture`): the PC's time for
    /// one bake of each track, best of 50 (each read after another
    /// track's bakes anew).
    #[test]
    #[ignore]
    fn bake_time() {
        for (k, t) in TRACKS.iter().enumerate() {
            let other = &TRACKS[(k + 1) % TRACKS.len()];
            let mut best = u128::MAX;
            for _ in 0..50 {
                other.n();
                let start = std::time::Instant::now();
                core::hint::black_box(t.n());
                best = best.min(start.elapsed().as_nanos());
            }
            std::println!(
                "{}: {} segments, {} us a bake, {} ns a segment",
                t.name,
                t.n(),
                best / 1000,
                best / t.n() as u128
            );
        }
    }

    #[test]
    fn a_wide_plan_fills_the_map_box_too() {
        // From 1 m to 32 km across (a track of 4,095 segments in a line),
        // wide and tall: one side spans the box to within a pixel, and
        // every corner of the plan lands inside it.
        for (sx, sz) in [
            (256, 256),
            (90_000, 120_000),
            (512_000, 256_000),
            (200_000, 600_000),
            (4_095 * SEG, 4_000),
        ] {
            let (x0, z0) = (-sx / 3, -sz / 2);
            let m = MapFit::new([x0, x0 + sx], [z0, z0 + sz]);
            let (w, h) = (i32::from(m.w), i32::from(m.h));
            assert!(w <= MAP_W && h <= MAP_H, "{sx} x {sz}: {m:?}");
            assert!(w >= MAP_W - 1 || h >= MAP_H - 1, "{sx} x {sz}: {m:?}");
            for p in [[x0, 0, z0], [x0 + sx, 0, z0 + sz], [x0, 0, z0 + sz]] {
                let (x, y) = m.at(p);
                assert!((0..m.w).contains(&x) && (0..m.h).contains(&y), "{m:?}");
            }
        }
        // A 2 km wide plan needs more than 16 bits: with 16 it was a
        // fifth smaller than the box.
        assert!(MapFit::new([0, 512_000], [0, 256_000]).shift > 16);
    }

    #[test]
    fn every_track_closes_and_keeps_its_segments_near_8_m() {
        for t in &TRACKS {
            let n = t.n();
            for i in 0..n {
                let a = t.seg(i).p;
                let b = t.seg(i + 1).p;
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]].map(i64::from);
                let len =
                    crate::fixed::isqrt((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) as u64) as i32;
                assert!(
                    (len - SEG).abs() < SEG / 25,
                    "{} segment {i} is {len} long",
                    t.name
                );
            }
        }
    }
}
