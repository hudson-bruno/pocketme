//! A real gamepad in the window (feature `window`): what SDL says it is
//! doing, as the board's pad state. No SDL calls here, only SDL's names
//! for buttons and axes, so everything below is tested with made-up
//! values and no pad.
//!
//! * Buttons go by their PLACE, as board-api's [`btn`] bits do: SDL's
//!   `South`, `East`, `West`, `North` are the bottom, right, left and top
//!   face buttons whatever their letters say (B, A, Y, X on a Switch
//!   pad). Start is `+`, Back `-`, Guide `HOME`, Misc1 (the Switch pad's
//!   capture button) `CAPTURE`.
//! * Sticks get the board's round dead zone (pad-host's `map::stick`,
//!   copied below: the console and the games get the same numbers from a
//!   real pad here as on the CYD).
//! * Triggers: SDL's 0 to 32767 becomes 0 to [`TRIGGER_MAX`]; past half
//!   way the trigger's button bit (`ZL`, `ZR`) is held too, as the CYD's
//!   pad decoder does it for an analog trigger. A Switch pad's triggers
//!   are buttons: SDL gives them as 0 or 32767.
//! * Motion: SDL's accelerometer (metres per second squared) and gyro
//!   (radians per second) in the console's units (4096 per g, 16 per
//!   degree per second) and axes (x right, y away from the player, z up
//!   out of the buttons). SDL's axes for a pad held in front of you are x
//!   right, y up out of the buttons, z towards the player; so console x
//!   = SDL x, console y = -SDL z, console z = SDL y (a turn, so the gyro
//!   turns the same way).
//! * Waking the console: as on the CYD (pad-host's `map::changed`), a
//!   button, a stick leaving or reaching its dead zone or moving a step,
//!   or a trigger moving a step wakes a console that sleeps until input;
//!   motion and wobble never do ([`RealPad::take_change`]).

use board_api::input::TRIGGER_MAX;
use board_api::{Motion, PadState, Stick, btn};
use sdl3::gamepad::{Axis, Button};

/// Stick values at or below this distance from the middle read 0 (about
/// 10 % of the travel). The same number as pad-host's `map::DEAD_ZONE`
/// (kept in step by hand).
pub const DEAD_ZONE: i32 = 3277;

/// The largest stick value (board-api: -32767 to +32767).
const STICK_MAX: i32 = 32767;

/// A trigger holds its button bit above this value (of `TRIGGER_MAX`), as
/// pad-view decides it for an analog trigger.
pub const TRIGGER_BUTTON_ABOVE: u16 = 512;

/// A stick axis moved enough to wake the console (pad-host's
/// `map::STICK_STEP`, kept in step by hand).
const STICK_STEP: i32 = 2048;

/// A trigger moved enough to wake the console (pad-host's
/// `map::TRIGGER_STEP`).
const TRIGGER_STEP: i32 = 32;

/// Standard gravity in metres per second squared (SDL's
/// `SDL_STANDARD_GRAVITY`).
const GRAVITY: f32 = 9.80665;

/// The board-api bit for an SDL gamepad button, by place. `None`: a
/// button the console's pad has no bit for (paddles, touchpad, the
/// extra Misc buttons).
pub fn button_bit(b: Button) -> Option<u32> {
    Some(match b {
        Button::South => btn::SOUTH,
        Button::East => btn::EAST,
        Button::West => btn::WEST,
        Button::North => btn::NORTH,
        Button::LeftShoulder => btn::L,
        Button::RightShoulder => btn::R,
        Button::Back => btn::MINUS,
        Button::Start => btn::PLUS,
        Button::Guide => btn::HOME,
        Button::Misc1 => btn::CAPTURE,
        Button::LeftStick => btn::LSTICK,
        Button::RightStick => btn::RSTICK,
        Button::DPadUp => btn::UP,
        Button::DPadDown => btn::DOWN,
        Button::DPadLeft => btn::LEFT,
        Button::DPadRight => btn::RIGHT,
        _ => return None,
    })
}

/// Where an SDL axis is kept in [`RealPad::axes`].
fn axis_index(a: Axis) -> usize {
    match a {
        Axis::LeftX => 0,
        Axis::LeftY => 1,
        Axis::RightX => 2,
        Axis::RightY => 3,
        Axis::TriggerLeft => 4,
        Axis::TriggerRight => 5,
    }
}

/// A stick with the board's round dead zone (pad-host's `map::stick`):
/// inside it reads (0, 0); outside, the distance from the zone's edge is
/// stretched to the full range, in the same direction. SDL's up and left
/// are negative, as the board's are.
pub fn stick(x: i16, y: i16) -> Stick {
    let (x, y) = (
        i64::from(x).clamp(-STICK_MAX as i64, STICK_MAX as i64),
        i64::from(y).clamp(-STICK_MAX as i64, STICK_MAX as i64),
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

/// An SDL trigger (0 to 32767) as the board's 0 to [`TRIGGER_MAX`].
pub fn trigger(v: i16) -> u16 {
    let v = u32::from(v.max(0).unsigned_abs());
    (v * u32::from(TRIGGER_MAX) / 32767) as u16
}

fn to_i16(v: f32) -> i16 {
    // `as` saturates and turns NaN into 0.
    v.round().clamp(-32767.0, 32767.0) as i16
}

/// SDL's axes (x right, y up, z towards the player) as the console's
/// (x right, y away, z up).
fn turn([x, y, z]: [f32; 3]) -> [f32; 3] {
    [x, -z, y]
}

/// An SDL accelerometer reading (m/s²) in the console's units and axes.
pub fn accel_from_sdl(v: [f32; 3]) -> [i16; 3] {
    turn(v).map(|a| to_i16(a / GRAVITY * 4096.0))
}

/// An SDL gyroscope reading (radians a second) in the console's units
/// and axes.
pub fn gyro_from_sdl(v: [f32; 3]) -> [i16; 3] {
    turn(v).map(|g| to_i16(g.to_degrees() * 16.0))
}

/// What one real pad is doing now, as SDL last said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RealPad {
    /// Buttons held, as board-api bits (the triggers' bits come from
    /// their axes, see [`RealPad::state`]).
    pub buttons: u32,
    /// SDL's axes: left x, left y, right x, right y, left trigger, right
    /// trigger.
    pub axes: [i16; 6],
    /// The last accelerometer reading, console units (none yet: `None`).
    pub accel: Option<[i16; 3]>,
    /// The last gyroscope reading, console units.
    pub gyro: Option<[i16; 3]>,
    /// The state at the last change worth waking for.
    seen: PadState,
}

impl RealPad {
    /// A button went down or up.
    pub fn button(&mut self, b: Button, down: bool) {
        if let Some(bit) = button_bit(b) {
            if down {
                self.buttons |= bit;
            } else {
                self.buttons &= !bit;
            }
        }
    }

    /// An axis moved.
    pub fn axis(&mut self, a: Axis, value: i16) {
        self.axes[axis_index(a)] = value;
    }

    /// A new accelerometer reading (SDL's units and axes).
    pub fn accel(&mut self, v: [f32; 3]) {
        self.accel = Some(accel_from_sdl(v));
    }

    /// A new gyroscope reading (SDL's units and axes).
    pub fn gyro(&mut self, v: [f32; 3]) {
        self.gyro = Some(gyro_from_sdl(v));
    }

    /// The pad as the board's pad state (connected).
    pub fn state(&self) -> PadState {
        let (lt, rt) = (trigger(self.axes[4]), trigger(self.axes[5]));
        let mut buttons = self.buttons;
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

    /// Whether the pad changed enough since the last change to wake the
    /// console (see the file's notes); if so, this is the new mark.
    pub fn take_change(&mut self) -> bool {
        let now = self.state();
        if changed(&self.seen, &now) {
            self.seen = now;
            return true;
        }
        false
    }

    /// The pad's motion, once its accelerometer has said anything (a
    /// gyro not heard from yet reads 0).
    pub fn motion(&self) -> Option<Motion> {
        Some(Motion {
            accel: self.accel?,
            gyro: self.gyro.unwrap_or([0; 3]),
        })
    }
}

/// pad-host's `map::changed`: `now` differs from `seen` enough to wake
/// the console. Motion is never part of it.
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

/// The keys' pad and a real pad together: the buttons of both; each
/// stick the real pad's when it is out of its dead zone, else the keys';
/// each trigger the further pulled of the two. Plugged in or not is the
/// keys' state (the window plugs the player in when a real pad comes).
pub fn combine(keys: &PadState, real: &PadState) -> PadState {
    let pick = |k: Stick, r: Stick| if r == Stick::default() { k } else { r };
    PadState {
        connected: keys.connected,
        buttons: keys.buttons | real.buttons,
        left: pick(keys.left, real.left),
        right: pick(keys.right, real.right),
        lt: keys.lt.max(real.lt),
        rt: keys.rt.max(real.rt),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_go_by_place() {
        assert_eq!(button_bit(Button::South), Some(btn::SOUTH));
        assert_eq!(button_bit(Button::East), Some(btn::EAST));
        assert_eq!(button_bit(Button::West), Some(btn::WEST));
        assert_eq!(button_bit(Button::North), Some(btn::NORTH));
        assert_eq!(button_bit(Button::Start), Some(btn::PLUS));
        assert_eq!(button_bit(Button::Back), Some(btn::MINUS));
        assert_eq!(button_bit(Button::Guide), Some(btn::HOME));
        assert_eq!(button_bit(Button::Misc1), Some(btn::CAPTURE));
        assert_eq!(button_bit(Button::Touchpad), None);
        assert_eq!(button_bit(Button::LeftPaddle1), None);
    }

    #[test]
    fn every_pad_bit_is_reached_by_a_button_or_a_trigger() {
        let all = [
            Button::North,
            Button::East,
            Button::South,
            Button::West,
            Button::Back,
            Button::Guide,
            Button::Start,
            Button::LeftStick,
            Button::RightStick,
            Button::LeftShoulder,
            Button::RightShoulder,
            Button::DPadUp,
            Button::DPadDown,
            Button::DPadLeft,
            Button::DPadRight,
            Button::Misc1,
        ];
        let mut bits = 0;
        for b in all {
            let bit = button_bit(b).unwrap();
            assert_eq!(bits & bit, 0, "{b:?} shares a bit");
            bits |= bit;
        }
        let mut p = RealPad::default();
        p.axis(Axis::TriggerLeft, i16::MAX);
        p.axis(Axis::TriggerRight, i16::MAX);
        bits |= p.state().buttons;
        assert_eq!(bits, btn::ALL);
    }

    #[test]
    fn a_press_and_a_release() {
        let mut p = RealPad::default();
        p.button(Button::East, true);
        p.button(Button::DPadUp, true);
        assert_eq!(p.state().buttons, btn::EAST | btn::UP);
        p.button(Button::East, false);
        assert_eq!(p.state().buttons, btn::UP);
        p.button(Button::Touchpad, true);
        assert_eq!(p.state().buttons, btn::UP, "no bit for the touchpad");
        assert!(p.state().connected);
    }

    #[test]
    fn sticks_have_the_boards_round_dead_zone() {
        assert_eq!(stick(0, 0), Stick { x: 0, y: 0 });
        assert_eq!(stick(3000, -1000), Stick { x: 0, y: 0 }, "resting noise");
        assert_eq!(stick(i16::MAX, 0), Stick { x: 32767, y: 0 });
        assert_eq!(stick(i16::MIN, 0), Stick { x: -32767, y: 0 });
        assert_eq!(stick(0, i16::MIN), Stick { x: 0, y: -32767 }, "up");
        // Just past the zone the value starts again from (nearly) 0.
        let s = stick(4000, 0);
        assert!(s.x > 0 && s.x < 1000, "{s:?}");
        // Half way out stays in its direction.
        let s = stick(16384, 16384);
        assert_eq!(s.x, s.y);
        let mut p = RealPad::default();
        p.axis(Axis::RightX, -20000);
        p.axis(Axis::RightY, 20000);
        let st = p.state();
        assert!(st.right.x < 0 && st.right.y > 0);
        assert_eq!(st.left, Stick::default());
    }

    #[test]
    fn the_same_numbers_as_the_boards_pad_host() {
        // pad-host's map::stick at a few points (crates/pad-host/src/map.rs).
        assert_eq!(DEAD_ZONE, 3277);
        assert_eq!(stick(3277, 0), Stick { x: 0, y: 0 });
        assert_eq!(stick(32767, 0), Stick { x: 32767, y: 0 });
        assert_eq!(stick(-32767, 0), Stick { x: -32767, y: 0 });
        assert_eq!(stick(18022, 0), Stick { x: 16383, y: 0 });
    }

    #[test]
    fn triggers_scale_and_hold_their_bit_past_half_way() {
        assert_eq!(trigger(0), 0);
        assert_eq!(trigger(i16::MAX), TRIGGER_MAX);
        assert_eq!(trigger(-5), 0);
        let mut p = RealPad::default();
        p.axis(Axis::TriggerLeft, 10000);
        let s = p.state();
        assert_eq!(s.lt, 312);
        assert_eq!(s.buttons & btn::ZL, 0, "a light pull is no press");
        p.axis(Axis::TriggerLeft, 20000);
        assert_eq!(p.state().buttons, btn::ZL);
        p.axis(Axis::TriggerRight, i16::MAX);
        let s = p.state();
        assert_eq!(s.buttons, btn::ZL | btn::ZR);
        assert_eq!(s.rt, TRIGGER_MAX);
    }

    #[test]
    fn motion_in_the_consoles_units_and_axes() {
        let mut p = RealPad::default();
        assert_eq!(p.motion(), None, "nothing heard yet");
        // Lying flat: gravity on SDL's +y, the console's +z.
        p.accel([0.0, GRAVITY, 0.0]);
        assert_eq!(
            p.motion(),
            Some(Motion {
                accel: [0, 0, 4096],
                gyro: [0; 3]
            })
        );
        // Far end tipped down: gravity towards the player in SDL (+z)
        // reads as -y on the console (y is away from the player).
        p.accel([GRAVITY / 2.0, 0.0, GRAVITY]);
        assert_eq!(p.motion().unwrap().accel, [2048, -4096, 0]);
        // 90 degrees a second about each SDL axis.
        let q = core::f32::consts::FRAC_PI_2;
        p.gyro([q, 0.0, 0.0]);
        assert_eq!(p.motion().unwrap().gyro, [1440, 0, 0]);
        p.gyro([0.0, q, 0.0]);
        assert_eq!(p.motion().unwrap().gyro, [0, 0, 1440]);
        p.gyro([0.0, 0.0, q]);
        assert_eq!(p.motion().unwrap().gyro, [0, -1440, 0]);
        // Out of range and NaN stay in range.
        p.gyro([1000.0, f32::NAN, -1000.0]);
        assert_eq!(p.motion().unwrap().gyro, [32767, 32767, 0]);
    }

    #[test]
    fn only_a_real_change_wakes_the_console() {
        let mut p = RealPad::default();
        assert!(p.take_change(), "a pad that came is a change");
        assert!(!p.take_change());
        p.accel([1.0, 9.0, 2.0]);
        p.gyro([0.5, 0.0, 0.0]);
        assert!(!p.take_change(), "motion is not");
        p.axis(Axis::LeftX, 2000);
        assert!(!p.take_change(), "wobble inside the dead zone is not");
        p.axis(Axis::LeftX, 20000);
        assert!(p.take_change(), "out of the dead zone");
        p.axis(Axis::LeftX, 20500);
        assert!(!p.take_change(), "less than a step");
        p.axis(Axis::LeftX, 26000);
        assert!(p.take_change(), "a step");
        p.button(Button::South, true);
        assert!(p.take_change());
        p.axis(Axis::TriggerRight, 500);
        assert!(p.take_change(), "a trigger leaves 0");
    }

    #[test]
    fn keys_and_a_real_pad_together() {
        let keys = PadState {
            connected: true,
            buttons: btn::SOUTH,
            left: Stick { x: -32767, y: 0 },
            right: Stick { x: 0, y: 32767 },
            lt: TRIGGER_MAX,
            rt: 0,
        };
        let mut p = RealPad::default();
        p.button(Button::North, true);
        p.axis(Axis::LeftX, 1000); // inside the dead zone
        p.axis(Axis::RightX, 30000);
        p.axis(Axis::TriggerRight, 16384);
        let both = combine(&keys, &p.state());
        assert_eq!(both.buttons, btn::SOUTH | btn::NORTH);
        assert_eq!(both.left, keys.left, "the real stick rests: the keys'");
        assert!(both.right.x > 29000 && both.right.y == 0, "the real stick");
        assert_eq!(both.lt, TRIGGER_MAX);
        assert_eq!(both.rt, 511);
        assert!(both.connected);
        let unplugged = PadState::NONE;
        assert!(!combine(&unplugged, &p.state()).connected);
    }
}
