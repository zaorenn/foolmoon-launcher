// Settings ▸ Appearance ▸ Liquid glass: the glass everything is made of, tried on a piece of it that can be moved about.
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { useGlass } from '../ui/glass';
import { Ic } from '../ui/icons';
import { choice, isGlass, readTheme, toKind, type Look } from '../ui/look';
import { clearest, cssVars, finishOf, resolve, type Finish, type Glass, type MaterialId } from '../ui/material';
import { TEXT } from '../i18n/settings/glasslab';
import { useWallpaper } from './stage';
import './glasslab.css';

type Knob = 'gloss' | 'tint' | 'blur' | 'refract' | 'fringe' | 'clear' | 'shadow';
type Word = keyof typeof TEXT['en'];
const KNOBS: { k: Knob; t: Word; max?: number }[] = [
  { k: 'gloss', t: 'reflect' }, { k: 'tint', t: 'tint' }, { k: 'blur', t: 'blur', max: 60 },
  { k: 'refract', t: 'refract' }, { k: 'fringe', t: 'fringe' }, { k: 'clear', t: 'see' }, { k: 'shadow', t: 'shadow' },
];

/** Glass to start from; each says all seven, so putting one on leaves nothing of the last. */
export const GLASSES: { id: Word; f: Pick<Finish, Knob>; stone?: [string, string] }[] = [
  { id: 'clear', f: { gloss: 0.9, tint: 0.3, blur: 5, refract: 0.85, fringe: 0.5, clear: 0.88, shadow: 0.45 } },
  { id: 'regular', f: { gloss: 0.8, tint: 0.5, blur: 20, refract: 0.65, fringe: 0.35, clear: 0.7, shadow: 0.5 } },
  { id: 'frosted', f: { gloss: 0.6, tint: 0.4, blur: 46, refract: 0.4, fringe: 0.2, clear: 0.6, shadow: 0.5 } },
  { id: 'tinted', f: { gloss: 0.85, tint: 1, blur: 18, refract: 0.7, fringe: 0.4, clear: 0.62, shadow: 0.55 }, stone: ['#2a4fae', '#bcd4ff'] },
  { id: 'still', f: { gloss: 0.35, tint: 0.5, blur: 34, refract: 0.15, fringe: 0, clear: 0.35, shadow: 0.3 } },
];
const TINTS = ['#2a4fae', '#0f7a72', '#7a3aa8', '#a8323f', '#a86a1c', '#4a4f58'];
const PALE = ['#bcd4ff', '#bfeee6', '#e2ccff', '#ffd0d3', '#ffe2b0', '#e6e9ee'];

/** A piece of glass in the preview; what is behind it is the picture, so the page can bend it like the real one. */
function Piece({ glass, className, children, style, ...rest }: { glass: Glass; className: string } & React.HTMLAttributes<HTMLDivElement>) {
  const ref = useRef<HTMLDivElement>(null);
  useGlass(ref, { glass });
  return <div ref={ref} className={'lq ' + className} style={style} {...rest}>{children}</div>;
}

const NUDGE: Record<string, [number, number]> = { ArrowLeft: [-12, 0], ArrowRight: [12, 0], ArrowUp: [0, -12], ArrowDown: [0, 12] };

/** Settings ▸ Appearance, first of all: a theme, or liquid glass. One leaves nothing of the other anywhere. */
export function KindCard({ L, theme, look, onKind }: { L: 'tr' | 'en'; theme: string; look: Look; onKind: (glass: boolean) => void }) {
  const T = TEXT[L], th = readTheme(theme), wall = useWallpaper(), on = isGlass(look);
  const face = (glass: boolean) => cssVars(resolve(choice({ ...look, ...toKind(look, glass, true) }, th))) as CSSProperties;
  return (
    <section className="gk" role="radiogroup" aria-label={T.kind}>
      {([false, true]).map(g => (
        <button key={String(g)} type="button" role="radio" aria-checked={on === g} className={on === g ? 'on' : ''} onClick={() => { if (on !== g) onKind(g); }}>
          <span className="gk-face" style={wall ? { backgroundImage: `url(${wall})` } : undefined} aria-hidden="true"><span className={g ? 'lq' : 'gk-stone'} style={face(g)} /></span>
          <b>{g ? T.kindGlass : T.kindTheme}</b><small>{g ? T.kindGlassSub : T.kindThemeSub}</small>
        </button>
      ))}
    </section>
  );
}

export function GlassLab({ L, theme, look, onLook }: { L: 'tr' | 'en'; theme: string; look: Look; onLook: (patch: Partial<Look>) => void }) {
  const T = TEXT[L], th = readTheme(theme), wall = useWallpaper();
  const mat = look.material, x = resolve(choice(look, th));
  const day = x.tokens.light, f = x.finish, own = finishOf(mat);
  const [ground, setGround] = useState<'wall' | 'white' | 'black'>('wall');
  const [at, setAt] = useState<[number, number]>([0, 0]);
  const from = useRef<[number, number, number, number] | null>(null), stage = useRef<HTMLDivElement>(null), card = useRef<HTMLDivElement>(null);

  const set = (p: Partial<Finish>, more: Partial<Look> = {}) => onLook({ finish: { ...look.finish, ...p }, ...more });
  // the other tone keeps what was set, but how clear and how soft it is are its own
  const tone = (m: MaterialId) => { const { clear, blur, ...rest } = look.finish; onLook({ material: m, stone: '', finish: m !== look.material ? rest : look.finish }); };
  const inside = (dx: number, dy: number) => {
    const s = stage.current!, c = card.current!, mx = (s.clientWidth - c.offsetWidth) / 2 - 8, my = (s.clientHeight - c.offsetHeight) / 2 - 8;
    setAt([Math.max(-mx, Math.min(mx, dx)), Math.max(-my, Math.min(my, dy))]);
  };
  // a window made narrower must not leave the glass outside its picture
  useEffect(() => { const ro = new ResizeObserver(() => setAt([0, 0])); if (stage.current) ro.observe(stage.current); return () => ro.disconnect(); }, []);

  const same = (p: (typeof GLASSES)[number]) => KNOBS.every(({ k }) => Math.abs(f[k] - p.f[k]) < 0.011) && (!p.stone || look.stone === p.stone[day ? 1 : 0]);
  return (
    <section className="gl" aria-label={T.title}>
      <div className="st-head"><h2>{T.title}</h2><p>{T.sub}</p></div>

      <div ref={stage} className={'gl-stage g-' + ground} style={{ ...cssVars(x) as CSSProperties, ...(wall && ground === 'wall' ? { backgroundImage: `url(${wall})` } : {}) }}>
        <Piece glass={x.glass} className="gl-bar" aria-hidden="true"><i /><i /><i /><i /><i /></Piece>
        <div ref={card} className="gl-card" style={{ translate: `${at[0]}px ${at[1]}px` }} tabIndex={0} role="group" aria-label={T.drag} title={T.drag}
          onPointerDown={e => { e.currentTarget.setPointerCapture(e.pointerId); from.current = [e.clientX, e.clientY, ...at]; }}
          onPointerMove={e => { const s = from.current; if (s) inside(s[2] + e.clientX - s[0], s[3] + e.clientY - s[1]); }}
          onPointerUp={() => { from.current = null; }} onPointerCancel={() => { from.current = null; }}
          onKeyDown={e => { const d = NUDGE[e.key]; if (d) { e.preventDefault(); inside(at[0] + d[0], at[1] + d[1]); } }}>
          <Piece glass={x.glass} className="gl-pane"><b>{T.sample}</b><span>{T.sampleSub}</span></Piece>
        </div>
        <Piece glass={x.glass} className="gl-dot a" aria-hidden="true"><Ic n="sun" sw={1.9} size={20} /></Piece>
        <Piece glass={x.glass} className="gl-dot b" aria-hidden="true"><Ic n="moon" sw={1.9} size={20} /></Piece>
      </div>

      <div className="gl-line">
        <span className="gl-lab">{T.behind}</span>
        <div className="seg">{(['wall', 'white', 'black'] as const).map(g => <button key={g} aria-pressed={ground === g} className={ground === g ? 'on' : ''} onClick={() => setGround(g)}>{T[g]}</button>)}</div>
        <span className="gl-lab">{T.tone}</span>
        <div className="seg">{([['glass', T.dark], ['crystal', T.light]] as const).map(([m, l]) => <button key={m} aria-pressed={look.material === m} className={look.material === m ? 'on' : ''} onClick={() => tone(m)}>{l}</button>)}</div>
      </div>

      <div className="gl-ready" role="group" aria-label={T.presets}>
        {GLASSES.map(p => {
          const stone = p.stone?.[day ? 1 : 0] ?? '', g = resolve({ base: th.base, material: mat, stone, finish: { ...p.f, angle: f.angle } });
          return (
            <button key={p.id} className={same(p) ? 'on' : ''} aria-pressed={same(p)} onClick={() => set(p.f, { stone })}>
              <span className="gl-try" style={wall ? { backgroundImage: `url(${wall})` } : undefined} aria-hidden="true"><span className="lq" style={{ ...cssVars(g) as CSSProperties, backdropFilter: `blur(${Math.max(0.5, g.glass.sigma / 3)}px) saturate(${g.glass.saturate}) brightness(${(g.glass.gain + g.glass.lift).toFixed(2)})` }} /></span>
              {T[p.id] as string}
            </button>
          );
        })}
      </div>

      <div className="st-slides">
        {KNOBS.map(({ k, t, max }) => {
          const top = max ?? (k === 'clear' ? clearest(mat) * 100 : 100), v = Math.round(max ? f[k] : f[k] * 100);
          return (
            <label key={k} className="st-slide"><span>{T[t]}</span>
              <input type="range" min={0} max={top} value={v} style={{ '--v': v / top } as CSSProperties} onChange={e => set({ [k]: max ? Number(e.target.value) : Number(e.target.value) / 100 })} />
              <em>{v}</em>
            </label>
          );
        })}
      </div>

      <div className="gl-line">
        <span className="gl-lab">{T.colour}</span>
        <div className="swatches">
          <button aria-pressed={!look.stone} className={'swc theme tn' + (!look.stone ? ' on' : '')} title={T.none} aria-label={T.none} onClick={() => set({}, { stone: '' })} />
          {(day ? PALE : TINTS).map(c => <button key={c} title={c} aria-label={c} aria-pressed={look.stone === c} className={'swc' + (look.stone === c ? ' on' : '')} style={{ background: c }} onClick={() => set(f.tint < 0.6 ? { tint: 1 } : {}, { stone: c })} />)}
          <label className="swc pick" title={T.custom}><input type="color" aria-label={T.custom} value={look.stone || '#2a4fae'} onChange={e => set(f.tint < 0.6 ? { tint: 1 } : {}, { stone: e.target.value })} /></label>
        </div>
        <button className="link gl-own" disabled={!KNOBS.some(({ k }) => Math.abs(f[k] - own[k]) > 0.005) && !look.stone} onClick={() => onLook({ stone: '', finish: { angle: look.finish.angle } })}>{T.reset}</button>
      </div>
      <p className="gl-note">{T.note}</p>
    </section>
  );
}
