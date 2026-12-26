// Draws the setup's picture away from the page (forge.ts). It says one thing back: that it cannot, or can no longer.
import type { Order } from './forge';
import type { Paint } from './pose';
import { startStage, type Stage } from './stage';

let stage: Stage | null = null;
const none = () => postMessage('none');
onmessage = (e: MessageEvent<Order | { canvas: OffscreenCanvas; first: Paint; box: { w: number; h: number; dpr: number } }>) => {
  if ('canvas' in e.data) { stage = startStage(e.data.canvas, e.data.first, e.data.box, none); if (!stage) none(); return; }
  if (stage) (stage[e.data.do] as (...a: unknown[]) => void)(...e.data.with);
};
