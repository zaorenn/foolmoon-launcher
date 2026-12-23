// The live glass under the notch (src-tauri/src/liquid.rs). It lies there while the notch rests at a size; on its way to another
// one the notch wears the pane the page draws, since the glass is a picture of its own and would trail behind the moving edge.
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import type { Glass } from '../ui/material';

/** x, y, width, height and corner in the window's pixels. */
export type Lain = [number, number, number, number, number];

let sent = '', there = false, show = () => {};
on<boolean>('liquid', ok => { there = ok; show(); });

/** `box` is null while the notch moves or is away; `glass` is null when the notch is of another material. */
export function lay(pill: HTMLElement, glass: Glass | null, box: Lain | null) {
  const live = !!glass && !!box;
  show = () => { if (live && there) pill.dataset.live = ''; else delete pill.dataset.live; };
  show();
  const rect = live ? box.map(v => Math.round(v * 10) / 10) : [0, 0, 0, 0, 0], now = glass ? JSON.stringify([glass, rect]) : '';
  if (now === sent) return;
  sent = now;
  invoke('notch_glass', { glass, rect }).catch(() => {});
}
