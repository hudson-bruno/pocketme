//! The window (feature `window`), through SDL3.
//!
//! The 320x240 panel picture is shown at a whole-number size (2x, 3x,
//! ...) with sharp pixels. The keyboard stands in for the gamepad (the
//! table is in `keymap.rs`) and the mouse for the finger. The loop is
//! the one in `run.rs`: the PC's real clock only decides how many ticks
//! to run, so pausing does not move the console's time on.
//!
//! The overlay (F1) draws the areas of the last send as outlines, and a
//! line with the bytes a real panel would have been sent and the
//! modelled send time, and the backlight value. It is drawn on the
//! window only, never into the panel picture.
//!
//! With `sound`, the window plays what the console's synthesiser makes
//! (F2 turns it off and on). The samples come from simulated time, so
//! they are handed on as each tick makes them; when the PC falls behind
//! or pauses, the speakers play silence for a moment instead.
//!
//! Real gamepads (SDL's gamepad part; on Linux a Switch-mode pad comes
//! through SDL's HIDAPI driver on `/dev/hidraw*`) drive the players' pads
//! beside the keys: the first pad that comes is player 1, the next player
//! 2, up to the four players. The mapping is `gamepad.rs`; the README says
//! how to plug a pad in under WSL. When SDL cannot start its gamepad
//! part, the window says so once and goes on with the keyboard.
//!
//! The window also shows the backlight: a lower value draws the picture
//! darker (see `board::window_dim`). Only the window: screenshots (F12)
//! and fingerprints stay the console's own picture.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use board_api::Wake;
use sdl3::GamepadSubsystem;
use sdl3::event::{Event, WindowEvent};
use sdl3::gamepad::Gamepad;
use sdl3::joystick::JoystickId;
use sdl3::keyboard::Scancode;
use sdl3::mouse::MouseButton;
use sdl3::pixels::{Color, PixelFormat};
use sdl3::render::{BlendMode, FRect, ScaleMode, Texture, WindowCanvas};

use crate::board::{DesktopBoard, PANEL_H, PANEL_W, window_dim};
use crate::controls::{Controls, PADS, window_to_panel};
use crate::keymap;
use crate::picture;
use crate::run::Runner;

/// Most ticks run in one go when the PC fell behind. Beyond this the
/// simulator drops time instead of rushing to catch up.
const MAX_CATCH_UP: u32 = 4;

/// How the window behaves. Filled in from the command line.
pub struct WindowOptions {
    /// 2 makes a 640x480 window, 3 makes 960x720, and so on.
    pub scale: u32,
    /// Ticks a second: 30 or 60.
    pub fps: u32,
    /// Close by itself after this long, and never take the keyboard
    /// (for quick checks while someone is typing elsewhere).
    pub close_after: Option<Duration>,
    /// Where F12 saves screenshots.
    pub shots_dir: PathBuf,
    /// Start with the overlay on.
    pub overlay: bool,
    /// Start with the sound off (F2 switches it).
    pub mute: bool,
    /// Take real gamepads. Tests leave it off, so that what they check
    /// never depends on a pad plugged into the PC.
    pub gamepads: bool,
}

/// A real gamepad, open, and whose it is.
struct OpenPad {
    id: JoystickId,
    /// Kept open while it is there (closing happens when it is dropped).
    _pad: Gamepad,
    /// 0 is player 1.
    player: usize,
    /// SDL's name for it (only the name is ever printed).
    name: String,
}

/// The open window and the loop's state.
pub struct SimWindow {
    // The SDL context must stay alive while the window is open.
    sdl: sdl3::Sdl,
    canvas: WindowCanvas,
    texture: Texture<'static>,
    events: sdl3::EventPump,
    options: WindowOptions,
    /// What the keyboard and mouse are doing.
    pub controls: Controls,
    /// The board's loop (ticks and the console's wake time).
    pub runner: Runner,
    pub paused: bool,
    pub overlay: bool,
    /// N was pressed while paused: run one tick.
    step_once: bool,
    /// The window should close.
    quit: bool,
    /// `board.screen.presents` when the texture was last filled.
    copied_presents: u32,
    /// A tick sent something since the texture was last filled.
    texture_stale: bool,
    /// The tick of the last present (for the overlay).
    last_present_tick: u64,
    opened: Instant,
    /// Screenshots saved, in order.
    pub shots: Vec<PathBuf>,
    /// The speakers (`None`: none could be opened).
    #[cfg(feature = "sound")]
    speakers: Option<sdl3::audio::AudioStreamOwner>,
    pub muted: bool,
    /// SDL's gamepad part (`None`: off, or it could not start).
    gamepads: Option<GamepadSubsystem>,
    /// The real gamepads open now.
    open_pads: Vec<OpenPad>,
}

impl SimWindow {
    pub fn open(options: WindowOptions) -> Result<Self, String> {
        let quick = options.close_after.is_some();
        // A quick check must not take the keyboard from whoever is
        // typing in another window. The hint must be set before SDL
        // starts.
        if quick {
            sdl3::hint::set("SDL_WINDOW_ACTIVATE_WHEN_SHOWN", "0");
        }
        if options.gamepads {
            // A pad passed into WSL belongs to the simulator alone, and
            // a quick window never takes the focus: keep its events
            // coming when the window is not the focused one (SDL drops
            // them then by default).
            sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        }
        let sdl = sdl3::init().map_err(|e| e.to_string())?;
        let video = sdl.video().map_err(|e| e.to_string())?;
        let scale = options.scale.max(1);
        let mut builder = video.window(
            "PocketMe simulator",
            u32::from(PANEL_W) * scale,
            u32::from(PANEL_H) * scale,
        );
        builder.position_centered();
        if quick {
            let flags = builder.flags() | sdl3::video::WindowFlags::NOT_FOCUSABLE;
            builder.set_flags(flags);
        }
        let window = builder.build().map_err(|e| e.to_string())?;
        let mut canvas = window.into_canvas();
        canvas.set_blend_mode(BlendMode::Blend);
        // The texture borrows the "texture creator" for as long as it
        // lives. Both live until the program ends, so the creator is
        // simply kept for ever ("leaked"); this happens once.
        let creator = Box::leak(Box::new(canvas.texture_creator()));
        // The texture takes the panel's own colour format, RGB565, so no
        // colour conversion is needed.
        let mut texture = creator
            .create_texture_streaming(PixelFormat::RGB565, u32::from(PANEL_W), u32::from(PANEL_H))
            .map_err(|e| e.to_string())?;
        // Sharp pixels: each panel pixel becomes a solid square.
        texture.set_scale_mode(ScaleMode::Nearest);
        let events = sdl.event_pump().map_err(|e| e.to_string())?;
        #[cfg(feature = "sound")]
        let speakers = open_speakers(&sdl);
        let muted = options.mute;
        let gamepads = if options.gamepads {
            match sdl.gamepad() {
                Ok(g) => Some(g),
                Err(e) => {
                    eprintln!("note: no gamepads ({e}); the keyboard still works");
                    None
                }
            }
        } else {
            None
        };
        let mut w = SimWindow {
            sdl,
            canvas,
            texture,
            events,
            runner: Runner::new(options.fps),
            overlay: options.overlay,
            options: WindowOptions { scale, ..options },
            controls: Controls::new(),
            paused: false,
            step_once: false,
            quit: false,
            copied_presents: 0,
            texture_stale: true,
            last_present_tick: 0,
            opened: Instant::now(),
            shots: Vec::new(),
            #[cfg(feature = "sound")]
            speakers,
            muted,
            gamepads,
            open_pads: Vec::new(),
        };
        w.open_present_pads();
        w.update_title();
        Ok(w)
    }

    /// Says how many gamepads SDL sees now, and opens them. (SDL may
    /// also announce them again as added; `add_pad` takes each once.)
    fn open_present_pads(&mut self) {
        let Some(g) = &self.gamepads else {
            return;
        };
        match g.gamepads() {
            Ok(ids) => {
                println!("gamepads: SDL sees {}", ids.len());
                for id in ids {
                    self.add_pad(id);
                }
            }
            Err(e) => eprintln!("note: could not list the gamepads ({e})"),
        }
    }

    /// Player numbers (0 is player 1) that have a real gamepad now.
    pub fn real_pad_players(&self) -> Vec<usize> {
        self.open_pads.iter().map(|p| p.player).collect()
    }

    /// A gamepad came: open it for the first player without one.
    fn add_pad(&mut self, id: JoystickId) {
        let Some(g) = &self.gamepads else {
            return;
        };
        if self.open_pads.iter().any(|p| p.id == id) {
            return;
        }
        let name = g
            .name_for_id(id)
            .unwrap_or_else(|_| "a gamepad".to_string());
        let Some(player) = (0..PADS).find(|n| self.open_pads.iter().all(|p| p.player != *n)) else {
            println!("gamepad: {name}: every player has one already, not used");
            return;
        };
        let pad = match g.open(id) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("note: gamepad {name} could not be opened ({e})");
                return;
            }
        };
        use sdl3::sensor::SensorType;
        let motion = pad
            .sensor_set_enabled(SensorType::Accelerometer, true)
            .is_ok();
        let _ = pad.sensor_set_enabled(SensorType::Gyroscope, true);
        // The pad's player lights, where it has them.
        let _ = pad.set_player_index(player as u16);
        self.controls.plug_real(player, motion);
        let sensor = if motion {
            "with motion"
        } else {
            "no motion sensor"
        };
        println!("gamepad: {name} is player {} ({sensor})", player + 1);
        self.open_pads.push(OpenPad {
            id,
            _pad: pad,
            player,
            name,
        });
        self.update_title();
    }

    /// A gamepad left: close it, and the player loses it.
    fn remove_pad(&mut self, id: JoystickId) {
        let Some(i) = self.open_pads.iter().position(|p| p.id == id) else {
            return;
        };
        let gone = self.open_pads.remove(i);
        self.controls.unplug_real(gone.player);
        println!("gamepad: {} (player {}) left", gone.name, gone.player + 1);
        self.update_title();
    }

    /// Whose (0 is player 1) the open gamepad `id` is.
    fn player_of(&self, id: JoystickId) -> Option<usize> {
        self.open_pads.iter().find(|p| p.id == id).map(|p| p.player)
    }

    /// Lets a test put key presses and clicks into the window's queue,
    /// as if they came from the keyboard and mouse.
    pub fn event_queue(&self) -> Result<sdl3::EventSubsystem, String> {
        self.sdl.event().map_err(|e| e.to_string())
    }

    /// Runs until Esc, the close button, or `close_after`. Returns a
    /// short line on how the run went.
    pub fn run(
        &mut self,
        board: &mut DesktopBoard,
        mut step: impl FnMut(&mut DesktopBoard) -> Wake,
    ) -> String {
        let tick = Duration::from_micros(self.runner.tick_us);
        #[cfg(feature = "sound")]
        if self.speakers.is_some() {
            board.audio.live.get_or_insert_with(Vec::new);
        }
        let mut owed = Duration::ZERO;
        let mut last = Instant::now();
        loop {
            self.handle_events(board);
            if self.quit || self.time_is_up() {
                break;
            }
            let now = Instant::now();
            owed += now - last;
            last = now;
            let mut n = 0;
            if self.paused {
                owed = Duration::ZERO;
                if std::mem::take(&mut self.step_once) {
                    n = 1;
                }
            } else {
                while owed >= tick && n < MAX_CATCH_UP {
                    owed -= tick;
                    n += 1;
                }
                if owed >= tick {
                    owed = Duration::ZERO; // too far behind: drop it
                }
            }
            self.advance(board, n, &mut step);
            self.draw(board);
            let wait = if self.paused {
                Duration::from_millis(15)
            } else {
                tick.saturating_sub(owed)
            };
            std::thread::sleep(wait.max(Duration::from_millis(1)));
        }
        let secs = self.opened.elapsed().as_secs_f64();
        format!(
            "window: {} ticks and {} steps in {secs:.1} s",
            self.runner.tick, self.runner.steps
        )
    }

    /// Reads every waiting key and mouse event.
    pub fn handle_events(&mut self, board: &mut DesktopBoard) {
        let scale = self.options.scale;
        let events: Vec<Event> = self.events.poll_iter().collect();
        for event in events {
            match event {
                Event::Quit { .. } => self.quit = true,
                Event::KeyDown {
                    scancode: Some(key),
                    repeat,
                    ..
                } => match key {
                    Scancode::Escape => self.quit = true,
                    Scancode::P if !repeat => {
                        self.paused = !self.paused;
                        self.update_title();
                    }
                    Scancode::N => self.step_once = true,
                    Scancode::F1 if !repeat => self.overlay = !self.overlay,
                    Scancode::F2 if !repeat => {
                        self.muted = !self.muted;
                        self.update_title();
                    }
                    Scancode::F12 if !repeat => self.screenshot(board),
                    _ => {
                        if let Some((n, c)) = keymap::for_any_key(key.name())
                            && !repeat
                        {
                            // Player 2's pad plugs itself in at its first
                            // key.
                            let plug = n > 0 && !self.controls.players[n].pad.connected;
                            if plug {
                                self.controls.set_connected_by(n, true);
                            }
                            self.controls.press_by(n, c);
                            if plug || c == keymap::Control::MotionSwitch {
                                self.update_title();
                            }
                        }
                    }
                },
                Event::KeyUp {
                    scancode: Some(key),
                    ..
                } => {
                    if let Some((n, c)) = keymap::for_any_key(key.name()) {
                        self.controls.release_by(n, c);
                    }
                }
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } => self.controls.touch(window_to_panel(x, y, scale)),
                Event::MouseMotion {
                    mousestate,
                    x,
                    y,
                    xrel,
                    yrel,
                    ..
                } => {
                    if mousestate.left() && self.controls.touch.is_some() {
                        self.controls.touch(window_to_panel(x, y, scale));
                    }
                    // With `V` held, the mouse tilts the pad.
                    self.controls.tilt_by(xrel, yrel);
                }
                Event::MouseButtonUp {
                    mouse_btn: MouseButton::Left,
                    ..
                } => self.controls.lift(),
                Event::GamepadAdded { which, .. } => self.add_pad(which),
                Event::GamepadRemoved { which, .. } => self.remove_pad(which),
                Event::GamepadButtonDown { which, button, .. } => {
                    if let Some(n) = self.player_of(which) {
                        self.controls.update_real(n, |r| r.button(button, true));
                    }
                }
                Event::GamepadButtonUp { which, button, .. } => {
                    if let Some(n) = self.player_of(which) {
                        self.controls.update_real(n, |r| r.button(button, false));
                    }
                }
                Event::GamepadAxisMotion {
                    which, axis, value, ..
                } => {
                    if let Some(n) = self.player_of(which) {
                        self.controls.update_real(n, |r| r.axis(axis, value));
                    }
                }
                Event::GamepadSensorUpdated {
                    which,
                    sensor,
                    data,
                    ..
                } => {
                    use sdl3::sensor::SensorType;
                    if let Some(n) = self.player_of(which) {
                        match sensor {
                            SensorType::Accelerometer => {
                                self.controls.update_real(n, |r| r.accel(data));
                            }
                            SensorType::Gyroscope => {
                                self.controls.update_real(n, |r| r.gyro(data));
                            }
                            _ => {}
                        }
                    }
                }
                Event::Window {
                    win_event: WindowEvent::FocusLost,
                    ..
                } => {
                    // Keys let go in another window never come here.
                    self.controls.release_all();
                    self.controls.lift();
                }
                _ => {}
            }
        }
    }

    /// Runs `ticks` ticks of the console's loop.
    pub fn advance(
        &mut self,
        board: &mut DesktopBoard,
        ticks: u32,
        mut step: impl FnMut(&mut DesktopBoard) -> Wake,
    ) {
        for _ in 0..ticks {
            let info = self.runner.run_tick(board, &mut self.controls, &mut step);
            if info.presents > 0 {
                self.last_present_tick = info.frame;
                self.texture_stale = true;
            }
        }
        for p in self.runner.problems.drain(..).chain(board.take_problems()) {
            eprintln!("problem: {p}");
        }
        #[cfg(feature = "sound")]
        self.play(board);
    }

    /// Hands the samples the ticks made to the speakers.
    #[cfg(feature = "sound")]
    fn play(&mut self, board: &mut DesktopBoard) {
        let Some(live) = &mut board.audio.live else {
            return;
        };
        let samples = std::mem::take(live);
        let Some(s) = &self.speakers else {
            return;
        };
        if self.muted || samples.is_empty() {
            return;
        }
        // More than a quarter second waiting: the PC ran ahead (or the
        // device stalled). Start again from now rather than lag behind.
        let rate = game_api::sound::RATE as i32;
        if s.queued_bytes().unwrap_or(0) > rate / 2 {
            let _ = s.clear();
        }
        let _ = s.put_data_i16(&samples);
    }

    /// Draws the window: the panel picture, then the overlay if on.
    pub fn draw(&mut self, board: &DesktopBoard) {
        self.show_picture(board);
        if self.overlay {
            self.draw_overlay(board);
        }
        self.canvas.present();
    }

    /// Draws the panel picture into the window's back buffer (not shown
    /// yet). Fills the texture only when the picture changed.
    fn show_picture(&mut self, board: &DesktopBoard) {
        if self.texture_stale || self.copied_presents != board.screen.presents {
            // RGB565 in the PC's own byte order, as the texture expects.
            let bytes: Vec<u8> = board
                .screen
                .image
                .iter()
                .flat_map(|p| p.to_ne_bytes())
                .collect();
            let _ = self.texture.update(None, &bytes, usize::from(PANEL_W) * 2);
            self.copied_presents = board.screen.presents;
            self.texture_stale = false;
        }
        // The backlight: the window shows the picture darker.
        let m = window_dim(board.screen.backlight);
        self.texture.set_color_mod(m, m, m);
        self.canvas.set_draw_color(Color::RGB(0, 0, 0));
        self.canvas.clear();
        let _ = self.canvas.copy(&self.texture, None, None);
    }

    fn draw_overlay(&mut self, board: &DesktopBoard) {
        let s = self.options.scale as f32;
        let screen = &board.screen;
        let rects: Vec<FRect> = screen
            .last_areas
            .iter()
            .map(|a| {
                FRect::new(
                    f32::from(a.x) * s,
                    f32::from(a.y) * s,
                    f32::from(a.w) * s,
                    f32::from(a.h) * s,
                )
            })
            .collect();
        self.canvas.set_draw_color(Color::RGB(255, 230, 0));
        let _ = self.canvas.draw_rects(&rects);
        let r = screen.last_report;
        let budget = console_core::FRAME_US;
        let line1 = format!(
            "frame {}  last send {} ago: {} areas  {} px  {} bytes",
            self.runner.tick.saturating_sub(1),
            self.runner
                .tick
                .saturating_sub(1)
                .saturating_sub(self.last_present_tick),
            r.areas,
            r.pixels,
            screen.last_bytes
        );
        let light = match screen.backlight {
            Some(v) => v.to_string(),
            None => "-".to_string(),
        };
        let line2 = format!(
            "send {}.{} ms of {}.{} ms (model)  over: {}  light {light}",
            r.send_us / 1000,
            r.send_us % 1000 / 100,
            budget / 1000,
            budget % 1000 / 100,
            screen.over_budget
        );
        let h = 22.0;
        let w = self.canvas.window().size().0 as f32;
        let top = u32::from(PANEL_H) as f32 * s - h;
        self.canvas.set_draw_color(Color::RGBA(0, 0, 0, 170));
        let _ = self.canvas.fill_rect(FRect::new(0.0, top, w, h));
        self.canvas.set_draw_color(Color::RGB(255, 255, 255));
        let _ = self.canvas.draw_debug_text(&line1, (3.0, top + 2.0));
        if u64::from(r.send_us) > budget {
            self.canvas.set_draw_color(Color::RGB(255, 80, 80));
        }
        let _ = self.canvas.draw_debug_text(&line2, (3.0, top + 12.0));
    }

    /// Reads back what the window shows: the window's width and height in
    /// pixels and 8-bit red, green, blue bytes, row by row. This checks
    /// the window's own path (colour order and scaling).
    /// The picture is drawn again for this, without the overlay.
    pub fn read_back(&mut self, board: &DesktopBoard) -> Result<(usize, usize, Vec<u8>), String> {
        self.show_picture(board);
        let surface = self
            .canvas
            .read_pixels(None)
            .and_then(|s| s.convert_format(PixelFormat::RGB24))
            .map_err(|e| e.to_string())?;
        let (w, h, pitch) = (
            surface.width() as usize,
            surface.height() as usize,
            surface.pitch() as usize,
        );
        let rgb = surface.with_lock(|bytes| {
            bytes
                .chunks(pitch)
                .take(h)
                .flat_map(|row| row[..w * 3].iter().copied())
                .collect()
        });
        Ok((w, h, rgb))
    }

    fn update_title(&mut self) {
        let state = if self.paused {
            "  PAUSED (N: one frame, P: go on)"
        } else {
            ""
        };
        let motion = if self.controls.motion_on() {
            ""
        } else {
            "  motion off (M)"
        };
        let sound = if !cfg!(feature = "sound") {
            ""
        } else if self.muted {
            "  muted (F2)"
        } else {
            ""
        };
        let mut real = self.real_pad_players();
        real.sort_unstable();
        let p2 = if self.controls.players[1].pad.connected && !real.contains(&1) {
            "  P2 pad (number pad)"
        } else {
            ""
        };
        let real: String = real
            .iter()
            .map(|n| format!("  P{} gamepad", n + 1))
            .collect();
        let title = format!(
            "PocketMe simulator  {} ticks/s  x{}{motion}{real}{p2}{sound}{state}",
            self.options.fps, self.options.scale
        );
        let _ = self.canvas.window_mut().set_title(&title);
    }

    fn time_is_up(&self) -> bool {
        self.options
            .close_after
            .is_some_and(|limit| self.opened.elapsed() >= limit)
    }

    fn screenshot(&mut self, board: &DesktopBoard) {
        let path = self.options.shots_dir.join(format!(
            "shot-{:05}.png",
            self.runner.tick.saturating_sub(1)
        ));
        let (w, h) = (usize::from(PANEL_W), usize::from(PANEL_H));
        match picture::save_png(&path, &board.screen.image, w, h) {
            Ok(()) => {
                println!("screenshot saved: {}", path.display());
                self.shots.push(path);
            }
            Err(e) => eprintln!("could not save {}: {e}", path.display()),
        }
    }
}

/// The PC's speakers, 16-bit mono at the console's rate (SDL converts),
/// or `None` with a note when there are none.
#[cfg(feature = "sound")]
fn open_speakers(sdl: &sdl3::Sdl) -> Option<sdl3::audio::AudioStreamOwner> {
    use sdl3::audio::{AudioFormat, AudioSpec};
    let open = || -> Result<sdl3::audio::AudioStreamOwner, String> {
        let audio = sdl.audio().map_err(|e| e.to_string())?;
        let spec = AudioSpec {
            freq: Some(game_api::sound::RATE as i32),
            channels: Some(1),
            format: Some(AudioFormat::S16LE),
        };
        let stream = audio
            .default_playback_device()
            .open_device_stream(Some(&spec))
            .map_err(|e| e.to_string())?;
        stream.resume().map_err(|e| e.to_string())?;
        Ok(stream)
    };
    match open() {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("note: no sound ({e})");
            None
        }
    }
}
