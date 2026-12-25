import { memo, type CSSProperties, type ReactNode } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, notes, pct } from '../ui/bridge';
import { Moon, lit, phase, phaseName } from '../ui/moon';
import { Ic } from '../ui/icons';
import { TEXT } from '../i18n/widgets/main';
import { control, running } from './controls';
import { Pane, useOwn } from './glass';
import { live, poke, tell, useLive } from './live';
import { FONT, dress, radiusOf } from './skins';
import { SIZES, needsOf, type ControlId, type Layer, type Source, type Spec } from './spec';
import './widgets.css';

const L = lang(), T = TEXT[L], LOC = L === 'tr' ? 'tr-TR' : 'en-GB';
const fmts = new Map<string, Intl.DateTimeFormat>();
/** Making a formatter is slow, using one is not. */
const fmt = (o: Intl.DateTimeFormatOptions, d: Date, zone?: string) => {
  const k = JSON.stringify(o) + zone;
  let f = fmts.get(k);
  if (!f) fmts.set(k, f = new Intl.DateTimeFormat(LOC, { ...o, timeZone: zone }));
  return f.format(d);
};
const two = (n: number) => String(n).padStart(2, '0');
const clock = (d: Date, zone?: string): [number, number, number] => {
  if (!zone) return [d.getHours(), d.getMinutes(), d.getSeconds()];
  const [h, m] = fmt({ hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }, d, zone).split(/\D+/).map(Number);
  return [h, m, d.getSeconds()];
};
const deg = (n: number | null | undefined) => (n === null || n === undefined ? '–' : `${Math.round(n)}°`);
const share = (n: number | null) => (n === null ? '–' : pct(Math.round(n)));
const dayStart = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
const DAY = 864e5;
const yearOf = (d: Date) => { const a = +new Date(d.getFullYear(), 0, 1), b = +new Date(d.getFullYear() + 1, 0, 1); return { part: (+d - a) / (b - a), day: Math.round((dayStart(d) - a) / DAY), days: Math.round((b - a) / DAY) }; };
const open = () => (live.todos ?? []).filter(t => !t.done);
/** ISO week: the one its Thursday is in. */
const week = (d: Date) => { const t = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate())); t.setUTCDate(t.getUTCDate() + 4 - (t.getUTCDay() || 7)); return Math.ceil(((+t - Date.UTC(t.getUTCFullYear(), 0, 1)) / DAY + 1) / 7); };

/** 0–100, or null while it is not known. */
function value(v: Source, d: Date): number | null {
  const s = live.sys;
  switch (v) {
    case 'cpu': return s && s.cpu;
    case 'ram': return s && s.ram_total_mb ? (100 * s.ram_used_mb) / s.ram_total_mb : null;
    case 'gpu': return s && s.gpu;
    case 'battery': return live.battery;
    case 'humidity': return live.weather?.humidity ?? null;
    case 'day': return (100 * (d.getHours() * 60 + d.getMinutes())) / 1440;
    case 'week': return (100 * ((d.getDay() + 6) % 7 + d.getHours() / 24)) / 7;
    case 'monthp': return (100 * (d.getDate() - 1 + d.getHours() / 24)) / new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate();
    case 'yearp': return 100 * yearOf(d).part;
    case 'hour': return (100 * d.getMinutes()) / 60;
    case 'minute': return (100 * d.getSeconds()) / 60;
    case 'moonlit': return 100 * lit(phase());
    case 'song': { const t = live.track; return t?.dur ? Math.min(100, (100 * (t.pos + (t.playing ? Math.max(0, Date.now() - t.at) : 0))) / t.dur) : 0; }
  }
}

function word(k: string, d: Date, spec: Spec, zone?: string): string {
  const w = live.weather, [h, m] = clock(d, zone);
  switch (k) {
    case 'time': return `${two(h)}:${two(m)}`;
    case 'h': return two(h);
    case 'm': return two(m);
    case 's': return two(d.getSeconds());
    case 'ampm': return T.half[h < 12 ? 0 : 1];
    case 'date': return fmt({ day: 'numeric', month: 'long' }, d, zone);
    case 'day': return fmt({ day: 'numeric' }, d, zone);
    case 'weekday': return fmt({ weekday: 'long' }, d, zone);
    case 'wday': return fmt({ weekday: 'short' }, d, zone);
    case 'month': return fmt({ month: 'long' }, d, zone);
    case 'year': return fmt({ year: 'numeric' }, d, zone);
    case 'week': return String(week(d));
    case 'hello': return T.hello[h < 5 ? 0 : h < 12 ? 1 : h < 18 ? 2 : 3];
    case 'temp': return deg(w?.temp);
    case 'feels': return deg(w?.feels);
    case 'max': return deg(w?.days[0]?.max);
    case 'min': return deg(w?.days[0]?.min);
    case 'rain': return w?.days[0]?.rain == null ? '–' : pct(Math.round(w.days[0].rain));
    case 'sky': return w ? w.text : live.weatherErr ? T.noWeather : '';
    case 'place': return w?.place.split(',')[0] ?? '';
    case 'cpu': case 'ram': case 'gpu': return share(value(k, d));
    case 'battery': return live.battery === null ? T.noBattery : share(live.battery);
    case 'track': return live.track?.title || T.nothing;
    case 'artist': return live.track?.artist ?? '';
    case 'moon': return phaseName(L);
    case 'left': return spec.to ? String(Math.max(0, Math.round((+new Date(spec.to + 'T00:00') - dayStart(d)) / DAY))) : '–';
    case 'dayp': return share(Math.floor(value('day', d)!));
    case 'yearp': return share(Math.floor(value('yearp', d)!));
    case 'todo': return live.todos ? String(open().length) : '–';
    default: return `{${k}}`;
  }
}

/** The sky in one drawing, still: a desktop full of falling rain would be drawn for ever. */
export function SkyMark({ code, day }: { code: number; day: boolean }) {
  const wet = (code >= 51 && code <= 67) || (code >= 80 && code <= 82), snow = (code >= 71 && code <= 77) || code === 85 || code === 86, storm = code >= 95, clear = code <= 2;
  const cloud = 'M7 17a3.8 3.8 0 0 1-.5-7.6A5.3 5.3 0 0 1 16.8 8a4.3 4.3 0 0 1 .5 9z';
  const orb = (x: number, y: number, r: number) => (day
    ? <g fill="#ffc53d" stroke="#ffc53d" strokeWidth="1.6" strokeLinecap="round"><circle cx={x} cy={y} r={r} stroke="none" />{Array.from({ length: 8 }, (_, i) => { const a = (i * Math.PI) / 4, c = Math.cos(a), s = Math.sin(a); return <path key={i} d={`M${x + c * (r + 2)} ${y + s * (r + 2)}L${x + c * (r + 3.6)} ${y + s * (r + 3.6)}`} />; })}</g>
    : <path d={`M${x + r} ${y + r * .5}A${r * 1.15} ${r * 1.15} 0 1 1 ${x - r * .3} ${y - r * 1.1}a${r * .95} ${r * .95} 0 0 0 ${r * 1.3} ${r * 1.6}z`} fill="#ffe9a8" />);
  return (
    <svg viewBox="0 0 24 24" width="100%" height="100%" aria-hidden="true">
      {clear && (code === 2 ? orb(9, 8.5, 3.6) : orb(12, 12, 5))}
      {code >= 2 && <path d={cloud} transform={wet || snow || storm ? 'translate(0 -2.5)' : 'translate(0 2)'} fill="#eef1f6" stroke="rgb(40 50 70 / .28)" strokeWidth=".6" />}
      {wet && <path d="M8.5 17.5l-1 3M12.5 17.5l-1 3M16.5 17.5l-1 3" stroke="#6db8ff" strokeWidth="1.7" strokeLinecap="round" />}
      {snow && <g fill="#a9d4ff"><circle cx="8.5" cy="19" r="1.2" /><circle cx="12.5" cy="20.5" r="1.2" /><circle cx="16" cy="18.6" r="1.2" /></g>}
      {storm && <path d="M12.8 14l-3 4.6h2.6l-1.2 4 4.4-5.6h-2.7l1.5-3z" fill="#ffc53d" />}
    </svg>
  );
}

function Dial({ zone, now }: { zone?: string; now: Date }) {
  const [h, m] = clock(now, zone), hand = (a: number, len: number, w: number, c: string) => <line x1="50" y1="50" x2={50 + Math.sin(a) * len} y2={50 - Math.cos(a) * len} stroke={c} strokeWidth={w} strokeLinecap="round" />;
  return (
    <svg viewBox="0 0 100 100" width="100%" height="100%" role="img" aria-label={`${two(h)}:${two(m)}`}>
      <circle cx="50" cy="50" r="49" fill="var(--wt)" />
      {Array.from({ length: 12 }, (_, i) => { const a = (i * Math.PI) / 6, r = i % 3 ? 42 : 39; return <line key={i} x1={50 + Math.sin(a) * 45} y1={50 - Math.cos(a) * 45} x2={50 + Math.sin(a) * r} y2={50 - Math.cos(a) * r} stroke="var(--wi)" strokeWidth={i % 3 ? 1.3 : 2.6} strokeLinecap="round" opacity={i % 3 ? .55 : 1} />; })}
      {hand(((h % 12) + m / 60) * (Math.PI / 6), 23, 4.6, 'var(--wi)')}
      {hand((m * Math.PI) / 30, 35, 3.2, 'var(--wi)')}
      <circle cx="50" cy="50" r="3.6" fill="var(--wa)" />
    </svg>
  );
}

function Month({ now }: { now: Date }) {
  const y = now.getFullYear(), m = now.getMonth(), first = (new Date(y, m, 1).getDay() + 6) % 7, days = new Date(y, m + 1, 0).getDate();
  // a Monday, for the letters over the columns
  const letters = Array.from({ length: 7 }, (_, i) => fmt({ weekday: 'narrow' }, new Date(2024, 0, 1 + i)));
  return (
    <div className="wg-month">
      <b>{fmt({ month: 'long' }, now)}</b>
      <div>{letters.map((l, i) => <i key={'l' + i}>{l}</i>)}{Array.from({ length: first }, (_, i) => <span key={'e' + i} />)}{Array.from({ length: days }, (_, i) => <span key={i} className={i + 1 === now.getDate() ? 'on' : (first + i) % 7 > 4 ? 'off' : ''}>{i + 1}</span>)}</div>
    </div>
  );
}

const tick = (e: { stopPropagation: () => void }) => e.stopPropagation();
function Todos({ on, h }: { on: boolean; h: number }) {
  const list = open(), fits = Math.max(1, Math.floor(h / 24));
  if (!live.todos) return null;
  if (!list.length) return <p className="wg-none">{T.noTasks}</p>;
  return <ul className="wg-todos">{list.slice(0, fits).map(t => <li key={t.id}>{on ? <button type="button" aria-label={T.done(t.text)} onPointerDown={tick} onClick={() => { notes.saveTodo({ ...t, done: true }).catch(() => {}); }} /> : <i />}<span>{t.text}</span></li>)}</ul>;
}

function Days({ now }: { now: Date }) {
  const w = live.weather;
  if (!w) return live.weatherErr ? <p className="wg-none">{T.noWeather}</p> : null;
  return <div className="wg-days">{w.days.slice(0, 5).map((d, i) => <div key={d.date}><small>{fmt({ weekday: 'short' }, i ? new Date(d.date + 'T12:00') : now)}</small><span><SkyMark code={d.code} day /></span><b>{deg(d.max)}</b><small>{deg(d.min)}</small></div>)}</div>;
}

function Year({ now, w, h }: { now: Date; w: number; h: number }) {
  const y = yearOf(now);
  // as many columns as make the dots as square as the room allows
  const cols = Math.ceil(Math.sqrt((y.days * w) / h)), step = w / cols, r = step * .32;
  const dot = (i: number) => `M${((i % cols) + .5) * step - r} ${(Math.floor(i / cols) + .5) * step}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`;
  const all = (a: number, b: number) => Array.from({ length: Math.max(0, b - a) }, (_, i) => dot(a + i)).join('');
  return <svg viewBox={`0 0 ${w} ${h}`} width="100%" height="100%" aria-hidden="true"><path d={all(0, y.day)} fill="var(--wi)" /><path d={all(y.day + 1, y.days)} fill="var(--wt)" /><path d={dot(y.day)} fill="var(--wa)" /></svg>;
}

const CTL = control(L === 'tr');
const until = (ms: number) => fmt({ hour: '2-digit', minute: '2-digit' }, new Date(ms));
/** What a control says under its name. */
function state(c: ControlId): string {
  const k = CTL[c], on = k.on?.();
  if (c === 'volume') return !live.quick ? '' : on ? pct(live.quick.volume) : T.muted;
  if (c === 'play') return live.track?.title || T.nothing;
  if (c === 'timer' || c === 'focus') { const t = running(c); return t ? T.till(until(t.ends)) : T.mins(c === 'focus' ? 25 : 5); }
  if (c === 'awake' && live.awake.on && live.awake.until) return T.till(until(live.awake.until));
  return on === undefined ? (['wifi', 'bluetooth', 'nightlight', 'display'].includes(c) ? T.open : '') : on ? T.isOn : T.isOff;
}
/** One control: a round button, a capsule with its name, or a square with room for a slider. */
function Ctl({ c, w, h, on }: { c: ControlId; w: number; h: number; on: boolean }) {
  const k = CTL[c], lit = !!k.on?.(), name = T.names['c-' + c], shape = w < 110 ? 'one' : h < 110 ? 'cap' : 'big';
  const icon = c === 'volume' && live.quick?.muted ? 'mute' : c === 'play' && lit ? 'pause' : k.icon, song = c === 'play' && shape === 'big', level = shape === 'big' ? k.level : undefined;
  const go = () => { k.run().catch(() => {}); };
  // the look of the thing is one button: in a preview, and while widgets are being arranged, it is only a picture
  const face = <><span className="wc-i"><Ic n={icon} size={shape === 'one' ? 27 : 23} sw={1.8} /></span>{shape !== 'one' && <span className="wc-t"><b>{name}</b><small>{state(c)}</small></span>}</>;
  const cls = `wc ${shape}${lit ? ' on' : ''}`, st = { '--hue': k.hue } as CSSProperties;
  const btn = (n: string, label: string, action: string) => (on ? <button type="button" aria-label={label} onClick={() => { invoke('media_control', { action, ms: null }).catch(() => {}); }}><Ic n={n} size={20} /></button> : <i><Ic n={n} size={20} /></i>);
  if (song) return <div className={cls} style={st}><span className="wc-now">{live.cover ? <img src={live.cover} alt="" draggable={false} /> : <span className="wc-i"><Ic n="note" size={22} /></span>}<span className="wc-t"><b>{live.track?.title || T.nothing}</b><small>{live.track?.artist}</small></span></span><span className="wc-keys">{btn('prev', T.prev, 'previous')}{btn(lit ? 'pause' : 'play', T.play, 'play-pause')}{btn('next', T.next, 'next')}</span></div>;
  if (level) { const v = level(); return <div className={cls} style={st}>{on ? <button type="button" className="wc-top" aria-pressed={lit} aria-label={name} onClick={go}>{face}</button> : <span className="wc-top">{face}</span>}<span className="wc-slide" style={{ '--v': v / 100 } as CSSProperties}><i />{on && <input type="range" min={0} max={100} value={v} aria-label={name} onPointerDown={tick} onChange={e => { k.slide!(Number(e.target.value)).then(() => poke(k.need!), () => {}); tell(k.need!); }} />}</span></div>; }
  if (!on) return <div className={cls} style={st}>{face}</div>;
  return <button type="button" className={cls} style={st} aria-label={name} title={shape === 'one' ? name : undefined} aria-pressed={k.on ? lit : undefined} onClick={go}>{face}</button>;
}

function Piece({ l, spec, now, on }: { l: Layer; spec: Spec; now: Date; on: boolean }): ReactNode {
  switch (l.k) {
    // whole lines only: half of a second one under the first reads as a fault
    case 'text': return <span className="wg-text" style={{ WebkitLineClamp: Math.max(1, Math.floor(l.h / ((l.size ?? 14) * 1.15))) }}>{(l.t ?? '').replace(/\{(\w+)\}/g, (_, k: string) => word(k, now, spec, l.zone))}</span>;
    case 'ring': {
      const v = value(l.v ?? 'day', now), w = Math.min(l.size ?? 9, l.w / 2), r = (l.w - w) / 2, len = 2 * Math.PI * r;
      return <svg viewBox={`0 0 ${l.w} ${l.w}`} width="100%" height="100%" aria-hidden="true"><g fill="none" strokeWidth={w} transform={`rotate(-90 ${l.w / 2} ${l.w / 2})`}><circle cx={l.w / 2} cy={l.w / 2} r={r} stroke="var(--wt)" />{!!v && <circle cx={l.w / 2} cy={l.w / 2} r={r} stroke="currentColor" strokeLinecap="round" strokeDasharray={`${(len * Math.min(100, v)) / 100} ${len}`} />}</g></svg>;
    }
    case 'bar': return <span className="wg-bar"><i style={{ width: `${Math.max(0, Math.min(100, value(l.v ?? 'day', now) ?? 0))}%` }} /></span>;
    case 'dial': return <Dial zone={l.zone} now={now} />;
    case 'moon': return <Moon size={Math.min(l.w, l.h)} dark="var(--wt)" light="var(--wi)" />;
    case 'sky': return live.weather && <SkyMark code={live.weather.code} day={live.weather.day} />;
    case 'cover': return live.cover ? <img src={live.cover} alt="" draggable={false} /> : <span className="wg-nocover"><Ic n="note" size={34} /></span>;
    case 'keys': {
      const b = (n: string, name: string, action: string) => (on ? <button type="button" aria-label={name} onPointerDown={tick} onClick={() => { invoke('media_control', { action, ms: null }).catch(() => {}); }}><Ic n={n} size={18} /></button> : <i><Ic n={n} size={18} /></i>);
      return <span className="wg-keys">{b('prev', T.prev, 'previous')}{b(live.track?.playing ? 'pause' : 'play', T.play, 'play-pause')}{b('next', T.next, 'next')}</span>;
    }
    case 'month': return <Month now={now} />;
    case 'todos': return <Todos on={on} h={l.h} />;
    case 'days': return <Days now={now} />;
    case 'year': return <Year now={now} w={l.w} h={l.h} />;
    case 'box': return null;
    case 'ctl': return l.c ? <Ctl c={l.c} w={l.w} h={l.h} on={on} /> : null;
  }
}

export type Back = { src: string; x: number; y: number; w: number; h: number };
/**
 * A widget at its own size (`z` times). `on`: its buttons work; a preview's do not. `back`: the
 * desktop's picture and where the widget lies on it, for the glass skins.
 */
export const WidgetView = memo(function WidgetView({ spec, z = 1, on = false, back, mark }: { spec: Spec; z?: number; on?: boolean; back?: Back; mark?: number }) {
  useLive(needsOf(spec));
  const now = new Date(), [w, h] = SIZES[spec.size], own = useOwn(), s = dress(spec, own.on);
  const ink = (t?: string) => (!t ? 'var(--wi)' : t === 'soft' ? 'var(--ws)' : t === 'acc' ? 'var(--wa)' : t);
  return (
    <div className="wg" style={{ width: w * z, height: h * z }}>
      <div className={'wg-card' + (s.bare ? ' bare' : '')} style={{ width: w, height: h, transform: z === 1 ? undefined : `scale(${z})`, borderRadius: radiusOf(spec, own.on), ...(s.liquid ? own.vars : {}), fontFamily: s.font, '--wi': s.ink, '--ws': s.soft, '--wa': spec.accent || s.acc, '--wt': s.track } as CSSProperties}>
        {s.liquid && !own.live && <Pane back={back} z={z} />}
        {s.glass && !s.liquid && <span className="wg-glass" style={back?.src ? { backgroundImage: `url("${back.src}")`, backgroundSize: `${back.w / z}px ${back.h / z}px`, backgroundPosition: `${40 - back.x / z}px ${40 - back.y / z}px` } : undefined} />}
        {!s.liquid && <span className="wg-bg" style={{ background: s.bg, boxShadow: s.edge }} />}
        {spec.layers.map((l, i) => (
          <div key={i} className={'wg-l ' + l.k + (mark === i ? ' mark' : '')} data-i={i} style={{ left: l.x, top: l.y, width: l.w, height: l.h, color: ink(l.tone), opacity: l.o, fontSize: l.k === 'ring' ? undefined : l.size, fontWeight: l.weight, justifyContent: l.align === 'c' ? 'center' : l.align === 'r' ? 'flex-end' : undefined, fontFamily: l.font ? FONT[l.font] : undefined, background: l.k === 'box' ? ink(l.tone) : undefined }}>
            <Piece l={l} spec={spec} now={now} on={on} />
          </div>
        ))}
      </div>
    </div>
  );
});
