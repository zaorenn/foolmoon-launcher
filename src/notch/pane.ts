// The live glass under the notch (src-tauri/src/liquid.rs). It is the whole of the notch's body: the page over it draws no pane, no
// edge and no shadow of its own, so while the notch changes its size the glass can go along, frame by frame, and nobody sees which of
// the two was first. (The page cannot blur the desktop, so a pane of its own on the way was another material.)
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import type { Glass } from '../ui/material';

/** x, y, width, height and corner in the window's pixels. */
export type Lain = [number, number, number, number, number];

/** Nothing of it shows. */
const NONE: Lain[] = [[0, 0, 0, 0, 0]];
// (nothing is known of the glass at first: a page that was loaded again takes away what the one before it left)
let made: string | null = null, at = '', there = false, show = () => {};
let want: Lain[] | null = null, busy = false;
on<boolean>('liquid', ok => { there = ok; if (!ok) made = ''; show(); });

/** One place at a time goes out, and then the newest: a place that is already old is never drawn, and the last one always is. */
function send() {
  if (busy || !want) return;
  const rects = want;
  want = null;
  busy = true;
  invoke('notch_glass_at', { rects }).catch(() => {}).finally(() => { busy = false; send(); });
}
const round = (l: Lain[]) => l.map(b => b.map(v => Math.round(v * 10) / 10) as Lain);
function put(rects: Lain[]) {
  const now = rects.join(';');
  if (now === at) return;
  at = now;
  want = rects;
  send();
}

/** `boxes` (the notch first, then the taskbar's islands) is null while the notch is away or thrown; `glass` is null when the notch is of
 *  another material. */
export function lay(pill: HTMLElement, isles: HTMLElement[], glass: Glass | null, boxes: Lain[] | null) {
  const live = !!glass && !!boxes;
  show = () => {
    for (const e of [pill, ...isles]) if (live && there) e.dataset.live = isles.length ? 'panes' : ''; else delete e.dataset.live;
  };
  show();
  const rects = live ? round(boxes) : NONE, of = glass ? JSON.stringify(glass) : '';
  // where there was none to be had it is asked for again when the notch comes to rest somewhere else
  if (of !== made || (glass && !there && rects.join(';') !== at)) {
    made = of;
    invoke('notch_glass', { glass, rects }).catch(() => {});
    at = '';
  }
  if (glass) put(rects);
  else { want = null; at = ''; }
}

/** The notch is on its way and has just been drawn here. */
export function follow(pill: HTMLElement, boxes: () => Lain[]) {
  if (there && 'live' in pill.dataset) put(round(boxes()));
}
