// @ts-check
// What somebody says, cut into pieces at their pauses, for the captions. On the browser's sound thread at 16 000 samples a second.

const RATE = 16000, BLOCK = 512;

/** Gathers sound and gives back a piece when whoever speaks pauses, or has spoken for long. */
export class Pieces {
  constructor() {
    /** @type {Float32Array[]} */
    this.held = [];
    this.floor = 0.004;
    this.talk = 0;
    this.rest = 0;
  }
  /** @param {Float32Array} b a block of sound @returns {Float32Array | null} */
  take(b) {
    let e = 0;
    for (const x of b) e += x * x;
    const rms = Math.sqrt(e / b.length), s = b.length / RATE;
    // the room is learnt quickly when it gets quieter, slowly when it gets louder
    this.floor = rms < this.floor ? this.floor * 0.8 + rms * 0.2 : Math.min(0.02, this.floor * 1.0008);
    const loud = rms > Math.max(0.006, this.floor * 2.6);
    this.held.push(b);
    if (loud) { this.talk += s; this.rest = 0; } else this.rest += s;
    // a little of what came before the first word belongs to it
    if (!this.talk) { while (this.held.length > 10) this.held.shift(); return null; }
    if (this.rest < 0.6 && this.held.length * s < 9) return null;
    const whole = this.talk > 0.25 ? this.held : [];
    this.held = []; this.talk = 0; this.rest = 0;
    if (!whole.length) return null;
    const out = new Float32Array(whole.reduce((n, x) => n + x.length, 0));
    whole.reduce((n, x) => { out.set(x, n); return n + x.length; }, 0);
    return out;
  }
}

if (typeof AudioWorkletProcessor !== 'undefined') {
  registerProcessor('moon-ears', class extends AudioWorkletProcessor {
    constructor() {
      super();
      this.p = new Pieces();
      this.b = new Float32Array(BLOCK);
      this.n = 0;
      this.on = true;
      this.port.onmessage = () => { this.on = false; };
    }
    /** @param {Float32Array[][]} i */
    process(i) {
      const s = i[0]?.[0];
      if (s) for (const x of s) {
        this.b[this.n++] = x;
        if (this.n === BLOCK) { const w = this.p.take(this.b); this.b = new Float32Array(BLOCK); this.n = 0; if (w) this.port.postMessage(w, [w.buffer]); }
      }
      return this.on;
    }
  });
}
