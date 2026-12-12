# web-board: the console in a web browser

The console's own code (console-core) and the games, built to
WebAssembly and run in a web page: a way to try PocketMe before
flashing a board. Like the simulator (`boards/desktop`) it is **not**
an emulator of the ESP32 chip: speed, memory, tearing and radio are the
PC's, and only the board decides those.

## Building and running it

```sh
boards/web/build.sh                                  # into target/web-site
python3 -m http.server -d target/web-site 8000       # then open http://localhost:8000/
```

It needs only the pinned Rust 1.99.0 with its `wasm32-unknown-unknown`
target (`rust-toolchain.toml` here). No wasm-bindgen, wasm-pack, npm or
bundler: the program exports plain `pm_*` functions (`src/lib.rs`) and
the page (`web/pocketme.js`) calls them and reads the picture, the sound
and the store straight from the program's memory. The folder must be
served over http (a `file://` page cannot fetch the program); sound
needs `localhost` or https.

`build.sh` remaps the source paths that panic messages carry (to
`rust/...` and `~/...`) and stops when the program still holds the
builder's home folder: the site is meant to be public.

The site is four files: `index.html`, `pocketme.js`, `audio-worklet.js`
and `pocketme.wasm` (about 1.3 MB; every game and the sample card's
tiles are in it).

## What the page gives the console

| Board part | In the browser |
| --- | --- |
| Screen | a 320x240 canvas, scaled by a whole number with `image-rendering: pixelated`; the backlight dims it |
| Clock | the page's `requestAnimationFrame` time; the console sets its own pace (30 or 60 pictures a second, as the game asks) |
| Keys, pad | the keyboard (the simulator's keys, the list is under "Keys" on the page) and up to four gamepads (Gamepad API, standard layout, players in the browser's order) |
| Touch | the mouse or a finger on the canvas |
| Sound | Web Audio: an AudioWorklet changes the console's 22,050 samples a second to the sound card's rate |
| Store | 16 KB kept in `localStorage` (brightness, volume, boot animation) |
| Card | the simulator's sample card (`boards/desktop/card`), compiled in |
| BOOT | the BOOT button under the screen, or the key B |

The gamepad mapping copies the simulator's (`boards/desktop/src/gamepad.rs`):
the same dead zone, the same sticks-as-buttons rule, triggers past half
way also press ZL/ZR. The settings app (GAMEPADS, SETTINGS) is not in
this build: it is for pairing a Bluetooth pad on the board.

The page starts with a PRESS TO START box, because browsers allow sound
only after a click or key press. `index.html?autostart=1` skips it (for
tests; then there may be no sound).

## When something goes wrong

A WebAssembly program cannot catch a panic: a game that panics stops the
whole page, which then shows THE CONSOLE STOPPED with the message and a
RELOAD button. The `web` profile in the root `Cargo.toml` therefore
builds without overflow checks (as CAMBER is built for the chip): a sum
that runs over wraps round and shows as a wrong picture instead of a
stopped page. The PC tests (`tests/web.rs`, dev profile) keep the checks on.

A page in a hidden tab gets no frames; when it comes back, the console
goes on from where it was instead of racing to catch up.

## On the project's site

`.github/workflows/pages.yml` builds it into `play/` next to the
1-click installer whenever a release is published (or the workflow is
run by hand), from the same commit as the installer page: it installs
Rust 1.99.0 with the wasm32 target, fetches the crates of the
workspace's `Cargo.lock` and runs `build.sh`. The installer's top bar
links to `play/`, and the page's footer links back.

## Checks

`boards/desktop/check.sh` checks it with the other PC crates (or alone:
`boards/desktop/check.sh boards/web`):

- format, clippy (`-D warnings`) on the PC and for wasm32, and the tests
  (`tests/web.rs`: the linked games are the card's game folders; every
  game starts from its tile, runs ten seconds and goes home; the pace;
  sound from CAMBER; the settings kept in the store);
- the wasm build (`build.sh`), then `tools/smoke.mjs`, which runs the
  built program in Node and plays every game the same way (skipped with
  a note when `node` is missing).

`tools/shot.html` is a test page for pictures in a headless browser:
copy it next to a built site and open `shot.html#w600,tArrowRight,tKeyZ,w300`
(steps: `wN` N frames, `tCODE` tap a key, `hCODE` hold, `uCODE` let go).

## Adding a game

A new game is linked in here too: its line in `src/games.rs` and its
path dependency in `Cargo.toml`. `tests/web.rs` fails when the list and
the sample card's game folders differ.
