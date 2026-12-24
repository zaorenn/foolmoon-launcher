// The microphone's sound goes through here before anybody hears it: its loudness is set, and what is too quiet to be a voice
// stays here. What does it is on the browser's sound thread (gate.worklet.js).
import code from './gate.worklet.js?url&no-inline';
import { LOW, voicing } from './voicing';

export class Through {
  /** What is sent; the microphone itself when the way through could not be made. */
  out: MediaStreamTrack;
  db = -100;
  /** Somebody speaks into it. */
  open = false;
  /** The loudness it opens at now. */
  at = LOW;
  private ctx: AudioContext | null = null;
  private node: AudioWorkletNode | null = null;
  private to: MediaStreamAudioDestinationNode | null = null;
  /** The voice alone, apart from what the sound board plays beside it. */
  private voice: GainNode | null = null;
  private sound: { src: AudioBufferSourceNode; end: () => void } | null = null;

  private constructor(readonly raw: MediaStreamTrack) { this.out = raw; }

  static async of(raw: MediaStreamTrack): Promise<Through> {
    const t = new Through(raw);
    try {
      const ctx = t.ctx = new AudioContext({ latencyHint: 'interactive' });
      await ctx.audioWorklet.addModule(code);
      const node = t.node = new AudioWorkletNode(ctx, 'moon-gate', { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [1], channelCount: 1, channelCountMode: 'explicit' });
      node.port.onmessage = e => { t.db = e.data.db; t.open = e.data.open; t.at = e.data.at; };
      const to = t.to = ctx.createMediaStreamDestination();
      const voice = t.voice = ctx.createGain();
      ctx.createMediaStreamSource(new MediaStream([raw])).connect(node).connect(voice).connect(to);
      t.set();
      ctx.resume().catch(() => {});
      t.out = to.stream.getAudioTracks()[0];
    } catch {
      // heard as it is: a voice without a gate is better than none
      t.ctx?.close().catch(() => {});
      t.ctx = null; t.node = null; t.voice = null; t.to = null;
    }
    return t;
  }
  /** Whether the voice goes out. What the sound board plays does either way: only then is the track open without a voice in it. */
  let(goes: boolean) {
    if (this.voice) this.voice.gain.value = goes ? 1 : 0;
    this.out.enabled = goes || (!!this.sound && !!this.voice);
  }
  /** Plays a sound to everybody and, softer, here. False when there is no way to. */
  play(b: AudioBuffer | null, goes: () => boolean, out: string, done: () => void): boolean {
    this.sound?.end();
    const { ctx, to } = this;
    if (!b || !ctx || !to || !this.voice) return false;
    const src = ctx.createBufferSource(), there = ctx.createGain(), here = ctx.createGain();
    src.buffer = b; there.gain.value = 0.7; here.gain.value = 0.4;
    src.connect(there).connect(to); src.connect(here).connect(ctx.destination);
    if (out) (ctx as AudioContext & { setSinkId?: (id: string) => Promise<void> }).setSinkId?.(out).catch(() => {});
    const end = () => {
      if (this.sound?.src !== src) return;
      src.onended = null;
      try { src.stop(); } catch { /* it ended */ }
      there.disconnect(); here.disconnect();
      this.sound = null;
      this.let(goes());
      done();
    };
    src.onended = end;
    this.sound = { src, end };
    this.let(goes());
    // a sound is for a laugh, not a song
    src.start(0, 0, 15);
    return true;
  }
  /** Takes over what was set. */
  set() { this.node?.port.postMessage(voicing()); }
  stop() {
    this.sound?.end();
    this.node?.port.postMessage('end');
    this.raw.stop();
    if (this.out !== this.raw) this.out.stop();
    this.ctx?.close().catch(() => {});
    this.open = false; this.db = -100;
  }
}
