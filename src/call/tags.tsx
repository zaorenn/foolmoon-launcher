// The tags somebody wears, how their name is written, and how far their moon has grown. Which achievements there are, what they are
// called and which are earned is asked of the app once (src-tauri/src/trophies.rs); the free ones are named here.
import { useSyncExternalStore } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { T as ALL } from '../i18n/call/tags';
import { litPath } from '../ui/moon';
import { type Look, useLook } from './looks';
import './tags.css';

export const G = ALL[lang()];
export type Goal = { id: string; group: string; icon: string; steps: number[]; n: number; at: number[]; name: string; how: string; go: string };
export type Trophies = { off: boolean; silent: boolean; points: number; phase: number; phases: number[]; names: string[]; new: string[]; months?: Record<string, Record<string, number>>; goals: Goal[]; earned: { kind: string; id: string; phase: number; open: boolean }[]; maker: boolean };
const FREE: Record<string, string> = { gamer: 'play', coder: 'term', artist: 'pen', music: 'note', film: 'cam', reader: 'doc', student: 'bulb', night: 'moon', early: 'sun', coffee: 'cup', chill: 'smile', photo: 'image', writer: 'scribble', sport: 'pulse', travel: 'globe', maths: 'calc', science: 'chip', chatty: 'chats', quiet: 'mute', lazy: 'pause', helper: 'hand', collect: 'box', dreamer: 'sparkle', streamer: 'screen' };
export const FREE_TAGS = Object.keys(FREE).map(k => 'f-' + k);
export const INKS = ['two', 'glow'];
export const MOST = 3;

let now: Trophies | null = null, asked = false;
const ears = new Set<() => void>();
export const set = (t: Trophies | null) => { if (t?.goals) { now = t; ears.forEach(f => f()); } };
const load = () => { invoke<Trophies | null>('trophies_get').then(set, () => {}); };
const listen = (f: () => void) => {
  ears.add(f);
  if (!asked) { asked = true; load(); on('trophies', load).catch(() => {}); }
  return () => { ears.delete(f); };
};
export const useTrophies = () => useSyncExternalStore(listen, () => now);

type Drawn = { icon: string; name: string; step: number; maker?: boolean; why: string };
/** How a tag is drawn; one a newer version knows is left out. */
export function draw(id: string, t: Trophies | null): Drawn | null {
  if (id === 'maker') return { icon: 'crown', name: G.maker, step: 3, maker: true, why: G.makerSub };
  const free = id.startsWith('f-') ? id.slice(2) : '';
  if (free) return FREE[free] ? { icon: FREE[free], name: G.tags[free], step: 0, why: G.tags[free] } : null;
  const [word, n] = id.split('.'), g = t?.goals.find(g => g.id === word), step = Number(n) || 1;
  return g ? { icon: g.icon, name: g.name, step, why: [g.how, g.steps.length > 1 ? G.step(step) : ''].filter(Boolean).join(' · ') } : null;
}
export function Tag({ id, small }: { id: string; small?: boolean }) {
  const d = draw(id, useTrophies());
  return d && <span className={'tag s' + d.step + (d.maker ? ' maker' : '') + (small ? ' small' : '')} title={d.why}><Ic n={d.icon} size={small ? 10 : 12} sw={2} /><span>{d.name}</span></span>;
}
/** The first tag beside a name, where there is little room. */
export function First({ who }: { who: string }) {
  const id = useLook(who)?.tags?.[0];
  return id ? <Tag id={id} small /> : null;
}
/** All of them, and the moon, on a card. */
export function Worn({ look }: { look?: Look | null }) {
  const t = useTrophies();
  if (!look?.tags?.length && !look?.moon) return null;
  return <span className="worn">{!!look.moon && t && <span className="tag moonp" title={t.names[look.moon]}><MoonAt phase={look.moon} size={14} /><span>{t.names[look.moon]}</span></span>}{look.tags?.map(x => <Tag key={x} id={x} />)}</span>;
}
export const inkOf = (l?: Look | null) => (l?.ink ? 'ink ' + l.ink : undefined);
/** A name the way its owner writes it. */
export function Name({ who, look, hue, children }: { who?: string; look?: Look | null; hue: number; children: React.ReactNode }) {
  const known = useLook(who), l = look ?? known;
  return <b className={inkOf(l)} style={{ ['--hue' as string]: hue, ['--hue2' as string]: l?.hue2 ?? (hue + 60) % 360 }}>{children}</b>;
}

/** Where each stands between one new moon (0) and the full one (0.5). */
const LIT = [0.06, 0.14, 0.25, 0.37, 0.5, 0.5, 0.5, 0];
/** The eight phases, from the new moon to the eclipse. */
export function MoonAt({ phase, size }: { phase: number; size: number }) {
  return <svg className={'moonat p' + phase} width={size} height={size} viewBox="0 0 40 40" aria-hidden="true"><circle cx="20" cy="20" r="15" className="mo" />{LIT[phase] >= 0.5 ? <circle cx="20" cy="20" r="15" className="ml" /> : LIT[phase] > 0 && <path d={litPath(LIT[phase], 20, 20, 15)} className="ml" />}{phase >= 5 && <circle cx="20" cy="20" r="17.5" className="mr" />}</svg>;
}
