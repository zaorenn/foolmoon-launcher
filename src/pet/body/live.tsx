// The 3D figure on the page: read once, drawn only as often as its movement needs, and not at all when nobody sees it.
import { useEffect, useRef, useState } from 'react';
import type { Mood } from '../face';
import type { Trick } from '../made';
import { animLevel, useAnim } from '../../ui/anim';
import { Body } from './moves';
import { Painter } from './draw';
import { gltfModel } from './gltf';
import { dress, soundHero } from './hero';
import type { Figure } from './figure';
import { figure } from './shelf';
import type { Model } from './model';

const read = new Map<string, Promise<Model>>();
/** One figure at a time stays in memory. */
export function figureModel(f: Figure): Promise<Model> {
  const key = f.file ? 'file:' + f.file : soundHero(f).build;
  let m = read.get(key);
  if (!m) {
    read.clear();
    m = f.file ? figure(f.file).then(b => gltfModel(b)) : fetch(`${import.meta.env.BASE_URL}hero/${key}.glb`).then(r => { if (!r.ok) throw new Error('no figure'); return r.arrayBuffer(); }).then(b => gltfModel(b));
    read.set(key, m); m.catch(() => read.delete(key));
  }
  return f.file ? m : m.then(x => dress(x, soundHero(f)));
}

/** Pictures of it for the places that show it small: the notch and the other apps. */
export async function figurePictures(f: Figure, moods: readonly Mood[], w = 200, h = 300): Promise<Partial<Record<Mood, string>>> {
  const m = await figureModel(f), c = document.createElement('canvas'); c.width = w; c.height = h;
  const p = new Painter(c, m), out: Partial<Record<Mood, string>> = {};
  for (const mood of moods) { const b = new Body(m); b.big = 1.6; b.still({ mood, trick: '', look: [0, 0], blink: false, dir: 0 }, 1.2); p.draw({ bones: b.bones, turn: 0.3 + b.turn, face: b.face, morphs: b.morphs }); out[mood] = c.toDataURL('image/webp', 0.9); }
  p.end(); return out;
}

/** Moods that hardly move: thirty pictures a second are enough, everything else gets sixty. */
const CALM = new Set<string>(['idle', 'sit', 'sleep', 'look', 'think', 'listen', 'read']);
export type LiveProps = { figure: Figure; mood: Mood; trick?: Trick | ''; eye?: [number, number]; blink?: boolean; dir?: number; /** nobody is there: it holds its pose */ still?: boolean; /** the figure's height within the canvas, and how far its feet are from the lower edge, in pixels */ tall: number; foot: number; width: number; height: number; className?: string; style?: React.CSSProperties; onFail?: () => void };

export function LiveFigure({ figure: f, still = false, tall, foot, width, height, className, style, onFail, ...now }: LiveProps) {
  const at = useRef<HTMLDivElement>(null), said = useRef(now), wake = useRef(() => {}), anim = useAnim(), [m, setM] = useState<Model | null>(null), key = JSON.stringify(f);
  said.current = now;
  const fail = useRef(onFail); fail.current = onFail;
  useEffect(() => { let on = true; figureModel(f).then(x => { if (on) setM(x); }, () => { if (on) fail.current?.(); }); return () => { on = false; }; }, [key]);
  useEffect(() => {
    if (!m || !at.current) return;
    // a canvas of its own for each painter: one whose surface was given back cannot be drawn on again
    const c = document.createElement('canvas'), k = 2; // always twice as fine: at a pet's size the thin lines need it, and it is still a small picture
    c.width = Math.round(width * k); c.height = Math.round(height * k); c.style.cssText = `display:block;width:${width}px;height:${height}px;pointer-events:none`;
    let p: Painter; try { p = new Painter(c, m); } catch { fail.current?.(); return; }
    at.current.append(c);
    const b = new Body(m), see = (height / tall) * m.tall, shot = { zoom: (1.16 * tall) / height, up: see * (0.5 - foot / height) - m.tall * 0.5 };
    b.big = tall < 260 ? 1.6 : 1.3;
    let id = 0, was = 0, lost = false, drawn = 0, late = false;
    const step = (dt: number) => { const n = said.current, swing = n.mood === 'drag' ? Number(at.current?.closest<HTMLElement>('.stage')?.style.getPropertyValue('--swing')) || 0 : 0; b.step(dt, { mood: n.mood, trick: n.trick ?? '', look: n.eye ?? [0, 0], blink: !!n.blink, dir: n.dir ?? 1, swing }); };
    const draw = () => { if (!lost) p.draw({ bones: b.bones, turn: 0.22 + b.turn, face: b.face, morphs: b.morphs, ...shot }); };
    const stop = () => { clearTimeout(id); id = 0; };
    const tick = () => {
      const t = performance.now();
      if (!p.done()) { late = true; id = window.setTimeout(tick, 15); return; }
      // a PC that is slow at it rests for as long as the picture took
      if (late) { late = false; id = window.setTimeout(tick, Math.min(1000, t - drawn)); return; }
      const dt = Math.min(0.1, (t - was) / 1000); was = t;
      // small steps keep cloth calm however rarely it is drawn
      for (let left = dt; left > 0.001; left -= 1 / 30) step(Math.min(left, 1 / 30));
      draw(); drawn = performance.now(); const n = said.current; id = window.setTimeout(tick, n.trick || !CALM.has(n.mood) ? 15 : 33);
    };
    const go = () => { stop(); if (document.hidden) return; if (still || animLevel() !== 'full') { const n = said.current; b.still({ mood: n.mood, trick: '', look: [0, 0], blink: false, dir: 0 }, 1.2); draw(); return; } was = performance.now(); tick(); };
    // a new mood is seen at once, also between two pictures
    wake.current = go; b.still({ mood: said.current.mood, trick: '', look: [0, 0], blink: false, dir: 0 }, 0.5); go();
    const gone = (e: Event) => { e.preventDefault(); lost = true; stop(); fail.current?.(); };
    c.addEventListener('webglcontextlost', gone); document.addEventListener('visibilitychange', go);
    return () => { stop(); wake.current = () => {}; c.removeEventListener('webglcontextlost', gone); document.removeEventListener('visibilitychange', go); p.end(); c.remove(); };
  }, [m, still, anim, tall, foot, width, height]);
  useEffect(() => { wake.current(); }, [now.mood, now.trick]);
  return <div ref={at} className={'figure ' + (className ?? '')} style={{ width, height, ...style }} aria-hidden="true" />;
}
