// The notch's animations, each as a small live picture drawn by the very code the notch uses (ui/fx.ts). They move while they are on
// the screen, thirty times a second from one timer, and stand still with less motion.
import { useEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { useAnim } from '../ui/anim';
import { BEAT, CHARGE, CHARGE_MS, Ear, FX, MUSIC, OPEN, TURN, VOICE, WAIT, fxOf, paintBeat, paintCharge, paintMusic, paintVoice, paintWait, songAt, speechAt, type Box, type Fx } from '../ui/fx';
import { Ic } from '../ui/icons';
import { ACCENTS, type Look } from '../ui/look';
import { toLuna, useLuna } from '../ui/luna';
import { TEXT } from '../i18n/settings/fxlab';
import './fxlab.css';

type Draw = (g: CanvasRenderingContext2D, w: number, h: number, t: number, ear: Ear, ink: { a: string; b: string; words: string; ground: string; font: string }) => void;

/** One timer for all pictures in sight. */
const seen = new Set<(now: number) => void>();
let clock = 0;
function watch(f: (now: number) => void) {
  seen.add(f);
  if (!clock) clock = window.setInterval(() => { if (!document.hidden) { const now = performance.now(); for (const g of seen) g(now); } }, 33);
  return () => { seen.delete(f); if (!seen.size) { clearInterval(clock); clock = 0; } };
}

export function Pic({ draw, sound, fx, wide }: { draw: Draw; sound: (t: number) => number; fx: Fx; wide?: boolean }) {
  const cv = useRef<HTMLCanvasElement>(null), full = useAnim() === 'full', of = useRef(draw);
  of.current = draw;
  useEffect(() => {
    const c = cv.current!, ear = new Ear();
    let t = 0, was = performance.now(), stop = () => {};
    // a second and a half of sound beforehand, so that even one that stands still shows what it is
    for (let i = 0; i < 48; i++) { t += 1 / 32; ear.hear(sound(t), 1 / 32); }
    const paint = () => {
      const w = c.clientWidth, h = c.clientHeight, d = devicePixelRatio || 1, g = c.getContext('2d')!, s = getComputedStyle(c), own = (k: string) => s.getPropertyValue(k).trim();
      if (c.width !== Math.round(w * d)) { c.width = Math.round(w * d); c.height = Math.round(h * d); }
      const a = fx.ink || own('--acc2') || '#e5383b', b = fx.ink2 || fx.ink || own('--acc') || a;
      g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, w, h);
      of.current(g, w, h, t, ear, { a, b, words: own('--fxink') || '#efe8da', ground: own('--fxpill') || '#0b0809', font: s.fontFamily });
    };
    paint();
    if (!full) return;
    const eye = new IntersectionObserver(([e]) => {
      stop(); stop = () => {};
      if (e.isIntersecting) { was = performance.now(); stop = watch(now => { const dt = Math.min(0.1, (now - was) / 1000) * fx.speed; was = now; t += dt; ear.hear(sound(t), dt); paint(); }); }
    });
    eye.observe(c);
    return () => { stop(); eye.disconnect(); };
  }, [full, fx, sound]);
  return <canvas ref={cv} className={'fxp' + (wide ? ' wide' : '')} aria-hidden="true" />;
}

const PILL = (w: number): Box => ({ x: w / 2 - 38, y: 12, w: 76, h: 20, r: 10 });
const pill = (g: CanvasRenderingContext2D, b: Box, ground: string) => { g.fillStyle = ground; g.beginPath(); g.roundRect(b.x, b.y, b.w, b.h, b.r); g.fill(); };
const Mini = ({ name, k, speed }: { name: string; k: 'o' | 't'; speed: number }) => <span className={`fxm ${k}-${name}`} style={{ '--fxs': 1 / speed } as CSSProperties}><span><i /><i /><i /></span></span>;

export function FxLab({ look, upd, L }: { look: Look; upd: (p: Partial<Look>) => void; L: 'tr' | 'en' }) {
  const T = TEXT[L], notch = useLuna('notch'), voice = useLuna('voice'), luna = notch || voice, may = (k: keyof Fx) => (k === 'voice' || k === 'around' || k === 'wait' ? voice : k === 'power' || k === 'speed' || k === 'ink' || k === 'ink2' ? luna : notch), fx = useMemo(() => ({ ...FX, ...fxOf(look, true) }), [JSON.stringify(look.fx)]);
  const set = (p: Partial<Fx>) => { if (Object.keys(p).every(k => may(k as keyof Fx))) upd({ fx: { ...look.fx, ...p } }); };
  const small = { ...fx, power: fx.power * 0.62 };
  const row = <V extends string>(title: string, key: keyof Fx, of: readonly V[], names: Record<V, string>, pic: (v: V) => React.ReactNode, sub?: string) => (
    <div className="fxrow">
      <h4>{title}{sub && <small>{sub}</small>}</h4>
      <div className="fxtiles" role="group" aria-label={title}>
        {of.map(v => <button key={v} type="button" className={'fxt' + (fx[key] === v ? ' on' : '')} aria-pressed={fx[key] === v} onClick={() => (may(key) ? set({ [key]: v }) : toLuna())}>{pic(v)}<b>{names[v]}</b></button>)}
      </div>
    </div>
  );
  const music = (v: Fx['music'], sound: (t: number) => number) => <Pic fx={fx} sound={sound} draw={(g, w, _h, _t, ear, c) => { const b = PILL(w); paintMusic(g, v, b, ear, c, small.power); pill(g, b, c.ground); }} />;
  const range = (key: 'power' | 'speed', a: number, b: number) => (
    <label className="fxnum"><span>{T[key]}<small>{Math.round(fx[key] * 100)}%</small></span><input type="range" min={a} max={b} step={0.1} value={fx[key]} disabled={!luna} style={{ '--v': (fx[key] - a) / (b - a) } as CSSProperties} onChange={e => set({ [key]: +e.target.value })} /></label>
  );
  const colours = (key: 'ink' | 'ink2', none: string) => (
    <div className="fxnum" role="group" aria-label={T[key]}><span>{T[key]}</span><span className="fxdots">
      <button type="button" className={'fxd own' + (fx[key] ? '' : ' on')} title={none} aria-label={none} aria-disabled={!luna} onClick={() => set({ [key]: '' })} />
      {ACCENTS.map(c => <button key={c} type="button" className={'fxd' + (fx[key] === c ? ' on' : '')} style={{ background: c }} aria-label={`${T[key]} ${c}`} aria-disabled={!luna} onClick={() => set({ [key]: c })} />)}
      <label className="fxd any"><Ic n="plus" sw={2.2} size={10} /><input type="color" value={fx[key] || '#e5383b'} aria-label={T[key]} disabled={!luna} onChange={e => set({ [key]: e.target.value })} /></label>
    </span></div>
  );
  return (
    <section className="nl-row fxlab" id="fx">
      <h4>{T.title}<span className="fxluna"><Ic n="moon" sw={2} size={11} />{T.luna}</span><small>{T.sub}</small></h4>
      {!(notch && voice) && <p className="fxlock"><Ic n="lock" sw={2} size={13} /><span>{T.lock} <button type="button" className="link" onClick={toLuna}>{T.more}</button></span></p>}
      <div className="fxset">{range('power', 0.4, 1.6)}{range('speed', 0.5, 2)}{colours('ink', T.auto)}{colours('ink2', T.auto2)}</div>
      {row(T.musicT, 'music', MUSIC, T.music, v => music(v, songAt))}
      {fx.music !== 'off' && <label className="fxmix"><input type="checkbox" checked={fx.mix} disabled={!notch} onChange={e => set({ mix: e.target.checked })} />{T.mix}</label>}
      {row(T.beatT, 'beat', BEAT, T.beat, v => <Pic fx={fx} sound={songAt} draw={(g, w, _h, t, _e, c) => { const b = PILL(w), at = t % 1.5; if (v !== 'sweep') paintBeat(g, v, b, at / 0.62, Math.floor(t / 1.5), c, small.power); pill(g, b, c.ground); if (v === 'sweep') paintBeat(g, v, b, at / 0.62, Math.floor(t / 1.5), c, fx.power); }} />)}
      {row(T.chargeT, 'charge', CHARGE, T.charge, v => <Pic fx={fx} sound={songAt} draw={(g, w, _h, t, _e, c) => { const b = { ...PILL(w), y: 16, h: 24, r: 12 }; pill(g, b, c.ground); paintCharge(g, v, b, (((t + 0.4) * 1000) % (CHARGE_MS + 900)) / CHARGE_MS, 0.78, c, c.ground, c.words, c.font); }} />, T.chargeSub)}
      {row(T.openT, 'open', OPEN, T.open, v => <Mini k="o" name={v} speed={fx.speed} />)}
      {row(T.turnT, 'turn', TURN, T.turn, v => <Mini k="t" name={v} speed={fx.speed} />)}
      {row(T.voiceT, 'voice', VOICE, T.voice, v => <Pic fx={fx} sound={speechAt} draw={(g, w, h, _t, ear, c) => { const b: Box = { x: 8, y: h / 2 - 15, w: w - 16, h: 30, r: 15 }; pill(g, b, c.ground); g.save(); g.translate(b.x + 13, b.y + 4); paintVoice(g, v, b.w - 26, 22, ear, c, c.words, fx.power); g.restore(); }} />)}
      {row(T.aroundT, 'around', MUSIC, T.music, v => music(v, speechAt))}
      {row(T.waitT, 'wait', WAIT, T.wait, v => <Pic fx={fx} sound={speechAt} draw={(g, w, h, t, _e, c) => { const b: Box = { x: 8, y: h / 2 - 15, w: w - 16, h: 30, r: 15 }; pill(g, b, c.ground); g.save(); g.translate(b.x + 13, b.y + 4); paintWait(g, v, b.w - 26, 22, t, c); g.restore(); }} />)}
      {luna && JSON.stringify(fx) !== JSON.stringify(FX) && <button type="button" className="btn ghost sm" onClick={() => upd({ fx: {} })}>{T.reset}</button>}
    </section>
  );
}
