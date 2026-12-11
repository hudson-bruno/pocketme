//! "ACID THRONE", CAMBER's song on FURNACE, through the song lab: the
//! game's own notes and instruments ([`camber::throne`]) in the game's
//! own bank ([`camber::bank::THRONE`]).

#[path = "songlab/lab.rs"]
mod lab;

use camber::throne::{HOOK, MUSIC, SONG};
use game_kit::sound::BankMaker;

const B: BankMaker<4096> = lab::bank(&MUSIC, &SONG);
static BANK: [u8; B.len()] = B.bytes();

fn main() {
    assert_eq!(
        &BANK[..],
        &camber::bank::THRONE[..],
        "the lab builds the game's bank"
    );
    lab::run("acid", &BANK, &SONG, HOOK)
}
