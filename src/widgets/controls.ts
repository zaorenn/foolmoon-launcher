import { invoke } from '@tauri-apps/api/core';
import { focus, snap, system, timers } from '../ui/bridge';
import { live, poke } from './live';
import type { ControlId, Need } from './spec';

/**
 * The switches and buttons a widget can hold, like the ones in a phone's control centre. A widget names one; what
 * it does is here and nowhere else, so a widget somebody sent can press nothing but these.
 */
export type Control = {
  icon: string;
  /** What it lights up in while it is on; without one it only ever does something once. */
  hue?: string;
  need?: Need;
  on?: () => boolean;
  /** 0–100: it is a slider where there is room for one. */
  level?: () => number;
  slide?: (v: number) => Promise<unknown>;
  run: () => Promise<unknown>;
};
const uri = (kind: string) => () => invoke('quick_open_uri', { kind });
const then = (n: Need, p: Promise<unknown>) => p.then(() => poke(n));
/** The timer a control started, if it runs; the names are what the launcher calls them in either language. */
export const running = (c: 'timer' | 'focus') => live.timers.find(t => !t.alarm && t.ends > Date.now() && (c === 'focus') === (t.label === 'Odak' || t.label === 'Focus'));
const clock = (c: 'timer' | 'focus', length: string, label: string) => () => { const t = running(c); return then('timers', t ? timers.cancel(t.id) : timers.start(length, label)); };

export const control = (tr: boolean): Record<ControlId, Control> => ({
  volume: {
    icon: 'vol', hue: '#0a84ff', need: 'quick', on: () => !!live.quick && !live.quick.muted, level: () => (live.quick && !live.quick.muted ? live.quick.volume : 0),
    slide: v => { if (live.quick) live.quick = { ...live.quick, volume: v, muted: false }; return invoke<typeof live.quick>('quick_volume_set', { percent: v }).then(q => { if (q) live.quick = q; }); },
    run: () => then('quick', invoke('quick_mute_toggle')),
  },
  play: { icon: 'play', hue: '#ff375f', need: 'media', on: () => !!live.track?.playing, run: () => invoke('media_control', { action: 'play-pause', ms: null }) },
  dark: { icon: 'moon', hue: '#5e5ce6', need: 'quick', on: () => !!live.quick?.darkMode, run: () => then('quick', invoke('quick_dark_toggle')) },
  awake: { icon: 'cup', hue: '#ff9f0a', need: 'awake', on: () => live.awake.on, run: () => then('awake', invoke('awake_set', { minutes: live.awake.on ? null : 0 })) },
  noise: { icon: 'pulse', hue: '#30b0c7', need: 'noise', on: () => live.noise, run: () => then('noise', focus.noise(!live.noise)) },
  focus: { icon: 'hash', hue: '#5e5ce6', need: 'timers', on: () => !!running('focus'), run: clock('focus', '25m', tr ? 'Odak' : 'Focus') },
  timer: { icon: 'timer', hue: '#ff9f0a', need: 'timers', on: () => !!running('timer'), run: clock('timer', '5m', tr ? 'Zamanlayıcı' : 'Timer') },
  wifi: { icon: 'wifi', run: uri('wifi') },
  bluetooth: { icon: 'blue', run: uri('bluetooth') },
  nightlight: { icon: 'drop', run: uri('nightlight') },
  display: { icon: 'screen', run: uri('display') },
  lock: { icon: 'lock', run: uri('lock') },
  screenoff: { icon: 'power', run: () => system.run('screen-off') },
  desktop: { icon: 'desk', run: () => system.run('desktop') },
  tasks: { icon: 'win', run: () => system.run('tasks') },
  shot: { icon: 'crop', run: () => snap.start('snap') },
  film: { icon: 'cam', run: () => snap.start('snap:film') },
  words: { icon: 'type', run: () => snap.start('snap:text') },
  colour: { icon: 'palette', run: () => snap.start('snap:color') },
});
