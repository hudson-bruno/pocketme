// The console's sound for the speakers: 16-bit mono samples at the
// console's rate (sent from pocketme.js as floats), changed to the
// sound card's rate. When the console sends nothing (nothing sounds, or
// the page fell behind) it plays silence, as the simulator does.

class PocketmeSound extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const from = options.processorOptions.from;
    this.step = from / sampleRate;
    this.most = Math.floor(from / 4); // a quarter second
    this.buf = new Float32Array(1 << 15); // about 1.5 s at 22,050
    this.read = 0; // position in source samples (fractional)
    this.write = 0;
    this.last = 0;
    this.port.onmessage = (e) => {
      if (e.data === 'clear') {
        this.read = this.write;
        return;
      }
      this.push(e.data);
    };
  }

  queued() {
    return this.write - Math.floor(this.read);
  }

  push(samples) {
    const mask = this.buf.length - 1;
    for (let i = 0; i < samples.length; i++) {
      this.buf[this.write & mask] = samples[i];
      this.write++;
    }
    // Never more than a quarter second behind: drop the oldest.
    if (this.queued() > this.most) this.read = this.write - this.most;
  }

  process(_inputs, outputs) {
    const out = outputs[0];
    const left = out[0];
    const mask = this.buf.length - 1;
    for (let i = 0; i < left.length; i++) {
      const at = Math.floor(this.read);
      if (at + 1 < this.write) {
        const f = this.read - at;
        const a = this.buf[at & mask];
        const b = this.buf[(at + 1) & mask];
        this.last = a + (b - a) * f;
        this.read += this.step;
      } else {
        // Nothing queued: let the last value fall to silence.
        this.last *= 0.995;
      }
      left[i] = this.last;
    }
    for (let c = 1; c < out.length; c++) out[c].set(left);
    return true;
  }
}

registerProcessor('pocketme-sound', PocketmeSound);
