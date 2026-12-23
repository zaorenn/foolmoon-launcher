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

  private constructor(readonly raw: MediaStreamTrack) { this.out = raw; }

  static async of(raw: MediaStreamTrack): Promise<Through> {
    const t = new Through(raw);
    try {
      const ctx = t.ctx = new AudioContext({ latencyHint: 'interactive' });
      await ctx.audioWorklet.addModule(code);
      const node = t.node = new AudioWorkletNode(ctx, 'moon-gate', { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [1], channelCount: 1, channelCountMode: 'explicit' });
      node.port.onmessage = e => { t.db = e.data.db; t.open = e.data.open; t.at = e.data.at; };
      const to = ctx.createMediaStreamDestination();
      ctx.createMediaStreamSource(new MediaStream([raw])).connect(node).connect(to);
      t.set();
      ctx.resume().catch(() => {});
      t.out = to.stream.getAudioTracks()[0];
    } catch {
      // heard as it is: a voice without a gate is better than none
      t.ctx?.close().catch(() => {});
      t.ctx = null; t.node = null;
    }
    return t;
  }
  /** Takes over what was set. */
  set() { this.node?.port.postMessage(voicing()); }
  stop() {
    this.node?.port.postMessage('end');
    this.raw.stop();
    if (this.out !== this.raw) this.out.stop();
    this.ctx?.close().catch(() => {});
    this.open = false; this.db = -100;
  }
}
