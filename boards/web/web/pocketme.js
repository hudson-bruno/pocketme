// The PocketMe web board: loads the console (pocketme.wasm, built from
// boards/web) and gives it the browser's screen, keys, touch, gamepads,
// speakers and storage. No libraries and no build step: the program
// exports plain `pm_*` functions (boards/web/src/lib.rs).
//
// `start(canvas, options)` makes a console and returns a handle. The
// page (index.html) drives it from requestAnimationFrame; a test page
// can call `handle.frame(ms)` itself with its own clock.

const W = 320;
const H = 240;
const RATE = 22050; // the console's sound: 16-bit mono samples a second
const STORE_KEY = 'pocketme.store.v1';
const PLAYERS = 4;

// Text from the program's memory.
function text(mem, ptr, len) {
  return new TextDecoder().decode(new Uint8Array(mem.buffer, ptr, len));
}

function toBase64(bytes) {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) {
    s += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
  }
  return btoa(s);
}

function fromBase64(s) {
  const bin = atob(s);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

// options:
//   wasm: URL of the program (default 'pocketme.wasm')
//   storage: false to keep nothing between visits (tests)
//   onStop(message): the program stopped (a panic); the page must reload
//   onLog(line): a console log line
export async function start(canvas, options = {}) {
  let memory = null;
  let stopped = null;
  const imports = {
    env: {
      pm_panic(ptr, len) {
        stopped = text(memory, ptr, len);
      },
    },
  };
  const url = options.wasm || 'pocketme.wasm';
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: ${response.status}`);
  const bytes = await response.arrayBuffer();
  const { instance } = await WebAssembly.instantiate(bytes, imports);
  const pm = instance.exports;
  memory = pm.memory;
  pm.pm_init();

  // Saved settings: the store's 16 KB, as the page last kept them.
  const keep = options.storage !== false && typeof localStorage !== 'undefined';
  if (keep) {
    try {
      const saved = localStorage.getItem(STORE_KEY);
      if (saved) {
        const data = fromBase64(saved);
        const len = pm.pm_store_len();
        if (data.length === len) {
          new Uint8Array(memory.buffer, pm.pm_store_ptr(), len).set(data);
        }
      }
    } catch (e) {
      console.warn('pocketme: saved settings not read', e);
    }
  }
  pm.pm_start();

  const ctx = canvas.getContext('2d', { alpha: false });
  const image = ctx.createImageData(W, H);
  let audio = null; // { ctx, node, gain }
  let muted = false;

  function guard(f) {
    if (stopped !== null) return undefined;
    try {
      return f();
    } catch (e) {
      // A panic ends in `unreachable` after pm_panic gave its message.
      if (stopped === null) stopped = String(e);
      if (options.onStop) options.onStop(stopped);
      return undefined;
    }
  }

  function draw() {
    const ptr = pm.pm_screen_ptr();
    image.data.set(new Uint8ClampedArray(memory.buffer, ptr, W * H * 4));
    ctx.putImageData(image, 0, 0);
    const b = pm.pm_backlight();
    // The panel's backlight: 255 full, lower dims the picture.
    const level = b < 0 ? 1 : Math.max(0.08, b / 255);
    canvas.style.filter = level >= 0.999 ? '' : `brightness(${level.toFixed(3)})`;
  }

  function pumpSound() {
    const len = pm.pm_audio_len();
    if (len === 0) return;
    if (audio && !muted) {
      const src = new Int16Array(memory.buffer, pm.pm_audio_ptr(), len);
      const f = new Float32Array(len);
      for (let i = 0; i < len; i++) f[i] = src[i] / 32768;
      audio.node.port.postMessage(f, [f.buffer]);
    }
    pm.pm_audio_clear();
  }

  function keepStore() {
    if (!pm.pm_store_take_dirty() || !keep) return;
    try {
      const data = new Uint8Array(memory.buffer, pm.pm_store_ptr(), pm.pm_store_len());
      localStorage.setItem(STORE_KEY, toBase64(data));
    } catch (e) {
      console.warn('pocketme: settings not kept', e);
    }
  }

  function drainLog() {
    let n = pm.pm_log_count();
    while (n-- > 0) {
      const len = pm.pm_log_take();
      const line = text(memory, pm.pm_out_ptr(), len);
      if (options.onLog) options.onLog(line);
    }
  }

  // Gamepads: the first four connected, in the browser's order, are
  // players 1 to 4 (as the simulator hands out SDL's pads).
  const padWas = new Array(PLAYERS).fill(false);
  function pollPads() {
    const list = typeof navigator !== 'undefined' && navigator.getGamepads ? navigator.getGamepads() : [];
    let n = 0;
    for (const gp of list) {
      if (!gp || !gp.connected || n >= PLAYERS) continue;
      let bits = 0;
      for (let i = 0; i < gp.buttons.length && i < 32; i++) {
        if (gp.buttons[i].pressed) bits |= 1 << i;
      }
      const ax = (i) => Math.round((gp.axes[i] || 0) * 32767);
      const trig = (i) => Math.round(((gp.buttons[i] && gp.buttons[i].value) || 0) * 1023);
      pm.pm_pad(n, 1, bits >>> 0, ax(0), ax(1), ax(2), ax(3), trig(6), trig(7));
      padWas[n] = true;
      n++;
    }
    for (; n < PLAYERS; n++) {
      if (padWas[n]) {
        pm.pm_pad(n, 0, 0, 0, 0, 0, 0, 0, 0);
        padWas[n] = false;
      }
    }
  }

  const encoder = new TextEncoder();
  function key(code, down) {
    return guard(() => {
      const b = encoder.encode(code).subarray(0, 64);
      new Uint8Array(memory.buffer, pm.pm_inbox_ptr(), 64).set(b);
      return pm.pm_key(b.length, down ? 1 : 0) === 1;
    });
  }

  // The panel pixel under a pointer.
  function panelAt(e) {
    const r = canvas.getBoundingClientRect();
    const x = Math.floor(((e.clientX - r.left) * W) / r.width);
    const y = Math.floor(((e.clientY - r.top) * H) / r.height);
    return [x, y];
  }

  const handle = {
    pm,
    get stopped() {
      return stopped;
    },
    // One page frame at the page's clock (ms). Draws a new picture.
    frame(ms) {
      return guard(() => {
        pollPads();
        const fresh = pm.pm_frame(ms) === 1;
        if (fresh) draw();
        pumpSound();
        keepStore();
        drainLog();
        return fresh;
      });
    },
    draw: () => guard(draw),
    key,
    releaseKeys: () => guard(() => pm.pm_release_keys()),
    boot: (down) => guard(() => pm.pm_boot(down ? 1 : 0)),
    touch: (x, y) => guard(() => pm.pm_touch(x, y)),
    lift: () => guard(() => pm.pm_lift()),
    page: () => pm.pm_page(), // 0 boot, 1 home, 2 a game
    homeSelected: () => pm.pm_home_selected(),
    frames: () => pm.pm_frames(),
    keyList() {
      const len = pm.pm_keys_text();
      return text(memory, pm.pm_out_ptr(), len)
        .split('\n')
        .filter((l) => l)
        .map((l) => l.split('\t'));
    },
    // Starts the speakers; call from a click or key press (browsers
    // only allow sound after one).
    async startSound() {
      if (audio) {
        await audio.ctx.resume();
        return;
      }
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return;
      const actx = new AC({ latencyHint: 'interactive' });
      const here = new URL('.', import.meta.url);
      await actx.audioWorklet.addModule(new URL('audio-worklet.js', here));
      const node = new AudioWorkletNode(actx, 'pocketme-sound', {
        numberOfInputs: 0,
        numberOfOutputs: 1,
        outputChannelCount: [2],
        processorOptions: { from: RATE },
      });
      node.connect(actx.destination);
      audio = { ctx: actx, node };
      await actx.resume();
    },
    get muted() {
      return muted;
    },
    set muted(m) {
      muted = m;
      if (m && audio) audio.node.port.postMessage('clear');
    },
    // Keyboard, pointer and focus handlers on the page.
    attach(target = window) {
      target.addEventListener('keydown', (e) => {
        if (e.ctrlKey || e.metaKey || e.altKey) return;
        if (e.repeat) {
          if (codes.has(e.code)) e.preventDefault();
          return;
        }
        if (key(e.code, true)) {
          codes.add(e.code);
          e.preventDefault();
        }
      });
      target.addEventListener('keyup', (e) => {
        if (codes.has(e.code)) {
          key(e.code, false);
          e.preventDefault();
        }
      });
      window.addEventListener('blur', () => handle.releaseKeys());
      document.addEventListener('visibilitychange', () => {
        if (document.hidden) handle.releaseKeys();
      });
      let down = null;
      canvas.addEventListener('pointerdown', (e) => {
        down = e.pointerId;
        canvas.setPointerCapture(e.pointerId);
        handle.touch(...panelAt(e));
        e.preventDefault();
      });
      canvas.addEventListener('pointermove', (e) => {
        if (down === e.pointerId) handle.touch(...panelAt(e));
      });
      const up = (e) => {
        if (down !== e.pointerId) return;
        down = null;
        handle.lift();
      };
      canvas.addEventListener('pointerup', up);
      canvas.addEventListener('pointercancel', up);
      canvas.addEventListener('contextmenu', (e) => e.preventDefault());
    },
  };
  const codes = new Set();
  draw();
  return handle;
}
