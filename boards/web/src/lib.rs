//! The web board: the console's own code (console-core) in a web
//! browser, built to WebAssembly (`wasm32-unknown-unknown`), with the
//! games linked in from the same source as the simulator and the chip.
//! A page to try PocketMe before flashing a board. Like the simulator it
//! is not an emulator of the chip: it cannot show the chip's memory,
//! speed or radio.
//!
//! * [`board`]: the board's parts, made of browser things.
//! * [`input`]: keyboard, browser gamepads and touch, as the board's input.
//! * [`card`]: the sample card, compiled in.
//! * [`games`]: the games linked into the program.
//! * [`App`]: the console, its saved settings and the board's loop.
//!
//! No wasm-bindgen: the page (`web/pocketme.js`) calls the plain `pm_*`
//! functions below and reads the picture, the sound and the store
//! straight from the program's memory. The only import is
//! `env.pm_panic`, which hands the page a panic's message.

pub mod board;
pub mod card;
pub mod games;
pub mod input;

use std::cell::RefCell;

use board_api::Wake;
use board_api::link::LogOut;
use console_core::{Console, Page};
use settings_store::{SaveTimer, Saved, SettingsStore};

use crate::board::WebBoard;
use crate::input::{BrowserPad, Controls};

/// Where the settings start in the store (as in the simulator).
pub const SETTINGS_BASE: u32 = 0;

/// Most console steps in one call of [`App::frame`].
pub const MAX_STEPS_PER_FRAME: u32 = 4;

/// The longest time one page frame may move the console's clock on. A
/// longer gap (a hidden tab, a slow PC) is dropped: the console's time
/// slows down instead of jumping.
pub const MAX_FRAME_GAP_US: u64 = 100_000;

/// How far behind the page's clock a step may be set: a step that is due
/// longer ago runs at "now minus this" instead, so a slow computer never
/// piles up steps to catch up.
pub const MAX_LAG_US: u64 = 50_000;

/// The console on the web board, with its settings kept in the store.
pub struct App {
    pub console: Box<Console>,
    pub board: WebBoard,
    pub controls: Controls,
    store: SettingsStore,
    timer: SaveTimer,
    /// The console's last answer (`None` before the first step).
    wake: Option<Wake>,
    /// The page's clock at the last frame (milliseconds).
    last_ms: Option<f64>,
    /// The console's clock the next frame steps up to.
    time_us: u64,
    /// Bytes the page writes in (a key's code).
    pub inbox: Vec<u8>,
    /// Bytes the page reads out (a log line, the key list).
    pub out: Vec<u8>,
    /// `board.screen.presents` when the page last took the picture.
    shown: u32,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    /// The console and the board, not started (the page may put saved
    /// store bytes in first).
    pub fn new() -> Self {
        App {
            console: Box::new(Console::new()),
            board: WebBoard::new(),
            controls: Controls::new(),
            store: SettingsStore::new(SETTINGS_BASE),
            timer: SaveTimer::new(),
            wake: None,
            last_ms: None,
            time_us: 0,
            inbox: vec![0; 64],
            out: Vec::new(),
            shown: 0,
        }
    }

    /// Reads the settings from the store and gives them to the console
    /// (as the simulator's `Kept::start`). Call before the first frame.
    pub fn start(&mut self) {
        let settings = self.store.load(&mut self.board.store);
        self.console.set_brightness(settings.brightness);
        self.console.set_volume(settings.volume());
        if self.store.found() {
            let anim = console_core::boot::Anim::from_byte(settings.boot_anim());
            self.console.set_boot_anim(anim);
        }
        let line = format!(
            "settings: brightness {} volume {} boot anim {} ({})",
            settings.brightness,
            self.console.volume(),
            self.console.boot_anim().word(),
            if self.store.found() {
                "saved"
            } else {
                "default"
            }
        );
        self.board.log.line(&line);
    }

    /// One frame of the page at its clock `now_ms`: runs every console
    /// step that is due. Returns true when a new picture is ready.
    pub fn frame(&mut self, now_ms: f64) -> bool {
        let gap_us = match self.last_ms {
            Some(last) if now_ms > last => ((now_ms - last) * 1000.0) as u64,
            _ => 0,
        };
        self.last_ms = Some(now_ms);
        self.time_us += gap_us.min(MAX_FRAME_GAP_US);
        self.run_until(self.time_us);
        self.board.screen.presents != self.shown
    }

    /// Runs the steps due up to the console's clock `target`.
    pub fn run_until(&mut self, target: u64) {
        let mut input_changed = self.controls.take_changed();
        self.controls.apply(&mut self.board);
        let floor = target.saturating_sub(MAX_LAG_US);
        for _ in 0..MAX_STEPS_PER_FRAME {
            let at = match self.wake {
                None => target,
                Some(w) if w.on_input() && input_changed => target,
                Some(w) if w.deadline() <= target => w.deadline().max(floor),
                Some(_) => break,
            };
            let clock = &mut self.board.clock.now_us;
            *clock = (*clock).max(at);
            self.wake = Some(self.step());
            self.controls.apply(&mut self.board);
            input_changed = false;
        }
    }

    /// The page took the picture.
    pub fn picture_shown(&mut self) {
        self.shown = self.board.screen.presents;
    }

    /// One console step; then the settings are saved if they are due
    /// (the simulator's `Kept::step`).
    fn step(&mut self) -> Wake {
        let wake = self.console.step(&mut self.board);
        let now = self.board.clock.now_us;
        if self.console.take_settings_changed() {
            self.timer.changed(now);
        }
        if self.timer.due(now) {
            self.save(now);
        }
        match (wake, self.timer.deadline()) {
            (Wake::At(t), Some(d)) => Wake::At(t.min(d)),
            (Wake::InputOr(t), Some(d)) => Wake::InputOr(t.min(d)),
            (w, None) => w,
        }
    }

    fn save(&mut self, now: u64) {
        let new = self
            .store
            .current()
            .with_brightness(self.console.brightness())
            .with_volume(self.console.volume())
            .with_boot_anim(self.console.boot_anim().byte());
        let line = match self.store.save(&mut self.board.store, &new) {
            Ok(Saved::Unchanged) => return,
            Ok(Saved::Written { .. }) => format!(
                "settings: saved brightness {} volume {}",
                new.brightness,
                new.volume()
            ),
            Err(e) => {
                self.timer.changed(now);
                format!("settings: not saved: {e:?}")
            }
        };
        self.board.log.line(&line);
    }

    /// The page on show: 0 boot, 1 home, 2 a game.
    pub fn page(&self) -> u32 {
        match self.console.page() {
            Page::Boot => 0,
            Page::Home => 1,
            Page::Game => 2,
        }
    }

    /// The key list for the page: one `code<TAB>label` line per key.
    pub fn keys_text() -> String {
        let mut s = String::new();
        for (code, _, label) in input::KEYS.iter().chain(input::PLAYER2_KEYS) {
            s.push_str(code);
            s.push('\t');
            s.push_str(label);
            s.push('\n');
        }
        s
    }
}

thread_local! {
    /// The one console of the page (a browser runs this on one thread).
    static APP: RefCell<Option<Box<App>>> = const { RefCell::new(None) };
}

/// Runs `f` on the app, made at the first call.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|cell| {
        let mut slot = cell.borrow_mut();
        f(slot.get_or_insert_with(|| Box::new(App::new())))
    })
}

#[cfg(target_arch = "wasm32")]
mod js {
    #[link(wasm_import_module = "env")]
    unsafe extern "C" {
        /// Hands the page a panic's message (UTF-8) before the program
        /// stops (a browser build stops at a panic: `panic = "abort"`).
        pub fn pm_panic(ptr: *const u8, len: usize);
    }
}

/// Makes the console and its board. A panic's message goes to the page.
#[unsafe(no_mangle)]
pub extern "C" fn pm_init() {
    #[cfg(target_arch = "wasm32")]
    std::panic::set_hook(Box::new(|info| {
        let text = info.to_string();
        // SAFETY: the page's import only reads `len` bytes at `ptr`.
        unsafe { js::pm_panic(text.as_ptr(), text.len()) };
    }));
    with(|_| ());
}

/// Loads the settings from the store (after the page put its saved
/// bytes in, see [`pm_store_ptr`]).
#[unsafe(no_mangle)]
pub extern "C" fn pm_start() {
    with(App::start);
}

/// One page frame at the page's clock (milliseconds). Returns 1 when a
/// new picture is ready (see [`pm_screen_ptr`]), else 0.
#[unsafe(no_mangle)]
pub extern "C" fn pm_frame(now_ms: f64) -> u32 {
    with(|a| u32::from(a.frame(now_ms)))
}

/// The panel picture: 320 x 240 RGBA bytes. Marks it as shown.
#[unsafe(no_mangle)]
pub extern "C" fn pm_screen_ptr() -> *const u8 {
    with(|a| {
        a.picture_shown();
        a.board.screen.rgba.as_ptr()
    })
}

/// The backlight value (0 to 255), or -1 before the console set it.
#[unsafe(no_mangle)]
pub extern "C" fn pm_backlight() -> i32 {
    with(|a| a.board.screen.backlight.map_or(-1, i32::from))
}

/// Where the page writes a key's code (64 bytes) for [`pm_key`].
#[unsafe(no_mangle)]
pub extern "C" fn pm_inbox_ptr() -> *mut u8 {
    with(|a| a.inbox.as_mut_ptr())
}

/// A key (its code is the first `len` bytes of the inbox) went down
/// (`down` 1) or up (0). Returns 1 when it is one of the console's keys.
#[unsafe(no_mangle)]
pub extern "C" fn pm_key(len: u32, down: u32) -> u32 {
    with(|a| {
        let len = (len as usize).min(a.inbox.len());
        let code = String::from_utf8_lossy(&a.inbox[..len]).into_owned();
        u32::from(a.controls.key(&code, down != 0))
    })
}

/// Lets go of every key (the page lost the keyboard).
#[unsafe(no_mangle)]
pub extern "C" fn pm_release_keys() {
    with(|a| a.controls.release_all_keys());
}

/// The board's BOOT button down (1) or up (0), from the page's button.
#[unsafe(no_mangle)]
pub extern "C" fn pm_boot(down: u32) {
    with(|a| {
        if down != 0 {
            a.controls.press_by(0, input::Control::Boot);
        } else {
            a.controls.release_by(0, input::Control::Boot);
        }
    });
}

/// The finger (or mouse) on panel pixel (x, y).
#[unsafe(no_mangle)]
pub extern "C" fn pm_touch(x: i32, y: i32) {
    with(|a| a.controls.touch(x, y));
}

/// The finger left the panel.
#[unsafe(no_mangle)]
pub extern "C" fn pm_lift() {
    with(|a| a.controls.lift());
}

/// Player `n`'s browser gamepad (`present` 0: none). `buttons`: bit `i`
/// is standard button `i`; sticks -32767 to 32767; triggers 0 to 1023.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn pm_pad(
    n: u32,
    present: u32,
    buttons: u32,
    lx: i32,
    ly: i32,
    rx: i32,
    ry: i32,
    lt: u32,
    rt: u32,
) {
    let axis = |v: i32| v.clamp(-32767, 32767) as i16;
    let pad = (present != 0).then(|| BrowserPad {
        std_buttons: buttons,
        axes: [axis(lx), axis(ly), axis(rx), axis(ry)],
        lt: lt.min(1023) as u16,
        rt: rt.min(1023) as u16,
    });
    with(|a| a.controls.set_pad(n as usize, pad));
}

/// The sound queued so far: 16-bit samples at 22,050 a second. Read
/// [`pm_audio_len`] samples, then call [`pm_audio_clear`].
#[unsafe(no_mangle)]
pub extern "C" fn pm_audio_ptr() -> *const i16 {
    with(|a| a.board.audio.queue.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_audio_len() -> u32 {
    with(|a| a.board.audio.queue.len() as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_audio_clear() {
    with(|a| a.board.audio.queue.clear());
}

/// The store's bytes (`pm_store_len` of them): the page puts its saved
/// copy here before [`pm_start`], and keeps a new copy when
/// [`pm_store_take_dirty`] says it changed.
#[unsafe(no_mangle)]
pub extern "C" fn pm_store_ptr() -> *mut u8 {
    with(|a| a.board.store.bytes.as_mut_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_store_len() -> u32 {
    with(|a| a.board.store.bytes.len() as u32)
}

/// 1 when the store changed since the last call.
#[unsafe(no_mangle)]
pub extern "C" fn pm_store_take_dirty() -> u32 {
    with(|a| u32::from(core::mem::take(&mut a.board.store.dirty)))
}

/// Log lines waiting for the page.
#[unsafe(no_mangle)]
pub extern "C" fn pm_log_count() -> u32 {
    with(|a| a.board.log.lines.len() as u32)
}

/// Puts the oldest waiting log line into the out buffer and drops it
/// from the queue; returns its length (see [`pm_out_ptr`]).
#[unsafe(no_mangle)]
pub extern "C" fn pm_log_take() -> u32 {
    with(|a| {
        let line = if a.board.log.lines.is_empty() {
            String::new()
        } else {
            a.board.log.lines.remove(0)
        };
        a.out = line.into_bytes();
        a.out.len() as u32
    })
}

/// The key list (`code<TAB>label` lines) into the out buffer; returns
/// its length.
#[unsafe(no_mangle)]
pub extern "C" fn pm_keys_text() -> u32 {
    with(|a| {
        a.out = App::keys_text().into_bytes();
        a.out.len() as u32
    })
}

/// The out buffer of the last `pm_log_take` or `pm_keys_text`.
#[unsafe(no_mangle)]
pub extern "C" fn pm_out_ptr() -> *const u8 {
    with(|a| a.out.as_ptr())
}

/// The page on show: 0 boot, 1 home, 2 a game (for the page's tests).
#[unsafe(no_mangle)]
pub extern "C" fn pm_page() -> u32 {
    with(|a| a.page())
}

/// The tile selected on the home screen (for the page's tests).
#[unsafe(no_mangle)]
pub extern "C" fn pm_home_selected() -> u32 {
    with(|a| a.console.home().selected() as u32)
}

/// Frames the console made so far.
#[unsafe(no_mangle)]
pub extern "C" fn pm_frames() -> u32 {
    with(|a| a.console.frames())
}

/// Tiles on the home screen (for the page's tests).
#[unsafe(no_mangle)]
pub extern "C" fn pm_tiles() -> u32 {
    with(|a| a.console.home_games(&mut a.board).len() as u32)
}

/// Lines of a game's pause menu; the last is BACK TO HOME (for the
/// page's tests).
#[unsafe(no_mangle)]
pub extern "C" fn pm_pause_items() -> u32 {
    console_core::pause::GAME_ITEMS.len() as u32
}
