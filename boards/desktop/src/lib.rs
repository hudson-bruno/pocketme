//! The simulator: the console's own code (console-core) on a desktop
//! board. Not an emulator of the chip: it cannot show memory limits,
//! speed, tearing or the radio. The board stays the judge of those.
//!
//! * [`board`]: the desktop board, every part of board-api on the PC.
//! * [`controls`]: keyboard, mouse or script, into the board's input.
//! * [`games`]: the games linked into the program.
//! * [`keymap`]: the one table of which key is which button.
//! * [`script`]: the frame-numbered input scripts.
//! * [`run`]: the board's loop, a fixed tick of simulated time.
//! * [`link`]: the debug link over TCP.
//! * [`picture`]: PNG files and fingerprints, no outside library.
//! * [`settings`]: the brightness kept in the store across restarts.
//! * [`fake_radio`]: the pairing radio's stand-in (board-api's scripted
//!   fake, shared by path).
//! * `audio` (feature `sound`): the sound out, WAV files.
//! * `window` (feature `window`): the SDL3 window.
//! * `gamepad` (feature `window`): a real gamepad's buttons, sticks,
//!   triggers and motion, as the board's pad state.

#[cfg(feature = "sound")]
pub mod audio;
pub mod board;
pub mod controls;
#[cfg(feature = "window")]
pub mod gamepad;
pub mod games;
pub mod keymap;
pub mod link;
pub mod picture;
pub mod run;
pub mod script;
pub mod settings;
#[cfg(feature = "window")]
pub mod window;

/// The pad's pairing radio: board-api's scripted fake radio
/// (`crates/board-api/src/fake_radio.rs`), compiled here from its source.
/// board-api exports it only with its `testing` feature, which is for
/// tests only, so the simulator takes the same file by path instead of
/// keeping a copy that could drift. The file names its types through
/// `crate::pair`, hence the small module below.
#[path = "../../../crates/board-api/src/fake_radio.rs"]
#[allow(rustdoc::broken_intra_doc_links)]
pub mod fake_radio;

/// What `fake_radio` reaches as `crate::pair`: board-api's pairing types.
mod pair {
    pub use board_api::pair::{FoundPad, PairFail, PairReq, PairState, SavedPad};
}

/// The sample card folder that comes with the simulator: one folder for
/// each linked game (see `games`), with its tile picture. See the README.
pub const SAMPLE_CARD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/card");
