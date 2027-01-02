// One's 3D companion in the place of the camera (Luna): it is drawn here and goes out as any picture does, so the others need nothing for it. It
// speaks when one speaks oneself. Without a companion of one's own it is ours.
import { packs, settings } from '../ui/bridge';
import { figureOf } from '../pet/body/figure';
import { figureModel } from '../pet/body/live';
import { Body } from '../pet/body/moves';
import { Painter } from '../pet/body/draw';

const W = 640, H = 480;

/** `loud`: how loud one speaks now, 0 to 1. */
export async function figureTrack(hue: number, loud: () => number): Promise<MediaStreamTrack> {
  const id = (await settings.get().catch(() => null))?.pet_pack, own = id ? figureOf((await packs.get(id).catch(() => null))?.pet?.recipe) : null;
  const m = await figureModel(own ?? { hero: 1 }), c = document.createElement('canvas'), out = document.createElement('canvas');
  c.width = W; c.height = H; out.width = W; out.height = H;
  const p = new Painter(c, m), b = new Body(m), x = out.getContext('2d', { alpha: false })!, back = x.createRadialGradient(W / 2, H * 0.4, 20, W / 2, H * 0.5, W * 0.65);
  back.addColorStop(0, `hsl(${hue} 34% 34%)`); back.addColorStop(1, `hsl(${hue} 32% 13%)`);
  b.big = 1.3; b.still({ mood: 'idle', trick: '', look: [0, 0], blink: false, dir: 0 }, 1.2);
  const s = out.captureStream(0), t = s.getVideoTracks()[0] as CanvasCaptureMediaStreamTrack, beat = new Worker(new URL('./tick.worker.ts', import.meta.url), { type: 'module' });
  let was = performance.now(), spoke = -1e9, mouth = 0, blink = was + 2000, glance = was + 3000, look: [number, number] = [0, 0];
  const draw = () => {
    const now = performance.now(), dt = Math.min(0.2, (now - was) / 1000), v = loud();
    was = now;
    if (v > 0.04) spoke = now;
    mouth += (v - mouth) * (1 - Math.exp(-dt * 26));
    if (now > blink + 130) blink = now + 1800 + Math.random() * 4200;
    if (now > glance) { glance = now + 2200 + Math.random() * 4000; look = Math.random() < 0.5 ? [0, 0] : [Math.random() - 0.5, (Math.random() - 0.5) / 2]; }
    for (let left = dt; left > 0.001; left -= 1 / 30) b.step(Math.min(left, 1 / 30), { mood: now - spoke < 700 ? 'talk' : 'idle', trick: '', look, blink: now > blink, dir: 0 });
    // head and shoulders
    p.draw({ bones: b.bones, turn: 0.12 + b.turn, face: b.face, morphs: { ...b.morphs, mouth }, zoom: 2.2, up: m.tall * 0.33 });
    x.fillStyle = back; x.fillRect(0, 0, W, H); x.drawImage(c, 0, 0);
    t.requestFrame();
  };
  // a PC that is slow at it waits until the last picture is done and then rests for as long as that took: they would pile up and hold the call
  let began = 0, next = 0, late = false;
  beat.onmessage = () => {
    const now = performance.now();
    if (now < next) return;
    if (!p.done()) { late = true; return; }
    if (late) { late = false; next = now + Math.min(1000, now - began); return; }
    began = now; draw();
    const took = performance.now() - now;
    if (took > 40) next = now + took + Math.min(1000, took);
  };
  draw(); began = performance.now();
  const stop = t.stop.bind(t);
  t.stop = () => { beat.terminate(); p.end(); stop(); };
  t.contentHint = 'motion';
  return t;
}
