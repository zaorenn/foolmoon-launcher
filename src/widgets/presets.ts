import { CONTROLS, SIZES, type ControlId, type Layer, type Size, type SkinId, type Source, type Spec } from './spec';

/** The ready-made widgets. Each is an ordinary spec, so any of them can be opened and changed. */
const text = (x: number, y: number, w: number, h: number, t: string, size: number, more: Partial<Layer> = {}): Layer => ({ k: 'text', x, y, w, h, t, size, ...more });
const ring = (x: number, y: number, d: number, v: Source, more: Partial<Layer> = {}): Layer => ({ k: 'ring', x, y, w: d, h: d, v, tone: 'acc', ...more });
const bar = (x: number, y: number, w: number, v: Source, more: Partial<Layer> = {}): Layer => ({ k: 'bar', x, y, w, h: 6, v, tone: 'acc', ...more });
const at = (k: Layer['k'], x: number, y: number, w: number, h: number, more: Partial<Layer> = {}): Layer => ({ k, x, y, w, h, ...more });
const make = (id: string, size: Size, skin: SkinId, layers: Layer[], more: Partial<Spec> = {}): Spec => ({ v: 1, id, name: id, size, skin, layers, ...more });
const soft = { tone: 'soft' }, mid = { align: 'c' as const };

export const GROUPS = ['controls', 'time', 'date', 'weather', 'pc', 'music', 'tasks', 'moon', 'words'] as const;
export type Group = (typeof GROUPS)[number];
/** What each control is as it comes out of the gallery; any of them can be one, two or four slots. */
const AS: Partial<Record<ControlId, Size>> = { volume: 's', play: 's', wifi: 'b', bluetooth: 'b', focus: 'b', dark: 'b' };
const ctl = (c: ControlId): Spec => { const size = AS[c] ?? 'c', [w, h] = SIZES[size]; return make('c-' + c, size, 'liquid', [{ k: 'ctl', x: 0, y: 0, w, h, c }]); };
export const PRESETS: { group: Group; spec: Spec }[] = [
  ...CONTROLS.map(c => ({ group: 'controls' as const, spec: ctl(c) })),
  { group: 'time', spec: make('dial', 's', 'night', [at('dial', 12, 12, 136, 136)]) },
  { group: 'time', spec: make('digits', 's', 'smoke', [text(16, 18, 128, 18, '{weekday}', 13, { tone: 'acc', weight: 600 }), text(16, 44, 130, 58, '{time}', 47, { weight: 600, font: 'display' }), text(16, 118, 128, 20, '{date}', 13, soft)]) },
  { group: 'time', spec: make('bigtime', 'm', 'bare', [text(0, 4, 334, 112, '{time}', 108, { ...mid, weight: 700, font: 'display' }), text(0, 122, 334, 26, '{weekday}, {date}', 17, { ...mid, weight: 500 })]) },
  { group: 'time', spec: make('stack', 's', 'candy', [text(0, 8, 160, 74, '{h}', 72, { ...mid, weight: 800, font: 'round' }), text(0, 76, 160, 74, '{m}', 72, { ...mid, weight: 800, font: 'round', tone: 'acc' })]) },
  { group: 'time', spec: make('seconds', 's', 'neon', [ring(16, 16, 128, 'minute', { size: 6 }), text(16, 56, 128, 36, '{time}', 31, { ...mid, weight: 600 }), text(16, 92, 128, 18, '{s}', 14, { ...mid, ...soft })]) },
  { group: 'time', spec: make('lcdclock', 'm', 'lcd', [text(18, 14, 200, 20, '{wday} {date}', 15), text(16, 40, 244, 88, '{time}', 74, { weight: 700 }), text(262, 88, 60, 36, '{s}', 32, { weight: 700 }), bar(18, 136, 298, 'day', { tone: undefined })]) },
  { group: 'time', spec: make('world', 'm', 'snow', [
    at('dial', 20, 20, 86, 86, { zone: 'Europe/Istanbul' }), at('dial', 124, 20, 86, 86, { zone: 'Europe/London' }), at('dial', 228, 20, 86, 86, { zone: 'Asia/Tokyo' }),
    text(20, 116, 86, 18, '@istanbul', 12, { ...mid, weight: 600 }), text(124, 116, 86, 18, '@london', 12, { ...mid, weight: 600 }), text(228, 116, 86, 18, '@tokyo', 12, { ...mid, weight: 600 }),
    text(20, 132, 86, 16, '{time}', 11, { ...mid, ...soft, zone: 'Europe/Istanbul' }), text(124, 132, 86, 16, '{time}', 11, { ...mid, ...soft, zone: 'Europe/London' }), text(228, 132, 86, 16, '{time}', 11, { ...mid, ...soft, zone: 'Asia/Tokyo' })]) },

  { group: 'date', spec: make('today', 's', 'snow', [text(16, 14, 128, 20, '{weekday}', 13, { tone: 'acc', weight: 700 }), text(14, 30, 130, 66, '{day}', 60, { weight: 400, font: 'display' }), text(16, 118, 128, 20, '{month} {year}', 13, soft)], { accent: '#e5352b' }) },
  { group: 'date', spec: make('month', 's', 'night', [at('month', 12, 12, 136, 136)]) },
  { group: 'date', spec: make('datemonth', 'm', 'frost', [text(20, 16, 120, 20, '{weekday}', 14, { tone: 'acc', weight: 700 }), text(18, 34, 130, 80, '{day}', 72, { weight: 300, font: 'display' }), text(20, 122, 130, 20, '{moon}', 12, soft), at('month', 180, 12, 140, 136)]) },
  { group: 'date', spec: make('yeardots', 'm', 'moon', [at('year', 18, 18, 298, 96), text(18, 124, 200, 20, '{year}', 14, { weight: 600 }), text(216, 124, 100, 20, '{yearp}', 14, { align: 'r', tone: 'acc', weight: 600 })]) },
  { group: 'date', spec: make('countdown', 's', 'dusk', [text(16, 16, 128, 20, '@newyear', 13, { weight: 600 }), text(14, 44, 132, 64, '{left}', 60, { weight: 700, font: 'display' }), bar(16, 132, 128, 'yearp', { tone: undefined })], { to: `${new Date().getFullYear() + 1}-01-01` }) },
  { group: 'date', spec: make('dayring', 's', 'ocean', [ring(18, 18, 124, 'day', { size: 12, tone: undefined }), text(18, 62, 124, 36, '{dayp}', 28, { ...mid, weight: 700 })]) },

  { group: 'weather', spec: make('now', 's', 'ocean', [text(16, 14, 128, 20, '{place}', 14, { weight: 600 }), text(14, 34, 130, 52, '{temp}', 46, { weight: 300, font: 'display' }), at('sky', 16, 94, 28, 28), text(16, 124, 130, 20, '{sky}', 12, { weight: 500 })]) },
  { group: 'weather', spec: make('days', 'm', 'ocean', [text(18, 14, 180, 20, '{place}', 14, { weight: 600 }), text(18, 32, 120, 44, '{temp}', 38, { weight: 300, font: 'display' }), text(180, 18, 136, 18, '{sky}', 12, { align: 'r', weight: 500 }), text(180, 38, 136, 18, '{max} / {min}', 12, { align: 'r' }), at('days', 14, 82, 306, 68)]) },
  { group: 'weather', spec: make('plainweather', 's', 'bare', [at('sky', 44, 6, 72, 72), text(0, 84, 160, 46, '{temp}', 40, { ...mid, weight: 700, font: 'display' }), text(0, 130, 160, 20, '{place}', 13, { ...mid, weight: 500 })]) },

  { group: 'pc', spec: make('rings', 's', 'night', [ring(14, 14, 132, 'cpu', { size: 13, tone: '#ff375f' }), ring(31, 31, 98, 'ram', { size: 13, tone: '#a4f43c' }), ring(48, 48, 64, 'gpu', { size: 13, tone: '#2fd8ee' })]) },
  { group: 'pc', spec: make('meters', 'm', 'moon', [
    text(18, 16, 120, 18, 'CPU', 12, { weight: 600 }), text(236, 16, 80, 18, '{cpu}', 12, { align: 'r', ...soft }), bar(18, 40, 298, 'cpu'),
    text(18, 60, 120, 18, 'RAM', 12, { weight: 600 }), text(236, 60, 80, 18, '{ram}', 12, { align: 'r', ...soft }), bar(18, 84, 298, 'ram'),
    text(18, 104, 120, 18, 'GPU', 12, { weight: 600 }), text(236, 104, 80, 18, '{gpu}', 12, { align: 'r', ...soft }), bar(18, 128, 298, 'gpu')]) },
  { group: 'pc', spec: make('terminal', 'm', 'term', [text(16, 14, 302, 20, 'moon@pc:~$ status', 13), text(16, 40, 302, 20, 'cpu  {cpu}', 13), text(16, 62, 302, 20, 'mem  {ram}', 13), text(16, 84, 302, 20, 'gpu  {gpu}', 13), text(16, 106, 302, 20, 'time {time}', 13), text(16, 128, 302, 20, '$ ▮', 13)]) },
  { group: 'pc', spec: make('battery', 's', 'forest', [ring(20, 20, 120, 'battery', { size: 11 }), text(20, 60, 120, 40, '{battery}', 28, { ...mid, weight: 700 })]) },

  { group: 'music', spec: make('cover', 's', 'night', [at('cover', 0, 0, 160, 160), at('box', 0, 92, 160, 68, { tone: '#000000', o: 0.55 }), text(14, 104, 132, 20, '{track}', 14, { weight: 600, tone: '#ffffff' }), text(14, 126, 132, 18, '{artist}', 12, { tone: '#d0d0d0' })]) },
  { group: 'music', spec: make('player', 'm', 'smoke', [at('cover', 16, 16, 128, 128), text(160, 20, 158, 22, '{track}', 16, { weight: 600 }), text(160, 44, 158, 20, '{artist}', 13, soft), bar(160, 78, 158, 'song', { h: 4 }), at('keys', 160, 98, 158, 40)]) },

  { group: 'tasks', spec: make('todo', 's', 'paper', [text(14, 10, 100, 24, '{wday} {day}', 16, { weight: 700 }), at('todos', 14, 38, 132, 112)]) },
  { group: 'tasks', spec: make('todolist', 'l', 'snow', [text(18, 16, 230, 30, '{hello}', 22, { weight: 700, font: 'display' }), text(260, 20, 56, 24, '{todo}', 20, { align: 'r', tone: 'acc', weight: 700 }), at('todos', 18, 56, 298, 262)]) },

  { group: 'moon', spec: make('moonphase', 's', 'moon', [at('moon', 32, 14, 96, 96), text(0, 122, 160, 22, '{moon}', 13, { ...mid, weight: 600 })]) },
  { group: 'moon', spec: make('moonnight', 'm', 'dusk', [at('moon', 20, 18, 124, 124), text(164, 34, 156, 46, '{time}', 40, { weight: 300, font: 'thin' }), text(164, 86, 156, 20, '{moon}', 14, { weight: 600 }), text(164, 108, 156, 20, '{date}', 12)]) },

  { group: 'words', spec: make('hello', 'm', 'dusk', [text(20, 22, 294, 40, '{hello}', 29, { weight: 700, font: 'display' }), text(20, 68, 294, 22, '{weekday}, {date}', 15), text(20, 120, 294, 22, '{place}  {temp}  {sky}', 13, { weight: 500 })]) },
  { group: 'words', spec: make('press', 'l', 'press', [text(18, 14, 298, 44, 'The Moon Times', 33, { ...mid, weight: 700 }), at('box', 18, 60, 298, 2, { tone: undefined, o: 0.8 }), text(18, 66, 298, 18, '{weekday}, {date} {year}', 12, mid), at('box', 18, 88, 298, 2, { tone: undefined, o: 0.8 }), text(18, 98, 200, 80, '{time}', 66, { weight: 700 }), at('sky', 232, 100, 40, 40), text(232, 144, 84, 24, '{temp}', 19, { weight: 700 }), at('box', 18, 184, 298, 2, { tone: undefined, o: 0.3 }), at('todos', 18, 194, 298, 126)]) },
  { group: 'words', spec: make('note', 'm', 'paper', [text(22, 20, 290, 120, '@note', 25, { weight: 600, font: 'serif' })]) },
  { group: 'words', spec: make('morning', 'l', 'frost', [text(20, 18, 294, 34, '{hello}', 25, { weight: 700, font: 'display' }), text(20, 52, 294, 20, '{weekday}, {date}', 14, soft), at('days', 16, 84, 302, 68), at('todos', 20, 164, 180, 152), ring(222, 172, 94, 'day', { size: 9 }), text(222, 204, 94, 30, '{dayp}', 19, { ...mid, weight: 700 }), text(222, 278, 94, 20, '{moon}', 11, { ...mid, ...soft })]) },
];
/** A preset in the reader's language: its name, and the few words written on it. */
export const named = (s: Spec, T: { names: Record<string, string>; on: Record<string, string> }): Spec => ({ ...s, name: T.names[s.id] ?? s.name, layers: s.layers.map(l => (l.t?.startsWith('@') ? { ...l, t: T.on[l.t.slice(1)] ?? '' } : l)) });
export const preset = (id: string) => PRESETS.find(p => p.spec.id === id)!.spec;

/** Whole desktops: which widgets, in which skin, on a 174-pixel grid counted from the right (negative) or left. */
export const SETS: { id: string; skin?: SkinId; accent?: string; at: [string, number, number][] }[] = [
  { id: 'centre', skin: 'liquid', at: [['c-wifi', -1, 0], ['c-bluetooth', -1, .5], ['c-play', -2, 0], ['c-volume', -1, 1], ['c-dark', -2, 1], ['c-awake', -2, 1.5], ['c-noise', -1.5, 1.5], ['c-focus', -2, 2], ['c-timer', -2, 2.5], ['c-shot', -1.5, 2.5], ['c-lock', -1, 2], ['c-colour', -.5, 2], ['c-screenoff', -1, 2.5], ['c-desktop', -.5, 2.5]] },
  { id: 'calm', at: [['bigtime', -2, 0], ['now', -1, 1], ['today', -2, 1]] },
  { id: 'glass', skin: 'frost', at: [['digits', -1, 0], ['now', -2, 0], ['datemonth', -2, 1], ['player', -2, 2]] },
  { id: 'fruit', skin: 'snow', at: [['dial', -1, 0], ['today', -2, 0], ['days', -2, 1], ['todo', -1, 2], ['rings', -2, 2]] },
  { id: 'hacker', skin: 'term', accent: '#53f08a', at: [['terminal', -2, 0], ['seconds', -1, 1], ['rings', -2, 1], ['player', -2, 2]] },
  { id: 'retro', skin: 'lcd', at: [['lcdclock', -2, 0], ['month', -1, 1], ['now', -2, 1]] },
  { id: 'moonlit', skin: 'moon', at: [['moonnight', -2, 0], ['yeardots', -2, 1], ['meters', -2, 2]] },
  { id: 'work', at: [['todolist', -2, 0], ['datemonth', -2, 2]] },
  { id: 'paperday', skin: 'press', at: [['press', -2, 0], ['countdown', -1, 2], ['month', -2, 2]] },
];
export function layout(set: (typeof SETS)[number], W: number, H: number, T: Parameters<typeof named>[1]) {
  const step = 174, edge = 24, stamp = Date.now().toString(36);
  return set.at.map(([id, c, r], i) => {
    const s = named(preset(id), T), [w, h] = SIZES[s.size];
    const x = c < 0 ? W - edge + 14 + c * step : edge + c * step;
    return { key: `${stamp}-${i}`, spec: { ...s, ...(set.skin ? { skin: set.skin } : {}), ...(set.accent ? { accent: set.accent } : {}) }, x: Math.max(0, Math.min(W - w, x)), y: Math.max(0, Math.min(H - h, edge + r * step)), z: 1 };
  });
}
