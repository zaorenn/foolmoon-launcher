// The Moon Pet's body and face, drawn the same on the taskbar and docked in the notch.

import { useEffect, useMemo, useState } from 'react';
import { litPath, phase } from '../ui/moon';
import { C, R, moonDots } from '../ui/halftone';

export type Mood = 'idle' | 'walk' | 'sit' | 'hop' | 'yawn' | 'look' | 'sleep' | 'happy' | 'drag' | 'dizzy' | 'think' | 'talk' | 'listen' | 'alarm';

/** The colour of the eyes: the dark of the body, so they read as holes in the dots. */
const INK = '#0a0708';

/** The halftone screen of the mark, as a whole round moon (no reflection) in the pet's box. */
function petDots(step: number) {
  const k = 40 / R;
  return moonDots(step).map(d => ({ x: +(60 + (d.x - C) * k).toFixed(1), y: +(62 + (d.y - C) * k).toFixed(1), r: +(d.r * k).toFixed(2), c: d.colour, core: d.core }));
}

type Layers = { base: string; rim: string; top: string };
const LAYERS = new Map<string, Layers>();
/** canvas pixels per unit of the 120-unit box: sharp up to a 240 px pet on a 2x screen */
const PX = 4;

/**
 * The moon's body and dots painted once into three pictures (under the rim, the lit rim, the
 * hot cores over it) instead of ~1,200 SVG circles under two blur filters, which the browser
 * repainted every time the pet breathed. Only the eyes and the mouth stay live SVG.
 */
function moonLayers(step: number, pp: number): Layers | null {
  const key = step + '|' + pp.toFixed(3);
  const hit = LAYERS.get(key);
  if (hit) return hit;
  const make = () => { const c = document.createElement('canvas'); c.width = c.height = 120 * PX; const g = c.getContext('2d'); if (g) g.scale(PX, PX); return [c, g] as const; };
  const [dotsC, d] = make(), [bloomC, b] = make(), [baseC, base] = make(), [rimC, rim] = make(), [topC, top] = make();
  if (!d || !b || !base || !rim || !top) return null;
  const dots = petDots(step);
  for (const x of dots) { d.fillStyle = x.c; d.beginPath(); d.arc(x.x, x.y, x.r, 0, 6.2832); d.fill(); }
  // feGaussianBlur 1.4 merged under the sharp dots
  b.save(); b.setTransform(1, 0, 0, 1, 0, 0); b.filter = `blur(${1.4 * PX}px)`; b.drawImage(dotsC, 0, 0); b.filter = 'none'; b.drawImage(dotsC, 0, 0); b.restore();
  const body = base.createRadialGradient(48.8, 44.4, 0, 48.8, 44.4, 64);
  body.addColorStop(0, '#1c1517'); body.addColorStop(0.5, '#0d0a0b'); body.addColorStop(1, '#040303');
  base.fillStyle = body; base.beginPath(); base.arc(60, 62, 40, 0, 6.2832); base.fill();
  base.save(); base.setTransform(1, 0, 0, 1, 0, 0); base.globalAlpha = 0.62; base.drawImage(bloomC, 0, 0); base.restore();
  // the lit part: the bloomed dots cut to today's phase
  rim.save(); rim.setTransform(1, 0, 0, 1, 0, 0); rim.drawImage(bloomC, 0, 0); rim.restore();
  rim.globalCompositeOperation = 'destination-in'; rim.fillStyle = '#fff'; rim.fill(new Path2D(litPath(pp, 60, 62, 40)));
  top.fillStyle = '#FFD0C4';
  for (const x of dots) { top.globalAlpha = +(Math.max(0.06, x.core) * 0.5).toFixed(2); top.beginPath(); top.arc(x.x, x.y, x.r * 0.42, 0, 6.2832); top.fill(); }
  top.globalAlpha = 0.06; top.strokeStyle = '#fff'; top.lineWidth = 1; top.beginPath(); top.arc(60, 62, 40, 0, 6.2832); top.stroke();
  const out = { base: baseC.toDataURL(), rim: rimC.toDataURL(), top: topC.toDataURL() };
  LAYERS.set(key, out);
  return out;
}

/**
 * The FoolMoon mark come to life: a red halftone moon on a dark body, lit as far as today's real
 * moon is, with two black eyes cut out of the dots that look toward `eye` (each axis -1…1).
 * `step` is the pitch of the dots; a small pet takes a coarser one. `id` keeps the gradients of
 * two pets on one page apart.
 */
export function PetFace({ mood, eye = [0, 0], blink = false, dir = 1, happy = false, id = 'pet', step = 1.25, className, style }: {
  mood: Mood; eye?: [number, number]; blink?: boolean; dir?: number; happy?: boolean; id?: string; step?: number; className?: string; style?: React.CSSProperties;
}) {
  const [p] = useState(phase);
  const look = mood === 'think' ? [0.25, -0.9] : mood === 'look' ? [0, -0.2] : eye;
  const ex = look[0] * 3.4 + (mood === 'walk' ? dir * 2 : 0);
  const ey = look[1] * 2.8;
  const closed = mood === 'sleep' || blink;
  const happyEyes = mood === 'happy' || happy;
  const wide = mood === 'listen' || mood === 'alarm' || mood === 'drag';
  const pp = p < 0.03 || p > 0.97 ? 0.03 : p;
  const u = (k: string) => `${id}-${k}`;
  const layers = useMemo(() => moonLayers(step, pp), [step, pp]);

  // the eyes and the mouth are drawn in the body's dark with a wide edge, so the dots they touch go too
  const eyeShape = (cx: number) => {
    if (closed) return <path d={`M${cx - 5} 62 h10`} stroke={INK} strokeWidth="3.6" strokeLinecap="round" />;
    if (happyEyes) return <path d={`M${cx - 5} 63 q5 -7 10 0`} stroke={INK} strokeWidth="4" fill="none" strokeLinecap="round" />;
    if (mood === 'dizzy') return <path className="spiral" d={`M${cx - 4} 57 l8 8 M${cx + 4} 57 l-8 8`} stroke={INK} strokeWidth="3.6" strokeLinecap="round" />;
    const h = wide ? 14 : mood === 'yawn' ? 4 : 11;
    return <rect x={cx - 3 + ex} y={61 - h / 2 + ey} width="6" height={h} rx="3" fill={INK} stroke={INK} strokeWidth="2.6" />;
  };
  const mouth = mood === 'talk' ? <rect className="mouth-talk" x="56" y="74" width="8" height="3" rx="1.5" fill={INK} stroke={INK} strokeWidth="2.2" />
    : mood === 'yawn' ? <ellipse className="mouth-yawn" cx="60" cy="76" rx="3.5" ry="4" fill={INK} stroke={INK} strokeWidth="2.6" />
    : null;

  return (
    <svg viewBox="0 0 120 120" className={className} style={style}>
      <defs>
        <radialGradient id={u('halo')} cx="50%" cy="50%" r="50%">
          <stop offset=".62" stopColor="#ff1f33" stopOpacity=".32" />
          <stop offset="1" stopColor="#ff1f33" stopOpacity="0" />
        </radialGradient>
      </defs>
      <circle className="glow" cx="60" cy="62" r="54" fill={`url(#${u('halo')})`} />
      {/* the body and the dots: faint on the shadowed side, full where today's moon is lit */}
      {layers ? <>
        <image href={layers.base} x="0" y="0" width="120" height="120" />
        <image className="rim" href={layers.rim} x="0" y="0" width="120" height="120" />
        <image href={layers.top} x="0" y="0" width="120" height="120" />
      </> : <circle cx="60" cy="62" r="40" fill="#0d0a0b" />}
      <g className="face" transform={`translate(${mood === 'walk' ? dir * 3 : ex * 0.4} ${ey * 0.3})`}>
        {eyeShape(50)}{eyeShape(70)}
        {mouth}
      </g>
    </svg>
  );
}

/** Blinks every few seconds, like the pet on the taskbar. */
export function useBlink() {
  const [blink, setBlink] = useState(false);
  useEffect(() => {
    let t = 0;
    const loop = () => { t = window.setTimeout(() => { setBlink(true); setTimeout(() => setBlink(false), 140); loop(); }, 2400 + Math.random() * 3600); };
    loop();
    return () => clearTimeout(t);
  }, []);
  return blink;
}

/** A line of an answer as the voice reads it: words light up as they are said. */
export type Said = { text: string; words: { start_ms: number; from: number; to: number }[]; elapsed: number };
