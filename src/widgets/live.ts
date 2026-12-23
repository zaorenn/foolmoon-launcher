import { useEffect, useSyncExternalStore } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { focus, notes, on, timers, type Timer, type Todo } from '../ui/bridge';
import { pref } from '../ui/look';
import type { Need } from './spec';

/**
 * What the widgets show. Each kind of news has its own feed, which starts with the first widget
 * that needs it and stops with the last: a desktop with only a clock wakes once a minute and
 * asks for nothing else.
 */
export type Track = { title: string; artist: string; playing: boolean; pos: number; dur: number; at: number };
export type Weather = { place: string; temp: number | null; feels: number | null; humidity: number | null; code: number; text: string; day: boolean; days: { date: string; code: number; max: number | null; min: number | null; rain: number | null }[] };
type Sys = { cpu: number; ram_used_mb: number; ram_total_mb: number; gpu: number | null };
export const live = {
  sys: null as Sys | null, weather: null as Weather | null, weatherErr: false, track: null as Track | null, cover: null as string | null,
  battery: null as number | null, charging: false, todos: null as Todo[] | null,
  quick: null as { volume: number; muted: boolean; darkMode: boolean } | null, awake: { on: false, until: 0 }, noise: false, timers: [] as Timer[],
};

/** A window over the whole desktop: nobody sees the widgets, so their clocks and meters wait. */
let rest = false;
const feeds = new Map<Need, { ver: number; subs: Set<() => void>; stop: () => void; go: () => void }>();
export const tell = (n: Need) => { const f = feeds.get(n); if (f) { f.ver++; f.subs.forEach(s => s()); } };

function every(first: () => number, run: () => void): { stop: () => void; go: () => void } {
  let id = 0;
  const step = () => { clearTimeout(id); if (rest) return; run(); id = window.setTimeout(step, first()); };
  id = window.setTimeout(step, first());
  return { stop: () => clearTimeout(id), go: step };
}
const listen = (load: () => void, evs: [string, (p: never) => void][]) => {
  load();
  const un = evs.map(([e, fn]) => on(e, fn as (p: unknown) => void));
  return () => un.forEach(u => u.then(f => f()));
};
export function weatherPlace() {
  const saved = pref.get('weather.place', ''), tz = Intl.DateTimeFormat().resolvedOptions().timeZone || '';
  return saved || (tz.includes('/') && !tz.startsWith('Etc/') ? tz.split('/').pop()!.replace(/_/g, ' ') : '');
}

/** Asks once and tells, then again at every `ms` or whenever something is said about it. */
const asked = <T,>(n: Need, ask: () => Promise<T>, keep: (v: T) => void, ms: number, ev?: string) => {
  const get = () => { ask().then(v => { keep(v); tell(n); }, () => {}); };
  get();
  const t = every(() => ms, get), un = ev ? on(ev, get) : null;
  return { ...t, stop: () => { t.stop(); un?.then(f => f()); } };
};
const START: Record<Need, () => { stop: () => void; go?: () => void }> = {
  sec: () => every(() => 1005 - (Date.now() % 1000), () => tell('sec')),
  min: () => every(() => 60_020 - (Date.now() % 60_000), () => tell('min')),
  song: () => every(() => 1000, () => { if (live.track?.playing) tell('song'); }),
  sys: () => {
    const ask = () => invoke<Sys | null>('sys_stats').then(s => { live.sys = s; tell('sys'); }, () => {});
    ask();
    return every(() => 3000, ask);
  },
  weather: () => {
    const ask = () => { const place = weatherPlace(); if (place) invoke<Weather | null>('weather_now', { place }).then(w => { live.weather = w; live.weatherErr = false; tell('weather'); }, () => { live.weatherErr = true; tell('weather'); }); };
    ask();
    const t = every(() => (live.weather ? 20 : 2) * 60_000, ask), un = on<{ k: string }>('fm-pref', p => { if (p.k === 'weather.place') ask(); });
    return { ...t, stop: () => { t.stop(); un.then(f => f()); } };
  },
  media: () => ({ stop: listen(
    () => { invoke<{ track: Track | null; cover: string | null } | null>('media_now').then(s => { live.track = s?.track ?? null; live.cover = s?.cover ?? null; tell('media'); }, () => {}); },
    [['media', (t: Track | null) => { live.track = t; if (!t) live.cover = null; tell('media'); tell('song'); }], ['media-cover', (c: { url: string | null }) => { live.cover = c.url; tell('media'); }]]) }),
  todos: () => {
    const load = () => { notes.todos().then(t => { live.todos = t; tell('todos'); }, () => {}); };
    return { stop: listen(load, [['notes-changed', load]]) };
  },
  // the keyboard and other programs turn the sound too, and Windows tells nobody here
  quick: () => asked('quick', () => invoke<typeof live.quick>('quick_controls_get'), v => { live.quick = v; }, 2500),
  awake: () => asked('awake', () => invoke<typeof live.awake | null>('awake_state'), v => { live.awake = v ?? { on: false, until: 0 }; }, 60_000, 'awake'),
  noise: () => asked('noise', () => focus.playing(), v => { live.noise = v === true; }, 5000),
  // looked at again as the next one ends, or its light would stay on
  timers: () => asked('timers', () => timers.list(), v => { live.timers = v ?? []; }, 15_000, 'timers'),
  battery: () => {
    type B = EventTarget & { level: number; charging: boolean };
    let b: B | null = null, off = false;
    const read = () => { if (b) { live.battery = b.level * 100; live.charging = b.charging; tell('battery'); } };
    (navigator as unknown as { getBattery?: () => Promise<B> }).getBattery?.().then(x => {
      if (off) return;
      // a desktop PC answers "full and charging for ever"
      b = x; x.addEventListener('levelchange', read); x.addEventListener('chargingchange', read); read();
    }, () => {});
    return { stop: () => { off = true; b?.removeEventListener('levelchange', read); b?.removeEventListener('chargingchange', read); } };
  },
};

function join(n: Need, fn: () => void) {
  let f = feeds.get(n);
  if (!f) {
    f = { ver: 0, subs: new Set(), stop: () => {}, go: () => {} };
    feeds.set(n, f);
    const s = START[n]();
    f.stop = s.stop; f.go = s.go ?? (() => {});
  }
  f.subs.add(fn);
  return () => { f.subs.delete(fn); if (!f.subs.size) { f.stop(); feeds.delete(n); } };
}

/** Draws the caller again whenever something it needs has changed. */
export function useLive(needs: Need[]) {
  const key = needs.join();
  // both kept steady while the needs are the same, or every draw would join and leave the feeds
  const [sub, get] = pair(key);
  useSyncExternalStore(sub, get);
}
const pairs = new Map<string, [(fn: () => void) => () => void, () => number]>();
function pair(key: string) {
  let p = pairs.get(key);
  if (!p) {
    const list = key.split(',').filter(Boolean) as Need[];
    pairs.set(key, p = [fn => { const off = list.map(n => join(n, fn)); return () => off.forEach(f => f()); }, () => list.reduce((a, n) => a + (feeds.get(n)?.ver ?? 0), 0)]);
  }
  return p;
}

/** Something was just changed from here: what the widgets show of it is asked for at once. */
export const poke = (n: Need) => feeds.get(n)?.go();

export function setRest(v: boolean) {
  if (rest === v) return;
  rest = v;
  if (!v) feeds.forEach(f => f.go());
}
/** The desktop's widgets wait while another window covers them; previews in Settings never do. */
export function useRest() {
  useEffect(() => {
    invoke<boolean>('widgets_covered').then(v => setRest(v === true), () => {});
    const un = on<boolean>('widgets-rest', v => setRest(v === true));
    return () => { un.then(f => f()); setRest(false); };
  }, []);
}
