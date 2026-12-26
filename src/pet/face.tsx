// The Moon Pet's body and face, drawn the same on the taskbar and docked in the notch.

import { useEffect, useMemo, useState } from 'react';
import { EYE, LINE, markInks, pieces } from '../ui/mark';
import { useWorn } from '../ui/worn';

export type Mood = 'idle' | 'walk' | 'sit' | 'hop' | 'yawn' | 'look' | 'sleep' | 'happy' | 'drag' | 'dizzy' | 'think' | 'talk' | 'listen' | 'alarm';

/**
 * The FoolMoon mark come to life. Its still parts are pictures cut from the logo's own drawing; the eyes, the star
 * and the line in the bar are live: the eyes look toward `eye` (each axis -1…1), and the line is its voice.
 * `bare` leaves the bar out, for a pet docked in the notch, which is that bar. `id` keeps two pets on one page apart.
 */
export function PetFace({ mood, eye = [0, 0], blink = false, dir = 1, happy = false, id = 'pet', bare = false, className, style }: {
  mood: Mood; eye?: [number, number]; blink?: boolean; dir?: number; happy?: boolean; id?: string; bare?: boolean; className?: string; style?: React.CSSProperties;
}) {
  const look = mood === 'think' ? [0.25, -0.9] : mood === 'look' ? [0, -0.2] : eye;
  const ex = look[0] * 4.4 + (mood === 'walk' ? dir * 2.4 : 0);
  const ey = look[1] * 3.6;
  const closed = mood === 'sleep' || blink;
  const happyEyes = mood === 'happy' || happy;
  const wide = mood === 'listen' || mood === 'alarm' || mood === 'drag';
  const x = useWorn(), p = useMemo(() => pieces(bare, x), [bare, x]), inks = useMemo(() => markInks(x), [x]);
  // the small drawing has bigger eyes, so they still read at 20 pixels
  const w = bare ? 8.5 : EYE.w, y = EYE.y;
  const stroke = { stroke: inks.eyes, strokeWidth: bare ? 5 : 3.6, strokeLinecap: 'round' as const, fill: 'none' };

  const eyeShape = (cx: number, n: number) => {
    if (closed) return <path key={n} d={`M${cx - 4.5} ${y + 2} h9`} {...stroke} />;
    if (happyEyes) return <path key={n} d={`M${cx - 5} ${y + 3} q5 -8 10 0`} {...stroke} />;
    if (mood === 'dizzy') return <path key={n} className="spiral" d={`M${cx - 4} ${y - 4} l8 8 M${cx + 4} ${y - 4} l-8 8`} {...stroke} />;
    const h = (wide ? 16 : mood === 'yawn' ? 5 : EYE.h) + (bare ? 2 : 0);
    return <rect key={n} x={cx - w / 2 + ex} y={y - h / 2 + ey} width={w} height={h} rx={Math.min(w, h) / 2} fill={inks.eyes} />;
  };
  // asleep the line is a dot, listening it is long, talking it moves
  const line = mood === 'sleep' ? 6 : mood === 'listen' ? 58 : happyEyes ? 44 : LINE.w;

  return (
    <svg viewBox={bare ? '12 4 114 114' : '0 0 128 128'} className={className} style={style}>
      <defs>
        <radialGradient id={`${id}-halo`} cx="50%" cy="50%" r="50%">
          <stop offset=".55" stopColor={inks.halo} stopOpacity=".3" />
          <stop offset="1" stopColor={inks.halo} stopOpacity="0" />
        </radialGradient>
      </defs>
      <circle className="glow" cx="64" cy="60" r="56" fill={`url(#${id}-halo)`} />
      <image href={p.back} width="128" height="128" />
      <image className="rim" href={p.moon} width="128" height="128" />
      <g className="face" transform={`translate(${mood === 'walk' ? dir * 2 : 0} 0)`}>
        {EYE.x.map(eyeShape)}
        {mood === 'yawn' && <ellipse className="mouth-yawn" cx="64" cy="70" rx="4" ry="4.6" fill={inks.eyes} />}
        {bare && mood === 'talk' && <rect className="mouth-talk" x="58" y="68" width="12" height="5" rx="2.5" fill={inks.line} />}
      </g>
      <image href={p.front} width="128" height="128" />
      {!bare && <image href={p.bar} width="128" height="128" />}
      {!bare && <rect className={'voice' + (mood === 'talk' ? ' mouth-talk' : '')} x={LINE.x - line / 2} y={LINE.y - LINE.h / 2} width={line} height={LINE.h} rx={LINE.h / 2} fill={inks.line} />}
      <image className="star" href={p.star} width="128" height="128" />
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
