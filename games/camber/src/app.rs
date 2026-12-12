//! The screens (title, race, pause, results), the menus and the controls.
//!
//! Time: the race moves in ticks of 1/60 s; each call runs as many ticks
//! as the time since the last call holds (at most [`MAX_TICKS`]), so 30
//! and 60 frames a second play the same.

use game_kit::{Frame, Touch, button};

use crate::art;
use crate::bank::{
    S_BACK, S_COUNT, S_DIVE_EARLY, S_DIVE_GOOD, S_DIVE_LATE, S_DIVE_PERFECT, S_EXPLODE, S_FENCE,
    S_FINAL, S_FINISH, S_GO, S_LAND, S_LAP, S_MOVE, S_OK, S_RESPAWN, S_SCRAPE, S_WALL,
    boost_sounds, sling_sounds,
};
use crate::hud;
use crate::poly::Stats;
use crate::race::{
    COUNT, Carve, CatchUp, Class, Ctl, DIVE_GOOD, DIVE_LATE, DIVE_PERFECT, Ev, Mode, Phase, Race,
};
use crate::scene::{
    self, Body, Cam, Cues, Detail, RING_TICKS, SPIN_TICKS, SpeedFx, ViewKind, WOB_FINISH,
};
use crate::track::FM;
use crate::track::TRACKS;
use crate::tv::{self, Tv};

/// One tick, in microseconds.
pub const TICK_US: u32 = 16_667;
/// At most this many ticks in one call.
pub const MAX_TICKS: u32 = 6;
/// A stick pushed less than this counts as let go.
pub const DEAD_ZONE: i32 = 6_000;
/// A finger below this line (the bottom sixth) is in the carve strip.
pub const TOUCH_STRIP: i16 = 100;
/// Ticks after the player's finish before the results show.
pub const RESULTS_AFTER: u32 = 150;
/// Ticks of SPEED FX's edge flash when a boost or a sling starts (or a
/// sling's chain grows).
pub const FLASH_TICKS: u8 = 22;

// ---- Layout shared by drawing and touch ------------------------------------

pub const LINE: i16 = 9;
/// The title's column on the left: its width, and its rows (one line of
/// the menu each, the label over the value).
pub const COL_W: i16 = 72;
pub const ROWS_Y: i16 = 30;
pub const ROW: i16 = 13;
/// The OPTIONS page's rows: closer and higher, so its nine fit.
pub const OPT_ROWS_Y: i16 = 27;
pub const OPT_ROW: i16 = 10;
/// Rows on the title's two pages.
pub const MAIN_LINES: u8 = 6;
pub const OPT_LINES: u8 = 9;
/// Sounds one call can queue for [`crate::sfx`] (more are dropped).
pub const SOUNDS: usize = 8;
pub const PAUSE_BOX: (i16, i16, u16, u16) = (24, 12, 112, 96);
pub const PAUSE_Y: i16 = 26;
pub const PAUSE_LINES: u8 = 9;
pub const END_BOX: (i16, i16, u16, u16) = (10, 8, 140, 104);
pub const END_Y: i16 = 92;
pub const END_LINES: u8 = 2;

/// The title's row on `page` a touch at (`x`, `y`) is on (only inside
/// the column).
pub fn row_at(x: i16, y: i16, page: Page) -> Option<u8> {
    let k = (y - page.top()).div_euclid(page.pitch());
    (x < COL_W && (0..i16::from(page.lines())).contains(&k)).then_some(k as u8)
}

/// The menu line a touch at `y` is on.
pub fn line_at(y: i16, top: i16, lines: u8) -> Option<u8> {
    let k = (y - top + 2).div_euclid(LINE);
    (0..i16::from(lines)).contains(&k).then_some(k as u8)
}

// ---- Input ------------------------------------------------------------------

/// Everything the game reads in one call (player 1 and the touch screen).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub held: u32,
    pub pressed: u32,
    pub stick: (i16, i16),
    /// Left and right trigger, 0..=1023.
    pub trig: (u16, u16),
    pub touch: Option<Touch>,
    pub delta_us: u32,
}

impl Keys {
    fn tap(&self) -> Option<(i16, i16)> {
        self.touch.filter(|t| t.started).map(|t| (t.x, t.y))
    }
}

// ---- Settings -----------------------------------------------------------------

/// The player's choices (all of them can be changed on the title; detail,
/// rate and view also in the pause menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opts {
    pub track: u8,
    pub class: Class,
    pub mode: Mode,
    pub detail: Detail,
    /// 60 frames a second (otherwise 30).
    pub fast: bool,
    pub view: ViewKind,
    /// The rivals' catch-up in a race ([`Race::pace_of`]); LIGHT unless
    /// the player picks OFF.
    pub catchup: CatchUp,
    /// What moves behind the title's menu (RACE unless the player picks
    /// SHIP).
    pub backdrop: Backdrop,
    /// How strongly the speed shows ([`SpeedFx`]; FULL unless the
    /// player picks less).
    pub fx: SpeedFx,
    /// The track's map in the race (ON unless the player picks OFF).
    pub map: bool,
    /// What is heard ([`Audio`]; ALL unless the player picks less).
    pub audio: Audio,
}

/// What the game lets be heard (the OPTIONS page's AUDIO line).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audio {
    /// The effects, the engine and the music.
    All,
    /// The effects and the engine, no music.
    Fx,
    /// The music alone.
    Music,
    Off,
}

impl Audio {
    pub const ALL: [Audio; 4] = [Audio::All, Audio::Fx, Audio::Music, Audio::Off];

    pub fn name(self) -> &'static str {
        match self {
            Audio::All => "ALL",
            Audio::Fx => "FX",
            Audio::Music => "MUSIC",
            Audio::Off => "OFF",
        }
    }

    /// Whether the effects and the engine are heard.
    pub fn fx(self) -> bool {
        matches!(self, Audio::All | Audio::Fx)
    }

    /// Whether the music is heard.
    pub fn music(self) -> bool {
        matches!(self, Audio::All | Audio::Music)
    }
}

/// Something for the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    Start,
    Lap { lap: i16, time: u32 },
    Finish { place: u8, time: u32 },
    Fell,
    Pause,
    Resume,
    Leave,
}

/// The title's two pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// PLAY, TRACK, CLASS, MODE, OPTIONS, LEAVE.
    Main,
    /// DETAIL, RATE, VIEW, CATCH-UP, BACKDROP, SPEED FX, MAP, AUDIO,
    /// BACK.
    Options,
}

impl Page {
    pub fn lines(self) -> u8 {
        match self {
            Page::Main => MAIN_LINES,
            Page::Options => OPT_LINES,
        }
    }

    /// The top of the page's first row.
    pub fn top(self) -> i16 {
        match self {
            Page::Main => ROWS_Y,
            Page::Options => OPT_ROWS_Y,
        }
    }

    /// The height of one of the page's rows.
    pub fn pitch(self) -> i16 {
        match self {
            Page::Main => ROW,
            Page::Options => OPT_ROW,
        }
    }
}

/// What moves behind the title's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    /// A made-up race of the computer's pilots, filmed ([`tv`]).
    Race,
    /// The player's ship alone on the grid, turning ([`tv::stand`]).
    Ship,
}

impl Backdrop {
    pub const ALL: [Backdrop; 2] = [Backdrop::Race, Backdrop::Ship];

    pub fn name(self) -> &'static str {
        match self {
            Backdrop::Race => "RACE",
            Backdrop::Ship => "SHIP",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Title,
    Race,
}

/// A short message in the middle of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    None,
    Lap(i16, u32),
    Final(u32),
    Boost,
    /// Flown out over the fence.
    Out,
    /// A dive's charge paid: its grade ([`crate::race::DIVE_GOOD`] and
    /// so on), the sling's step it paid and the charge in metres (before
    /// the bonus).
    Dive(u8, u8, u8),
}

pub struct App {
    pub opts: Opts,
    pub scene: Scene,
    pub page: Page,
    /// The title's cameras.
    pub tv: Tv,
    pub sel: u8,
    pub pause: Option<u8>,
    pub end_sel: u8,
    pub race: Race,
    pub cam: Cam,
    acc: u32,
    pub note: Note,
    pub note_t: u32,
    /// SPEED FX's edge flash: ticks left and its colour; the player's
    /// sling ticks last tick (a sling starts when they go up).
    pub flash: u8,
    pub flash_c: u8,
    last_sling: u16,
    /// The player's dive cues: the landing ahead, a paid landing's ring.
    pub cues: Cues,
    /// The best lap of this session on each track and class (ticks).
    pub best: [[u32; 3]; 3],
    logs: [Option<Log>; 4],
    /// This call's sounds for [`crate::sfx`]: effect and pitch (1/256
    /// semitones), in the order they happened.
    sounds: [(u8, i16); SOUNDS],
    sounds_n: u8,
    /// Races started so far (a new one restarts the music).
    pub starts: u32,
    /// The player's ship last tick: its ticks in the air, whether that
    /// flight went high, its ticks fallen (for the landing and the
    /// put-back sounds), and ticks before a scrape sounds again.
    last_fly: u8,
    last_high: bool,
    last_fall: u8,
    scrape_t: u8,
    /// SPEED FX: the player's ship's squash, stretch and sway (stepped
    /// with the race, never part of it), and the player's ship's climb
    /// and slip last tick (a touchdown's weight, a wall's side).
    pub body: Body,
    last_vh: i32,
    last_vl: i32,
    /// What the renderer did in the last picture.
    pub stats: Stats,
    /// Ticks run in the last call (for the tests).
    pub ticks: u32,
    pub frames: u32,
}

impl App {
    pub const fn new() -> App {
        App {
            opts: Opts {
                track: 0,
                class: Class::Brisk,
                mode: Mode::Race,
                detail: Detail::High,
                fast: true,
                view: ViewKind::Chase,
                catchup: CatchUp::Light,
                backdrop: Backdrop::Race,
                fx: SpeedFx::Full,
                map: true,
                audio: Audio::All,
            },
            scene: Scene::Title,
            page: Page::Main,
            tv: Tv::new(),
            sel: 0,
            pause: None,
            end_sel: 0,
            race: Race::new(),
            cam: Cam::new(),
            acc: 0,
            note: Note::None,
            note_t: 0,
            flash: 0,
            flash_c: 0,
            last_sling: 0,
            cues: Cues::new(),
            best: [[0; 3]; 3],
            logs: [None; 4],
            sounds: [(0, 0); SOUNDS],
            sounds_n: 0,
            starts: 0,
            last_fly: 0,
            last_high: false,
            last_fall: 0,
            scrape_t: 0,
            body: Body::rest(),
            last_vh: 0,
            last_vl: 0,
            stats: Stats {
                verts: 0,
                projected: 0,
                polys: 0,
                clipped: 0,
                tris: 0,
                rows: 0,
                pixels: 0,
                dropped: 0,
            },
            ticks: 0,
            frames: 0,
        }
    }

    pub fn take_log(&mut self) -> Option<Log> {
        let l = self.logs[0];
        if l.is_some() {
            self.logs.copy_within(1.., 0);
            self.logs[3] = None;
        }
        l
    }

    /// The next of this call's sounds: effect and pitch.
    pub fn take_sound(&mut self) -> Option<(u8, i16)> {
        let n = usize::from(self.sounds_n);
        if n == 0 {
            return None;
        }
        let s = self.sounds[0];
        self.sounds.copy_within(1..n, 0);
        self.sounds_n -= 1;
        Some(s)
    }

    /// Queues effect `n` moved by `pitch` (1/256 semitones).
    fn sound(&mut self, n: u8, pitch: i16) {
        let k = usize::from(self.sounds_n);
        if k < SOUNDS {
            self.sounds[k] = (n, pitch);
            self.sounds_n += 1;
        }
    }

    fn log(&mut self, l: Log) {
        if let Some(s) = self.logs.iter_mut().find(|x| x.is_none()) {
            *s = Some(l);
        }
    }

    /// Nothing moves: a paused race (the title has its backdrop).
    pub fn still(&self) -> bool {
        self.scene == Scene::Race && self.pause.is_some()
    }

    /// The theme the palette must hold.
    pub fn theme(&self) -> u8 {
        match self.scene {
            Scene::Title => self.opts.track,
            Scene::Race => self.race.track,
        }
    }

    pub fn results(&self) -> bool {
        self.race.phase == Phase::Done && self.race.after >= RESULTS_AFTER
    }

    /// One call: read the keys, run the ticks. False: leave the game.
    pub fn update(&mut self, k: &Keys) -> bool {
        self.ticks = 0;
        // Sounds the last call left untaken are stale.
        self.sounds_n = 0;
        let was = (self.scene, self.page, self.sel, self.pause, self.end_sel);
        let (opts, starts) = (self.opts, self.starts);
        let going = match self.scene {
            Scene::Title => self.title(k),
            Scene::Race => self.racing(k),
        };
        // The menus' clicks: in, back, a setting changed, a move.
        let now = (self.scene, self.page, self.sel, self.pause, self.end_sel);
        let back = (was.0 == Scene::Race && now.0 == Scene::Title)
            || (was.1 == Page::Options && now.1 == Page::Main)
            || (was.3.is_some() && now.3.is_none() && self.starts == starts);
        if !going || back {
            self.sound(S_BACK, 0);
        } else if self.starts != starts
            || was.0 != now.0
            || was.1 != now.1
            || was.3.is_some() != now.3.is_some()
        {
            self.sound(S_OK, 0);
        } else if self.opts != opts {
            self.sound(S_OK, 3 * 256);
        } else if was != now {
            self.sound(S_MOVE, 0);
        }
        going
    }

    fn title(&mut self, k: &Keys) -> bool {
        self.backdrop_step(k.delta_us);
        let lines = self.page.lines();
        let mut step = 0i32;
        let mut act = false;
        let p = k.pressed;
        if p & button::UP != 0 {
            self.sel = (self.sel + lines - 1) % lines;
        }
        if p & button::DOWN != 0 {
            self.sel = (self.sel + 1) % lines;
        }
        if p & button::LEFT != 0 {
            step = -1;
        }
        if p & button::RIGHT != 0 {
            step = 1;
        }
        if p & (button::A | button::START) != 0 {
            act = true;
            step = 1;
        }
        if p & button::B != 0 && self.page == Page::Options {
            self.page = Page::Main;
            self.sel = 4;
            return true;
        }
        if let Some(line) = k.tap().and_then(|(x, y)| row_at(x, y, self.page)) {
            self.sel = line;
            act = true;
            step = 1;
        }
        if step == 0 {
            return true;
        }
        let o = &mut self.opts;
        match (self.page, self.sel) {
            (Page::Main, 0) if act => {
                self.start();
                return true;
            }
            (Page::Main, 1) => {
                o.track = (i32::from(o.track) + step).rem_euclid(TRACKS.len() as i32) as u8;
            }
            (Page::Main, 2) => o.class = cycle(&Class::ALL, o.class, step),
            (Page::Main, 3) => o.mode = cycle(&[Mode::Race, Mode::Trial], o.mode, step),
            (Page::Main, 4) if act => {
                self.page = Page::Options;
                self.sel = 0;
            }
            (Page::Main, 5) if act => {
                self.log(Log::Leave);
                return false;
            }
            (Page::Options, 0) => o.detail = cycle(&Detail::ALL, o.detail, step),
            (Page::Options, 1) => o.fast = !o.fast,
            (Page::Options, 2) => o.view = cycle(&ViewKind::ALL, o.view, step),
            (Page::Options, 3) => o.catchup = cycle(&CatchUp::ALL, o.catchup, step),
            (Page::Options, 4) => o.backdrop = cycle(&Backdrop::ALL, o.backdrop, step),
            (Page::Options, 5) => o.fx = cycle(&SpeedFx::ALL, o.fx, step),
            (Page::Options, 6) => o.map = !o.map,
            (Page::Options, 7) => o.audio = cycle(&Audio::ALL, o.audio, step),
            (Page::Options, 8) if act => {
                self.page = Page::Main;
                self.sel = 4;
            }
            _ => {}
        }
        // A new track, class or backdrop: show it at once.
        if !self.shows_opts() {
            self.backdrop_restart();
        }
        true
    }

    /// Whether the backdrop shows the menu's track, class and backdrop
    /// (the SHIP backdrop is the only one with a time trial's one ship).
    fn shows_opts(&self) -> bool {
        let (o, r) = (&self.opts, &self.race);
        r.track == o.track
            && r.class == o.class
            && (r.mode == Mode::Trial) == (o.backdrop == Backdrop::Ship)
    }

    /// The title's backdrop: its ticks for `delta_us` (the same clock as
    /// a race), a new made-up race when the menu's track or class is not
    /// the one shown or the last one is over. Its events are dropped: no
    /// best lap, no log line, no note. [`App::ticks`] stays 0.
    fn backdrop_step(&mut self, delta_us: u32) {
        if !self.tv.live || !self.shows_opts() {
            self.backdrop_restart();
        }
        self.acc = self.acc.saturating_add(delta_us).min(TICK_US * MAX_TICKS);
        while self.acc >= TICK_US {
            self.acc -= TICK_US;
            match self.opts.backdrop {
                Backdrop::Race => {
                    if tv::done(&self.race) {
                        self.backdrop_restart();
                    }
                    self.race.step(None);
                    while self.race.take_ev().is_some() {}
                    self.tv.step(&self.race, &mut self.cam);
                }
                // Not a race: only its clock runs (the ship's turn, bob
                // and engine).
                Backdrop::Ship => {
                    self.race.tick = self.race.tick.wrapping_add(1);
                    tv::stand(&mut self.race, &mut self.cam);
                }
            }
        }
    }

    fn backdrop_restart(&mut self) {
        self.cam = Cam::new();
        let o = self.opts;
        match o.backdrop {
            Backdrop::Race => {
                self.tv
                    .restart(&mut self.race, &mut self.cam, o.track, o.class);
            }
            Backdrop::Ship => {
                self.race.setup(o.track, o.class, Mode::Trial, 0);
                self.tv.live = true;
                tv::stand(&mut self.race, &mut self.cam);
            }
        }
    }

    pub fn start(&mut self) {
        let o = self.opts;
        self.race.setup(o.track, o.class, o.mode, self.frames);
        self.race.catchup = o.catchup;
        self.cam = Cam::new();
        self.cam.follow(self.race.tr(), &self.race.ships[0], o.view);
        self.scene = Scene::Race;
        self.pause = None;
        self.note = Note::None;
        self.end_sel = 0;
        self.acc = 0;
        self.flash = 0;
        self.last_sling = 0;
        self.cues = Cues::new();
        self.starts = self.starts.wrapping_add(1);
        self.last_fly = 0;
        self.last_high = false;
        self.last_fall = 0;
        self.scrape_t = 0;
        self.body = Body::rest();
        self.last_vh = 0;
        self.last_vl = 0;
        // The count's first number; the others as they show (`tick`).
        self.sound(S_COUNT, 0);
        self.log(Log::Start);
    }

    fn back_to_title(&mut self) {
        self.scene = Scene::Title;
        self.pause = None;
        self.page = Page::Main;
        self.sel = 0;
        self.acc = 0;
        self.backdrop_restart();
    }

    fn racing(&mut self, k: &Keys) -> bool {
        if let Some(sel) = self.pause {
            return self.paused(k, sel);
        }
        let top_tap = k.tap().is_some_and(|(_, y)| y < 16);
        if self.results() {
            return self.end(k);
        }
        if k.pressed & button::START != 0 || top_tap {
            self.pause = Some(0);
            self.log(Log::Pause);
            return true;
        }
        if k.pressed & button::X != 0 {
            self.opts.detail = cycle(&Detail::ALL, self.opts.detail, 1);
        }
        if k.pressed & button::Y != 0 {
            self.opts.view = cycle(&ViewKind::ALL, self.opts.view, 1);
            self.cam.set = false;
        }
        if k.pressed & button::SELECT != 0 {
            self.opts.fast = !self.opts.fast;
        }
        let ctl = control(k);
        // Saturating: the console hands up to u32::MAX microseconds after
        // a long gap, and a wrapped sum would stop the chip.
        self.acc = self.acc.saturating_add(k.delta_us).min(TICK_US * MAX_TICKS);
        while self.acc >= TICK_US {
            self.acc -= TICK_US;
            self.tick(ctl);
        }
        true
    }

    /// One tick of the race, the camera and the notes.
    pub fn tick(&mut self, ctl: Ctl) {
        self.ticks += 1;
        let count = count_shown(&self.race);
        self.race.step(Some(ctl));
        if self.race.phase == Phase::Count && count_shown(&self.race) != count {
            self.sound(S_COUNT, 0);
        }
        // SPEED FX's lens kick this tick (1/16 pixel; the largest push
        // wins).
        let mut kick = 0;
        self.note_t = self.note_t.saturating_add(1);
        self.flash = self.flash.saturating_sub(1);
        let fx = self.opts.fx;
        // What the camera feels: a hard wall hit (its event below), a
        // scrape (a wall or a ship touched this tick).
        let mut knock = u8::from(self.race.ships[0].hit == 8);
        while let Some(e) = self.race.take_ev() {
            match e {
                Ev::Lap { ship: 0, lap, time } => {
                    self.set_best(time);
                    self.note = if lap == crate::race::LAPS {
                        Note::Final(time)
                    } else {
                        Note::Lap(lap, time)
                    };
                    self.note_t = 0;
                    self.log(Log::Lap { lap: lap - 1, time });
                    self.sound(
                        if lap == crate::race::LAPS {
                            S_FINAL
                        } else {
                            S_LAP
                        },
                        0,
                    );
                }
                Ev::Go => {
                    self.sound(S_GO, 0);
                    self.body.punch();
                    kick = kick.max(6 * 16);
                }
                Ev::Finish {
                    ship: 0,
                    place,
                    time,
                } => {
                    let best = self.race.ships[0].best;
                    self.set_best(best);
                    self.note = Note::None;
                    self.log(Log::Finish { place, time });
                    // A podium place rolls the ship once round; the rest
                    // only sway.
                    if place <= 3 {
                        self.body.spin = 1;
                        self.body.mute = SPIN_TICKS;
                    } else {
                        self.body.wob = 1;
                        self.body.wob_a = WOB_FINISH;
                    }
                    // A win rings higher.
                    self.sound(S_FINISH, if place == 1 { 5 * 256 } else { 0 });
                }
                Ev::Fell { ship: 0 } => self.log(Log::Fell),
                Ev::Out { ship: 0 } => {
                    self.log(Log::Fell);
                    knock = 2;
                    if fx != SpeedFx::Off {
                        self.flash = FLASH_TICKS;
                        self.flash_c = art::RED;
                    }
                    self.note = Note::Out;
                    self.note_t = 0;
                    self.sound(S_EXPLODE, 0);
                }
                Ev::Dive {
                    ship: 0,
                    grade,
                    step,
                    metres,
                } => {
                    let sh = &self.race.ships[0];
                    self.note = Note::Dive(grade, step, metres);
                    self.note_t = 0;
                    // The charge's shock ring, and a jolt.
                    self.cues.ring = RING_TICKS;
                    self.cues.ring_s = sh.s;
                    self.cues.ring_x = sh.x;
                    self.cues.ring_c = match grade {
                        DIVE_PERFECT => art::GOLD,
                        DIVE_GOOD => art::SEL,
                        _ => art::VIOLET,
                    };
                    self.cues.ring_big = step >= 3;
                    let s = match grade {
                        DIVE_PERFECT => S_DIVE_PERFECT,
                        DIVE_GOOD => S_DIVE_GOOD,
                        DIVE_LATE => S_DIVE_LATE,
                        _ => S_DIVE_EARLY,
                    };
                    self.sound(s, 0);
                    knock = if grade == DIVE_PERFECT || step >= 3 {
                        2
                    } else {
                        1
                    };
                }
                Ev::Wall { ship: 0 } => {
                    knock = 2;
                    self.body
                        .knock(side(self.race.ships[0].vl - self.last_vl), true);
                    // Above the wall (1.1 m) it is the catch fence.
                    let fence = self.race.ships[0].h > FM * 11 / 10;
                    self.sound(if fence { S_FENCE } else { S_WALL }, 0);
                }
                Ev::Boost { ship: 0 } => {
                    if fx != SpeedFx::Off {
                        self.flash = FLASH_TICKS;
                        self.flash_c = art::BOOST_UI;
                    }
                    if matches!(self.note, Note::None) || self.note_t > 60 {
                        self.note = Note::Boost;
                        self.note_t = 0;
                    }
                    for &(n, pitch) in boost_sounds() {
                        self.sound(n, pitch);
                    }
                    self.body.punch();
                    kick = kick.max(6 * 16);
                }
                _ => {}
            }
        }
        let sh = &self.race.ships[0];
        // Where the player's flight comes down, while a dive can pay.
        // A landing's shock ring runs out around the ship.
        self.cues.ring = self.cues.ring.saturating_sub(1);
        self.cues.ring_s = sh.s;
        self.cues.ring_x = sh.x;
        self.cues.land = if sh.high && self.race.phase == Phase::Run {
            sh.land_in(self.race.tr())
        } else {
            None
        };
        self.cues.pays = self
            .cues
            .land
            .is_some_and(|l| l.hold_pays(sh) == Some(true));
        let slung = sh.sling > self.last_sling;
        // A sling's stretch: 12 % at step 1 to 20 % at step 3, a point
        // more for each level the chain is past the step, at most 22 %.
        let (step, chain) = (i32::from(sh.sling_step), i32::from(sh.chain));
        let snap = (8 + 4 * step + (chain - step).max(0)).min(22) * 41;
        if slung {
            kick = kick.max(if step >= 3 || chain >= 4 { 10 } else { 8 } * 16);
            let chain = sh.chain.clamp(1, 6);
            if fx != SpeedFx::Off {
                self.flash = FLASH_TICKS;
                self.flash_c = art::CHAIN[usize::from(chain)];
            }
            for &(n, pitch) in sling_sounds(chain) {
                self.sound(n, pitch);
            }
        }
        let sh = &self.race.ships[0];
        self.last_sling = sh.sling;
        // A scrape along a wall or a ship (at most every 9 ticks), a
        // high flight's touchdown, the ship put back after a fall.
        let scrape = sh.hit == 8 && sh.fall == 0;
        let touch = self.last_fly > 0 && sh.fly == 0 && sh.fall == 0;
        let high = self.last_high;
        let landed = touch && high;
        let back = self.last_fall > 0 && sh.fall == 0;
        self.last_fly = sh.fly;
        self.last_high = sh.high;
        self.last_fall = sh.fall;
        self.scrape_t = self.scrape_t.saturating_sub(1);
        let scraped = scrape && self.scrape_t == 0 && knock < 2;
        if scraped {
            self.scrape_t = 9;
            self.sound(S_SCRAPE, 0);
        }
        if landed {
            self.sound(S_LAND, 0);
        }
        if back {
            self.sound(S_RESPAWN, 0);
        }
        // The body: a touchdown squashes (the harder, the more; a sling
        // let go on it snaps once the squash is seen), a let-go dive
        // pops, a scrape sways a little.
        let sh = &self.race.ships[0];
        let b = &mut self.body;
        let fall = (-self.last_vh).max(0);
        if touch && (high || fall >= 3_000) {
            // 30 % flatter, 45 % wider and dropped 0.19 m; a fall of
            // 6.9 m/s or more: 45 %, 50 % and 0.38 m (the draw's
            // limits).
            let e = ((fall - 3_000).max(0) * 614 / 15_000).min(614);
            b.land(1_229 + e, 48 + e * 48 / 614);
            if slung {
                b.snap_in = 5;
                b.snap_len = snap as i16;
            }
        } else if slung {
            b.snap(snap);
        }
        if sh.dove == 1 && sh.fly > 0 {
            b.dive_pop();
        }
        if scraped {
            b.knock(side(sh.vl - self.last_vl), false);
        }
        if kick > 0 {
            self.cam.kick = self.cam.kick.max(fx.of(kick));
            b.kick_hold = 1;
        } else if b.kick_hold > 0 {
            b.kick_hold -= 1;
        } else {
            self.cam.kick = self.cam.kick * 13 / 16;
        }
        b.step(sh, self.race.tick);
        // A new number of the count pops in (after the step, so its
        // largest size shows two ticks).
        if count_shown(&self.race).is_some() && count_shown(&self.race) != count {
            b.count_t = 0;
        }
        self.last_vh = sh.vh;
        self.last_vl = sh.vl;
        let (tr, top, tick) = (self.race.tr(), self.race.class.top(), self.race.tick);
        self.cam
            .feel(sh, top, fx, knock, tick, self.opts.view == ViewKind::Nose);
        self.cam.follow(tr, sh, self.opts.view);
    }

    fn set_best(&mut self, t: u32) {
        let (a, b) = (
            usize::from(self.race.track) % 3,
            class_index(self.race.class),
        );
        if t > 0 && (self.best[a][b] == 0 || t < self.best[a][b]) {
            self.best[a][b] = t;
        }
    }

    /// The session's best lap on `track` in `class` (0: none yet).
    pub fn session_best(&self, track: u8, class: Class) -> u32 {
        self.best[usize::from(track) % 3][class_index(class)]
    }

    fn paused(&mut self, k: &Keys, sel: u8) -> bool {
        let mut sel = sel;
        let p = k.pressed;
        let mut step = 0;
        let mut act = false;
        if p & button::UP != 0 {
            sel = (sel + PAUSE_LINES - 1) % PAUSE_LINES;
        }
        if p & button::DOWN != 0 {
            sel = (sel + 1) % PAUSE_LINES;
        }
        if p & button::LEFT != 0 {
            step = -1;
        }
        if p & button::RIGHT != 0 {
            step = 1;
        }
        if p & button::A != 0 {
            act = true;
            step = 1;
        }
        if p & (button::START | button::B) != 0 {
            self.pause = None;
            self.log(Log::Resume);
            return true;
        }
        if let Some((x, y)) = k.tap() {
            if in_box(x, y, PAUSE_BOX) {
                if let Some(line) = line_at(y, PAUSE_Y, PAUSE_LINES) {
                    sel = line;
                    act = true;
                    step = 1;
                }
            } else {
                self.pause = None;
                self.log(Log::Resume);
                return true;
            }
        }
        self.pause = Some(sel);
        if step == 0 {
            return true;
        }
        match sel {
            0 if act => {
                self.pause = None;
                self.log(Log::Resume);
            }
            1 => self.opts.detail = cycle(&Detail::ALL, self.opts.detail, step),
            2 => self.opts.fast = !self.opts.fast,
            3 => {
                self.opts.view = cycle(&ViewKind::ALL, self.opts.view, step);
                self.cam.set = false;
                let v = self.opts.view;
                self.cam.follow(self.race.tr(), &self.race.ships[0], v);
            }
            4 => self.opts.fx = cycle(&SpeedFx::ALL, self.opts.fx, step),
            5 => self.opts.map = !self.opts.map,
            6 if act => self.start(),
            7 if act => self.back_to_title(),
            8 if act => {
                self.log(Log::Leave);
                return false;
            }
            _ => {}
        }
        true
    }

    fn end(&mut self, k: &Keys) -> bool {
        let p = k.pressed;
        if p & (button::UP | button::DOWN) != 0 {
            self.end_sel ^= 1;
        }
        let mut act = p & (button::A | button::START) != 0;
        if let Some(line) = k.tap().and_then(|(_, y)| line_at(y, END_Y, END_LINES)) {
            self.end_sel = line;
            act = true;
        }
        // The others go on racing behind the panel.
        self.acc = self.acc.saturating_add(k.delta_us).min(TICK_US * MAX_TICKS);
        while self.acc >= TICK_US {
            self.acc -= TICK_US;
            self.tick(Ctl::default());
        }
        if act {
            if self.end_sel == 0 {
                self.start();
            } else {
                self.back_to_title();
            }
        }
        true
    }

    /// Draws the picture for this call.
    pub fn draw(&mut self, f: &mut Frame, time: u32) {
        self.frames = self.frames.wrapping_add(1);
        let mut st = Stats::default();
        let rest = Body::rest();
        let (view, time) = if self.scene == Scene::Title {
            (ViewKind::Show, self.race.tick)
        } else {
            (self.opts.view, time)
        };
        scene::draw(
            f,
            &self.race,
            &self.cam,
            view,
            self.opts.detail,
            self.opts.fx,
            if self.scene == Scene::Race {
                self.cues
            } else {
                Cues::new()
            },
            if self.scene == Scene::Race {
                &self.body
            } else {
                &rest
            },
            time,
            &mut st,
        );
        self.stats = st;
        hud::draw(self, f);
    }
}

impl Default for App {
    fn default() -> Self {
        App::new()
    }
}

/// The player's controls from the keys: stick or pad to steer, A or the
/// right trigger to thrust, B or the left trigger the brake (both air
/// brakes), L and R the carve; on the touch screen a finger thrusts and
/// steers towards itself, and in the bottom strip far to one side it
/// carves that way (anywhere in the strip it keeps a carve going).
pub fn control(k: &Keys) -> Ctl {
    let mut steer = 0;
    let sx = i32::from(k.stick.0);
    if sx.abs() > DEAD_ZONE {
        steer = (sx - DEAD_ZONE * sx.signum()) * 256 / (32_767 - DEAD_ZONE);
    }
    if k.held & button::LEFT != 0 {
        steer = -256;
    }
    if k.held & button::RIGHT != 0 {
        steer = 256;
    }
    let mut thrust = k.held & button::A != 0 || k.trig.1 > 300;
    let brake = k.held & button::B != 0 || k.trig.0 > 500;
    let mut carve = match (k.held & button::L != 0, k.held & button::R != 0) {
        (true, true) => Carve::Both,
        (true, false) => Carve::Left,
        (false, true) => Carve::Right,
        (false, false) => Carve::Off,
    };
    if let Some(t) = k.touch.filter(|t| t.down && t.y >= 16) {
        thrust = true;
        steer = ((i32::from(t.x) - 80) * 256 / 48).clamp(-256, 256);
        if t.y > TOUCH_STRIP {
            carve = if steer < -128 {
                Carve::Left
            } else if steer > 128 {
                Carve::Right
            } else {
                Carve::Keep
            };
        }
    }
    Ctl {
        steer: steer.clamp(-256, 256),
        thrust,
        brake_l: brake,
        brake_r: brake,
        carve,
    }
}

pub fn class_index(c: Class) -> usize {
    Class::ALL.iter().position(|&x| x == c).unwrap_or(0)
}

fn in_box(x: i16, y: i16, b: (i16, i16, u16, u16)) -> bool {
    x >= b.0 && y >= b.1 && x < b.0 + b.2 as i16 && y < b.1 + b.3 as i16
}

/// -1, or 1 (a slip that did not change counts as right).
fn side(v: i32) -> i16 {
    if v < 0 { -1 } else { 1 }
}

fn cycle<T: Copy + PartialEq>(all: &[T], now: T, step: i32) -> T {
    let i = all.iter().position(|&x| x == now).unwrap_or(0) as i32;
    all[(i + step).rem_euclid(all.len() as i32) as usize]
}

/// The count's number (3, 2, 1) or 0 for GO, while it shows.
pub fn count_shown(race: &Race) -> Option<u32> {
    if race.phase == Phase::Count {
        Some(3 - race.tick * 3 / COUNT)
    } else if race.clock() < 40 && race.phase == Phase::Run {
        Some(0)
    } else {
        None
    }
}

/// Which colour a place gets on the results.
pub fn place_colour(place: u8) -> u8 {
    match place {
        1 => art::GOLD,
        2 => art::SILVER,
        3 => art::BRONZE,
        _ => art::TEXT,
    }
}
