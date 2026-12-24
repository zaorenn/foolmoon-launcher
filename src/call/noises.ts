// The sound board's own sounds, made here out of tones and noise: no file is shipped, and nobody's recording is used.
export const MADE = ['drums', 'horn', 'clap', 'sad', 'ding', 'wrong', 'crickets', 'magic'] as const;

type C = OfflineAudioContext;
const tone = (c: C, type: OscillatorType, at: number, dur: number, from: number, to = from, vol = 0.4, soft = 0.008) => {
  const o = c.createOscillator(), g = c.createGain();
  o.type = type; o.frequency.setValueAtTime(from, at); o.frequency.exponentialRampToValueAtTime(to, at + dur);
  g.gain.setValueAtTime(0, at); g.gain.linearRampToValueAtTime(vol, at + soft); g.gain.setValueAtTime(vol, at + Math.max(soft, dur * 0.6)); g.gain.linearRampToValueAtTime(0, at + dur);
  o.connect(g).connect(c.destination); o.start(at); o.stop(at + dur);
};
const hiss = (c: C, at: number, dur: number, kind: BiquadFilterType, freq: number, vol: number, q = 0.8) => {
  const b = c.createBuffer(1, Math.ceil(dur * c.sampleRate), c.sampleRate), d = b.getChannelData(0);
  for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
  const s = c.createBufferSource(), f = c.createBiquadFilter(), g = c.createGain();
  s.buffer = b; f.type = kind; f.frequency.value = freq; f.Q.value = q;
  g.gain.setValueAtTime(vol, at); g.gain.exponentialRampToValueAtTime(0.001, at + dur);
  s.connect(f).connect(g).connect(c.destination); s.start(at);
};
const drum = (c: C, at: number, f: number) => { tone(c, 'sine', at, 0.2, f, f / 2.4, 0.8, 0.002); hiss(c, at, 0.09, 'highpass', 1800, 0.35); };

const HOW: Record<(typeof MADE)[number], [number, (c: C) => void]> = {
  // ba dum tss
  drums: [1.9, c => { drum(c, 0, 230); drum(c, 0.2, 150); drum(c, 0.46, 110); hiss(c, 0.48, 1.35, 'highpass', 6500, 0.5); }],
  horn: [1.5, c => { for (const [a, d] of [[0, 0.16], [0.21, 0.16], [0.42, 1]]) for (const f of [466, 470, 587]) tone(c, 'sawtooth', a, d, f, f * 0.985, 0.17); }],
  clap: [2.6, c => { for (let i = 0; i < 90; i++) { const t = Math.random() * 2.3; hiss(c, t, 0.05, 'bandpass', 900 + Math.random() * 1500, 0.55 * Math.min(1, (2.4 - t) * 1.2), 1.2); } }],
  sad: [2.6, c => { [311, 294, 277].forEach((f, i) => tone(c, 'sawtooth', i * 0.42, 0.38, f, f * 0.97, 0.22, 0.05)); tone(c, 'sawtooth', 1.26, 1.2, 262, 220, 0.24, 0.05); }],
  ding: [1.4, c => { tone(c, 'sine', 0, 1.3, 1318, 1318, 0.32); tone(c, 'sine', 0, 0.8, 2637, 2637, 0.12); }],
  wrong: [0.8, c => { for (const f of [147, 156]) tone(c, 'square', 0, 0.7, f, f, 0.2); }],
  crickets: [3, c => { for (let i = 0; i < 4; i++) for (let k = 0; k < 6; k++) tone(c, 'sine', i * 0.72 + k * 0.055, 0.035, 4300, 4450, 0.2, 0.004); }],
  magic: [1.6, c => { [784, 988, 1175, 1568, 1976, 2349].forEach((f, i) => tone(c, 'triangle', i * 0.08, 0.8, f, f, 0.16)); }],
};

export async function make(id: string): Promise<AudioBuffer> {
  const [secs, how] = HOW[id as keyof typeof HOW];
  const c = new OfflineAudioContext(1, Math.ceil(secs * 48_000), 48_000);
  how(c);
  return c.startRendering();
}
