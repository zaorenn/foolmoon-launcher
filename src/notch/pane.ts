// The live glass under the notch (src-tauri/src/liquid.rs). It is the whole of the notch's body: the page over it draws no pane, no
// edge and no shadow of its own, so while the notch changes its size the glass can go along, frame by frame, and nobody sees which of
// the two was first. (The page cannot blur the desktop, so a pane of its own on the way was another material.)
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import type { Glass } from '../ui/material';

/** x, y, width, height and corner in the window's pixels. */
export type Lain = [number, number, number, number, number];

const NONE: Lain = [0, 0, 0, 0, 0];
let made = '', at = '', there = false, show = () => {};
let want: Lain | null = null, busy = false;
on<boolean>('liquid', ok => { there = ok; if (!ok) made = ''; show(); });

/** One place at a time goes out, and then the newest: a place that is already old is never drawn, and the last one always is. */
function send() {
  if (busy || !want) return;
  const rect = want;
  want = null;
  busy = true;
  invoke('notch_glass_at', { rect }).catch(() => {}).finally(() => { busy = false; send(); });
}
const round = (b: Lain) => b.map(v => Math.round(v * 10) / 10) as Lain;
function put(rect: Lain) {
  const now = rect.join();
  if (now === at) return;
  at = now;
  want = rect;
  send();
}

/** `box` is null while the notch is away or thrown; `glass` is null when the notch is of another material. */
export function lay(pill: HTMLElement, glass: Glass | null, box: Lain | null) {
  const live = !!glass && !!box;
  show = () => { if (live && there) pill.dataset.live = ''; else delete pill.dataset.live; };
  show();
  const rect = live ? round(box) : NONE, of = glass ? JSON.stringify(glass) : '';
  // where there was none to be had it is asked for again when the notch comes to rest somewhere else
  if (of !== made || (glass && !there && rect.join() !== at)) {
    made = of;
    invoke('notch_glass', { glass, rect }).catch(() => {});
    at = '';
  }
  if (glass) put(rect);
  else { want = null; at = ''; }
}

/** The notch is on its way and has just been drawn here. */
export function follow(pill: HTMLElement, box: () => Lain) {
  if (there && 'live' in pill.dataset) put(round(box()));
}
