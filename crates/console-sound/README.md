# console-sound

The console's synthesiser. A game never makes samples: it hands the
console a **sound bank** once (instruments, sound effects, songs) and,
in each call, a few 8-byte **sound commands** (`game_api::sound`). This
crate turns the two into 16-bit samples at 22,050 a second.

No std, no heap, no unsafe, no floating point. It depends only on
`game-api`; `console-core` uses it behind its feature `sound`.

## What is in it

- `Synth<ECHO>`: 8 game voices and 6 music channels (`VOICES`), a
  command queue (`QUEUE`, 64), the music player and an echo line of
  `ECHO` samples (0: no echo). `Synth::new()` is all zero bytes.
  - `push(at, cmd)`: a command for sample `at` of the synth's clock.
  - `render(bank, out)`: mixes the next `out.len()` samples (a multiple
    of `BLOCK`, 32) into `i32`s; `finish(mix, gain, out)` turns them
    into clipped `i16`s at a volume.
  - `pos()` (the sample clock), `busy()` (a voice or a song sounds),
    `queued()`, `music_pos()`, `dropped()`, `reset()`.
- Voices: saw, square with pulse width, triangle, sine and noise, a
  state-variable filter (low, band, high pass; the trapezoidal kind,
  stable at every cutoff and resonance, where the older Chamberlin
  filter rang at 11 kHz when opened bright with little resonance) with
  its own envelope,
  an ADSR volume envelope, vibrato, and pitch and volume slides.
- Effects: short programs of note, wait, slide and loop steps, played
  on any free voice (`ANY_VOICE` takes a silent voice, then one in
  release, then another effect, a held tone last).
- Songs: rows of up to 6 channels, patterns in an order list, a loop
  point, fade-out, and an echo with feedback. For dance music: the
  `SUPER` wave (three saws, the side ones detuned by the instrument's
  `unison`), the song's duck byte (each note on channel 0 pushes the
  other channels down and lets them come back over a few rows, the
  kick's pumping), the pattern effect `fN` (a channel's filter cutoff
  from that row on; on a row without a note it moves the held note's
  filter there over the row) and `rN` (the row's note played N times,
  evenly: rolls).
- `Blip`: the console's own small sounds (menu clicks, notices, the
  boot chime), with no bank and no game. One voice plays a queue of up
  to `BLIP_NOTES` (6) `Note`s one after the other: `Note::new(wave, hz,
  ms, level)`, `Note::rest(ms)`, `.slide(to_hz)`; waves `Sine`,
  `Triangle` and `Soft` (a triangle clipped at a third, brighter without
  a square's hard edges). Each note falls from its level to silence as
  the square of the time left, so it ends at zero by itself; the level
  follows its target through a 16-sample smoothing, and `play` on a
  sounding blip first fades the old sound out in 16 samples (under
  1 ms), so nothing clicks. `render(out)` adds its samples into the
  same `i32` mix as the synthesiser's, before `finish`; `busy()`,
  `left()`, `stop()`. `Blip::new()` is all zero bytes.

Everything runs in blocks of 32 samples: commands, effect steps, music
rows, envelopes and slides are taken at block starts; inside a block
only the oscillators, the filter and a straight volume ramp run per
sample. A bank is checked whole (length, CRC-32, every offset) before
the console takes it; a broken one is refused, and nonsense commands
never panic (`tests/synth.rs`).

## Memory

`size_of::<Synth<8192>>()` with the echo is about 20 KB of the
console's `GameSound` (25,096 bytes on the PC with the 4 KB bank, the
command list and the blip; `crates/console-core/tests/memory.rs` prints it).

## Tests

```bash
cargo test --offline
```

`tests/synth.rs` also checks the blip: silent when new, a note for its
length that ends at zero, a new queue that cuts the old one without a
jump, a slide that moves the pitch, and a full-level blip over a loud
mix that never clips.

CAMBER's `examples/sounds.rs` renders its bank through this crate to
WAV files on the PC (`cargo run --offline --release --example sounds --
../../.local/sound` from `games/camber`).
