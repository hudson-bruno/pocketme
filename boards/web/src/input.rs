//! The controls in the browser: the keyboard, the browser's gamepads
//! (Gamepad API) and the mouse or a finger on the picture, as the board's
//! input. The page only passes raw facts in (a key's `code`, a pad's
//! buttons and axes, a point on the panel); every rule is here, so the
//! PC tests check it.
//!
//! * Keys: [`KEYS`] and [`PLAYER2_KEYS`], the simulator's keys
//!   (`boards/desktop/src/keymap.rs`) by the browser's names for keys by
//!   their place (`KeyboardEvent.code`), so the letters' layout does not
//!   matter. No motion stand-in: a browser pad sends no motion.
//! * Gamepads: the browser's "standard" layout, by place as board-api's
//!   [`btn`] bits are ([`std_button_bit`]); the round dead zone, trigger
//!   bits and the "worth waking for" rule are pad-host's (`map::stick`,
//!   `map::changed`), copied here as `boards/desktop/src/gamepad.rs`
//!   copies them (kept in step by hand). The first pad that comes is
//!   player 1 (beside the keyboard), the next player 2, up to 4.
//! * Touch: a point on the 320 x 240 panel, or none.
//!
//! A short press is never lost: a press between two console steps is
//! noted and handed to the board's `take_pressed` (and a touch start to
//! `take_tap`), as in the simulator.

use board_api::input::TRIGGER_MAX;
use board_api::{PadState, Stick, TouchPoint, btn, key};

use crate::board::{PANEL_H, PANEL_W, WebBoard};

/// One thing a key can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// A gamepad button (`board_api::btn` bits).
    Button(u32),
    /// The board's own BOOT button (`board_api::key::BOOT`).
    Boot,
    /// Push a stick fully one way while held.
    Stick(Side, Toward),
    /// Pull a trigger fully while held (its button bit too).
    Trigger(Side),
}

/// Left or right stick or trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A stick direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    Up,
    Down,
    Left,
    Right,
}

/// Player 1's keys: the browser's key code, what it does, its label
/// (the page's key list is made from this table, see `pm_keys_text`).
/// The same keys as the simulator's `KEYS`.
pub const KEYS: &[(&str, Control, &str)] = &[
    ("ArrowUp", Control::Button(btn::UP), "d-pad up"),
    ("ArrowDown", Control::Button(btn::DOWN), "d-pad down"),
    ("ArrowLeft", Control::Button(btn::LEFT), "d-pad left"),
    ("ArrowRight", Control::Button(btn::RIGHT), "d-pad right"),
    ("KeyZ", Control::Button(btn::SOUTH), "bottom face button"),
    ("KeyX", Control::Button(btn::EAST), "right face button"),
    ("KeyA", Control::Button(btn::WEST), "left face button"),
    ("KeyS", Control::Button(btn::NORTH), "top face button"),
    ("KeyQ", Control::Button(btn::L), "left shoulder"),
    ("KeyW", Control::Button(btn::R), "right shoulder"),
    ("Digit1", Control::Trigger(Side::Left), "left trigger"),
    ("Digit2", Control::Trigger(Side::Right), "right trigger"),
    ("Enter", Control::Button(btn::PLUS), "start (+)"),
    ("Backspace", Control::Button(btn::MINUS), "select (-)"),
    ("Tab", Control::Button(btn::HOME), "home"),
    ("KeyC", Control::Button(btn::CAPTURE), "capture"),
    (
        "KeyI",
        Control::Stick(Side::Left, Toward::Up),
        "left stick up",
    ),
    (
        "KeyK",
        Control::Stick(Side::Left, Toward::Down),
        "left stick down",
    ),
    (
        "KeyJ",
        Control::Stick(Side::Left, Toward::Left),
        "left stick left",
    ),
    (
        "KeyL",
        Control::Stick(Side::Left, Toward::Right),
        "left stick right",
    ),
    (
        "KeyU",
        Control::Button(btn::LSTICK),
        "left stick pressed in",
    ),
    (
        "KeyT",
        Control::Stick(Side::Right, Toward::Up),
        "right stick up",
    ),
    (
        "KeyG",
        Control::Stick(Side::Right, Toward::Down),
        "right stick down",
    ),
    (
        "KeyF",
        Control::Stick(Side::Right, Toward::Left),
        "right stick left",
    ),
    (
        "KeyH",
        Control::Stick(Side::Right, Toward::Right),
        "right stick right",
    ),
    (
        "KeyY",
        Control::Button(btn::RSTICK),
        "right stick pressed in",
    ),
    ("KeyB", Control::Boot, "the board's BOOT button"),
];

/// Player 2's keys, on the number pad (the simulator's `PLAYER2_KEYS`).
/// Pad 2 counts as plugged in from its first key press.
pub const PLAYER2_KEYS: &[(&str, Control, &str)] = &[
    ("Numpad8", Control::Button(btn::UP), "player 2 d-pad up"),
    ("Numpad2", Control::Button(btn::DOWN), "player 2 d-pad down"),
    ("Numpad4", Control::Button(btn::LEFT), "player 2 d-pad left"),
    (
        "Numpad6",
        Control::Button(btn::RIGHT),
        "player 2 d-pad right",
    ),
    (
        "Numpad0",
        Control::Button(btn::SOUTH),
        "player 2 bottom face button",
    ),
    (
        "NumpadDecimal",
        Control::Button(btn::EAST),
        "player 2 right face button",
    ),
    (
        "Numpad1",
        Control::Button(btn::WEST),
        "player 2 left face button",
    ),
    (
        "Numpad3",
        Control::Button(btn::NORTH),
        "player 2 top face button",
    ),
    ("Numpad7", Control::Button(btn::L), "player 2 left shoulder"),
    (
        "Numpad9",
        Control::Button(btn::R),
        "player 2 right shoulder",
    ),
    (
        "NumpadDivide",
        Control::Trigger(Side::Left),
        "player 2 left trigger",
    ),
    (
        "NumpadMultiply",
        Control::Trigger(Side::Right),
        "player 2 right trigger",
    ),
    (
        "NumpadAdd",
        Control::Button(btn::PLUS),
        "player 2 start (+)",
    ),
    (
        "NumpadSubtract",
        Control::Button(btn::MINUS),
        "player 2 select (-)",
    ),
];

/// The player and control of a key code, if it is one of the keys.
pub fn key_control(code: &str) -> Option<(usize, Control)> {
    let find = |table: &[(&str, Control, &str)]| {
        table
            .iter()
            .find(|(c, _, _)| *c == code)
            .map(|(_, k, _)| *k)
    };
    find(KEYS)
        .map(|c| (0, c))
        .or_else(|| find(PLAYER2_KEYS).map(|c| (1, c)))
}

/// How many pads: one per player of the game interface.
pub const PADS: usize = game_api::PLAYERS;

/// Stick values at or below this distance from the middle read 0 (about
/// 10 % of the travel). pad-host's `map::DEAD_ZONE`, kept in step by hand.
pub const DEAD_ZONE: i32 = 3277;

const STICK_MAX: i32 = 32767;

/// A trigger holds its button bit above this value (of `TRIGGER_MAX`).
pub const TRIGGER_BUTTON_ABOVE: u16 = 512;

/// pad-host's `map::STICK_STEP` and `map::TRIGGER_STEP`.
const STICK_STEP: i32 = 2048;
const TRIGGER_STEP: i32 = 32;

/// The board-api bit for button `i` of the browser's standard gamepad
/// layout (w3.org/TR/gamepad, "Standard Gamepad"), by place. 6 and 7 are
/// the triggers: their bits come from their values ([`BrowserPad::state`]).
/// 17 is not in the standard, but Chrome gives the Switch pad's capture
/// button there. `None`: no bit.
pub fn std_button_bit(i: u32) -> Option<u32> {
    Some(match i {
        0 => btn::SOUTH,
        1 => btn::EAST,
        2 => btn::WEST,
        3 => btn::NORTH,
        4 => btn::L,
        5 => btn::R,
        8 => btn::MINUS,
        9 => btn::PLUS,
        10 => btn::LSTICK,
        11 => btn::RSTICK,
        12 => btn::UP,
        13 => btn::DOWN,
        14 => btn::LEFT,
        15 => btn::RIGHT,
        16 => btn::HOME,
        17 => btn::CAPTURE,
        _ => return None,
    })
}

/// A stick with the board's round dead zone (pad-host's `map::stick`).
pub fn stick(x: i16, y: i16) -> Stick {
    let (x, y) = (
        i64::from(x).clamp(-(STICK_MAX as i64), STICK_MAX as i64),
        i64::from(y).clamp(-(STICK_MAX as i64), STICK_MAX as i64),
    );
    let r = ((x * x + y * y) as u64).isqrt() as i64;
    if r <= DEAD_ZONE as i64 {
        return Stick { x: 0, y: 0 };
    }
    let over = r - DEAD_ZONE as i64;
    let span = (STICK_MAX - DEAD_ZONE) as i64;
    let m = STICK_MAX as i64;
    let scale = |v: i64| -> i16 { (v * over * m / (span * r)).clamp(-m, m) as i16 };
    Stick {
        x: scale(x),
        y: scale(y),
    }
}

/// pad-host's `map::changed`: `now` differs from `seen` enough to wake
/// the console.
pub fn changed(seen: &PadState, now: &PadState) -> bool {
    if seen.connected != now.connected || seen.buttons != now.buttons {
        return true;
    }
    let axis = |a: i16, b: i16| -> bool {
        (a == 0) != (b == 0) || (i32::from(a) - i32::from(b)).abs() >= STICK_STEP
    };
    let trig = |a: u16, b: u16| -> bool {
        (a == 0) != (b == 0)
            || (a == TRIGGER_MAX) != (b == TRIGGER_MAX)
            || (i32::from(a) - i32::from(b)).abs() >= TRIGGER_STEP
    };
    axis(seen.left.x, now.left.x)
        || axis(seen.left.y, now.left.y)
        || axis(seen.right.x, now.right.x)
        || axis(seen.right.y, now.right.y)
        || trig(seen.lt, now.lt)
        || trig(seen.rt, now.rt)
}

/// One browser gamepad, as the page last read it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BrowserPad {
    /// Standard-layout buttons held: bit `i` is button `i`.
    pub std_buttons: u32,
    /// Left x, left y, right x, right y: -32767 to 32767, up and left
    /// negative (the browser's -1.0 to 1.0, times 32767).
    pub axes: [i16; 4],
    /// The triggers, 0 to `TRIGGER_MAX` (the browser's 0.0 to 1.0).
    pub lt: u16,
    pub rt: u16,
}

impl BrowserPad {
    /// The pad as the board's pad state (connected).
    pub fn state(&self) -> PadState {
        let mut buttons = 0;
        for i in 0..32 {
            if self.std_buttons & (1 << i) != 0
                && let Some(bit) = std_button_bit(i)
            {
                buttons |= bit;
            }
        }
        // A trigger that is only a button (value 0, pressed) counts as
        // fully pulled.
        let full = |pressed: bool, v: u16| if pressed && v == 0 { TRIGGER_MAX } else { v };
        let lt = full(self.std_buttons & (1 << 6) != 0, self.lt.min(TRIGGER_MAX));
        let rt = full(self.std_buttons & (1 << 7) != 0, self.rt.min(TRIGGER_MAX));
        if lt > TRIGGER_BUTTON_ABOVE {
            buttons |= btn::ZL;
        }
        if rt > TRIGGER_BUTTON_ABOVE {
            buttons |= btn::ZR;
        }
        PadState {
            connected: true,
            buttons,
            left: stick(self.axes[0], self.axes[1]),
            right: stick(self.axes[2], self.axes[3]),
            lt,
            rt,
        }
    }
}

/// The keys' pad and a browser pad together (the simulator's
/// `gamepad::combine`): the buttons of both; each stick the real pad's
/// when out of its dead zone, else the keys'; each trigger the further.
pub fn combine(keys: &PadState, real: &PadState) -> PadState {
    let pick = |k: Stick, r: Stick| if r == Stick::default() { k } else { r };
    PadState {
        connected: keys.connected || real.connected,
        buttons: keys.buttons | real.buttons,
        left: pick(keys.left, real.left),
        right: pick(keys.right, real.right),
        lt: keys.lt.max(real.lt),
        rt: keys.rt.max(real.rt),
    }
}

/// One player's controls.
#[derive(Clone, Copy, Debug, Default)]
pub struct PadControls {
    /// The keys' pad (connected: the keys plugged it in).
    pub keys: PadState,
    /// Stick keys held down: bit (side * 4 + direction).
    stick_keys: u8,
    /// A browser pad on this player.
    pub real: Option<BrowserPad>,
    /// The state at the last change worth waking for.
    seen: PadState,
    /// Presses not yet handed to the board.
    latched: u32,
}

impl PadControls {
    /// What the board's pad shows now.
    pub fn state(&self) -> PadState {
        let real = self.real.map_or(PadState::NONE, |r| r.state());
        let s = combine(&self.keys, &real);
        if s.connected { s } else { PadState::NONE }
    }

    fn update_sticks(&mut self) {
        let axis = |minus: bool, plus: bool| match (minus, plus) {
            (true, false) => -(STICK_MAX as i16),
            (false, true) => STICK_MAX as i16,
            _ => 0,
        };
        let held = |side, toward| self.stick_keys & stick_bit(side, toward) != 0;
        for side in [Side::Left, Side::Right] {
            let s = Stick {
                x: axis(held(side, Toward::Left), held(side, Toward::Right)),
                y: axis(held(side, Toward::Up), held(side, Toward::Down)),
            };
            match side {
                Side::Left => self.keys.left = s,
                Side::Right => self.keys.right = s,
            }
        }
    }
}

/// Everything the person does, and the notes for the next step.
#[derive(Clone, Debug)]
pub struct Controls {
    pub players: [PadControls; PADS],
    /// The board's own buttons now (`board_api::key` bits).
    pub keys: u16,
    /// The finger (or the mouse button held) on the panel now.
    pub touch: Option<TouchPoint>,
    latched_keys: u16,
    latched_touch: Option<TouchPoint>,
    /// Something changed since the last step (wakes a console that
    /// sleeps until input).
    changed: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self::new()
    }
}

impl Controls {
    /// Nothing held; the keyboard's pad (player 1) plugged in, as in the
    /// simulator.
    pub fn new() -> Self {
        let mut players = [PadControls::default(); PADS];
        players[0].keys.connected = true;
        players[0].seen = players[0].state();
        Controls {
            players,
            keys: 0,
            touch: None,
            latched_keys: 0,
            latched_touch: None,
            changed: false,
        }
    }

    /// A key went down (`down`) or up. False: not one of the keys (the
    /// page lets the browser have it).
    pub fn key(&mut self, code: &str, down: bool) -> bool {
        let Some((n, c)) = key_control(code) else {
            return false;
        };
        if down {
            self.press_by(n, c);
        } else {
            self.release_by(n, c);
        }
        true
    }

    /// A control goes down on player `n`'s keys. A player's first key
    /// plugs its keys' pad in.
    pub fn press_by(&mut self, n: usize, c: Control) {
        let p = &mut self.players[n];
        if !matches!(c, Control::Boot) {
            p.keys.connected = true;
        }
        match c {
            Control::Button(b) => {
                p.keys.buttons |= b;
                p.latched |= b;
            }
            Control::Boot => {
                self.keys |= key::BOOT;
                self.latched_keys |= key::BOOT;
            }
            Control::Stick(side, toward) => {
                p.stick_keys |= stick_bit(side, toward);
                p.update_sticks();
            }
            Control::Trigger(side) => {
                let bit = trigger_bit(side);
                p.keys.buttons |= bit;
                p.latched |= bit;
                match side {
                    Side::Left => p.keys.lt = TRIGGER_MAX,
                    Side::Right => p.keys.rt = TRIGGER_MAX,
                }
            }
        }
        self.changed = true;
    }

    /// A control goes up on player `n`'s keys.
    pub fn release_by(&mut self, n: usize, c: Control) {
        let p = &mut self.players[n];
        match c {
            Control::Button(b) => p.keys.buttons &= !b,
            Control::Boot => self.keys &= !key::BOOT,
            Control::Stick(side, toward) => {
                p.stick_keys &= !stick_bit(side, toward);
                p.update_sticks();
            }
            Control::Trigger(side) => {
                p.keys.buttons &= !trigger_bit(side);
                match side {
                    Side::Left => p.keys.lt = 0,
                    Side::Right => p.keys.rt = 0,
                }
            }
        }
        self.changed = true;
    }

    /// Lets go of every key (the page lost the keyboard). Browser pads
    /// and the finger stay; noted presses are still handed on.
    pub fn release_all_keys(&mut self) {
        for p in &mut self.players {
            p.keys.buttons = 0;
            p.keys.lt = 0;
            p.keys.rt = 0;
            p.stick_keys = 0;
            p.update_sticks();
        }
        self.keys = 0;
        self.changed = true;
    }

    /// Player `n`'s browser pad now (`None`: no pad on this player). New
    /// presses are noted; a change worth waking for wakes the console.
    pub fn set_pad(&mut self, n: usize, pad: Option<BrowserPad>) {
        let Some(p) = self.players.get_mut(n) else {
            return;
        };
        let before = p.real.map_or(0, |r| r.state().buttons);
        p.real = pad;
        let now = p.state();
        p.latched |= pad.map_or(0, |r| r.state().buttons) & !before;
        if changed(&p.seen, &now) {
            p.seen = now;
            self.changed = true;
        }
    }

    /// The finger touches (or moves to) a panel pixel. Outside the panel
    /// it sticks to the nearest edge.
    pub fn touch(&mut self, x: i32, y: i32) {
        let at = TouchPoint {
            x: x.clamp(0, i32::from(PANEL_W) - 1) as u16,
            y: y.clamp(0, i32::from(PANEL_H) - 1) as u16,
        };
        if self.touch.is_none() {
            self.latched_touch = Some(at);
        }
        if self.touch != Some(at) {
            self.changed = true;
        }
        self.touch = Some(at);
    }

    /// The finger leaves the panel.
    pub fn lift(&mut self) {
        if self.touch.is_some() {
            self.changed = true;
        }
        self.touch = None;
    }

    /// Whether anything changed since the last call.
    pub fn take_changed(&mut self) -> bool {
        core::mem::take(&mut self.changed)
    }

    /// Puts the controls into the board: the state now, and the presses
    /// and touch start noted since the last call.
    pub fn apply(&mut self, board: &mut WebBoard) {
        for (n, p) in self.players.iter_mut().enumerate() {
            let s = p.state();
            board.pad.state[n] = s;
            if s.connected {
                board.pad.pressed[n] |= p.latched;
            }
            p.latched = 0;
        }
        board.keys.held = self.keys;
        board.keys.pressed |= self.latched_keys;
        self.latched_keys = 0;
        board.touch.at = self.touch;
        if board.touch.tap.is_none() {
            board.touch.tap = self.latched_touch;
        }
        self.latched_touch = None;
    }
}

fn stick_bit(side: Side, toward: Toward) -> u8 {
    let s = match side {
        Side::Left => 0,
        Side::Right => 4,
    };
    let t = match toward {
        Toward::Up => 0,
        Toward::Down => 1,
        Toward::Left => 2,
        Toward::Right => 3,
    };
    1 << (s + t)
}

fn trigger_bit(side: Side) -> u32 {
    match side {
        Side::Left => btn::ZL,
        Side::Right => btn::ZR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_code_is_used_once() {
        let mut seen = std::collections::HashSet::new();
        for (code, _, _) in KEYS.iter().chain(PLAYER2_KEYS) {
            assert!(seen.insert(*code), "{code} twice");
        }
    }

    #[test]
    fn the_keys_reach_every_pad_bit() {
        let mut bits = 0;
        for (_, c, _) in KEYS {
            match c {
                Control::Button(b) => bits |= b,
                Control::Trigger(s) => bits |= trigger_bit(*s),
                _ => {}
            }
        }
        assert_eq!(bits, btn::ALL);
    }

    #[test]
    fn the_standard_layout_reaches_every_pad_bit_by_place() {
        let pad = BrowserPad {
            std_buttons: (1 << 18) - 1,
            ..BrowserPad::default()
        };
        assert_eq!(pad.state().buttons, btn::ALL, "digital triggers count");
        assert_eq!(std_button_bit(0), Some(btn::SOUTH));
        assert_eq!(std_button_bit(1), Some(btn::EAST));
        assert_eq!(std_button_bit(9), Some(btn::PLUS));
        assert_eq!(std_button_bit(16), Some(btn::HOME));
        assert_eq!(std_button_bit(6), None);
        assert_eq!(std_button_bit(18), None);
    }

    #[test]
    fn analog_triggers_hold_their_bit_past_half_way() {
        let mut pad = BrowserPad {
            lt: 400,
            rt: 900,
            ..BrowserPad::default()
        };
        let s = pad.state();
        assert_eq!((s.lt, s.rt), (400, 900));
        assert_eq!(s.buttons, btn::ZR);
        pad.lt = 5000;
        assert_eq!(pad.state().lt, TRIGGER_MAX);
    }

    #[test]
    fn sticks_have_a_round_dead_zone() {
        assert_eq!(stick(3000, 0), Stick { x: 0, y: 0 });
        assert_eq!(stick(32767, 0), Stick { x: 32767, y: 0 });
        assert_eq!(stick(-32767, 0), Stick { x: -32767, y: 0 });
        let s = stick(16000, -16000);
        assert!(s.x > 0 && s.y < 0 && s.x == -s.y);
    }

    #[test]
    fn a_short_key_press_is_noted_once() {
        let mut board = WebBoard::new();
        let mut c = Controls::new();
        assert!(c.key("KeyZ", true));
        assert!(c.key("KeyZ", false));
        assert!(!c.key("KeyP", true), "not a console key");
        assert!(c.take_changed());
        c.apply(&mut board);
        assert_eq!(board.pad.state[0].buttons, 0);
        assert_eq!(board.pad.pressed[0], btn::SOUTH);
        board.pad.pressed[0] = 0;
        c.apply(&mut board);
        assert_eq!(board.pad.pressed[0], 0);
    }

    #[test]
    fn player_2_keys_plug_pad_2_in() {
        let mut board = WebBoard::new();
        let mut c = Controls::new();
        c.apply(&mut board);
        assert!(board.pad.state[0].connected);
        assert!(!board.pad.state[1].connected);
        c.key("Numpad0", true);
        c.apply(&mut board);
        assert!(board.pad.state[1].connected);
        assert_eq!(board.pad.state[1].buttons, btn::SOUTH);
    }

    #[test]
    fn a_browser_pad_wakes_and_notes_its_presses() {
        let mut board = WebBoard::new();
        let mut c = Controls::new();
        c.set_pad(2, Some(BrowserPad::default()));
        assert!(c.take_changed(), "a pad came");
        c.set_pad(2, Some(BrowserPad::default()));
        assert!(!c.take_changed());
        let a = BrowserPad {
            std_buttons: 1,
            ..BrowserPad::default()
        };
        c.set_pad(2, Some(a));
        c.set_pad(2, Some(BrowserPad::default()));
        c.apply(&mut board);
        assert!(board.pad.state[2].connected);
        assert_eq!(board.pad.pressed[2], btn::SOUTH);
        let wobble = BrowserPad {
            axes: [1000, 0, 0, 0],
            ..BrowserPad::default()
        };
        c.take_changed();
        c.set_pad(2, Some(wobble));
        assert!(!c.take_changed(), "inside the dead zone");
        c.set_pad(2, None);
        c.apply(&mut board);
        assert!(!board.pad.state[2].connected);
    }

    #[test]
    fn touch_sticks_to_the_panel_and_notes_its_start() {
        let mut board = WebBoard::new();
        let mut c = Controls::new();
        c.touch(-5, 400);
        c.touch(10, 10);
        c.lift();
        c.apply(&mut board);
        assert_eq!(board.touch.at, None);
        assert_eq!(board.touch.tap, Some(TouchPoint { x: 0, y: 239 }));
    }
}
