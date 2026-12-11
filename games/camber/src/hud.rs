//! Everything drawn over the 3D picture: the race's few numbers, the
//! count, the notes, the title, the pause menu and the results.

use game_kit::{Frame, W, text_width};

use crate::app::{
    App, COL_W, END_BOX, END_LINES, END_Y, FLASH_TICKS, LINE, Note, PAUSE_BOX, PAUSE_LINES,
    PAUSE_Y, Page, RESULTS_AFTER, Scene, count_shown, place_colour,
};
use crate::art::{
    ACCENT, BOOST_UI, ENTRANTS, GOLD, INK, PANEL, PANEL_LIGHT, SEL, SHIELD, SHIELD_LOW, SPARK,
    TEXT, TEXT_DIM, VIOLET, body, chain_colour,
};
use crate::fixed::{cos, hash, sin};
use crate::race::{
    BOOST_TICKS, CHAIN_MAX, DIVE_GOOD, DIVE_PAY, DIVE_PERFECT, HEAT_1, HEAT_2, HEAT_3, HOVER, LAPS,
    Mode, Phase, Race, SHIELD_MAX, Ship, heat_step,
};
use crate::scene::{SpeedFx, ViewKind, cue_colour};
use crate::track::{FM, TRACKS};

// ---- Text without a heap ---------------------------------------------------------

/// A short line of text built in place.
pub struct Line {
    buf: [u8; 40],
    len: usize,
}

impl Line {
    pub fn new() -> Line {
        Line {
            buf: [0; 40],
            len: 0,
        }
    }

    pub fn push(&mut self, s: &str) -> &mut Line {
        for &b in s.as_bytes() {
            if self.len < self.buf.len() {
                self.buf[self.len] = b;
                self.len += 1;
            }
        }
        self
    }

    pub fn num(&mut self, mut n: u32, width: usize) -> &mut Line {
        let mut d = [0u8; 10];
        let mut k = 0;
        loop {
            d[k] = b'0' + (n % 10) as u8;
            n /= 10;
            k += 1;
            if n == 0 && k >= width {
                break;
            }
        }
        while k > 0 && self.len < self.buf.len() {
            k -= 1;
            self.buf[self.len] = d[k];
            self.len += 1;
        }
        self
    }

    /// Ticks (1/60 s) as `1:02.3`.
    pub fn time(&mut self, ticks: u32) -> &mut Line {
        let tenths = ticks / 6;
        self.num(tenths / 600, 1)
            .push(":")
            .num(tenths / 10 % 60, 2)
            .push(".")
            .num(tenths % 10, 1)
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl Default for Line {
    fn default() -> Self {
        Line::new()
    }
}

/// `s` centred on `cx`.
fn centre(f: &mut Frame, cx: i16, y: i16, s: &str, c: u8, scale: u8) {
    let w = text_width(s) as i16 * i16::from(scale.max(1));
    f.text_scaled(cx - w / 2, y, s, c, scale);
}

/// `s` ending at `x1`.
fn right(f: &mut Frame, x1: i16, y: i16, s: &str, c: u8, scale: u8) {
    let w = text_width(s) as i16 * i16::from(scale.max(1));
    f.text_scaled(x1 - w, y, s, c, scale);
}

/// Text with a dark outline all round, so it reads over sky, snow, lamp
/// posts and wall stripes alike (cheaper in code than backing bars, and
/// it hides less of the picture).
fn inked(f: &mut Frame, x: i16, y: i16, s: &str, c: u8, scale: u8) {
    // The eight neighbours; the middle one is covered by the text itself.
    for d in (0..9).filter(|&d| d != 4) {
        f.text_scaled(x + d % 3 - 1, y + d / 3 - 1, s, INK, scale);
    }
    f.text_scaled(x, y, s, c, scale);
}

fn inked_centre(f: &mut Frame, cx: i16, y: i16, s: &str, c: u8, scale: u8) {
    let w = text_width(s) as i16 * i16::from(scale.max(1));
    inked(f, cx - w / 2, y, s, c, scale);
}

fn inked_right(f: &mut Frame, x1: i16, y: i16, s: &str, c: u8, scale: u8) {
    let w = text_width(s) as i16 * i16::from(scale.max(1));
    inked(f, x1 - w, y, s, c, scale);
}

/// The bottom row's gauges lean forwards: a parallelogram, each row
/// one pixel further right than the row below it, counted from the row
/// `FOOT` so a gauge's frame, its fill and its marks line up.
const FOOT: i16 = 116;

/// A slanted box `w` wide and `h` high from (x, y) (its bottom-left at
/// [`FOOT`] has no shift; rows above it move right).
fn slant(f: &mut Frame, x: i16, y: i16, w: i16, h: i16, c: u8) {
    if w <= 0 {
        return;
    }
    for row in y..y + h {
        f.rect(x + FOOT - row, row, w as u16, 1, c);
    }
}

fn panel(f: &mut Frame, b: (i16, i16, u16, u16)) {
    f.rect(b.0, b.1, b.2, b.3, PANEL);
    f.outline(b.0, b.1, b.2, b.3, PANEL_LIGHT);
}

/// One menu line: a label, and a value with arrows when it has one.
fn menu_line(f: &mut Frame, x0: i16, x1: i16, y: i16, label: &str, value: Option<&str>, on: bool) {
    if on {
        f.rect(x0 - 3, y - 2, (x1 - x0 + 6) as u16, 9, PANEL_LIGHT);
        f.text(x0 - 2, y, ">", SEL);
    }
    let c = if on { SEL } else { TEXT };
    f.text(x0 + 4, y, label, c);
    if let Some(v) = value {
        let mut s = Line::new();
        s.push("< ").push(v).push(" >");
        right(f, x1, y, s.as_str(), if on { SEL } else { TEXT_DIM }, 1);
    }
}

fn ordinal(n: u8) -> &'static str {
    match n {
        1 => "ST",
        2 => "ND",
        3 => "RD",
        _ => "TH",
    }
}

// ---- The screens --------------------------------------------------------------------

pub fn draw(app: &App, f: &mut Frame) {
    match app.scene {
        Scene::Title => title(app, f),
        Scene::Race => {
            if app.results() {
                results(app, f);
            } else {
                hud(app, f);
                if let Some(sel) = app.pause {
                    pause(app, sel, f);
                }
            }
        }
    }
}

/// The title: a column on the left (the name, the menu's page, the
/// session's best lap) over the backdrop. The column is the same from
/// picture to picture except for the small cue, so only the backdrop
/// right of it is sent.
fn title(app: &App, f: &mut Frame) {
    let w = COL_W as u16;
    f.rect(0, 0, w - 1, 120, PANEL);
    f.vline(COL_W - 1, 0, 120, PANEL_LIGHT);
    // The name, twice the size, with a shadow; an accent stripe under it.
    f.text_scaled(7, 5, crate::NAME, INK, 2);
    f.text_scaled(6, 4, crate::NAME, TEXT, 2);
    f.rect(6, 16, 60, 2, ACCENT);
    f.rect(6, 18, 60, 1, INK);
    let options = app.page == Page::Options;
    let head = if options { "OPTIONS" } else { "HOVER RACING" };
    f.text(6, 21, head, if options { ACCENT } else { TEXT_DIM });

    let o = &app.opts;
    let tr = &TRACKS[usize::from(o.track) % TRACKS.len()];
    let main: [(&str, Option<&str>); 6] = [
        ("PLAY", None),
        ("TRACK", Some(tr.name)),
        ("CLASS", Some(o.class.name())),
        ("MODE", Some(o.mode.name())),
        ("OPTIONS", None),
        ("LEAVE", None),
    ];
    let opts: [(&str, Option<&str>); 9] = [
        ("DETAIL", Some(o.detail.name())),
        ("RATE", Some(if o.fast { "60 FPS" } else { "30 FPS" })),
        ("VIEW", Some(o.view.name())),
        ("CATCH-UP", Some(o.catchup.name())),
        ("BACKDROP", Some(o.backdrop.name())),
        ("SPEED FX", Some(o.fx.name())),
        ("MAP", Some(if o.map { "ON" } else { "OFF" })),
        ("AUDIO", Some(o.audio.name())),
        ("BACK", None),
    ];
    let lines: &[(&str, Option<&str>)] = if options { &opts } else { &main };
    // The cue slides out and back, a pixel every four pictures.
    let cue = [0, 1, 2, 1][(app.frames / 4 % 4) as usize];
    // A row: the label over the value, or the label alone in the middle.
    let (top, pitch) = (app.page.top(), app.page.pitch());
    let alone = (pitch - 5) / 2;
    for (k, (label, value)) in lines.iter().enumerate() {
        let y = top + k as i16 * pitch;
        let on = k == usize::from(app.sel);
        if on {
            f.rect(1, y, w - 3, pitch as u16 - 1, PANEL_LIGHT);
            f.rect(1, y, 2, pitch as u16 - 1, SEL);
            f.text(
                4 + cue,
                y + if value.is_some() { 1 } else { alone },
                ">",
                SEL,
            );
        }
        let c = if on { SEL } else { TEXT };
        match value {
            Some(v) => {
                f.text(10, y + 1, label, c);
                let mut s = Line::new();
                if on {
                    s.push("< ").push(v).push(" >");
                } else {
                    s.push(v);
                }
                right(
                    f,
                    COL_W - 5,
                    y + pitch - 6,
                    s.as_str(),
                    if on { SEL } else { TEXT_DIM },
                    1,
                );
            }
            None => {
                f.text(10, y + alone, label, c);
            }
        }
    }
    // The options' last rows stand where the best lap is.
    if options {
        return;
    }
    let best = app.session_best(o.track, o.class);
    let mut s = Line::new();
    s.push("BEST ");
    if best > 0 {
        s.time(best);
    } else {
        s.push("-:--.-");
    }
    f.rect(6, 109, 60, 1, PANEL_LIGHT);
    f.text(6, 112, s.as_str(), if best > 0 { GOLD } else { TEXT_DIM });
}

/// The carve's heat, low in the middle: three marks that light up in the
/// step's colour, the next one filling as the heat grows; during a
/// sling, the step it pays. Nothing when neither.
/// With SPEED FX, a sling's lit marks empty as its push runs out.
fn carve_marks(f: &mut Frame, sh: &Ship, tick: u32, nose: bool, fx: SpeedFx) {
    if fx != SpeedFx::Off {
        chain_marks(f, sh, tick, nose);
        return;
    }
    if sh.carve == 0 && sh.sling == 0 {
        return;
    }
    let (heat, step) = if sh.carve != 0 {
        (sh.heat, heat_step(sh.heat))
    } else {
        (0, sh.sling_step)
    };
    let lit = SPARK[usize::from(step.min(3))];
    // The top step blinks (white and dark), so 2 and 3 differ at a glance.
    let lit = if step >= 3 && (tick >> 3) & 1 != 0 {
        PANEL_LIGHT
    } else {
        lit
    };
    let steps = [0, HEAT_1, HEAT_2, HEAT_3];
    slant(f, 63, 111, 30, 6, INK);
    for k in 0..3usize {
        let x = 64 + 10 * k as i16;
        slant(f, x, 112, 8, 4, PANEL_LIGHT);
        if usize::from(step) > k {
            slant(f, x, 112, 8, 4, lit);
        } else if sh.carve != 0 && usize::from(step) == k {
            let part = (heat - steps[k]) * 8 / (steps[k + 1] - steps[k]);
            slant(f, x, 112, part.min(8) as i16, 4, TEXT_DIM);
        }
    }
    // From the nose the ship is not in the picture: two small sparks rise
    // from the bottom edge beside the marks instead, 3, 6 and 10 pixels
    // high by the step (a pixel of dust below the first), flickering.
    if nose && sh.carve != 0 {
        let c = SPARK[usize::from(step.min(3))];
        let tall = [1i16, 3, 6, 10][usize::from(step.min(3))] + (tick & 1) as i16;
        for (x0, way) in [(60i16, -1i16), (99, 1)] {
            for k in 0..tall {
                f.rect(x0 + way * (k / 3), 119 - k, 2, 1, c);
            }
        }
    }
}

/// SPEED FX's carve marks: the three heat steps, lit in the colour of
/// the chain level a let-go now would reach (during a sling the steps add
/// to its level), the next one filling as the heat grows. During a sling
/// without a carve, its level ("X3") in its colour; the time it has left
/// is the edge's fuse ([`fuse`]). From the nose two sparks rise beside
/// the marks while carving.
fn chain_marks(f: &mut Frame, sh: &Ship, tick: u32, nose: bool) {
    if sh.carve == 0 {
        if sh.sling > 0 && sh.chain > 0 {
            let mut s = Line::new();
            s.push("X").num(u32::from(sh.chain), 1);
            inked_centre(f, 80, 110, s.as_str(), chain_colour(sh.chain, tick), 1);
        }
        return;
    }
    let step = heat_step(sh.heat);
    let reach = if step == 0 {
        0
    } else if sh.sling > 0 {
        (sh.chain.max(sh.sling_step) + step).min(CHAIN_MAX)
    } else {
        step
    };
    let lit = chain_colour(reach, tick);
    let steps = [0, HEAT_1, HEAT_2, HEAT_3];
    slant(f, 63, 111, 30, 6, INK);
    for k in 0..3usize {
        let x = 64 + 10 * k as i16;
        slant(f, x, 112, 8, 4, PANEL_LIGHT);
        if usize::from(step) > k {
            slant(f, x, 112, 8, 4, lit);
        } else if usize::from(step) == k {
            let part = (sh.heat - steps[k]) * 8 / (steps[k + 1] - steps[k]);
            slant(f, x, 112, part.min(8) as i16, 4, TEXT_DIM);
        }
    }
    // A running sling: its level above the marks, the one a let-go
    // reaches beside it.
    if sh.sling > 0 && sh.chain > 0 {
        let mut s = Line::new();
        s.push("X").num(u32::from(sh.chain), 1);
        if reach > sh.chain {
            s.push(">").num(u32::from(reach), 1);
        }
        inked_centre(f, 80, 103, s.as_str(), chain_colour(sh.chain, tick), 1);
    }
    if nose {
        let c = SPARK[usize::from(step.min(3))];
        let tall = [1i16, 3, 6, 10][usize::from(step.min(3))] + (tick & 1) as i16;
        for (x0, way) in [(60i16, -1i16), (99, 1)] {
            for k in 0..tall {
                f.rect(x0 + way * (k / 3), 119 - k, 2, 1, c);
            }
        }
    }
}

/// SPEED FX's fuse: the screen's edge lit in `c` from the middle of the
/// bottom, up both sides and along the top to its middle; `n` of the 276
/// pixels a side (all of it: the push just started).
fn fuse(f: &mut Frame, n: i32, c: u8, thick: i16) {
    let t = thick.max(1);
    let b = n.clamp(0, 80);
    let s = (n - 80).clamp(0, 116);
    let u = (n - 196).clamp(0, 80);
    let w = W as i16;
    if b > 0 {
        f.rect(80 - b as i16, 120 - t, (2 * b) as u16, t as u16, c);
    }
    if s > 0 {
        f.rect(0, 120 - t - s as i16, t as u16, s as u16, c);
        f.rect(w - t, 120 - t - s as i16, t as u16, s as u16, c);
    }
    if u > 0 {
        f.rect(0, 0, u as u16, t as u16, c);
        f.rect(w - u as i16, 0, u as u16, t as u16, c);
    }
}

/// SPEED FX's streaks past the screen's edges, from the far end of the
/// road outwards. They start faint, few and short at 3/4 of the class's
/// top speed (`r`, 1/1024 of it), a handful at the top itself, and
/// grow in number, length and brightness all the way past it (a pad's
/// push, a sling's chain); on a push, half take its colour (`hot`). New
/// ones every tick.
fn speed_lines(f: &mut Frame, r: i32, hot: Option<u8>, fx: SpeedFx, tick: u32) {
    if r < 768 {
        return;
    }
    let n = if r <= 1024 {
        // (r - 768) / 64, not * 4 / 256: the chip's compiler fails on
        // the constant -3072 the second folds to.
        1 + (r - 768) / 64
    } else {
        (5 + (r - 1024) * 25 / 836).min(30)
    };
    let n = fx.of(n);
    let p = (r - 768).min(1100);
    let base = if r < 900 {
        PANEL_LIGHT
    } else if r < 1100 {
        TEXT_DIM
    } else {
        TEXT
    };
    for k in 0..n as u32 {
        let h = hash(tick, k);
        let a = (h & 0xFFFF) as u16;
        let (dx, dy) = (cos(a), sin(a));
        let r0 = 58 - p * 14 / 1100 + ((h >> 16) & 15) as i32;
        let len = 3 + p * 11 / 1100 + ((h >> 20) & 3) as i32;
        let c = match hot {
            Some(c) if k & 1 == 0 => c,
            _ => base,
        };
        for t in r0..r0 + len {
            // Wider than high, like the screen; the road's far end is a
            // little above the middle.
            let x = 80 + ((dx * t * 4 / 3) >> 14);
            let y = 52 + ((dy * t) >> 14);
            f.pixel(x as i16, y as i16, c);
        }
    }
}

/// SPEED FX's speed gauge under the number, slanted like the shield's:
/// up to the class's top speed two thirds of it (the mark), the last
/// third for twice the top; past the top it takes the push's colour
/// (`over`: a pad's, a sling chain's).
fn speed_bar(f: &mut Frame, r: i32, over: u8) {
    const X: i16 = 102;
    const LEN: i32 = 48;
    const TOP: i32 = 32;
    let w = if r <= 1024 {
        r.max(0) * TOP / 1024
    } else {
        (TOP + (r - 1024) * (LEN - TOP) / 1024).min(LEN)
    };
    slant(f, X, 111, LEN as i16 + 2, 6, INK);
    slant(f, X + 1, 112, w.min(TOP) as i16, 4, TEXT);
    if w > TOP {
        slant(f, X + 1 + TOP as i16, 112, (w - TOP) as i16, 4, over);
    }
    slant(f, X + 1 + TOP as i16, 110, 1, 8, PANEL_LIGHT);
}

/// The race's numbers: place, lap and time, shield, speed.
fn hud(app: &App, f: &mut Frame) {
    let race = &app.race;
    let sh = &race.ships[0];
    let fx = app.opts.fx;
    let (vs, _) = sh.v_track();
    let r = (i64::from(vs.max(0)) * 1024 / i64::from(race.class.top().max(1))).min(2048) as i32;
    let hot = sh.boost > 0 || sh.sling > 0;
    // A push's colour: a sling chain's level, else a pad's.
    let push = if sh.sling > 0 {
        Some(chain_colour(sh.chain.max(1), race.tick))
    } else if sh.boost > 0 {
        Some(BOOST_UI)
    } else {
        None
    };
    if fx != SpeedFx::Off && !app.still() && race.phase == Phase::Run {
        speed_lines(f, r, push, fx, race.tick);
    }
    if fx != SpeedFx::Off {
        // The fuse: the push's time left burning down the edge, from the
        // top to the bottom's middle (thicker the longer the chain).
        if sh.sling > 0 {
            let full = i32::from(sh.sling_full.max(1));
            let n = (i32::from(sh.sling) * 276 + full - 1) / full;
            let c = chain_colour(sh.chain.max(1), race.tick);
            fuse(f, n, c, 1 + i16::from(sh.chain.min(6)) / 2);
        } else if sh.boost > 0 {
            let n = i32::from(sh.boost) * 276 / i32::from(BOOST_TICKS);
            fuse(f, n, BOOST_UI, 1);
        }
    }
    // The edge flash as a push starts or a chain grows: a thick frame
    // that thins out, then blinks.
    if app.flash > 0 && (app.flash > FLASH_TICKS / 3 || app.flash & 2 != 0) {
        let c = app.flash_c;
        let t = (1 + i16::from(app.flash) * 5 / i16::from(FLASH_TICKS)).min(5);
        fuse(f, 276, c, t);
        // The first ticks also a white inner line.
        if app.flash > FLASH_TICKS - 4 {
            let w = W as i16;
            f.rect(t, t, (w - 2 * t) as u16, 1, TEXT);
            f.rect(t, 119 - t, (w - 2 * t) as u16, 1, TEXT);
            f.rect(t, t, 1, (120 - 2 * t) as u16, TEXT);
            f.rect(w - 1 - t, t, 1, (120 - 2 * t) as u16, TEXT);
        }
    }
    // Place, big, top left (a race only).
    if race.mode == Mode::Race {
        let place = race.place(0);
        let mut s = Line::new();
        s.num(u32::from(place), 1);
        inked(f, 3, 3, s.as_str(), place_colour(place), 3);
        let mut s = Line::new();
        s.push(ordinal(place)).push("/").num(u32::from(race.n), 1);
        inked(
            f,
            4 + text_width(Line::new().num(u32::from(place), 1).as_str()) as i16 * 3,
            3,
            s.as_str(),
            TEXT,
            1,
        );
    }
    // Lap and time, top right.
    let lap = sh.lap.clamp(1, LAPS) as u32;
    let mut s = Line::new();
    if sh.finished() {
        s.push("FINISHED");
    } else if sh.lap == LAPS {
        s.push("FINAL LAP");
    } else {
        s.push("LAP ").num(lap, 1).push("/").num(LAPS as u32, 1);
    }
    inked_right(f, W as i16 - 3, 3, s.as_str(), TEXT, 1);
    let now = if sh.finished() {
        sh.finish
    } else {
        race.clock()
    };
    let mut s = Line::new();
    s.time(now);
    inked_right(f, W as i16 - 3, 10, s.as_str(), TEXT, 1);
    if sh.best > 0 {
        let mut s = Line::new();
        s.push("BEST ").time(sh.best);
        inked_right(f, W as i16 - 3, 17, s.as_str(), TEXT_DIM, 1);
    }
    // Shield, bottom left.
    let full = 44i32;
    let w = i32::from(sh.shield.max(0)) * full / i32::from(SHIELD_MAX);
    let low = sh.limp || sh.shield < 300;
    slant(f, 3, 111, full as i16 + 2, 6, INK);
    slant(
        f,
        4,
        112,
        w as i16,
        4,
        if low { SHIELD_LOW } else { SHIELD },
    );
    if sh.limp && app.frames & 8 != 0 {
        inked(f, 3, 103, "LIMP", SHIELD_LOW, 1);
    } else {
        inked(f, 3, 103, "SHIELD", TEXT_DIM, 1);
    }
    // Speed, bottom right (km/h); with SPEED FX its gauge below it.
    let gauge = fx != SpeedFx::Off;
    if gauge {
        speed_bar(f, r, push.unwrap_or(BOOST_UI));
    }
    let kmh = (i64::from(vs.max(0)) * 60 * 36 / (i64::from(FM) * 10)) as u32;
    let mut s = Line::new();
    s.num(kmh, 1);
    let c = match push {
        Some(c) if fx != SpeedFx::Off => c,
        _ if hot => BOOST_UI,
        _ => TEXT,
    };
    let y = if gauge { 99 } else { 105 };
    inked_right(f, W as i16 - 22, y, s.as_str(), c, 2);
    inked_right(f, W as i16 - 3, y + 5, "KMH", TEXT_DIM, 1);
    carve_marks(f, sh, race.tick, app.opts.view == ViewKind::Nose, fx);
    dive_gauge(f, app);
    if app.opts.map {
        map(f, race);
    }

    // The count, the notes.
    if let Some(n) = count_shown(race) {
        let mut s = Line::new();
        if n == 0 {
            s.push("GO!");
        } else {
            s.num(n, 1);
        }
        // SPEED FX: each number (and the GO) pops in larger and settles
        // in four ticks, round the same middle (font 5 pixels high).
        let t = app.body.count_t;
        let k: u8 = match (fx, t) {
            (SpeedFx::Full, 0..=1) => 6,
            (SpeedFx::Full, 2..=3) | (SpeedFx::Light, 0..=1) => 5,
            _ => 4,
        };
        inked_centre(
            f,
            80,
            46 - 5 * i16::from(k) / 2,
            s.as_str(),
            if n == 0 { BOOST_UI } else { TEXT },
            k,
        );
    } else if race.phase == Phase::Done && race.after < RESULTS_AFTER {
        let place = race.place(0);
        let mut s = Line::new();
        if race.mode == Mode::Race {
            s.num(u32::from(place), 1)
                .push(ordinal(place))
                .push(" PLACE");
        } else {
            s.push("FINISHED");
        }
        inked_centre(f, 80, 40, s.as_str(), place_colour(place), 2);
    } else if app.note_t < 90 {
        let mut s = Line::new();
        let c = match app.note {
            Note::Lap(lap, t) => {
                s.push("LAP ")
                    .num((lap - 1).max(1) as u32, 1)
                    .push("  ")
                    .time(t);
                TEXT
            }
            Note::Final(t) => {
                s.push("FINAL LAP  ").time(t);
                SEL
            }
            Note::Boost if app.note_t < 40 => {
                s.push("BOOST");
                BOOST_UI
            }
            Note::Out if app.note_t < 60 => {
                s.push("OUT");
                SHIELD_LOW
            }
            Note::Dive(grade, step, metres) if app.note_t < 60 => {
                let (t, bonus, c) = match grade {
                    DIVE_PERFECT => ("PERFECT DIVE", "  +50%", GOLD),
                    DIVE_GOOD => ("GOOD DIVE", "  +25%", SEL),
                    _ => ("DIVE", "", VIOLET),
                };
                s.push(t);
                // The charge under it, and the bonus.
                let mut a = Line::new();
                a.num(u32::from(metres), 1).push(" M").push(bonus);
                inked_centre(
                    f,
                    80,
                    38,
                    a.as_str(),
                    if step >= 3 { GOLD } else { TEXT },
                    1,
                );
                c
            }
            _ => TEXT,
        };
        if !s.as_str().is_empty() {
            inked_centre(f, 80, 30, s.as_str(), c, 1);
        }
    }
}

/// The dive gauge, right of the ship while a dive can pay: the ticks to
/// the ground if the dive is let go now, falling to the bottom, past
/// a cyan GOOD band onto a gold PERFECT one; the flight's height above
/// it, the charge right of its top while diving; beside the marker what
/// to do (hold L and R, let go, no road). A charge kept on the road
/// shows a blinking LET GO with the charge instead.
const GAUGE_X: i16 = 112;
const GAUGE_Y: i16 = 44;
const GAUGE_H: i16 = 48;
/// Ticks the gauge's top stands for.
const GAUGE_TICKS: i16 = 40;

fn dive_gauge(f: &mut Frame, app: &App) {
    let sh = &app.race.ships[0];
    let t = app.race.tick;
    // The charge, under the gauge's place: growing while the dive is
    // held, kept on the road until the let-go (blinking LET GO).
    let charge = |f: &mut Frame, x: i16, y: i16| {
        let mut s = Line::new();
        s.push("+").num((sh.charge / FM) as u32, 1).push(" M");
        inked(f, x, y, s.as_str(), VIOLET, 1);
    };
    if sh.hold > 0 {
        let c = if t & 4 != 0 { TEXT } else { VIOLET };
        inked(f, GAUGE_X - 2, GAUGE_Y + GAUGE_H / 2 - 4, "LET GO", c, 1);
        charge(f, GAUGE_X - 2, GAUGE_Y + GAUGE_H / 2 + 4);
        return;
    }
    let Some(l) = app.cues.land else {
        return;
    };
    if sh.dove > 0 {
        return;
    }
    // While diving, right of the gauge's top (the LET GO label stays
    // in its bottom quarter).
    if sh.diving() {
        charge(f, GAUGE_X + 7, GAUGE_Y);
    }
    let bottom = GAUGE_Y + GAUGE_H;
    let y_of = |k: i16| bottom - k.min(GAUGE_TICKS) * GAUGE_H / GAUGE_TICKS;
    f.rect(GAUGE_X - 1, GAUGE_Y - 1, 6, (GAUGE_H + 2) as u16, INK);
    f.rect(GAUGE_X, GAUGE_Y, 4, GAUGE_H as u16, PANEL);
    // The windows: a let-go `k - 1` ticks before touchdown.
    let good = y_of(i16::from(DIVE_PAY[1]) + 1);
    let best = y_of(i16::from(DIVE_PAY[0]) + 1);
    f.rect(GAUGE_X, good, 4, (best - good) as u16, SEL);
    f.rect(GAUGE_X, best, 4, (bottom - best) as u16, GOLD);
    let hold = l.hold_pays(sh);
    let c = cue_colour(&l, hold == Some(true), t);
    let y = y_of(i16::from(l.k)).clamp(GAUGE_Y, bottom - 1);
    f.rect(GAUGE_X - 3, y - 1, 10, 3, INK);
    f.rect(GAUGE_X - 2, y, 8, 1, c);
    // The height, over the gauge.
    let mut s = Line::new();
    s.num(((sh.h - HOVER).max(0) / FM) as u32, 1).push(" M");
    inked(f, GAUGE_X - 2, GAUGE_Y - 8, s.as_str(), TEXT_DIM, 1);
    let what = if !l.road {
        Some(("NO ROAD", c))
    } else if hold.is_none() {
        // Too close to the ground for a dive to be held long enough.
        None
    } else if !sh.diving() {
        (sh.dive == 0).then_some(("L+R", TEXT_DIM))
    } else if hold == Some(false) {
        // A young dive: only holding on can still pay.
        Some(("HOLD", VIOLET))
    } else {
        match l.grade() {
            DIVE_PERFECT => Some(("LET GO!", c)),
            DIVE_GOOD => Some(("LET GO", c)),
            _ => None,
        }
    };
    if let Some((w, c)) = what {
        inked(f, GAUGE_X + 7, (y - 3).clamp(GAUGE_Y, bottom - 6), w, c, 1);
    }
}

/// The map's top left corner: left, under the place.
const MAP_X: i16 = 4;
const MAP_Y: i16 = 26;
/// Segments a stroke of the map's line spans.
const MAP_STEP: usize = 2;

/// A line from (`x0`, `y0`) to (`x1`, `y1`), both ends drawn.
fn line(f: &mut Frame, (x0, y0): (i16, i16), (x1, y1): (i16, i16), c: u8) {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let (mut x, mut y, mut e) = (x0, y0, dx + dy);
    loop {
        f.pixel(x, y, c);
        if x == x1 && y == y1 {
            return;
        }
        let e2 = 2 * e;
        if e2 >= dy {
            e += dy;
            x += sx;
        }
        if e2 <= dx {
            e += dx;
            y += sy;
        }
    }
}

/// The map, left under the place: the track's plan seen from above (a
/// light line on a dark shadow), the start line, the rivals as dots in
/// their colours and the player's ship on top, white.
fn map(f: &mut Frame, race: &Race) {
    let tr = race.tr();
    let m = &tr.map;
    let n = tr.n();
    let pt = |k: usize| {
        let (x, y) = m.at(tr.seg(k % n).p);
        (MAP_X + x, MAP_Y + y)
    };
    for (d, c) in [(1, INK), (0, TEXT_DIM)] {
        let mut k = 0;
        while k < n {
            let (a, b) = (pt(k), pt(k + MAP_STEP));
            line(f, (a.0 + d, a.1 + d), (b.0 + d, b.1 + d), c);
            k += MAP_STEP;
        }
    }
    // The start: a small chequer.
    let (x, y) = pt(0);
    f.rect(x - 1, y - 1, 2, 2, TEXT);
    f.rect(x, y - 1, 1, 1, INK);
    f.rect(x - 1, y, 1, 1, INK);
    let dot = |sh: &Ship| {
        let (x, y) = m.at(tr.at(sh.s).p);
        (MAP_X + x, MAP_Y + y)
    };
    for i in (1..usize::from(race.n)).rev() {
        let (x, y) = dot(&race.ships[i]);
        f.rect(x - 1, y - 1, 3, 3, INK);
        f.pixel(x, y, body(i as u8));
    }
    let (x, y) = dot(&race.ships[0]);
    f.rect(x - 2, y - 2, 5, 5, INK);
    f.rect(x - 1, y - 1, 3, 3, TEXT);
}

fn pause(app: &App, sel: u8, f: &mut Frame) {
    panel(f, PAUSE_BOX);
    centre(f, 80, PAUSE_BOX.1 + 5, "PAUSED", TEXT, 1);
    let (x0, x1) = (PAUSE_BOX.0 + 6, PAUSE_BOX.0 + PAUSE_BOX.2 as i16 - 6);
    let o = &app.opts;
    let lines: [(&str, Option<&str>); PAUSE_LINES as usize] = [
        ("RESUME", None),
        ("DETAIL", Some(o.detail.name())),
        ("RATE", Some(if o.fast { "60" } else { "30" })),
        ("VIEW", Some(o.view.name())),
        ("SPEED FX", Some(o.fx.name())),
        ("MAP", Some(if o.map { "ON" } else { "OFF" })),
        ("RESTART", None),
        ("TITLE", None),
        ("LEAVE", None),
    ];
    for (k, (label, value)) in lines.iter().enumerate() {
        let y = PAUSE_Y + k as i16 * LINE;
        menu_line(f, x0, x1, y, label, *value, k == usize::from(sel));
    }
}

fn results(app: &App, f: &mut Frame) {
    let race: &Race = &app.race;
    let sh = &race.ships[0];
    panel(f, END_BOX);
    let mut s = Line::new();
    let place = race.place(0);
    if race.mode == Mode::Race {
        s.num(u32::from(place), 1)
            .push(ordinal(place))
            .push(" PLACE");
    } else {
        s.push("TIME TRIAL");
    }
    centre(f, 80, END_BOX.1 + 4, s.as_str(), place_colour(place), 2);
    let top = END_BOX.1 + 18;
    if race.mode == Mode::Race {
        for (k, &i) in race.order.iter().take(usize::from(race.n)).enumerate() {
            let y = top + k as i16 * 8;
            let o = &race.ships[usize::from(i)];
            let me = i == 0;
            let c = if me { SEL } else { TEXT };
            let mut s = Line::new();
            s.num(k as u32 + 1, 1);
            f.text(END_BOX.0 + 6, y, s.as_str(), place_colour(k as u8 + 1));
            let name = ENTRANTS[usize::from(i) % ENTRANTS.len()].name;
            f.text(END_BOX.0 + 16, y, name, c);
            let mut s = Line::new();
            if o.finished() {
                s.time(o.finish);
            } else {
                s.push("RACING");
            }
            right(
                f,
                END_BOX.0 + END_BOX.2 as i16 - 6,
                y,
                s.as_str(),
                if o.finished() { c } else { TEXT_DIM },
                1,
            );
        }
    } else {
        let mut s = Line::new();
        s.push("TOTAL  ").time(sh.finish);
        centre(f, 80, top + 8, s.as_str(), TEXT, 1);
        let mut s = Line::new();
        s.push("BEST LAP  ").time(sh.best);
        centre(f, 80, top + 20, s.as_str(), SEL, 1);
        let best = app.session_best(race.track, race.class);
        let mut s = Line::new();
        s.push("SESSION BEST  ").time(best);
        centre(f, 80, top + 32, s.as_str(), TEXT_DIM, 1);
    }
    let (x0, x1) = (END_BOX.0 + 30, END_BOX.0 + END_BOX.2 as i16 - 30);
    menu_line(f, x0, x1, END_Y, "AGAIN", None, app.end_sel == 0);
    menu_line(f, x0, x1, END_Y + LINE, "TITLE", None, app.end_sel == 1);
    let _ = END_LINES;
}
