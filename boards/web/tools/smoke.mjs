// Runs the built web program (pocketme.wasm) in Node, without a page:
// boots to home, starts every game from its tile, plays it ten seconds
// with keys held, and goes back home. Fails on a panic (in the browser
// that stops the page), on a game that stops with an error, or when a
// game does not start. This checks the WebAssembly build itself (its
// `web` profile: no overflow checks, panic = abort); tests/web.rs checks
// the same board code on the PC.
//
//   node boards/web/tools/smoke.mjs target/web-site/pocketme.wasm

import { readFileSync } from 'node:fs';

const path = process.argv[2];
if (!path) {
  console.error('usage: smoke.mjs <pocketme.wasm>');
  process.exit(2);
}

let memory;
let panic = null;
const { instance } = await WebAssembly.instantiate(readFileSync(path), {
  env: {
    pm_panic(ptr, len) {
      panic = new TextDecoder().decode(new Uint8Array(memory.buffer, ptr, len));
    },
  },
});
const pm = instance.exports;
memory = pm.memory;

const log = [];
let now = 0;
function frame() {
  now += 1000 / 60;
  try {
    pm.pm_frame(now);
  } catch (e) {
    fail(`stopped: ${panic ?? e}`);
  }
  pm.pm_audio_clear();
  let n = pm.pm_log_count();
  while (n-- > 0) {
    const len = pm.pm_log_take();
    log.push(new TextDecoder().decode(new Uint8Array(memory.buffer, pm.pm_out_ptr(), len)));
  }
}
function frames(n) {
  for (let i = 0; i < n; i++) frame();
}
function key(code, down) {
  const b = new TextEncoder().encode(code);
  new Uint8Array(memory.buffer, pm.pm_inbox_ptr(), 64).set(b);
  if (pm.pm_key(b.length, down ? 1 : 0) !== 1) fail(`${code} is no key`);
}
function tap(code) {
  key(code, true);
  frames(2);
  key(code, false);
  frames(2);
}
function fail(why) {
  console.error(`smoke: FAILED: ${why}`);
  console.error(log.slice(-20).join('\n'));
  process.exit(1);
}

pm.pm_init();
pm.pm_start();
for (let i = 0; pm.pm_page() !== 1; i++) {
  if (i > 60 * 30) fail('no home screen after 30 s');
  frame();
}

const tiles = pm.pm_tiles();
if (tiles < 1) fail('no tiles');

const started = Date.now();
for (let t = 0; t < tiles; t++) {
  while (pm.pm_home_selected() < t) tap('ArrowRight');
  tap('KeyZ');
  if (pm.pm_page() !== 2) fail(`tile ${t} did not start`);
  const f0 = pm.pm_frames();
  tap('Enter');
  tap('KeyZ');
  for (const k of ['KeyZ', 'ArrowUp', 'Digit2']) key(k, true);
  frames(60 * 10);
  pm.pm_release_keys();
  frames(2);
  if (pm.pm_page() !== 2) fail(`tile ${t} left the game`);
  if (log.some((l) => l.includes('stopped with an error'))) fail(`tile ${t} stopped with an error`);
  console.log(`smoke: tile ${t}: ${pm.pm_frames() - f0} frames in 10 s`);
  tap('Tab');
  for (let i = 1; i < pm.pm_pause_items(); i++) tap('ArrowDown');
  tap('KeyZ');
  if (pm.pm_page() !== 1) fail(`tile ${t}: not back home`);
}
console.log(`smoke: ok, ${tiles} games, ${((Date.now() - started) / 1000).toFixed(1)} s`);
