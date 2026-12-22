import { useRef, useState, type CSSProperties } from 'react';
import { packs, store, type Pack } from '../ui/bridge';
import { choice, notchChoice, readTheme, themePack, type Look } from '../ui/look';
import { MATERIALS, cssVars, finishOf, resolve, type Finish, type MaterialId, type Resolved } from '../ui/material';
import { Ic } from '../ui/icons';
import { Logo } from '../ui/logo';
import { TEXT } from '../i18n/settings/studio';
import './studio.css';

type Preset = { id: string; name: string; base: 'blood' | 'new'; look: Partial<Look> };

// Each is a whole: stone, light, finish and the notch that goes with them.
const PRESETS: Preset[] = [
  { id: 'blood', name: 'Blood Moon', base: 'blood', look: { accent: '', material: 'moonstone', stone: '', finish: {}, notch: 'pill', notchColor: '', notchRadius: 18 } },
  { id: 'new', name: 'New Moon', base: 'new', look: { accent: '', material: 'moonstone', stone: '', finish: { gloss: 0.5 }, notch: 'pill', notchColor: '', notchRadius: 18 } },
  { id: 'tide', name: 'Low Tide', base: 'new', look: { accent: '#3E8E9C', material: 'glass', stone: '#14201d', finish: { clear: 0.3 }, notch: 'glass', notchColor: '', notchRadius: 20 } },
  { id: 'ink', name: 'Black Mirror', base: 'blood', look: { accent: '#C99A3C', material: 'obsidian', stone: '', finish: { radius: 8, depth: 0.55 }, notch: 'pill', notchColor: '', notchRadius: 12 } },
  { id: 'porcelain', name: 'Porcelain', base: 'new', look: { accent: '#B65C86', material: 'ceramic', stone: '', finish: {}, notch: 'pill', notchColor: '', notchRadius: 22 } },
  { id: 'harbour', name: 'Harbour', base: 'new', look: { accent: '#D9653B', material: 'titanium', stone: '', finish: { grain: 0.7 }, notch: 'pill', notchColor: '#1b1c22', notchRadius: 10 } },
  { id: 'letter', name: 'Old Letter', base: 'blood', look: { accent: '#A8412E', material: 'paper', stone: '#efe8da', finish: {}, notch: 'paper', notchColor: '', notchRadius: 14 } },
  { id: 'harvest', name: 'Harvest Moon', base: 'blood', look: { accent: '#D98A3A', material: 'frost', stone: '#2a1d12', finish: { gloss: 0.55 }, notch: 'frost', notchColor: '', notchRadius: 18 } },
];

/** The look as a pack to keep, send or write to a file. */
export function buildMoonpackV2(name: string, theme: string, look: Look, author = ''): Pack {
  const tp = theme.startsWith('pack:') ? themePack() : null;
  const colors: Record<string, string> = { ...(tp?.colors ?? {}) };
  if (look.accent) { colors.acc = look.accent; delete colors.acc2; delete colors.sel; }
  if (look.stone) colors.tint = look.stone;
  if (look.notchColor) colors.notch = look.notchColor;
  const { notchEdge, notchGlow, notchPattern, notchSpring, notchFace, notchWidth, notch, notchColor, notchRadius, notchScale, tabsPlace, place, idleShow, hoverOpen, wheel, music, lyrics, musicTint, shelf, weather, sys, compact, width, font, anim, material, stone, finish } = look;
  return {
    moonpack: 2,
    name: name.trim() || tp?.name || (theme === 'new' ? 'New Moon' : 'Blood Moon'),
    author,
    theme: {
      base: tp ? tp.base : theme === 'new' ? 'new' : 'blood',
      colors,
      look: { material, ...(stone ? { stone } : {}), finish, notch, ...(notchColor ? { notchColor } : {}), notchRadius, notchScale, tabsPlace, place, idleShow, notchEdge, notchGlow, notchPattern, notchSpring, notchFace, notchWidth, hoverOpen, wheel, music, lyrics, musicTint, shelf, weather, sys, compact, width, font, anim },
    },
  };
}

const vars = (x: Resolved) => cssVars(x) as CSSProperties;

/** Where the light comes from: the moon on a ring around a stone that throws its shadow. */
function Light({ value, label, hint, onChange }: { value: number; label: string; hint: string; onChange: (v: number) => void }) {
  const ring = useRef<HTMLDivElement>(null);
  const turn = (e: React.PointerEvent) => {
    const r = ring.current!.getBoundingClientRect();
    const a = (Math.atan2(e.clientX - (r.left + r.width / 2), (r.top + r.height / 2) - e.clientY) * 180) / Math.PI;
    // it settles on the eight main directions when it is near one
    const v = Math.round((a + 360) % 360), near = Math.round(v / 45) * 45;
    onChange((Math.abs(v - near) < 5 ? near : v) % 360);
  };
  const key = (e: React.KeyboardEvent) => {
    const d = ({ ArrowRight: 5, ArrowUp: 5, ArrowLeft: -5, ArrowDown: -5, PageUp: 45, PageDown: -45 } as Record<string, number>)[e.key];
    if (!d) return;
    e.preventDefault();
    onChange((value + d + 360) % 360);
  };
  return (
    <div className="st-light">
      <div ref={ring} className="st-ring" role="slider" tabIndex={0} aria-label={label} aria-valuemin={0} aria-valuemax={359} aria-valuenow={value} aria-valuetext={`${value}°`} onKeyDown={key}
        onPointerDown={e => { e.currentTarget.setPointerCapture(e.pointerId); turn(e); }} onPointerMove={e => { if (e.currentTarget.hasPointerCapture(e.pointerId)) turn(e); }}>
        <i className="st-stone" />
        <span className="st-orbit" style={{ transform: `rotate(${value}deg)` }}><span style={{ transform: `rotate(${-value}deg)` }}><Logo size={22} /></span></span>
      </div>
      <div><b>{label}</b><small>{hint}</small></div>
    </div>
  );
}

const SLIDES: { k: Exclude<keyof Finish, 'angle'>; t: 'depth' | 'soft' | 'gloss' | 'grain' | 'clear' | 'blur' | 'corner'; min: number; max: number; show: (v: number) => string }[] = [
  { k: 'depth', t: 'depth', min: 0, max: 100, show: v => String(v) }, { k: 'soft', t: 'soft', min: 0, max: 100, show: v => String(v) },
  { k: 'gloss', t: 'gloss', min: 0, max: 100, show: v => String(v) }, { k: 'grain', t: 'grain', min: 0, max: 100, show: v => String(v) },
  { k: 'clear', t: 'clear', min: 0, max: 60, show: v => String(v) }, { k: 'radius', t: 'corner', min: 4, max: 22, show: v => v + ' px' },
];

/** The picture that goes with a shared look: the same window and notch, drawn as they are. */
async function cardPng(name: string, win: Resolved, notch: Resolved, words: { search: string; row1: string; row2: string }) {
  const cv = document.createElement('canvas');
  cv.width = 1200; cv.height = 675;
  const g = cv.getContext('2d');
  if (!g) return '';
  const t = win.tokens, n = notch.tokens, r = win.finish.radius * 1.6, [fx, fy] = win.fall;
  const box = (x: number, y: number, w: number, h: number, rad: number) => { g.beginPath(); g.roundRect(x, y, w, h, rad); };
  const font = (w: number, px: number) => { g.font = `${w} ${px}px "Segoe UI Variable Display","Segoe UI",sans-serif`; };
  // a raised stone: its light on one side, its shade on the other, then the stone itself
  const raised = (x: number, y: number, w: number, h: number, rad: number, fill: string, d: number) => {
    for (const [sx, sy, c] of [[-fx * d, -fy * d, t.hi], [fx * d, fy * d, t.sh]] as const) { g.save(); g.shadowColor = c; g.shadowBlur = d * 3; g.shadowOffsetX = sx; g.shadowOffsetY = sy; g.fillStyle = fill; box(x, y, w, h, rad); g.fill(); g.restore(); }
  };
  const well = (x: number, y: number, w: number, h: number, rad: number) => {
    g.save(); box(x, y, w, h, rad); g.fillStyle = t.sunk; g.fill(); g.clip();
    g.shadowColor = t.sh; g.shadowBlur = 14; g.shadowOffsetX = fx * 5; g.shadowOffsetY = fy * 5; g.lineWidth = 2; g.strokeStyle = t.sunk; box(x - 1, y - 1, w + 2, h + 2, rad); g.stroke(); g.restore();
  };
  g.fillStyle = t.canvas; g.fillRect(0, 0, 1200, 675);
  raised(220, 130, 760, 372, r, t.stone, 12);
  well(244, 154, 712, 62, r * 0.75);
  g.textBaseline = 'middle';
  g.fillStyle = t.ink3; font(400, 23); g.fillText(words.search, 276, 186);
  raised(244, 240, 712, 60, r * 0.6, t.raise, 5);
  for (const [i, s] of [words.row1, words.row2].entries()) {
    const y = 270 + i * 72;
    raised(266, y - 17, 34, 34, 9, t.raise, 2.5);
    if (!i) { g.fillStyle = t.accent; box(276, y - 7, 14, 14, 7); g.fill(); }
    g.fillStyle = t.ink1; font(i ? 400 : 600, 21); g.fillText(s, 320, y + 1);
  }
  raised(810, 420, 146, 50, r * 0.6, t.accent, 5);
  g.fillStyle = t.onAccent; font(600, 19); g.textAlign = 'center'; g.fillText('FoolMoon', 883, 446); g.textAlign = 'left';
  g.save(); g.shadowColor = '#00000066'; g.shadowBlur = 30; g.shadowOffsetY = 10; g.fillStyle = n.stone; box(470, 34, 260, 54, 27); g.fill(); g.restore();
  g.fillStyle = n.accentInk; g.beginPath(); g.arc(500, 61, 8, 0, Math.PI * 2); g.fill();
  g.fillStyle = n.ink1; font(600, 20); g.textAlign = 'right'; g.fillText('09:41', 704, 62); g.textAlign = 'left';
  g.fillStyle = t.ink1; font(600, 34); g.fillText(name, 220, 566);
  g.fillStyle = t.ink3; font(400, 18); g.fillText('FoolMoon', 220, 606);
  return cv.toDataURL('image/png');
}

/**
 * Settings ▸ Appearance ▸ Material: what the windows are made of. There is no preview beside it:
 * this window is made of the same stone, so it is the preview.
 */
export function StudioCard({ L, theme, look, onLook, pickTheme, flash }: {
  L: 'tr' | 'en';
  theme: string;
  look: Look;
  onLook: (patch: Partial<Look>) => void;
  pickTheme: (v: string) => Promise<void>;
  flash: (t: string, bad?: boolean) => void;
}) {
  const T = TEXT[L];
  const [name, setName] = useState('');
  const [code, setCode] = useState('');
  const [err, setErr] = useState('');
  const th = readTheme(theme), now = choice(look, th);
  const f = { ...finishOf(look.material), ...look.finish };
  const set = (p: Partial<Finish>) => onLook({ finish: { ...look.finish, ...p } });
  const changed = Object.keys(look.finish).length > 0;
  // a colour that was picked for pale stone is not carried onto dark stone, and the other way round
  const pick = (m: MaterialId) => onLook({ material: m, finish: look.finish.angle === undefined ? {} : { angle: look.finish.angle }, ...(finishOf(m) && resolve({ ...now, material: m, stone: '' }).tokens.light !== resolve(now).tokens.light ? { stone: '' } : {}) });

  const use = async (p: Preset) => { setErr(''); await pickTheme(p.base); onLook(p.look); setName(p.name); flash(T.imported(p.name)); };
  const title = () => name.trim() || themePackName(theme);
  const doing = (fn: () => Promise<void>) => async () => { setErr(''); try { await fn(); } catch (e) { setErr(String(e)); } };
  const copyCode = doing(async () => { await store.copy(await packs.encodeShare(buildMoonpackV2(name, theme, look))); flash(T.copied); });
  const keep = doing(async () => { const i = await packs.saveLocal(buildMoonpackV2(name, theme, look)); await pickTheme('pack:' + i.id); flash(T.savedLocal(i.name)); });
  const apply = doing(async () => { if (!code.trim()) return; const i = await packs.importShare(code.trim()); await pickTheme('pack:' + i.id); setCode(''); flash(T.imported(i.name)); });
  const picture = doing(async () => {
    const a = document.createElement('a');
    a.href = await cardPng(title(), resolve(now), resolve(notchChoice(look, th)), { search: T.search, row1: T.row1, row2: T.row2 });
    a.download = `${title().toLowerCase().replace(/[^a-z0-9]+/g, '-') || 'foolmoon'}.png`;
    a.click();
    flash(T.cardDone);
  });

  return (
    <section className="studio" aria-label={T.title}>
      <div className="st-head"><h2>{T.title}</h2><p>{T.sub}</p></div>

      <div className="st-mats" role="radiogroup" aria-label={T.title}>
        {MATERIALS.map(m => {
          const x = resolve({ ...now, material: m, finish: { angle: look.finish.angle }, stone: m === look.material ? now.stone : '' });
          return (
            <button key={m} role="radio" aria-checked={look.material === m} className={'st-mat' + (look.material === m ? ' on' : '')} onClick={() => pick(m)}>
              <span className="st-chip" style={vars(x)}><i /></span>{T[m]}
            </button>
          );
        })}
      </div>

      <div className="st-tune">
        <Light value={Math.round(f.angle)} label={T.light} hint={T.lightSub} onChange={angle => set({ angle })} />
        <div className="st-slides">
          {SLIDES.map(({ k, t, min, max, show }) => {
            const unit = k === 'radius', v = Math.round(unit ? f[k] : f[k] * 100);
            return (
              <label key={k} className="st-slide"><span>{T[t]}</span>
                <input type="range" min={min} max={max} value={v} style={{ '--v': (v - min) / (max - min) } as CSSProperties} onChange={e => set({ [k]: unit ? Number(e.target.value) : Number(e.target.value) / 100 })} />
                <em>{show(v)}</em>
              </label>
            );
          })}
          <button className="link st-own" disabled={!changed} onClick={() => onLook({ finish: {} })}>{T.own}</button>
        </div>
      </div>

      <div className="grp">{T.looks}</div>
      <div className="st-looks">
        {PRESETS.map(p => {
          const l = { ...look, ...p.look } as Look, x = resolve(choice(l, { base: p.base, colors: {} })), n = resolve(notchChoice(l, { base: p.base, colors: {} }));
          return (
            <button key={p.id} className="st-look" onClick={() => use(p)}>
              <span className="st-win" style={vars(x)} aria-hidden="true">
                <span className="st-pill" style={{ ...vars(n), borderRadius: Math.round((p.look.notchRadius ?? 18) / 2.4) }}><i /></span>
                <span className="st-well" /><span className="st-row"><i /></span>
              </span>
              {p.name}
            </button>
          );
        })}
      </div>

      <div className="st-share">
        <div className="ft"><b>{T.shareTitle}</b><small>{T.shareSub}</small></div>
        <div className="st-line">
          <input className="inp" value={name} maxLength={60} placeholder={T.namePh} aria-label={T.namePh} spellCheck={false} onChange={e => setName(e.target.value)} />
          <button className="btn ghost sm" onClick={copyCode}><Ic n="copy" sw={1.8} size={13} />{T.copyCode}</button>
          <button className="btn ghost sm" onClick={keep}><Ic n="box" sw={1.8} size={13} />{T.savePack}</button>
          <button className="btn ghost sm" onClick={picture}><Ic n="down" sw={1.8} size={13} />{T.cardBtn}</button>
        </div>
        <div className="st-line">
          <input className="inp" value={code} placeholder={T.pastePh} aria-label={T.pastePh} spellCheck={false} onChange={e => setCode(e.target.value)} onKeyDown={e => { if (e.key === 'Enter') apply(); }} />
          <button className="btn ghost sm" disabled={!code.trim()} onClick={apply}>{T.applyCode}</button>
        </div>
        {err && <p className="err" role="alert">{err}</p>}
      </div>
    </section>
  );
}

const themePackName = (theme: string) => (theme.startsWith('pack:') && themePack()?.name) || (theme === 'new' ? 'New Moon' : 'Blood Moon');
