//! The games linked into the web board, as in the simulator
//! (`boards/desktop/src/games.rs`): the same game source, found by its
//! folder on the card. The home screen lists what the card holds; a game
//! starts only when it is also in this list.
//!
//! A new game: add it to Cargo.toml and one line below.
//! `tests/web.rs` checks this list against the sample card's folders.

use game_api::LinkedGame;

/// Every linked game, by its folder on the card.
// SAFETY (each line): the entry function is made by `game_kit::game!`.
pub static GAMES: &[LinkedGame] = &[
    unsafe { LinkedGame::new("BENCH", bench::game_entry) },
    unsafe { LinkedGame::new("CAMBER", camber::game_entry) },
    unsafe { LinkedGame::new("DRIVE3D", drive3d::game_entry) },
    unsafe { LinkedGame::new("HAIRPIN", hairpin::game_entry) },
    unsafe { LinkedGame::new("KESTREL", kestrel::game_entry) },
    unsafe { LinkedGame::new("LANDER", lander::game_entry) },
    unsafe { LinkedGame::new("LANTERN", lantern::game_entry) },
    unsafe { LinkedGame::new("MERCATOR", mercator::game_entry) },
    unsafe { LinkedGame::new("PADTEST", padtest::game_entry) },
    unsafe { LinkedGame::new("PROTO3D", proto3d::game_entry) },
    unsafe { LinkedGame::new("ROOFTOP", rooftop::game_entry) },
    unsafe { LinkedGame::new("SKIMMER", skimmer::game_entry) },
    unsafe { LinkedGame::new("STARDUST", stardust::game_entry) },
    unsafe { LinkedGame::new("TUNDRA", tundra::game_entry) },
];
