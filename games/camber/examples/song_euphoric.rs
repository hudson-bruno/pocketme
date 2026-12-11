//! "ZENITH", CAMBER's song on LAGOON and GLACIER, through the song lab:
//! the game's own notes and instruments ([`camber::zenith`]) in the
//! game's own bank ([`camber::bank::ZENITH`]).

#[path = "songlab/lab.rs"]
mod lab;

use camber::zenith::{HOOK, MUSIC, SONG};
use game_kit::sound::BankMaker;

const B: BankMaker<4096> = lab::bank(&MUSIC, &SONG);
static BANK: [u8; B.len()] = B.bytes();

fn main() {
    assert_eq!(
        &BANK[..],
        &camber::bank::ZENITH[..],
        "the lab builds the game's bank"
    );
    lab::run("euphoric", &BANK, &SONG, HOOK)
}
