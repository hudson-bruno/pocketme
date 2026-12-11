//! The 3D picture: the backdrop, the track, the scenery and the ships.
//!
//! The track is drawn from the far end towards the camera, one segment
//! at a time; the track's own order is the painter's order. Each
//! boundary is turned into the camera's view once ([`Bnd`]) and its
//! corners are shared by every polygon that touches them. Inside one
//! segment the order is: road, inner wall faces and roof; the ships on
//! that segment (shadow, trail, hull); the outer faces (walls from
//! outside, the underside); then what stands on the segment's near
//! boundary (posts, arches, the gantry, a tunnel mouth, pillars, trees).
//!
//! The haze grows in four steps with the distance in segments, so the
//! far end of the track fades into the sky instead of popping in.

use game_kit::{Frame, H, W};

use crate::art::{
    self, BOOSTM, CHARGEM, CHECK, ENGINE, ENGINE_HOT, Flora, LAMP, METAL, ROAD, ROOFM, SCEN_A,
    SCEN_B, SHADOW, STRIPE, THEMES, Theme, UNDER, WALL, mat,
};
use crate::fixed::{Mat3, ONE14, atan2, cos, hash, sin};
use crate::poly::{
    Camber, Camera, MAX_POLY, NEAR as NEAR_PLANE, Object, Planes, Pt, Rect, Renderer, Stats, Steps,
    View, draw_poly,
};
use crate::race::{
    DIVE_GOOD, DIVE_PERFECT, FENCE_H, HEAT_3, HOVER, Land, Race, SHIPS, Ship, heat_step,
};
use crate::track::{
    ARCH, BOOST, CHARGE, FM, GANTRY, GAP, LIGHTS, PILLAR, PORTAL, ROOF, SCEN_L, SCEN_R, SEG_BITS,
    Track, WALL_L, WALL_R,
};

/// The lens: 1 m at 1 m is this many pixels (about 80 degrees across).
/// The title always uses it; in a race SPEED FX widens it with the
/// speed ([`Cam::feel`]), down to [`FOCAL_MIN`].
pub const FOCAL: i32 = 96;
/// The widest lens (about 96 degrees across). game-3d's fast
/// projection needs the lens below 128.
pub const FOCAL_MIN: i32 = 44;
/// The whole picture at the lens `focal`.
pub const fn view(focal: i32) -> View {
    View::new(Rect::new(0, 0, W as i32, H as i32), focal)
}
/// The resting lens's view and its five planes, worked out while
/// compiling.
pub const VIEW: View = view(FOCAL);
const PLANES: Planes = VIEW.clip_planes_at(NEAR_PLANE);

/// One metre in world units.
const M: i32 = 256;
const WALL_H: i32 = M * 11 / 10;
const ROOF_Y: i32 = M * 52 / 10;
const SKIRT: i32 = M * 12 / 10;
const STRIPE_W: i32 = M * 8 / 10;
const CHARGE_W: i32 = M * 35 / 10;

// ---- Settings ---------------------------------------------------------------

/// How strongly the speed shows in a race: the lens widening, the
/// camera's shake and pull, the engine's trail, the speed lines and bar,
/// the edge flash and the kerbs. Only the picture: the race is the same
/// race at every setting. OFF is the picture as it was before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeedFx {
    Off,
    Light,
    Full,
}

impl SpeedFx {
    pub const ALL: [SpeedFx; 3] = [SpeedFx::Off, SpeedFx::Light, SpeedFx::Full];

    pub fn name(self) -> &'static str {
        match self {
            SpeedFx::Off => "OFF",
            SpeedFx::Light => "LIGHT",
            SpeedFx::Full => "FULL",
        }
    }

    /// `v` at this setting: none, half, all.
    pub fn of(self, v: i32) -> i32 {
        match self {
            SpeedFx::Off => 0,
            SpeedFx::Light => v / 2,
            SpeedFx::Full => v,
        }
    }
}

/// How much is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Low,
    Mid,
    High,
}

impl Detail {
    pub const ALL: [Detail; 3] = [Detail::Low, Detail::Mid, Detail::High];

    pub fn name(self) -> &'static str {
        match self {
            Detail::Low => "LOW",
            Detail::Mid => "MID",
            Detail::High => "HIGH",
        }
    }

    /// Segments drawn ahead of the camera.
    pub fn segs(self) -> i32 {
        match self {
            Detail::Low => 16,
            Detail::Mid => 24,
            Detail::High => 32,
        }
    }

    /// Segments with edge stripes, posts and arches.
    fn near(self) -> i32 {
        match self {
            Detail::Low => 6,
            Detail::Mid => 14,
            Detail::High => 32,
        }
    }

    /// Segments with trees and rocks.
    fn flora(self) -> i32 {
        match self {
            Detail::Low => 0,
            Detail::Mid => 14,
            Detail::High => 28,
        }
    }
}

/// Where the camera is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewKind {
    /// Behind and above the ship.
    Chase,
    /// Further back and higher.
    Far,
    /// From the nose, no ship in the picture.
    Nose,
    /// The title's still shot of the grid.
    Show,
}

impl ViewKind {
    pub const ALL: [ViewKind; 3] = [ViewKind::Chase, ViewKind::Far, ViewKind::Nose];

    pub fn name(self) -> &'static str {
        match self {
            ViewKind::Chase => "CHASE",
            ViewKind::Far => "FAR",
            ViewKind::Nose => "NOSE",
            ViewKind::Show => "SHOW",
        }
    }

    /// Back, up (fine units) and the downward look (angle units).
    fn place(self) -> (i32, i32, i32) {
        match self {
            ViewKind::Chase => (FM * 65 / 10, FM * 21 / 10, 1_000),
            ViewKind::Far => (FM * 11, FM * 36 / 10, 1_500),
            ViewKind::Nose => (-FM * 15 / 10, FM * 5 / 10, 200),
            ViewKind::Show => (FM * 20, FM * 7, 2_000),
        }
    }
}

/// The camera, following the player's ship with a little lag (moved
/// once per tick, so 30 and 60 frames a second show the same).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cam {
    pub s: i32,
    pub x: i32,
    pub h: i32,
    pub yaw: i32,
    pub pitch: i32,
    pub roll: i32,
    /// False until the first follow (then it jumps into place).
    pub set: bool,
    /// The lens in 1/16 pixel ([`FOCAL`] at rest, narrower numbers are
    /// wider views).
    pub zoom: i32,
    /// How much further back than its place the camera is (fine units;
    /// below zero: closer), from the ship's surge and braking.
    pub pull: i32,
    /// The ship's change of speed along the track, smoothed (fine units
    /// a tick, a tick), and its speed last tick (`i32::MIN`: none yet).
    pub acc: i32,
    pub last_v: i32,
    /// The shake: its size now (angle units) and this tick's turn of the
    /// view (heading, pitch).
    pub shake: i32,
    pub jolt: (i32, i32),
    /// SPEED FX's lens kick on a push (a sling, a boost pad, the GO;
    /// 1/16 pixel, decaying): as much as the lens can still widen goes
    /// into the lens, the rest into the camera's pull. The app sets it.
    pub kick: i32,
}

impl Cam {
    pub const fn new() -> Cam {
        Cam {
            s: 0,
            x: 0,
            h: 0,
            yaw: 0,
            pitch: 0,
            roll: 0,
            set: false,
            zoom: FOCAL * 16,
            pull: 0,
            acc: 0,
            last_v: i32::MIN,
            shake: 0,
            jolt: (0, 0),
            kick: 0,
        }
    }

    /// The part of the lens kick the lens takes (never wider than
    /// [`FOCAL_MIN`]).
    fn kick_lens(&self) -> i32 {
        self.kick.min(self.zoom - FOCAL_MIN * 16).max(0)
    }

    /// The lens in whole pixels.
    pub fn focal(&self) -> i32 {
        ((self.zoom - self.kick_lens() + 8) / 16).clamp(FOCAL_MIN, FOCAL)
    }

    /// One tick of the speed's feel for ship `sh` (before
    /// [`Cam::follow`]): the lens widens with the speed past a quarter
    /// of the class's top `top` (to 70 at the top, about 50 in a
    /// third-step sling, 44 at most; quickly, and back slowly), the
    /// camera falls back while the ship surges and closes in while it
    /// brakes, and it shakes after a wall (`knock`: 2 a hard hit, 1 a
    /// scrape). Past the top speed only the NOSE view (`nose`) trembles:
    /// in the others the ship itself does ([`ship_rattle`]). All of it
    /// at `fx`'s strength; nothing at OFF.
    pub fn feel(&mut self, sh: &Ship, top: i32, fx: SpeedFx, knock: u8, tick: u32, nose: bool) {
        let (vs, _) = sh.v_track();
        // The speed in 1/1024 of the class's top.
        let r = (i64::from(vs.max(0)) * 1024 / i64::from(top.max(1))).min(2048) as i32;
        // From a quarter of the top the lens widens: 26 steps of focal
        // length by the top (96 to 70), then 22 more for every half of
        // the top past it (a level-3 sling about 50, a long chain down to
        // 44).
        let wide = if r <= 256 {
            0
        } else if r <= 1024 {
            (r - 256) * 26 * 16 / 768
        } else {
            26 * 16 + (r - 1024) * 22 * 16 / 512
        };
        let want = FOCAL * 16 - fx.of(wide).min((FOCAL - FOCAL_MIN) * 16);
        let d = want - self.zoom;
        self.zoom += if d < 0 { d / 8 - 1 } else { (d + 19) / 20 };
        self.zoom = self.zoom.clamp(FOCAL_MIN * 16, FOCAL * 16);
        // The change of speed (a fall's put-back or the grid's first
        // tick is not one).
        let a = if self.last_v == i32::MIN || sh.fall > 0 {
            0
        } else {
            (vs - self.last_v).clamp(-3_000, 3_000)
        };
        self.last_v = vs;
        self.acc += (a - self.acc) / 6;
        let want = fx.of((self.acc * 64).clamp(-FM * 6 / 10, FM * 14 / 10));
        self.pull += (want - self.pull) / 10;
        // The shake: a hard hit, a scrape, the buzz past the top.
        let kick = match knock {
            2 => 260,
            1 => 110,
            _ if nose && r > 1_040 => 40 + (r - 1_040) / 6,
            _ => 0,
        };
        self.shake = fx.of(kick).max(self.shake * 13 / 16);
        let h = hash(tick, 0x5EED);
        let j = |b: u32| ((h >> b) & 255) as i32 - 128;
        self.jolt = (self.shake * j(0) / 128, self.shake * j(8) / 160);
    }

    /// One tick of following ship `sh`.
    pub fn follow(&mut self, tr: &Track, sh: &Ship, kind: ViewKind) {
        let (back, up, down) = kind.place();
        // A wider lens draws the ship smaller: the camera comes half of
        // that back in (it stays where it is from the nose).
        let s = if kind == ViewKind::Chase || kind == ViewKind::Far {
            let dolly = back * (FOCAL * 16 - self.zoom) / (FOCAL * 32);
            // The lens kick is left out of the dolly (the ship shoots
            // away from the eye); what the lens could not take pulls the
            // camera back, 5 cm a pixel, at most half a metre.
            let kicked = ((self.kick - self.kick_lens()) * (FM / 320)).min(FM / 2);
            sh.s - back - self.pull - kicked + dolly
        } else {
            sh.s - back
        };
        let at = tr.at(s);
        let ahead = tr.at(sh.s + FM * 14);
        let lean = (sh.rate * 5).clamp(-2_400, 2_400);
        let half = at.half * 256;
        let tx = (sh.x * 9 / 10).clamp(-half + FM / 2, (half - FM / 2).max(-half + FM / 2));
        let th = sh.h.max(-FM * 2) + up;
        let tyaw = sh.psi / 2;
        let tpitch = (at.pitch + ahead.pitch) / 2 - down;
        let troll = at.bank
            + if kind == ViewKind::Nose {
                lean
            } else {
                lean / 3
            };
        if !self.set || kind == ViewKind::Show {
            *self = Cam {
                s,
                x: tx,
                h: th,
                yaw: tyaw,
                pitch: tpitch,
                roll: troll,
                set: true,
                ..*self
            };
        } else {
            self.s = s;
            self.x += (tx - self.x) / 5;
            self.h += (th - self.h) / 4;
            self.yaw += (tyaw - self.yaw) / 6;
            self.pitch += (tpitch - self.pitch) / 5;
            self.roll += (troll - self.roll) / 6;
        }
        if kind == ViewKind::Nose {
            self.x = sh.x;
            self.yaw = sh.psi;
        }
        // Inside a tunnel, below its roof.
        let seg = tr.seg(at.seg);
        if seg.kind & ROOF != 0 {
            self.h = self.h.min(FM * 46 / 10);
        }
        self.h = self.h.max(FM / 3);
    }

    /// The camera as the renderer wants it, and its heading.
    pub fn camera(&self, tr: &Track) -> (Camera, u16) {
        let at = tr.at(self.s);
        let pos = world_at(tr, self.s, self.x, self.h);
        let yaw = (i32::from(at.yaw) + self.yaw + self.jolt.0) as u16;
        let pitch = (self.pitch + self.jolt.1) as u16;
        let rot = Mat3::rotation_fine(yaw, pitch, self.roll as u16).transposed();
        (Camera { pos, rot }, yaw)
    }
}

impl Default for Cam {
    fn default() -> Self {
        Cam::new()
    }
}

// ---- The backdrop -------------------------------------------------------------

const BAYER: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// Sky, sun, stars, far hills and the ground (or sea) to the horizon.
/// The lens is `focal` pixels.
pub fn backdrop(f: &mut Frame, cam: &Camera, yaw: u16, focal: i32, th: &Theme, st: &mut Stats) {
    // The world's up in camera space; a pixel's ray is (dx, -dy, focal).
    let wu = cam.rot.apply([0, ONE14, 0]);
    let (cx, cy) = (W as i32 / 2, H as i32 / 2);
    for y in 0..H as i32 {
        let dy = cy * 2 - 2 * y - 1;
        let e0 = (wu[0] * (1 - 2 * cx) + wu[1] * dy + wu[2] * 2 * focal) / 2;
        let row = f.row_mut(y as usize);
        let b = &BAYER[(y & 3) as usize];
        let mut e = e0;
        for (x, px) in row.iter_mut().enumerate() {
            let d = b[x & 3];
            *px = if e >= 0 {
                let k = (e * 18 + (d << 16)) >> 20;
                art::SKY + k.min(art::SKY_STEPS - 1) as u8
            } else {
                let k = ((-e) * 27 + (d << 18)) >> 22;
                art::GROUND + k.min(3) as u8
            };
            e += wu[0];
        }
    }
    st.pixels += (W * H) as u32;
    // Stars and the sun (only above the horizon).
    if th.stars {
        for k in 0..60u32 {
            let hh = hash(k, 7);
            let a = (hh & 0xFFFF) as u16;
            let up = ((hh >> 16) % 12_000 + 600) as u16;
            if let Some((x, y)) = sky_point(cam, focal, a, up) {
                f.pixel(x, y, art::STAR);
            }
        }
    }
    if let Some((x, y)) = sky_point(cam, focal, th.sun_yaw, th.sun_up) {
        let r = th.sun_r;
        disc(f, x, y, r + 2, art::SUN_RING);
        disc(f, x, y, r, art::SUN);
    }
    // Far hills along the horizon: two rows, the nearer lower and darker.
    if wu[1] > 2_000 {
        for x in 0..W as i32 {
            let dx2 = 2 * x + 1 - 2 * cx;
            // The horizon row in this column (where e = 0).
            let yh2 = 2 * cy - (-(wu[0] * dx2) - wu[2] * 2 * focal) / wu[1];
            let yh = yh2.div_euclid(2);
            // The column's heading: its offset seen through the resting
            // lens (the same table at every lens).
            let k = (dx2.unsigned_abs() as i32 * FOCAL / focal).min(AZ_N as i32 - 1);
            let az0 = i32::from(COLUMN_AZ[k as usize]);
            let az = i32::from(yaw) + if dx2 < 0 { -az0 } else { az0 };
            for (layer, (seed, scale)) in [(0usize, (th.hill_seed, 10)), (1, (th.hill_seed + 5, 6))]
            {
                let hgt = hill(seed, az + layer as i32 * 9_000) * th.hill_h * scale / (255 * 10);
                if hgt > 0 {
                    let top = (yh - hgt).max(0);
                    let bot = (yh + 1).min(H as i32);
                    if top < bot {
                        f.vline(
                            x as i16,
                            top as i16,
                            (bot - top) as u16,
                            art::HILL + layer as u8,
                        );
                    }
                }
            }
        }
    }
}

/// The heading of a column `k` half pixels right of the middle through
/// the resting lens, in 1/65536 of a turn (atan of the offset over the
/// focal length, made at build time), so the far hills turn with the
/// stars and the road. It reaches the edge of the widest lens.
const AZ_N: usize = (W as i32 * FOCAL / FOCAL_MIN) as usize + 2;
static COLUMN_AZ: [i16; AZ_N] = column_az();

const fn column_az() -> [i16; AZ_N] {
    let mut t = [0i16; AZ_N];
    let mut k = 0;
    while k < AZ_N {
        t[k] = atan2(k as i64, 2 * FOCAL as i64) as i16;
        k += 1;
    }
    t
}

/// Height 0..255 of a range of hills at heading `az` (smooth, repeats
/// once a turn).
fn hill(seed: u32, az: i32) -> i32 {
    let a = (az as u32 & 0xFFFF) as i32;
    let i = a >> 10;
    let fr = a & 1023;
    let h0 = (hash(seed, i as u32) & 255) as i32;
    let h1 = (hash(seed, ((i + 1) & 63) as u32) & 255) as i32;
    let g0 = (hash(seed + 1, (i >> 2) as u32) & 255) as i32;
    let g1 = (hash(seed + 1, (((i >> 2) + 1) & 15) as u32) & 255) as i32;
    let fine = h0 + (h1 - h0) * fr / 1024;
    let fr2 = (a & 4095) * 1024 / 4096;
    let broad = g0 + (g1 - g0) * fr2 / 1024;
    (fine / 3 + broad * 2 / 3).clamp(0, 255) * broad / 255
}

fn sky_point(cam: &Camera, focal: i32, yaw: u16, up: u16) -> Option<(i16, i16)> {
    let cu = cos(up);
    let d = [(sin(yaw) * cu) >> 14, sin(up), (cos(yaw) * cu) >> 14];
    let c = cam.rot.apply(d);
    if c[2] < 2_000 {
        return None;
    }
    let x = W as i32 / 2 + c[0] * focal / c[2];
    let y = H as i32 / 2 - c[1] * focal / c[2];
    ((-10..W as i32 + 10).contains(&x) && (-10..H as i32 + 10).contains(&y))
        .then_some((x as i16, y as i16))
}

fn disc(f: &mut Frame, x: i16, y: i16, r: i32, c: u8) {
    for dy in -r..=r {
        let w = crate::fixed::isqrt((r * r - dy * dy) as u64) as i16;
        f.hline(x - w, y + dy as i16, (2 * w + 1) as u16, c);
    }
}

// ---- The track -------------------------------------------------------------------

/// One boundary in the camera's view.
#[derive(Clone, Copy, Default)]
struct Bnd {
    /// Middle, right and up (unit, 1/16384) in camera space.
    c: [i32; 3],
    r: [i32; 3],
    u: [i32; 3],
    half: i32,
    /// Road edges, stripe edges, low wall tops, tunnel tops, skirts, the
    /// recharge lane's edge.
    l: Pt,
    rr: Pt,
    li: Pt,
    ri: Pt,
    wl: Pt,
    wr: Pt,
    tl: Pt,
    tr: Pt,
    sl: Pt,
    sr: Pt,
    ci: Pt,
}

/// Road points of a boundary, left to right, as bits: the road's edges,
/// the stripes' inner edges and the recharge lane's edge.
const P_L: u8 = 1;
const P_LI: u8 = 2;
const P_CI: u8 = 4;
const P_RI: u8 = 8;
const P_RR: u8 = 16;

impl Bnd {
    /// Road point `bit` (one of the `P_` bits).
    fn road(&self, bit: u8) -> &Pt {
        match bit {
            P_L => &self.l,
            P_LI => &self.li,
            P_CI => &self.ci,
            P_RI => &self.ri,
            _ => &self.rr,
        }
    }
}

/// The road points segment `kind` cuts its road at (drawn with the
/// stripes when `near`).
fn road_points(kind: u8, near: bool) -> u8 {
    if kind & GAP != 0 {
        0
    } else if kind & CHARGE != 0 {
        P_L | P_CI | P_RR
    } else if near {
        P_L | P_LI | P_RI | P_RR
    } else {
        P_L | P_RR
    }
}

#[inline(never)]
fn off(b: &Bnd, x: i32, y: i32) -> [i32; 3] {
    [
        b.c[0] + ((b.r[0] * x + b.u[0] * y) >> 14),
        b.c[1] + ((b.r[1] * x + b.u[1] * y) >> 14),
        b.c[2] + ((b.r[2] * x + b.u[2] * y) >> 14),
    ]
}

#[inline(never)]
fn dot(a: [i32; 3], b: [i32; 3]) -> i64 {
    i64::from(a[0]) * i64::from(b[0])
        + i64::from(a[1]) * i64::from(b[1])
        + i64::from(a[2]) * i64::from(b[2])
}

/// Everything one picture's drawing needs.
/// Ticks a paid dive landing's shock ring lasts.
pub const RING_TICKS: u8 = 24;
/// The dive target's inner ring (world units): the outer ring closes on
/// it as the let-go's best moment nears ([`target`]).
const RING_IN: i32 = M * 13 / 10;

/// The player's dive cues the race picture draws (the app keeps them,
/// the race never sees them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cues {
    /// Where the flight comes down with a dive let go now
    /// ([`Ship::land_in`]); None on the ground or in a low hop.
    pub land: Option<Land>,
    /// Whether a let-go now pays, as far as the dive's hold goes
    /// ([`Land::hold_pays`]): only then the cues show GOOD or PERFECT.
    pub pays: bool,
    /// A paid dive's shock ring: ticks left (0: none), its spot, its
    /// colour, and whether it paid a step 3 sling (a wider ring, more
    /// sparks).
    pub ring: u8,
    pub ring_s: i32,
    pub ring_x: i32,
    pub ring_c: u8,
    pub ring_big: bool,
}

impl Cues {
    pub const fn new() -> Cues {
        Cues {
            land: None,
            pays: false,
            ring: 0,
            ring_s: 0,
            ring_x: 0,
            ring_c: 0,
            ring_big: false,
        }
    }
}

impl Default for Cues {
    fn default() -> Self {
        Cues::new()
    }
}

// ---- The player's ship's body ---------------------------------------------------------

/// The springs' stiffness and damping (per tick, in 1/256). Soft: about
/// 13 % past rest, settled in about 25 ticks (a shape followed, the
/// victory roll's end). Jelly (every pop): one clear bounce about 28 %
/// past rest and a small one back, settled to the eye in about 22 ticks
/// and wholly in about 33.
const SOFT: (i32, i32) = (40, 100);
const JELLY: (i32, i32) = (44, 74);

/// One channel of the player's ship's body: how far it is from rest (a
/// size in 1/4096 of the ship's own, world units or angle units), its
/// speed, the ticks it holds still at a peak (so a picture at 30 a
/// second never misses one) and its spring (jelly or soft).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spring {
    pub x: i32,
    pub v: i32,
    pub hold: u8,
    pub jelly: bool,
}

impl Spring {
    pub const REST: Spring = Spring {
        x: 0,
        v: 0,
        hold: 0,
        jelly: false,
    };

    /// Jumps to `x`, holds it `hold` ticks (this one counted), then
    /// springs back.
    pub fn hit(&mut self, x: i32, hold: u8, jelly: bool) {
        *self = Spring {
            x,
            v: 0,
            hold,
            jelly,
        };
    }

    /// One tick towards `to`.
    pub fn step(&mut self, to: i32) {
        if self.hold > 0 {
            self.hold -= 1;
            return;
        }
        let (k, c) = if self.jelly { JELLY } else { SOFT };
        self.v += (k * (to - self.x) - c * self.v) / 256;
        self.x += self.v;
        // Whole numbers leave a dead band round the rest: snap into it.
        if (to - self.x).abs() < 8 && self.v.abs() < 8 {
            *self = Spring {
                x: to,
                ..Spring::REST
            };
        }
    }
}

/// The body's sizes drawn at most this far from the ship's own (in
/// 1/256): 55 % to 150 %, whatever the springs add up to.
pub const BODY_MIN: i32 = 141;
pub const BODY_MAX: i32 = 384;

/// Ticks of the finish's victory roll.
pub const SPIN_TICKS: u8 = 40;
/// Ticks of a wall's wobble (two swings, a sixteenth of a turn of its
/// sine a tick, fading).
pub const WOB_TICKS: u8 = 32;
/// A wall's wobble (angle units, about 14 degrees), a scrape's (5) and
/// the sway of a finish off the podium.
pub const WOB_WALL: i16 = 2_600;
pub const WOB_SCRAPE: i16 = 900;
pub const WOB_FINISH: i16 = 2_600;

/// SPEED FX: the player's ship's squash, stretch and sway (the app steps
/// it once a tick, so 30 and 60 a second show the same; the race never
/// sees it). Drawn only for the player's ship, at SPEED FX's strength.
/// Sized to read at a glance from behind (CHASE): there the camera looks
/// down on the hull, so its width is the picture's width and its length
/// (and the nose's pitch) the picture's height, while its height hardly
/// shows; every pop works on width and length first, height for the
/// other views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body {
    /// Width, height and length, in 1/4096 of the ship's own (0: as
    /// built).
    pub wid: Spring,
    pub hgt: Spring,
    pub len: Spring,
    /// Up from the hover height (world units).
    pub dy: Spring,
    /// Nose up and bank right (angle units).
    pub pitch: Spring,
    pub roll: Spring,
    /// Ticks the rattle ([`ship_rattle`]) is halved, and held off.
    pub duck: u8,
    pub mute: u8,
    /// A sling's snap waiting for a touchdown's squash: ticks left (0:
    /// none) and its length.
    pub snap_in: u8,
    pub snap_len: i16,
    /// Ticks since the count's number changed (the HUD's pop).
    pub count_t: u8,
    /// The victory roll's tick (0: none; [`SPIN_TICKS`] when done).
    pub spin: u8,
    /// A wall's wobble: its tick (0: none) and its size and side (angle
    /// units, bank right).
    pub wob: u8,
    pub wob_a: i16,
    /// Ticks the camera's lens kick ([`Cam::kick`]) holds before it
    /// fades.
    pub kick_hold: u8,
    /// The carve's heat step last tick (each step up squeezes).
    pub heat_s: u8,
    /// The shiver at full heat: its tick, 1 to [`SHIVER_TICKS`] round
    /// and round (0: none).
    pub shiv: u8,
}

/// The carve's coil at full heat ([`HEAT_3`]; less in proportion to the
/// heat on the way): width, height and length (1/4096 of the ship's
/// own), drop (world units) and nose down (angle units): 35 % wider,
/// 12 % lower, 22 % shorter, 0.06 m down and 6.6 degrees nose down.
/// From behind (CHASE) measured about 20 % wider and 23 % flatter in the
/// picture: the width is the picture's width, the length and the nose's
/// pitch its height (the length also takes a little width).
pub const COIL: [i32; 5] = [1_434, -492, -900, -16, -1_200];
/// The squeeze each heat step reached adds to the coil, held 3 ticks
/// then sprung back (jelly): width, length, nose down. From behind
/// measured 2 to 14 % wider and 7 to 12 % flatter again (the higher the
/// step, the more).
pub const SQUEEZE: [i32; 3] = [410, -512, -300];
/// The shiver at full heat: the width and the length swing this far
/// (1/4096) against each other, two ticks one way, two the other (15 a
/// second at 60; at 30 a second every picture the other way). From
/// behind measured about 3 % each way.
pub const SHIVER: i32 = 200;
pub const SHIVER_TICKS: u8 = 4;

impl Body {
    pub const fn rest() -> Body {
        Body {
            wid: Spring::REST,
            hgt: Spring::REST,
            len: Spring::REST,
            dy: Spring::REST,
            pitch: Spring::REST,
            roll: Spring::REST,
            duck: 0,
            mute: 0,
            snap_in: 0,
            snap_len: 0,
            count_t: 0,
            spin: 0,
            wob: 0,
            wob_a: 0,
            kick_hold: 0,
            heat_s: 0,
            shiv: 0,
        }
    }

    /// Whether every channel is at rest (the count's pop, a finished
    /// victory roll and the carve's last heat step aside).
    pub fn at_rest(&self) -> bool {
        let r = Spring::REST;
        [self.wid, self.hgt, self.len, self.dy, self.pitch, self.roll] == [r; 6]
            && self.snap_in == 0
            && self.wob == 0
            && self.shiv == 0
            && (self.spin == 0 || self.spin == SPIN_TICKS)
    }

    /// The shiver's swing now (1/4096: added to the width, taken from
    /// the length; 0 below full heat).
    pub fn shiver(&self) -> i32 {
        match self.shiv {
            0 => 0,
            t if t <= SHIVER_TICKS / 2 => SHIVER,
            _ => -SHIVER,
        }
    }

    /// The pop of a push, `p` (1/4096) its strength: at once thinner by
    /// a fifth more than `p`, longer and taller by three quarters and a
    /// half of it, the nose up (three quarters of `p` in angle units) and
    /// lifted, held 5 ticks, then a jelly spring back through a wide,
    /// short bounce; the rattle halved meanwhile. From behind, `p` 25 %:
    /// about 20 % thinner and 30 % taller in the picture.
    fn pop(&mut self, p: i32) {
        self.wid.hit(-p * 6 / 5, 5, true);
        self.len.hit(p * 3 / 4, 5, true);
        self.hgt.hit(p / 2, 5, true);
        self.pitch.hit(p * 3 / 4, 5, true);
        self.dy.hit(p / 32, 5, true);
        self.duck = 8;
    }

    /// A sling let go, `l` (1/4096) its strength (12 % at step 1 to 22 %
    /// at step 3 with a long chain): a pop of half as much again and a
    /// little more (21 % to 36 %).
    pub fn snap(&mut self, l: i32) {
        self.pop(l * 3 / 2 + 123);
    }

    /// A boost pad's push (and the GO): a pop of 25 %.
    pub fn punch(&mut self) {
        self.pop(1_024);
    }

    /// A touchdown's squash, `q` (1/4096) its weight (30 % to 45 %): half
    /// as much again wider (at most half the ship's width), `q` flatter,
    /// three fifths of it shorter, the nose dipped
    /// (four fifths of `q` in angle units) and dropped `drop` (world
    /// units), held 5 ticks, then a jelly bounce up long and tall; the
    /// rattle off meanwhile. From behind, `q` 30 %: about 20 % wider and
    /// 30 % flatter in the picture.
    pub fn land(&mut self, q: i32, drop: i32) {
        self.wid.hit((q * 3 / 2).min(2_048), 5, true);
        self.hgt.hit(-q, 5, true);
        self.len.hit(-q * 3 / 5, 5, true);
        self.pitch.hit(-q * 4 / 5, 5, true);
        self.dy.hit(-drop, 5, true);
        self.mute = 5;
    }

    /// A dive let go in the air: the wings thrown wide (25 %), the hull
    /// short (10 %) and flat (10 %), held 3 ticks, a jelly spring back.
    pub fn dive_pop(&mut self) {
        self.wid.hit(1_024, 3, true);
        self.len.hit(-410, 3, true);
        self.hgt.hit(-410, 3, true);
    }

    /// A wall (`hard`) or a scrape on side `side` (bank right +1): the
    /// wobble, and the hull squashed across (20 %, a scrape 8 %) and
    /// pushed long (10 %, a scrape 4 %), a jelly spring back.
    pub fn knock(&mut self, side: i16, hard: bool) {
        let (a, w, hold) = if hard {
            (WOB_WALL, 820, 3)
        } else {
            (WOB_SCRAPE, 328, 2)
        };
        self.wob = 1;
        self.wob_a = a * side;
        self.wid.hit(-w, hold, true);
        self.len.hit(w / 2, hold, true);
    }

    /// One tick for the player's ship `sh` at the race's tick `tick`:
    /// the shape it is pulled towards (a carve's coil by its heat, with a
    /// squeeze at each heat step reached and a shiver at full heat; a
    /// dive's tuck; a kept charge's throb) and every spring and clock.
    pub fn step(&mut self, sh: &Ship, tick: u32) {
        let heat = if sh.carve != 0 && !sh.diving() && sh.hold == 0 {
            sh.heat.clamp(0, HEAT_3)
        } else {
            0
        };
        let s = heat_step(heat);
        // The coil's share of its full size (1/4096).
        let c = heat * 4_096 / HEAT_3;
        let (w, h, l, y, p) = if sh.diving() {
            // The tuck: curled up, 27 % thinner, 10 % shorter and 10 %
            // taller (from behind about a quarter thinner in the
            // picture).
            (-1_106, 410, -410, 0, 0)
        } else if sh.hold > 0 {
            (if tick & 4 != 0 { 246 } else { -246 }, 0, 0, 0, 0)
        } else if c > 0 {
            // The coil grows with the heat (followed by the springs):
            // wider, flatter, shorter, lower and nose down ([`COIL`] at
            // full heat).
            let [w, h, l, y, p] = COIL.map(|v| v * c / 4_096);
            (w, h, l, y, p)
        } else {
            (0, 0, 0, 0, 0)
        };
        if s > self.heat_s {
            // A step reached squeezes: past the coil, held, and back.
            self.wid.hit(w + SQUEEZE[0], 3, true);
            self.len.hit(l + SQUEEZE[1], 3, true);
            self.pitch.hit(p + SQUEEZE[2], 3, true);
        }
        self.heat_s = s;
        // Full heat shivers (from its first tick; let go, it stops).
        self.shiv = if s >= 3 {
            self.shiv % SHIVER_TICKS + 1
        } else {
            0
        };
        if self.snap_in > 0 {
            self.snap_in -= 1;
            if self.snap_in == 0 {
                self.snap(i32::from(self.snap_len));
            }
        }
        self.wid.step(w);
        self.hgt.step(h);
        self.len.step(l);
        self.dy.step(y);
        self.pitch.step(p);
        self.roll.step(0);
        self.duck = self.duck.saturating_sub(1);
        self.mute = self.mute.saturating_sub(1);
        self.count_t = self.count_t.saturating_add(1);
        if self.spin > 0 && self.spin < SPIN_TICKS {
            self.spin += 1;
            if self.spin == SPIN_TICKS {
                // A clear way past level, and back.
                self.roll.hit(1_456, 3, true);
            }
        }
        if self.wob > 0 {
            self.wob = (self.wob + 1) % (WOB_TICKS + 1);
        }
    }

    /// The bank added now (angle units): the wobble's decaying sine and
    /// the roll's spring at SPEED FX's strength `fx`, plus the victory
    /// roll (whole at every setting but OFF: half a roll would end
    /// upside down).
    pub fn bank(&self, fx: SpeedFx) -> i32 {
        let t = i32::from(self.wob);
        // Its sine's top (at ticks 4 and 5) lasts two ticks.
        let wob = if self.wob > 0 {
            i32::from(self.wob_a) * sin(((2 * t - 1) * 2_048) as u16) / ONE14
                * (WOB_TICKS as i32 + 1 - t)
                / WOB_TICKS as i32
        } else {
            0
        };
        // Ease in and out: (1 - cos) / 2 of a whole turn.
        let spin = (ONE14 - cos((i32::from(self.spin) * 32_768 / SPIN_TICKS as i32) as u16)) * 2;
        fx.of(wob + self.roll.x) + if fx == SpeedFx::Off { 0 } else { spin }
    }
}

impl Default for Body {
    fn default() -> Self {
        Body::rest()
    }
}

/// The colour of a dive cue for a let-go now: violet too early, cyan in
/// the GOOD window, gold (blinking white) in the PERFECT one, red with
/// no road where it lands.
pub fn cue_colour(l: &Land, pays: bool, time: u32) -> u8 {
    if !l.road {
        return art::SHIELD_LOW;
    }
    if !pays {
        return art::VIOLET;
    }
    match l.grade() {
        DIVE_PERFECT if time & 2 != 0 => art::TEXT,
        DIVE_PERFECT => art::GOLD,
        DIVE_GOOD => art::SEL,
        _ => art::VIOLET,
    }
}

struct Ctx<'a> {
    f: &'a mut Frame,
    cam: Camera,
    tr: &'a Track,
    /// The ships' renderer; its counts are the whole picture's.
    rn: &'a mut Renderer,
    /// The world's up in camera space.
    wu: [i32; 3],
    flora: Flora,
    /// The title's lone turning ship (the SHIP backdrop): its shadow
    /// turns with it.
    spin: bool,
    /// The lens of this picture and its planes.
    view: View,
    planes: Planes,
    /// The speed's feel, and the class's top speed (for the trails).
    fx: SpeedFx,
    top: i32,
    /// The player's dive: its cue colour while held (0: no dive).
    dive_c: u8,
    /// The player's ship's squash and stretch.
    body: &'a Body,
}

impl Ctx<'_> {
    #[inline(never)]
    fn pt(&mut self, c: [i32; 3]) -> Pt {
        Pt::new::<Camber>(c, &self.view, &self.planes, &mut self.rn.stats)
    }

    #[inline(never)]
    fn poly(&mut self, pts: &[&Pt], c: u8) {
        draw_poly::<Camber, MAX_POLY>(self.f, &self.view, &self.planes, pts, c, &mut self.rn.stats);
    }

    /// The road between road points `lo` and `hi` (`P_` bits) of two
    /// boundaries, through every point either boundary has between them
    /// (`en`, `ef`): a neighbour that cuts a boundary at more points
    /// then shares each of them, and no pixel row slips between the two.
    #[inline(never)]
    fn strip(&mut self, (n, en): (&Bnd, u8), (f, ef): (&Bnd, u8), lo: u8, hi: u8, c: u8) {
        let mut r: [&Pt; 10] = [&n.l; 10];
        let mut m = 0;
        let mut bit = lo;
        while bit <= hi {
            if (en | lo | hi) & bit != 0 {
                r[m] = n.road(bit);
                m += 1;
            }
            bit <<= 1;
        }
        let mut bit = hi;
        while bit >= lo {
            if (ef | lo | hi) & bit != 0 {
                r[m] = f.road(bit);
                m += 1;
            }
            bit >>= 1;
        }
        self.poly(&r[..m], c);
    }

    /// `base` moved `h` up the world (camera space).
    #[inline(never)]
    fn up(&self, base: [i32; 3], h: i32) -> [i32; 3] {
        [
            base[0] + ((self.wu[0] * h) >> 14),
            base[1] + ((self.wu[1] * h) >> 14),
            base[2] + ((self.wu[2] * h) >> 14),
        ]
    }

    /// An upright box `x0..x1` across and `y0..y1` up in boundary `b`'s
    /// plane.
    #[inline(never)]
    fn rect(&mut self, b: &Bnd, x0: i32, y0: i32, x1: i32, y1: i32, c: u8) {
        self.poly_c(
            &[
                off(b, x0, y0),
                off(b, x1, y0),
                off(b, x1, y1),
                off(b, x0, y1),
            ],
            c,
        );
    }

    /// A polygon of camera-space points made on the spot.
    #[inline(never)]
    fn poly_c(&mut self, pts: &[[i32; 3]], c: u8) {
        let mut p = [Pt::default(); 6];
        let n = pts.len().min(6);
        for k in 0..n {
            p[k] = self.pt(pts[k]);
        }
        let r: [&Pt; 6] = [&p[0], &p[1], &p[2], &p[3], &p[4], &p[5]];
        self.poly(&r[..n], c);
    }

    fn bnd(&mut self, j: usize, kinds: u8) -> Bnd {
        let s = *self.tr.seg(j);
        let m = Mat3::rotation_fine(s.yaw, s.pitch as u16, s.bank as u16);
        let c = self.cam.to_cam(s.p);
        let r = self.cam.rot.apply(m.col(0));
        let u = self.cam.rot.apply(m.col(1));
        let half = s.half_world();
        let mut b = Bnd {
            c,
            r,
            u,
            half,
            ..Bnd::default()
        };
        b.l = self.pt(off(&b, -half, 0));
        b.rr = self.pt(off(&b, half, 0));
        b.li = self.pt(off(&b, -half + STRIPE_W, 0));
        b.ri = self.pt(off(&b, half - STRIPE_W, 0));
        b.sl = self.pt(off(&b, -half, -SKIRT));
        b.sr = self.pt(off(&b, half, -SKIRT));
        if kinds & (WALL_L | WALL_R) != 0 {
            b.wl = self.pt(off(&b, -half, WALL_H));
            b.wr = self.pt(off(&b, half, WALL_H));
        }
        if kinds & ROOF != 0 {
            b.tl = self.pt(off(&b, -half, ROOF_Y));
            b.tr = self.pt(off(&b, half, ROOF_Y));
        }
        if kinds & CHARGE != 0 {
            b.ci = self.pt(off(&b, -half + CHARGE_W, 0));
        }
        b
    }
}

/// The 3D picture of a race, seen from `cam`. Each ship is drawn in the
/// turn of the segment under its tail, so nearer road, walls and crests
/// paint over it. From the nose the player's own ship is not drawn;
/// from behind, a rival passing the camera is left out (see below).
#[allow(clippy::too_many_arguments)]
pub fn draw(
    f: &mut Frame,
    race: &Race,
    cam: &Cam,
    kind: ViewKind,
    detail: Detail,
    fx: SpeedFx,
    cues: Cues,
    body: &Body,
    time: u32,
    st: &mut Stats,
) {
    let tr = race.tr();
    let th = &THEMES[usize::from(race.track) % THEMES.len()];
    let (camera, yaw) = cam.camera(tr);
    let wu = camera.rot.apply([0, ONE14, 0]);
    // The title's cameras keep the resting lens.
    let focal = if kind == ViewKind::Show {
        FOCAL
    } else {
        cam.focal()
    };
    let (v, planes) = if focal == FOCAL {
        (VIEW, PLANES)
    } else {
        let v = view(focal);
        (v, v.clip_planes_at(NEAR_PLANE))
    };
    let mut rn = Renderer::new();
    let mut cx = Ctx {
        f,
        cam: camera,
        tr,
        rn: &mut rn,
        wu,
        flora: th.flora,
        spin: kind == ViewKind::Show && race.n == 1,
        view: v,
        planes,
        fx,
        top: race.class.top(),
        dive_c: if race.ships[0].diving() {
            cues.land
                .map_or(art::VIOLET, |l| cue_colour(&l, cues.pays, time))
        } else if race.ships[0].hold > 0 {
            // A charge kept on the road, waiting for the let-go.
            if time & 4 != 0 {
                art::TEXT
            } else {
                art::VIOLET
            }
        } else {
            0
        },
        body,
    };
    backdrop(cx.f, &cx.cam, yaw, focal, th, &mut cx.rn.stats);
    let n = tr.n() as i32;
    let c0 = (cam.s.rem_euclid(tr.len()) >> SEG_BITS) - 1;
    let segs = detail.segs();
    // Segments ahead of the camera (`fw`, from the one behind it) and
    // behind it (`bk`): a race camera looks ahead; the title's cameras
    // may look back along the road, and then share the same number of
    // segments out by their heading against the track.
    let (fw, bk) = if kind == ViewKind::Show {
        let ahead = (segs * (ONE14 + cos(cam.yaw as u16)) / (2 * ONE14)).clamp(2, segs);
        (ahead, segs - ahead)
    } else {
        (segs, 0)
    };
    // Which ships are drawn in which segment's turn: the segment under
    // the tail, so all road under a ship is painted before it and all
    // that stands nearer (a wall, a tunnel mouth, a crest) after it
    // (behind the camera: under the nose, as a negative number).
    // From behind the ship, a rival passing the camera (from a segment
    // behind it to NEAR ahead) is left out: it would fill the picture
    // and hide the player's ship. The title's cameras leave out a ship
    // going through the camera.
    let mut on = [i32::MIN; SHIPS];
    for (i, sh) in race.ships.iter().enumerate().take(usize::from(race.n)) {
        let own = i == 0 && kind == ViewKind::Nose;
        let past = if kind == ViewKind::Show {
            (sh.s - cam.s + FM * 4).rem_euclid(tr.len()) < FM * 8 && (sh.x - cam.x).abs() < FM * 3
        } else {
            i != 0
                && kind != ViewKind::Nose
                && (sh.s - cam.s + FM * 8).rem_euclid(tr.len()) < FM * 8 + NEAR
        };
        if own || past || sh.fall > 30 || (sh.ghost > 0 && time & 2 != 0) {
            continue;
        }
        let k = (((sh.s - TAIL) >> SEG_BITS) - c0).rem_euclid(n);
        if k <= fw {
            on[i] = k;
        } else {
            let b = (c0 - ((sh.s + TAIL) >> SEG_BITS)).rem_euclid(n).max(1);
            if b <= bk {
                on[i] = -b;
            }
        }
    }
    // The dive cues on the road, each drawn in the turn of the nearest
    // segment it covers (after all road under it).
    let turn_of = |s: i32, r: i32| {
        let far = (tr.index(s) as i32 - c0).rem_euclid(n);
        let near = (tr.index(s - r * 256) as i32 - c0).rem_euclid(n);
        if far > fw { None } else { Some(near.min(far)) }
    };
    let land_k = cues.land.and_then(|l| turn_of(l.s, target_r(&l)));
    let ring_k = if cues.ring > 0 && fx != SpeedFx::Off {
        turn_of(cues.ring_s, M * 9)
    } else {
        None
    };
    let kind_at = |k: i32| tr.seg((c0 + k).rem_euclid(n) as usize).kind;
    // The road points of boundary `k` (shared by segments `k - 1` and
    // `k`): what either of them cuts its road at.
    let points = |k: i32| {
        road_points(kind_at(k), k.abs() <= detail.near())
            | road_points(kind_at(k - 1), (k - 1).abs() <= detail.near())
    };
    let mut far = cx.bnd(
        (c0 + fw + 1).rem_euclid(n) as usize,
        kind_at(fw) | kind_at(fw + 1),
    );
    let mut far_pts = points(fw + 1);
    // Behind the camera: the far boundary is the lower one.
    let mut back = Bnd::default();
    let mut back_pts = 0;
    if bk > 0 {
        back = cx.bnd(
            (c0 - bk).rem_euclid(n) as usize,
            kind_at(-bk) | kind_at(-bk - 1),
        );
        back_pts = points(-bk);
    }
    for d in (0..=fw.max(bk)).rev() {
        let haze = ((d - 1).max(0) * 4 / segs).min(3) as u8;
        let close = d <= detail.near();
        let plain = d > detail.near() / 2 && detail != Detail::High;
        if d >= 1 && d <= bk {
            // Segment `-d` lies between boundary `-d` (far) and `1 - d`.
            let j = (c0 - d).rem_euclid(n) as usize;
            let near = cx.bnd(
                (c0 - d + 1).rem_euclid(n) as usize,
                kind_at(-d) | kind_at(1 - d),
            );
            let near_pts = points(1 - d);
            let seg = *tr.seg(j);
            // In the track's order, so boost arrows point the right way.
            let outer = segment(
                &mut cx,
                j,
                seg.kind,
                (&back, back_pts),
                (&near, near_pts),
                haze,
                close,
                time,
                seg.pad,
            );
            ships_on(&mut cx, race, &on, -d, time, plain);
            outer_faces(&mut cx, &back, &near, seg.kind, outer, haze);
            if d > 1 {
                deco(
                    &mut cx,
                    (c0 - d + 1).rem_euclid(n) as usize,
                    &near,
                    haze,
                    d - 1,
                    detail,
                );
            }
            back = near;
            back_pts = near_pts;
        }
        if d > fw {
            continue;
        }
        let k = d;
        let j = (c0 + k).rem_euclid(n) as usize;
        let near = cx.bnd(j, kind_at(k) | kind_at(k - 1));
        let near_pts = points(k);
        let seg = *tr.seg(j);
        let outer = segment(
            &mut cx,
            j,
            seg.kind,
            (&near, near_pts),
            (&far, far_pts),
            haze,
            close,
            time,
            seg.pad,
        );
        if land_k == Some(k)
            && let Some(l) = cues.land
        {
            target(&mut cx, &l, cues.pays, time);
        }
        if ring_k == Some(k) {
            shock(&mut cx, &cues, time);
        }
        ships_on(&mut cx, race, &on, k, time, plain);
        outer_faces(&mut cx, &near, &far, seg.kind, outer, haze);
        deco(&mut cx, j, &near, haze, k, detail);
        far = near;
        far_pts = near_pts;
    }
    *st = cx.rn.stats;
}

/// The ships drawn in the turn of segment `k` (see `on` in [`draw`]),
/// far to near: ahead of the camera the furthest along first, behind
/// it the least far along first.
fn ships_on(cx: &mut Ctx<'_>, race: &Race, on: &[i32; SHIPS], k: i32, time: u32, plain: bool) {
    let mut order = [0usize; SHIPS];
    let mut m = 0;
    for (i, &o) in on.iter().enumerate() {
        if o == k {
            order[m] = i;
            m += 1;
        }
    }
    // By raw position: two ships in one segment either side of the
    // start line (within 5 m before and 3 m after it) are put in the
    // wrong order for a moment. Fixing it cost about 200 bytes of
    // code (MEASURED, 2026-11-18), so it is left.
    for a in 1..m {
        let mut b = a;
        while b > 0 && race.ships[order[b]].s < race.ships[order[b - 1]].s {
            order.swap(b, b - 1);
            b -= 1;
        }
    }
    if k < 0 {
        order[..m].reverse();
    }
    for &i in order[..m].iter().rev() {
        ship(cx, &race.ships[i], time, i, plain);
    }
}

/// How far behind its middle a ship is put for the drawing order (fine
/// units): past the hull's back (1.9 m) and most of the engine's trail.
const TAIL: i32 = FM * 3;
/// How far ahead of a camera behind the ship a rival must be to be drawn.
const NEAR: i32 = FM * 3;

/// What [`segment`] left for the outer pass.
#[derive(Clone, Copy, Default)]
struct Outer {
    under: bool,
    wall_l: bool,
    wall_r: bool,
    edge_l: bool,
    edge_r: bool,
    roof_top: bool,
}

/// The road, the inner wall faces and the roof of segment `j`.
#[allow(clippy::too_many_arguments)]
fn segment(
    cx: &mut Ctx<'_>,
    j: usize,
    kind: u8,
    nb: (&Bnd, u8),
    fb: (&Bnd, u8),
    haze: u8,
    near: bool,
    time: u32,
    pad: i8,
) -> Outer {
    let mut o = Outer::default();
    let (n, f) = (nb.0, fb.0);
    let alt = (j & 1) as u8;
    let roof = kind & ROOF != 0;
    if kind & GAP == 0 {
        if dot(n.u, n.l.c) < 0 || dot(f.u, f.l.c) < 0 {
            let road = mat(ROAD, haze, alt);
            if kind & CHARGE != 0 {
                let lane = mat(CHARGEM, haze, ((time >> 3) as u8 ^ alt) & 1);
                cx.strip(nb, fb, P_L, P_CI, lane);
                cx.strip(nb, fb, P_CI, P_RR, road);
            } else if near {
                // SPEED FX: the kerb's blocks twice as short, so they
                // flick past twice as often.
                let blocks = if cx.fx == SpeedFx::Off { j >> 1 } else { j };
                let kerb = mat(STRIPE, haze, (blocks & 1) as u8);
                cx.strip(nb, fb, P_L, P_LI, kerb);
                cx.strip(nb, fb, P_LI, P_RI, road);
                cx.strip(nb, fb, P_RI, P_RR, kerb);
            } else {
                cx.strip(nb, fb, P_L, P_RR, road);
            }
            if kind & BOOST != 0 {
                chevrons(cx, n, f, i32::from(pad) * 128, haze, time);
            }
        } else {
            o.under = true;
        }
    }
    let wall = if roof { ROOFM } else { WALL };
    if kind & WALL_L != 0 {
        let top = if roof { (&n.tl, &f.tl) } else { (&n.wl, &f.wl) };
        if dot(n.r, n.l.c) < 0 {
            cx.poly(&[&n.l, &f.l, top.1, top.0], mat(wall, haze, 1));
            if !roof {
                fence(cx, n, f, -1, haze, time, j, near);
            }
        } else {
            o.wall_l = true;
        }
    } else {
        o.edge_l = dot(n.r, n.l.c) > 0;
    }
    if kind & WALL_R != 0 {
        let top = if roof { (&n.tr, &f.tr) } else { (&n.wr, &f.wr) };
        if dot(n.r, n.rr.c) > 0 {
            cx.poly(&[&n.rr, &f.rr, top.1, top.0], mat(wall, haze, 0));
            if !roof {
                fence(cx, n, f, 1, haze, time, j, near);
            }
        } else {
            o.wall_r = true;
        }
    } else {
        o.edge_r = dot(n.r, n.rr.c) < 0;
    }
    if roof {
        if dot(n.u, n.tl.c) > 0 {
            cx.poly(&[&n.tl, &n.tr, &f.tr, &f.tl], mat(ROOFM, haze, 2));
            // A strip of lights along the roof, every other segment.
            if near && j & 1 == 0 {
                let a = off(n, -M / 2, ROOF_Y - 8);
                let b = off(n, M / 2, ROOF_Y - 8);
                let c = off(f, M / 2, ROOF_Y - 8);
                let d = off(f, -M / 2, ROOF_Y - 8);
                cx.poly_c(&[a, b, c, d], mat(LAMP, haze, 0));
            }
        } else {
            o.roof_top = true;
        }
    }
    o
}

/// The energy catch fence on a wall (`side` -1 left, 1 right): two
/// glowing beams up to [`FENCE_H`], flickering down the track, and near
/// the camera a post at each boundary. A ship above it flies out
/// ([`crate::race::WALL_TOP`]).
#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn fence(cx: &mut Ctx<'_>, n: &Bnd, f: &Bnd, side: i32, haze: u8, time: u32, j: usize, near: bool) {
    let x = side * n.half;
    let xf = side * f.half;
    let beam = M * 12 / 100;
    for (k, y) in [(0u32, M * 175 / 100), (1, FENCE_H)] {
        let light = (((time >> 2) + j as u32 + k) & 1) as u8;
        cx.poly_c(
            &[
                off(n, x, y - beam),
                off(f, xf, y - beam),
                off(f, xf, y),
                off(n, x, y),
            ],
            mat(CHARGEM, haze, light),
        );
    }
    if near {
        let at = |y: i32, t: i32| lerp16(off(n, x, y), off(f, xf, y), t);
        cx.poly_c(
            &[at(WALL_H, 0), at(WALL_H, 1), at(FENCE_H, 1), at(FENCE_H, 0)],
            mat(METAL, haze, 2),
        );
    }
}

/// Two arrows on a boost pad, flashing forwards.
fn chevrons(cx: &mut Ctx<'_>, n: &Bnd, f: &Bnd, x: i32, haze: u8, time: u32) {
    let lift = 6;
    for k in 0..2 {
        let t0 = k * 8;
        let at = |t: i32, dx: i32| lerp16(off(n, x + dx, lift), off(f, x + dx, lift), t);
        let w = M * 16 / 10;
        let tip = at(t0 + 7, 0);
        let bl = at(t0 + 1, -w);
        let br = at(t0 + 1, w);
        let notch = at(t0 + 4, 0);
        let light = ((time >> 2) as i32 + k) as u8 & 1;
        let c = mat(BOOSTM, haze, light);
        cx.poly_c(&[bl, tip, notch], c);
        cx.poly_c(&[notch, tip, br], c);
    }
}

/// The faces seen from outside: walls, road edges, the underside, roofs
/// from above.
fn outer_faces(cx: &mut Ctx<'_>, n: &Bnd, f: &Bnd, kind: u8, o: Outer, haze: u8) {
    let c = mat(UNDER, haze, 1);
    let roof = kind & ROOF != 0;
    if o.under {
        cx.poly(&[&n.sl, &n.sr, &f.sr, &f.sl], mat(UNDER, haze, 2));
    }
    if o.wall_l {
        let top = if roof { (&n.tl, &f.tl) } else { (&n.wl, &f.wl) };
        cx.poly(&[&n.sl, &f.sl, top.1, top.0], c);
    } else if o.edge_l {
        cx.poly(&[&n.sl, &f.sl, &f.l, &n.l], c);
    }
    if o.wall_r {
        let top = if roof { (&n.tr, &f.tr) } else { (&n.wr, &f.wr) };
        cx.poly(&[&n.sr, &f.sr, top.1, top.0], mat(UNDER, haze, 0));
    } else if o.edge_r {
        cx.poly(&[&n.sr, &f.sr, &f.rr, &n.rr], mat(UNDER, haze, 0));
    }
    if o.roof_top {
        cx.poly(&[&n.tl, &n.tr, &f.tr, &f.tl], mat(ROOFM, haze, 0));
    }
}

// ---- Scenery -----------------------------------------------------------------------

/// A flat shape standing upright at `base` (camera space), facing the
/// camera: corners as (across, up) in world units.
#[inline(never)]
fn stand(cx: &mut Ctx<'_>, base: [i32; 3], shape: &[(i32, i32)], c: u8) {
    let mut p = [[0i32; 3]; 6];
    let n = shape.len().min(6);
    for k in 0..n {
        let (a, u) = shape[k];
        let q = cx.up(base, u);
        p[k] = [q[0] + a, q[1], q[2]];
    }
    cx.poly_c(&p[..n], c);
}

#[inline(never)]
fn post(cx: &mut Ctx<'_>, base: [i32; 3], w: i32, h: i32, c: u8) {
    stand(cx, base, &[(-w, 0), (w, 0), (w, h), (-w, h)], c);
}

/// What stands at boundary `j`.
fn deco(cx: &mut Ctx<'_>, j: usize, b: &Bnd, haze: u8, k: i32, detail: Detail) {
    let s = *cx.tr.seg(j);
    if s.deco == 0 || b.c[2] < -M * 30 {
        return;
    }
    let half = b.half;
    let metal = mat(METAL, haze, 0);
    let near = k <= detail.near();
    if s.deco & PILLAR != 0 {
        let top = off(b, 0, -SKIRT);
        post(cx, top, M, -M * 40, mat(UNDER, haze, 2));
    }
    if s.deco & (SCEN_L | SCEN_R) != 0 && k <= detail.flora() {
        for side in [-1i32, 1] {
            let bit = if side < 0 { SCEN_L } else { SCEN_R };
            if s.deco & bit == 0 {
                continue;
            }
            let hh = hash(j as u32, (side + 10) as u32);
            let dist = half + M * 5 + (hh & 2047) as i32 * 4;
            let base = off(b, side * dist, -M * 3);
            let kind = cx.flora;
            flora(cx, base, hh, haze, kind);
        }
    }
    if s.deco & LIGHTS != 0 && near {
        for side in [-1i32, 1] {
            let base = off(b, side * (half + M), 0);
            post(cx, base, M / 8, M * 6, metal);
            let top = cx.up(base, M * 6);
            stand(
                cx,
                top,
                &[
                    (-M / 3, -M / 4),
                    (M / 3, -M / 4),
                    (M / 3, M / 4),
                    (-M / 3, M / 4),
                ],
                mat(LAMP, haze, 0),
            );
        }
    }
    if s.deco & PORTAL != 0 {
        let wall = mat(WALL, haze, 1);
        let top = M * 10;
        let side = M * 9;
        cx.rect(b, -half - side, -M * 2, -half, top, wall);
        cx.rect(b, half, -M * 2, half + side, top, wall);
        cx.rect(b, -half, ROOF_Y, half, top, mat(WALL, haze, 0));
        // A band of lights over the mouth.
        cx.rect(
            b,
            -half,
            ROOF_Y + M / 2,
            half,
            ROOF_Y + M,
            mat(LAMP, haze, 1),
        );
    }
    if s.deco & (ARCH | GANTRY) != 0 && (near || s.deco & GANTRY != 0) {
        let gantry = s.deco & GANTRY != 0;
        let (hgt, leg, beam) = if gantry {
            (M * 8, M * 6 / 10, M * 18 / 10)
        } else {
            (M * 7, M * 4 / 10, M * 7 / 10)
        };
        let x = half + M * 12 / 10;
        for side in [-1i32, 1] {
            let base = off(b, side * x, -M);
            post(cx, base, leg, hgt + beam, metal);
        }
        if gantry {
            // A banner of checks across the road.
            let cells = 8;
            for c in 0..cells {
                let x0 = -x + 2 * x * c / cells;
                let x1 = -x + 2 * x * (c + 1) / cells;
                for row in 0..2 {
                    let y0 = hgt + beam * row / 2;
                    let y1 = hgt + beam * (row + 1) / 2;
                    let colour = mat(CHECK, haze, ((c + row) & 1) as u8);
                    cx.rect(b, x0, y0, x1, y1, colour);
                }
            }
        } else {
            cx.rect(b, -x, hgt, x, hgt + beam, mat(METAL, haze, 1));
            cx.rect(
                b,
                -x / 2,
                hgt + beam / 4,
                x / 2,
                hgt + beam * 3 / 4,
                mat(LAMP, haze, 1),
            );
        }
    }
}

/// A tree, a rock needle or an ice spire.
fn flora(cx: &mut Ctx<'_>, base: [i32; 3], hh: u32, haze: u8, kind: Flora) {
    let size = 8 + ((hh >> 12) & 7) as i32;
    let a = mat(SCEN_A, haze, ((hh >> 16) & 1) as u8);
    let b = mat(SCEN_B, haze, 0);
    match kind {
        Flora::Palms => {
            let h = M * size;
            post(cx, base, M / 3, h, b);
            let top = cx.up(base, h);
            stand(
                cx,
                top,
                &[
                    (-M * 3, 0),
                    (0, -M),
                    (M * 3, 0),
                    (M * 2, M),
                    (0, M * 3 / 2),
                    (-M * 2, M),
                ],
                a,
            );
        }
        Flora::Needles => {
            let h = M * size * 2;
            stand(
                cx,
                base,
                &[(-M * 3, 0), (M * 3, 0), (M / 2, h), (-M / 2, h * 9 / 10)],
                a,
            );
            if hh & 0x100 != 0 {
                let c = mat(SCEN_B, haze, 1);
                post(cx, [base[0] + M * 5, base[1], base[2]], M, h / 2, c);
            }
        }
        Flora::Firs => {
            if hh & 0x300 == 0 {
                let h = M * size * 2;
                stand(cx, base, &[(-M * 2, 0), (M * 2, 0), (0, h)], a);
            } else {
                let h = M * size;
                stand(
                    cx,
                    base,
                    &[(-M * 5 / 2, M), (M * 5 / 2, M), (0, h * 3 / 5)],
                    b,
                );
                let up = cx.up(base, h / 2);
                stand(cx, up, &[(-M * 2, 0), (M * 2, 0), (0, h * 3 / 5)], b);
            }
        }
    }
}

// ---- Ships ---------------------------------------------------------------------------

/// Where a ship is in the world and how it is turned.
#[inline(never)]
pub fn ship_pose(tr: &Track, sh: &Ship, time: u32, i: usize) -> ([i32; 3], Mat3, Mat3) {
    let at = tr.at(sh.s);
    let m = Mat3::rotation_fine(at.yaw, at.pitch as u16, at.bank as u16);
    let bob = sin((time.wrapping_mul(1_800) as u16).wrapping_add(i as u16 * 9_000)) >> 11;
    let pos = add3(at.p, m.apply([sh.x / 256, sh.h / 256 + bob, 0]));
    let lean = (sh.rate * 8).clamp(-2_800, 2_800);
    let nose = (sh.vh / 3).clamp(-1_800, 1_800);
    let rot = Mat3::rotation_fine(
        (i32::from(at.yaw) + sh.psi) as u16,
        (at.pitch + nose) as u16,
        (at.bank + lean) as u16,
    );
    (pos, rot, m)
}

/// SPEED FX: how hard the player's ship rattles (angle units, 0: still):
/// carving, more by the heat step; in a boost pad's push; in a sling,
/// more by its chain level; and past the top speed, more the faster
/// (`r`, 1/1024 of the class's top). The largest of them.
pub fn ship_rattle(sh: &Ship, r: i32) -> i32 {
    let carve = if sh.carve != 0 {
        [30, 80, 150, 240][usize::from(heat_step(sh.heat).min(3))]
    } else {
        0
    };
    let push = if sh.sling > 0 {
        120 + 50 * i32::from(sh.chain)
    } else if sh.boost > 0 {
        170
    } else {
        0
    };
    let over = if r > 1_040 { (r - 1_040) / 4 } else { 0 };
    carve.max(push).max(over).min(480)
}

#[inline(never)]
fn ship(cx: &mut Ctx<'_>, sh: &Ship, time: u32, i: usize, plain: bool) {
    let (pos, rot, road) = ship_pose(cx.tr, sh, time, i);
    if sh.fall > 0 && sh.out != 0 {
        burst(cx, pos, u32::from(sh.fall), i as u32);
        return;
    }
    // SPEED FX: the player's ship rattles (a carve, a push, past the top;
    // the camera stays steady), and squashes, stretches, dips and banks
    // with its body ([`Body`]): `d` its width, height and length in
    // 1/256 of its own.
    let (pos, rot, d) = if i == 0 && !plain && cx.fx != SpeedFx::Off {
        let (vs, _) = sh.v_track();
        let r = (i64::from(vs.max(0)) * 1024 / i64::from(cx.top.max(1))).min(2048) as i32;
        let b = cx.body;
        let fx = cx.fx;
        let a = fx.of(ship_rattle(sh, r));
        let a = if b.mute > 0 {
            0
        } else if b.duck > 0 {
            a / 2
        } else {
            a
        };
        let h = hash(time, 0x5A4E);
        let j = |b: u32| ((h >> b) & 255) as i32 - 128;
        let at = cx.tr.at(sh.s);
        let lean = (sh.rate * 8).clamp(-2_800, 2_800);
        let nose = (sh.vh / 3).clamp(-1_800, 1_800);
        let rot = Mat3::rotation_fine(
            (i32::from(at.yaw) + sh.psi + j(0) * a / 512) as u16,
            (at.pitch + nose + j(8) * a / 384 + fx.of(b.pitch.x)) as u16,
            (at.bank + lean + j(16) * a / 128 + b.bank(fx)) as u16,
        );
        let d = a * M / 2_048;
        let pos = add3(
            pos,
            rot.apply([j(24) * d / 128, (j(4) * d / 256).abs() + fx.of(b.dy.x), 0]),
        );
        let s = |x: i32| (256 + fx.of(x) / 16).clamp(BODY_MIN, BODY_MAX);
        let sv = b.shiver();
        (pos, rot, [s(b.wid.x + sv), s(b.hgt.x), s(b.len.x - sv)])
    } else {
        (pos, rot, [256; 3])
    };
    // The effects' anchors stretch with the hull's length, so the trail
    // and the sparks stay at its tail.
    let rot_fx = rot.stretched([256, 256, d[2]]);
    // The shadow on the road, while low.
    if sh.h < HOVER * 5 && sh.fall == 0 && !plain {
        let at = cx.tr.at(sh.s);
        let x = sh.x / 256;
        // Turned with the ship's nose only for the title's turning ship
        // (a race's shadow keeps to the road, as it always has).
        let (m, x0, x1) = if cx.spin {
            let yaw = (i32::from(at.yaw) + sh.psi) as u16;
            let m = Mat3::rotation_fine(yaw, at.pitch as u16, at.bank as u16);
            (m, x, 0)
        } else {
            (road, 0, x)
        };
        let base = add3(at.p, road.apply([x0, 0, 0]));
        let corner = |a: i32, z: i32| cx.cam.to_cam(add3(base, m.apply([x1 + a, 5, z])));
        let w = M * 9 / 10;
        let q = [
            corner(-w / 3, M * 17 / 10),
            corner(w / 3, M * 17 / 10),
            corner(w, -M * 13 / 10),
            corner(-w, -M * 13 / 10),
        ];
        cx.poly_c(&q, SHADOW);
    }
    // The engine's trail behind the hull (long and hot on a boost pad's
    // push and on a sling). SPEED FX: it grows with the speed, takes the
    // sling's step colour, and sputters while limping.
    let hot = sh.boost > 0 || sh.sling > 0;
    let sputter = sh.limp && cx.fx != SpeedFx::Off && hash(time, 0x11A) & 3 == 0;
    let (vs, _) = sh.v_track();
    let r = (i64::from(vs.max(0)) * 1024 / i64::from(cx.top.max(1))).min(2048) as i32;
    let fire = (sh.ctl.thrust || hot) && !sputter;
    if fire {
        let flick = ((time & 3) as i32) * M / 8;
        let len = if cx.fx == SpeedFx::Off {
            if hot { M * 2 } else { M * 2 / 3 }
        } else {
            let len = if hot {
                M * 2 + (r - 1024).max(0) * M * 3 / (4 * 512) + i32::from(sh.chain) * M / 4
            } else {
                M / 3 + r.min(1536) * M * 2 / (3 * 1024)
            };
            if sh.limp { len / 2 } else { len }
        } + flick;
        let tc = cx
            .cam
            .to_cam(add3(pos, rot_fx.apply([0, 0, -M * 17 / 10 - len])));
        let root = add3(pos, rot_fx.apply([0, 0, -M * 16 / 10]));
        let rc = cx.cam.to_cam([root[0], root[1] + M / 3, root[2]]);
        let w = M / 3;
        let c = if i == 0 && cx.dive_c != 0 {
            cx.dive_c
        } else if sh.sling > 0 && cx.fx != SpeedFx::Off {
            art::chain_colour(sh.chain.max(1), time)
        } else if hot {
            ENGINE_HOT
        } else {
            ENGINE
        };
        cx.poly_c(
            &[[rc[0] - w, rc[1], rc[2]], [rc[0] + w, rc[1], rc[2]], tc],
            c,
        );
    }
    // SPEED FX, the player's ship only: embers from the engine, and
    // sparks flying off the skids while carving.
    if i == 0 && !plain && cx.fx != SpeedFx::Off {
        if fire {
            embers(cx, sh, pos, rot_fx, time, r);
        }
        if sh.carve != 0 {
            skid_sparks(cx, sh, pos, rot_fx, time);
        }
        if cx.dive_c != 0 {
            dive_wind(cx, sh, pos, road, time);
        }
    }
    // The sparks at every distance (a plain far ship too): a rival's
    // carve must show from afar.
    if sh.carve != 0 {
        sparks(cx, sh, pos, rot_fx, time);
    }
    let look = Steps {
        base: [
            art::body(i as u8),
            art::trim(i as u8),
            art::CANOPY,
            art::DARK,
            if hot { ENGINE_HOT } else { ENGINE },
            0,
            0,
            0,
        ],
        glow: 1 << art::S_ENGINE,
        light: art::LIGHT,
    };
    let ship = Object {
        model: &art::SHIP,
        pos,
        rot,
        scale: 256,
        swap: (0, 0),
    };
    cx.rn.draw_in_stretched(
        cx.f,
        &cx.view,
        &cx.planes,
        &cx.cam,
        &look,
        &ship,
        M * 400,
        d,
    );
}

/// The carve's sparks: thrown from under the back of the hull at both
/// skids, drawn before the hull so they show only behind and beside it,
/// the outer side (the tail's side) longer, in the heat step's colour
/// ([`art::SPARK`]); each step is clearly longer and wider (about 0.3,
/// 0.7, 1.1 and 1.6 m before the flicker). They flicker with the game's
/// time. Beyond SPARK_NEAR from the eye they grow with the distance (up
/// to SPARK_GROW times), so a carving rival far ahead still shows a few
/// pixels of them.
/// Sparks keep their size up to this far from the eye (16 m), and then
/// grow with the distance, at most SPARK_GROW times (at 64 m and beyond).
const SPARK_NEAR: i32 = M * 16;
const SPARK_GROW: i32 = 4;

#[inline(never)]
fn sparks(cx: &mut Ctx<'_>, sh: &Ship, pos: [i32; 3], rot: Mat3, time: u32) {
    // Growth in 256ths: 1 up to SPARK_NEAR, then in step with the depth.
    let depth = cx.cam.to_cam(pos)[2].clamp(0, SPARK_NEAR * SPARK_GROW);
    let g = (depth * 256 / SPARK_NEAR).clamp(256, 256 * SPARK_GROW);
    let step = heat_step(sh.heat);
    let c = art::SPARK[usize::from(step)];
    let dir = i32::from(sh.carve);
    let s = i32::from(step);
    let flick = ((time.wrapping_add(sh.s as u32 >> 12) & 3) as i32) * M / 10;
    let reach = [3, 7, 11, 16][usize::from(step)];
    for side in [-1i32, 1] {
        // The tail swings out on the side away from the turn.
        let outer = side == -dir;
        let len = (M * reach / 10 + flick + if outer { M * 4 / 10 } else { 0 }) * g / 256;
        let root = add3(pos, rot.apply([side * M * 4 / 10, -M / 8, -M * 11 / 10]));
        let tip = add3(
            pos,
            rot.apply([
                side * (M * 6 / 10 + len / 3),
                (M / 6 + s * M / 10) * g / 256,
                -M * 13 / 10 - len,
            ]),
        );
        let rc = cx.cam.to_cam(root);
        let tc = cx.cam.to_cam(tip);
        let w = (M / 6 + s * M / 16) * g / 256;
        cx.poly_c(
            &[[rc[0] - w, rc[1], rc[2]], [rc[0] + w, rc[1] + w, rc[2]], tc],
            c,
        );
    }
}

/// A small diamond at world point `p`, `w` world units across.
#[inline(never)]
fn speck(cx: &mut Ctx<'_>, p: [i32; 3], w: i32, c: u8) {
    let q = cx.cam.to_cam(p);
    if q[2] < M / 2 {
        return;
    }
    // Never more than about 6 pixels across, however near.
    let w = w.min(q[2] * 3 / FOCAL);
    cx.poly_c(
        &[
            [q[0] - w, q[1], q[2]],
            [q[0], q[1] - w, q[2]],
            [q[0] + w, q[1], q[2]],
            [q[0], q[1] + w, q[2]],
        ],
        c,
    );
}

/// The outer ring's radius of a dive target (world units): it closes on
/// the inner ring ([`RING_IN`]) as the let-go's last tick nears, a
/// quarter metre a tick.
fn target_r(l: &Land) -> i32 {
    RING_IN + i32::from(l.k.saturating_sub(1).min(20)) * M / 4
}

/// A flat ring on the road at `s`, `x` (fine units): radius `r`, width
/// `w`, `lift` above the road (world units), in eight pieces.
#[inline(never)]
fn road_ring(cx: &mut Ctx<'_>, s: i32, x: i32, r: i32, w: i32, lift: i32, c: u8) {
    let at = cx.tr.at(s);
    let m = Mat3::rotation_fine(at.yaw, at.pitch as u16, at.bank as u16);
    let xw = x / 256;
    let mut pts = [[[0i32; 3]; 2]; 9];
    for (j, p) in pts.iter_mut().enumerate() {
        let a = (j as u16).wrapping_mul(8192);
        let (cs, sn) = (cos(a), sin(a));
        for (k, rr) in [r, r + w].into_iter().enumerate() {
            p[k] = cx.cam.to_cam(add3(
                at.p,
                m.apply([xw + rr * cs / ONE14, lift, rr * sn / ONE14]),
            ));
        }
    }
    for j in 0..8 {
        cx.poly_c(&[pts[j][0], pts[j][1], pts[j + 1][1], pts[j + 1][0]], c);
    }
}

/// The dive target where the player's flight comes down: a gold inner
/// ring, and an outer one that closes on it, coloured by what a let-go
/// now would earn ([`cue_colour`]); both red with no road there.
#[inline(never)]
fn target(cx: &mut Ctx<'_>, l: &Land, pays: bool, time: u32) {
    let c = cue_colour(l, pays, time);
    let inner = if l.road { art::GOLD } else { art::SHIELD_LOW };
    road_ring(cx, l.s, l.x, RING_IN - M / 4, M / 4, M / 8, inner);
    road_ring(cx, l.s, l.x, target_r(l), M / 3, M / 8, c);
}

/// A paid dive landing: a shock ring running out over the road, and
/// sparks thrown up (a big flight's ring wider, with more sparks).
#[inline(never)]
fn shock(cx: &mut Ctx<'_>, q: &Cues, time: u32) {
    let age = i32::from(RING_TICKS - q.ring);
    let reach = if q.ring_big { M * 9 } else { M * 6 };
    let r = M + age * reach / i32::from(RING_TICKS);
    let w = (M / 2 - age * M / 64).max(M / 8);
    let c = if age > 16 && time & 2 != 0 {
        art::TEXT
    } else {
        q.ring_c
    };
    road_ring(cx, q.ring_s, q.ring_x, r, w, M / 8, c);
    if age > 14 {
        return;
    }
    let base = world_at(cx.tr, q.ring_s, q.ring_x, 0);
    let n = if q.ring_big { 16 } else { 10 };
    for k in 0..n {
        let h = hash(k, 0xD1F3 + q.ring_s as u32);
        let j = |b: u32| ((h >> b) & 255) as i32 - 128;
        let p = [
            base[0] + j(0) * M * age / 512,
            base[1] + (j(8).abs() + 64) * M * age / 768 - age * age * M / 120,
            base[2] + j(16) * M * age / 512,
        ];
        let c = if k % 3 == 0 { art::TEXT } else { q.ring_c };
        speck(cx, p, M * 3 / 10, c);
    }
}

/// The player's dive: streaks of wind rushing up past the ship, longer
/// the faster it falls, in the dive cue's colour.
#[inline(never)]
fn dive_wind(cx: &mut Ctx<'_>, sh: &Ship, pos: [i32; 3], road: Mat3, time: u32) {
    let fall = (-sh.vh).max(0);
    let len = M + (i64::from(fall) * i64::from(M) * 3 / i64::from(FM)) as i32;
    for k in 0..10u32 {
        let h = hash(k, 0xD17E);
        let j = |b: u32| ((h >> b) & 255) as i32 - 128;
        let mut dx = j(0) * M * 2 / 128;
        dx += if dx < 0 { -M } else { M };
        let dz = j(8) * M * 3 / 128;
        let ph = ((time + (h >> 16)) % 12) as i32;
        let dy = -M * 3 + ph * M / 2;
        let a = cx.cam.to_cam(add3(pos, road.apply([dx, dy, dz])));
        let b = cx.cam.to_cam(add3(pos, road.apply([dx, dy + len, dz])));
        if a[2] < M / 2 || b[2] < M / 2 {
            continue;
        }
        let w = (a[2] / FOCAL).max(1);
        let c = if k % 3 == 0 { art::TEXT } else { cx.dive_c };
        cx.poly_c(
            &[
                [a[0] - w, a[1], a[2]],
                [a[0] + w, a[1], a[2]],
                [b[0] + w, b[1], b[2]],
                [b[0] - w, b[1], b[2]],
            ],
            c,
        );
    }
}

/// A ship flown out over the fence explodes: a flash, then pieces flying
/// out and falling, in the fire's colours. `age` is the fall's tick
/// (1..=30, the ship is hidden after); keyed on the ship alone, so it
/// needs no state.
#[inline(never)]
fn burst(cx: &mut Ctx<'_>, pos: [i32; 3], age: u32, seed: u32) {
    const FIRE: [u8; 4] = [art::TEXT, art::GOLD, art::BOOST_UI, art::SHIELD_LOW];
    let a = age as i32;
    if a <= 8 {
        // The flash: a big diamond, shrinking.
        let q = cx.cam.to_cam(pos);
        if q[2] > M {
            let w = M * (16 - a) / 6;
            let c = FIRE[((age >> 1) as usize).min(3)];
            cx.poly_c(
                &[
                    [q[0] - w, q[1], q[2]],
                    [q[0], q[1] - w, q[2]],
                    [q[0] + w, q[1], q[2]],
                    [q[0], q[1] + w, q[2]],
                ],
                c,
            );
        }
    }
    for k in 0..14u32 {
        let h = hash(seed * 31 + k, 0xB005);
        let j = |b: u32| ((h >> b) & 255) as i32 - 128;
        let v = M / 5 + (j(24).abs() * M / 640);
        let p = [
            pos[0] + j(0) * v * a / 128,
            pos[1] + (j(8).abs() * v / 128) * a - a * a * M / 160,
            pos[2] + j(16) * v * a / 128,
        ];
        let c = FIRE[((k as usize) + (age as usize >> 2)).min(15) & 3];
        speck(cx, p, M * 4 / 10 - a * M / 100, c);
    }
}

/// SPEED FX: embers streaming back from the engine, in the ship's own
/// frame. More, longer and faster with the speed; a boost pad's push and a
/// sling throw many more, a sling's in its chain's colours (a long chain
/// mixes them all). Each ember lives EMBER_LIFE ticks; where and how it
/// drifts comes from its slot and its birth tick, so the picture needs no
/// state and repeats exactly.
const EMBER_LIFE: u32 = 10;

#[inline(never)]
fn embers(cx: &mut Ctx<'_>, sh: &Ship, pos: [i32; 3], rot: Mat3, time: u32, r: i32) {
    let lv = u32::from(sh.chain);
    let n = if sh.sling > 0 {
        10 + 5 * lv
    } else if sh.boost > 0 {
        16
    } else {
        (2 + r.max(0) / 192) as u32
    };
    let n = cx.fx.of(n as i32) as u32;
    let back = M / 5
        + r.max(0) * M / (3 * 1024)
        + if sh.sling > 0 || sh.boost > 0 {
            M / 4
        } else {
            0
        };
    for k in 0..n {
        let t = time.wrapping_add(k * 7);
        let age = (t % EMBER_LIFE) as i32;
        let h = hash(t / EMBER_LIFE, k ^ 0xE3B);
        let j = |b: u32, a: i32| (((h >> b) & 255) as i32 - 128) * a / 128;
        let spread = M / 6 + age * M / 14;
        let p = add3(
            pos,
            rot.apply([
                j(0, spread),
                M / 4 + j(8, spread / 2),
                -M * 17 / 10 - age * back - j(16, M / 3).abs(),
            ]),
        );
        let c = if sh.sling > 0 {
            // The newest levels' colours, the oldest embers dimmer.
            let l = if lv >= 4 && h & 64 != 0 {
                (lv - 1 - (h >> 24) % 2) as u8
            } else {
                lv as u8
            };
            if age > 7 {
                art::TEXT_DIM
            } else {
                art::chain_colour(l.max(1), time + k)
            }
        } else if sh.boost > 0 {
            if h & 1 == 0 {
                art::BOOST_UI
            } else {
                ENGINE_HOT
            }
        } else if age < 3 {
            ENGINE_HOT
        } else {
            ENGINE
        };
        let w = (M / 4 - age * M / 48).max(M / 12);
        speck(cx, p, w, c);
    }
}

/// SPEED FX: sparks thrown off the skids while carving: from the back of
/// the hull outwards (the tail's side most), up, then falling; more and
/// faster by the heat's step, in its colour.
#[inline(never)]
fn skid_sparks(cx: &mut Ctx<'_>, sh: &Ship, pos: [i32; 3], rot: Mat3, time: u32) {
    let step = heat_step(sh.heat);
    let n = cx.fx.of(6 + 6 * i32::from(step)) as u32;
    let dir = i32::from(sh.carve);
    for k in 0..n {
        let t = time.wrapping_add(k * 5);
        let age = (t % 12) as i32;
        let h = hash(t / 12, k ^ 0x5C1D);
        // Mostly the outer side (away from the turn).
        let side = if h & 3 == 0 { dir } else { -dir };
        let out = M / 10 + ((h >> 4) & 63) as i32 * M / 256 + i32::from(step) * M / 16;
        let up = M / 6 + ((h >> 10) & 31) as i32 * M / 128;
        let x = side * (M * 4 / 10 + age * out / 2);
        let y = -M / 8 + age * up / 3 - age * age * M / 90;
        let z = -M * 11 / 10 - age * (M / 6 + i32::from(step) * M / 20);
        let p = add3(pos, rot.apply([x, y, z]));
        let c = if age < 4 {
            art::TEXT
        } else {
            art::SPARK[usize::from(step)]
        };
        speck(cx, p, (M / 5 - age * M / 80).max(M / 16), c);
    }
}

/// A world point at `s` along the track, `x` across, `h` up (fine units).
#[inline(never)]
pub fn world_at(tr: &Track, s: i32, x: i32, h: i32) -> [i32; 3] {
    let at = tr.at(s);
    let m = Mat3::rotation_fine(at.yaw, at.pitch as u16, at.bank as u16);
    add3(at.p, m.apply([x / 256, h / 256, 0]))
}

/// From `a` towards `b`, `t` sixteenths of the way.
#[inline(never)]
fn lerp16(a: [i32; 3], b: [i32; 3], t: i32) -> [i32; 3] {
    [
        a[0] + (b[0] - a[0]) * t / 16,
        a[1] + (b[1] - a[1]) * t / 16,
        a[2] + (b[2] - a[2]) * t / 16,
    ]
}

/// `a + b`.
#[inline(never)]
fn add3(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
