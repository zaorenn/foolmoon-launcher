// @ts-check
// The voice's way out of the microphone, on the browser's sound thread: how loud it is, and whether it is let through. Below the
// chosen loudness nothing goes, so keys and a fan are not heard between two sentences. Runs also while the window is put away,
// which a timer in the page does not.

/** Whether what comes in now is a voice. Kept apart from the sound itself so it can be tried without any. */
export class Gate {
  /** @param {number} rate samples a second */
  constructor(rate) {
    this.rate = rate;
    this.floor = -75;
    // the quietest moment of each half second, the last four seconds of them
    this.lows = [-75];
    this.low = 0;
    this.since = 0;
    this.even = -75;
    this.open = false;
    this.left = 0;
    this.db = -100;
  }
  /** The loudness it opens at: the chosen one, or a little over what the room sounds like.
   *  @param {number | null} at */
  opens(at) { return at === null ? Math.min(-36, Math.max(-58, this.floor + 14)) : at; }
  /** @param {number} rms @param {number} n samples it was taken over @param {number | null} at a loudness, or null for by itself */
  hear(rms, n, at) {
    const db = rms > 1e-5 ? 20 * Math.log10(rms) : -100, s = n / this.rate;
    // up at once, down slowly: the short gaps inside a word are not gaps
    this.db = db > this.db ? db : Math.max(db, this.db - 90 * s);
    // the room is what is left between words: somebody who speaks has gaps in four seconds, a fan has none
    this.even += (db - this.even) * Math.min(1, 20 * s);
    this.low = Math.min(this.low, this.even);
    this.since += s;
    if (this.since >= 0.5) { this.lows = [...this.lows.slice(-7), this.low]; this.low = 0; this.since = 0; }
    this.floor = Math.max(-85, Math.min(...this.lows));
    const th = this.opens(at);
    if (this.db >= th) { this.open = true; this.left = 0.32; } else if (this.open && this.db < th - 3) { this.left -= s; if (this.left <= 0) this.open = false; }
    return this.open;
  }
}

/** Samples it is held back, so the first sound of a word that opens the gate is still in it. */
const AHEAD = 480;

// @ts-ignore (only there on the sound thread)
const Base = typeof AudioWorkletProcessor === 'undefined' ? class {} : AudioWorkletProcessor;
class MoonGate extends Base {
  constructor() {
    super();
    // @ts-ignore
    this.rate = sampleRate;
    this.gate = new Gate(this.rate);
    this.how = { on: true, at: null, gain: 1 };
    this.ring = new Float32Array(AHEAD);
    this.i = 0;
    this.g = 0;
    this.told = 0;
    this.was = false;
    // @ts-ignore
    this.port.onmessage = e => { if (e.data === 'end') this.over = true; else this.how = e.data; };
  }
  /** @param {Float32Array[][]} ins @param {Float32Array[][]} outs */
  process(ins, outs) {
    if (this.over) return false;
    const x = ins[0]?.[0], y = outs[0][0], n = y.length, { on, at, gain } = this.how;
    let p = 0;
    for (let k = 0; k < n; k++) { const v = (x ? x[k] : 0) * gain; p += v * v; }
    const speaks = this.gate.hear(Math.sqrt(p / n), n, on ? at : -50), to = !on || speaks ? 1 : 0;
    // open within 4 ms, shut within 80: neither clicks
    const up = 1 / (0.004 * this.rate), dn = 1 / (0.08 * this.rate);
    for (let k = 0; k < n; k++) {
      const v = this.ring[this.i];
      this.ring[this.i] = (x ? x[k] : 0) * gain;
      this.i = (this.i + 1) % AHEAD;
      this.g = to > this.g ? Math.min(1, this.g + up) : Math.max(0, this.g - dn);
      // louder than there is room for is rounded off, not cut
      const o = v * this.g;
      y[k] = o > 0.9 || o < -0.9 ? Math.sign(o) * (0.9 + 0.1 * Math.tanh((Math.abs(o) - 0.9) * 10)) : o;
    }
    this.told += n;
    if (speaks !== this.was || this.told > this.rate / 20) {
      this.told = 0;
      this.was = speaks;
      // @ts-ignore
      this.port.postMessage({ db: this.gate.db, open: speaks, at: this.gate.opens(on ? at : -50) });
    }
    return true;
  }
}
// @ts-ignore
if (typeof registerProcessor === 'function') registerProcessor('moon-gate', MoonGate);
