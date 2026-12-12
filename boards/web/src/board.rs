//! The web board: every part the console needs, made of browser things.
//! The parts only hold state; the page (`web/pocketme.js`) moves it in
//! and out through the exports in `lib.rs`.
//!
//! * Screen: the 320 x 240 panel as RGBA bytes, ready for a canvas.
//! * Touch, keys, pads: filled by `input::Controls`.
//! * Clock: the page's clock (set by the loop in `lib.rs`).
//! * Files: the sample card, compiled in (`card`).
//! * Store: 16 KB of fake flash, which the page keeps in the browser's
//!   localStorage after each change.
//! * Audio: the samples, queued for the page's Web Audio player.
//! * Log: lines handed to the page (the browser's console).
//! * Link: none (no debug link in a browser).

use board_api::game::{GameCallbacks, StartError};
use board_api::link::SECTOR;
use board_api::{
    Absent, Audio, Board, ByteOrder, Clock, Dir, Keys, LogOut, Pad, PadState, Parts, PixelSource,
    Rect, Screen, SendReport, Store, StoreError, Touch, TouchPoint,
};
use game_api::LinkedGame;

use crate::card::MemoryCard;

/// The panel: the CYD's 320 x 240.
pub const PANEL_W: u16 = 320;
pub const PANEL_H: u16 = 240;
const PIXELS: usize = PANEL_W as usize * PANEL_H as usize;

/// The screen: the panel's picture as RGBA bytes, row after row. Only
/// the presented areas change, as on the panel.
pub struct WebScreen {
    pub rgba: Vec<u8>,
    /// How many times `present` was called, in all.
    pub presents: u32,
    /// The backlight value last asked for (`None` before the first call).
    pub backlight: Option<u8>,
}

impl WebScreen {
    fn new() -> Self {
        let mut rgba = vec![0; PIXELS * 4];
        for px in rgba.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }
        WebScreen {
            rgba,
            presents: 0,
            backlight: None,
        }
    }

    /// One pixel as RGB565 again (for tests).
    pub fn pixel565(&self, x: u16, y: u16) -> u16 {
        let i = (usize::from(y) * usize::from(PANEL_W) + usize::from(x)) * 4;
        let (r, g, b) = (
            u16::from(self.rgba[i]),
            u16::from(self.rgba[i + 1]),
            u16::from(self.rgba[i + 2]),
        );
        ((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)
    }
}

/// An RGB565 colour as R, G, B bytes (the low bits copied from the high
/// ones, so white is 255, 255, 255).
pub fn rgb565_to_rgb(c: u16) -> [u8; 3] {
    let r = ((c >> 11) & 0x1F) as u8;
    let g = ((c >> 5) & 0x3F) as u8;
    let b = (c & 0x1F) as u8;
    [
        (r << 3) | (r >> 2),
        (g << 2) | (g >> 4),
        (b << 3) | (b >> 2),
    ]
}

impl Screen for WebScreen {
    const PANEL_W: u16 = PANEL_W;
    const PANEL_H: u16 = PANEL_H;

    fn present<S: PixelSource + ?Sized>(&mut self, src: &S, areas: &[Rect]) -> SendReport {
        let panel = Rect::new(0, 0, PANEL_W, PANEL_H);
        let mut row = [0u16; PANEL_W as usize];
        let mut pixels = 0;
        let mut sent = 0;
        for a in areas {
            let inside = a.intersect(&panel);
            if inside.is_empty() {
                continue;
            }
            let w = usize::from(inside.w);
            for y in inside.y..inside.bottom() {
                src.run(inside.x, y, Dir::Right, ByteOrder::Native, &mut row[..w]);
                let start = (usize::from(y) * usize::from(PANEL_W) + usize::from(inside.x)) * 4;
                for (px, &c) in self.rgba[start..start + w * 4]
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(&row[..w])
                {
                    px[..3].copy_from_slice(&rgb565_to_rgb(c));
                }
            }
            pixels += inside.area();
            sent += 1;
        }
        self.presents += 1;
        SendReport {
            areas: sent,
            pixels,
            send_us: 0,
            wait_us: 0,
        }
    }

    fn backlight(&mut self, level: u8) {
        self.backlight = Some(level);
    }
}

/// The clock: set by the board's loop from the page's clock.
#[derive(Default)]
pub struct WebClock {
    pub now_us: u64,
}

impl Clock for WebClock {
    fn now_us(&self) -> u64 {
        self.now_us
    }
}

/// Touch: the mouse or a finger on the picture.
#[derive(Default)]
pub struct WebTouch {
    pub at: Option<TouchPoint>,
    pub tap: Option<TouchPoint>,
}

impl Touch for WebTouch {
    fn read(&mut self) -> Option<TouchPoint> {
        self.at
    }

    fn take_tap(&mut self) -> Option<TouchPoint> {
        self.tap.take()
    }
}

/// The BOOT button: a key, or the page's BOOT button.
#[derive(Default)]
pub struct WebKeys {
    pub held: u16,
    pub pressed: u16,
}

impl Keys for WebKeys {
    fn held(&mut self) -> u16 {
        self.held
    }

    fn take_pressed(&mut self) -> u16 {
        core::mem::take(&mut self.pressed)
    }
}

/// The four pads (one per player): the keys' and the browser's pads
/// together (see `input`). No motion, no pairing radio.
#[derive(Default)]
pub struct WebPad {
    pub state: [PadState; 4],
    pub pressed: [u32; 4],
}

impl Pad for WebPad {
    fn read(&mut self, index: u8) -> PadState {
        self.state
            .get(usize::from(index))
            .copied()
            .unwrap_or(PadState::NONE)
    }

    fn take_pressed(&mut self, index: u8) -> u32 {
        let i = usize::from(index);
        match self.pressed.get_mut(i) {
            Some(p) if self.state[i].connected => core::mem::take(p),
            Some(p) => {
                *p = 0;
                0
            }
            None => 0,
        }
    }
}

/// The log: lines kept for the page to print, oldest first.
#[derive(Default)]
pub struct WebLog {
    pub lines: Vec<String>,
}

/// Most log lines kept for the page; older ones are dropped.
pub const LOG_KEEP: usize = 256;

impl LogOut for WebLog {
    fn line(&mut self, text: &str) {
        if self.lines.len() == LOG_KEEP {
            self.lines.remove(0);
        }
        self.lines.push(text.to_string());
    }
}

/// Size of the store: 4 sectors, 16 KB, as the simulator's.
pub const STORE_SIZE: usize = 4 * SECTOR as usize;

/// Saved settings: fake flash in memory. The page copies the bytes to
/// localStorage when `dirty` (and back in before the start).
pub struct WebStore {
    pub bytes: Vec<u8>,
    /// Changed since the page last kept a copy.
    pub dirty: bool,
}

impl Default for WebStore {
    fn default() -> Self {
        WebStore {
            bytes: vec![0xFF; STORE_SIZE],
            dirty: false,
        }
    }
}

impl WebStore {
    fn range(&self, offset: u32, len: usize) -> Result<core::ops::Range<usize>, StoreError> {
        let start = offset as usize;
        match start.checked_add(len) {
            Some(end) if end <= self.bytes.len() => Ok(start..end),
            _ => Err(StoreError::OutOfRange),
        }
    }
}

impl Store for WebStore {
    fn size(&self) -> u32 {
        self.bytes.len() as u32
    }
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), StoreError> {
        let r = self.range(offset, buf.len())?;
        buf.copy_from_slice(&self.bytes[r]);
        Ok(())
    }
    fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), StoreError> {
        if !offset.is_multiple_of(4) || !data.len().is_multiple_of(4) {
            return Err(StoreError::OutOfRange);
        }
        let r = self.range(offset, data.len())?;
        for (b, &d) in self.bytes[r].iter_mut().zip(data) {
            *b &= d; // like flash: bits only go from 1 to 0
        }
        self.dirty = true;
        Ok(())
    }
    fn erase_sector(&mut self, offset: u32) -> Result<(), StoreError> {
        if !offset.is_multiple_of(SECTOR) {
            return Err(StoreError::OutOfRange);
        }
        let r = self.range(offset, SECTOR as usize)?;
        self.bytes[r].fill(0xFF);
        self.dirty = true;
        Ok(())
    }
}

/// Most samples kept for the page: half a second. When the page cannot
/// keep up (a hidden tab), the oldest are dropped.
pub const AUDIO_KEEP: usize = game_api::sound::RATE as usize / 2;

/// The sound out: samples queued for the page's player.
#[derive(Default)]
pub struct WebAudio {
    pub queue: Vec<i16>,
    /// Samples taken so far.
    pub taken: u64,
}

impl Audio for WebAudio {
    fn push(&mut self, samples: &[i16]) -> usize {
        self.queue.extend_from_slice(samples);
        if self.queue.len() > AUDIO_KEEP {
            let drop = self.queue.len() - AUDIO_KEEP;
            self.queue.drain(..drop);
        }
        self.taken += samples.len() as u64;
        samples.len()
    }
}

/// The RAM the board lends the console while no game is loaded (the
/// chip's game data slot; `board_api::lent`).
pub const LENT_SIZE: usize = game_api::layout::DATA_SLOT_SIZE as usize;

/// The web board.
pub struct WebBoard {
    pub screen: WebScreen,
    pub touch: WebTouch,
    pub keys: WebKeys,
    pub pad: WebPad,
    pub clock: WebClock,
    pub files: MemoryCard,
    pub link: Absent,
    pub log: WebLog,
    pub store: WebStore,
    pub audio: WebAudio,
    /// The games linked into the program.
    pub games: &'static [LinkedGame],
    lent: Vec<u8>,
    /// A game is loaded: nothing is lent.
    pub loaded: bool,
}

impl Default for WebBoard {
    fn default() -> Self {
        Self::new()
    }
}

impl WebBoard {
    /// A board with a black screen, no input, the clock at 0, the sample
    /// card in and an erased store.
    pub fn new() -> Self {
        WebBoard {
            screen: WebScreen::new(),
            touch: WebTouch::default(),
            keys: WebKeys::default(),
            pad: WebPad::default(),
            clock: WebClock::default(),
            files: MemoryCard::default(),
            link: Absent,
            log: WebLog::default(),
            store: WebStore::default(),
            audio: WebAudio::default(),
            games: crate::games::GAMES,
            lent: vec![0; LENT_SIZE],
            loaded: false,
        }
    }
}

impl Board for WebBoard {
    type Screen = WebScreen;
    type Touch = WebTouch;
    type Keys = WebKeys;
    type Pad = WebPad;
    type Clock = WebClock;
    type Files = MemoryCard;
    type Link = Absent;
    type Log = WebLog;
    type Store = WebStore;
    type Audio = WebAudio;

    fn parts(&mut self) -> Parts<'_, Self> {
        self.parts_and_lent().0
    }

    fn parts_and_lent(&mut self) -> (Parts<'_, Self>, Option<&mut [u8]>) {
        let parts = Parts {
            screen: &mut self.screen,
            touch: &mut self.touch,
            keys: &mut self.keys,
            pad: &mut self.pad,
            clock: &mut self.clock,
            files: &mut self.files,
            link: &mut self.link,
            log: &mut self.log,
            store: &mut self.store,
            audio: &mut self.audio,
        };
        let lent = if self.loaded {
            None
        } else {
            Some(&mut self.lent[..])
        };
        (parts, lent)
    }

    /// Finds the game by its folder among the linked games. Every call
    /// ends the loan of the lent RAM, as the chip's loader writes over it.
    fn start_game(&mut self, folder: &str) -> Result<GameCallbacks, StartError> {
        let got = if !self.files.inserted {
            Err(StartError::NotFound)
        } else {
            match self.games.iter().find(|g| g.folder == folder) {
                Some(g) => g
                    .open(&game_api::UNWIND_CONSOLE_API)
                    .map_err(StartError::from),
                None => Err(StartError::NotFound),
            }
        };
        self.lent.fill(0);
        self.loaded = got.is_ok();
        got
    }

    fn end_game(&mut self) {
        self.lent.fill(0);
        self.loaded = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb565_white_black_and_pure_colours() {
        assert_eq!(rgb565_to_rgb(0xFFFF), [255, 255, 255]);
        assert_eq!(rgb565_to_rgb(0), [0, 0, 0]);
        assert_eq!(rgb565_to_rgb(0xF800), [255, 0, 0]);
        assert_eq!(rgb565_to_rgb(0x07E0), [0, 255, 0]);
        assert_eq!(rgb565_to_rgb(0x001F), [0, 0, 255]);
    }

    #[test]
    fn the_store_behaves_like_flash_and_says_when_it_changed() {
        let mut s = WebStore::default();
        assert!(!s.dirty);
        s.write(8, &[0x0F, 0xF0, 0x12, 0x34]).unwrap();
        s.write(8, &[0xFF, 0x0F, 0xFF, 0xFF]).unwrap();
        assert!(s.dirty);
        let mut b = [0; 4];
        s.read(8, &mut b).unwrap();
        assert_eq!(b, [0x0F, 0x00, 0x12, 0x34]);
        assert_eq!(s.write(2, &[0; 4]), Err(StoreError::OutOfRange));
        assert_eq!(s.erase_sector(100), Err(StoreError::OutOfRange));
        s.erase_sector(0).unwrap();
        s.read(8, &mut b).unwrap();
        assert_eq!(b, [0xFF; 4]);
    }

    #[test]
    fn the_audio_queue_keeps_half_a_second_at_most() {
        let mut a = WebAudio::default();
        a.push(&vec![1; AUDIO_KEEP]);
        a.push(&[2, 3]);
        assert_eq!(a.queue.len(), AUDIO_KEEP);
        assert_eq!(a.queue[AUDIO_KEEP - 2..], [2, 3]);
        assert_eq!(a.taken, AUDIO_KEEP as u64 + 2);
    }
}
