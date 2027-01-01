// MoonCall without a window: the list, the picture, the conversation and the buttons each stand on the desktop as a piece of glass of
// their own. The page says where the pieces are, and src-tauri/src/panes.rs lets Windows blur what is behind each of them.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { reframe } from '../ui/look';
import type { Arrange } from './arrange';
import './pieces.css';

type Box = [x: number, y: number, w: number, h: number, round: number];
const ROOT = document.documentElement;
/** What stands on glass; the elements of one line are one piece together. (The picture and the faces of a call are no glass.) */
const OF = [['.cw:not(:has(>.side))'], ['.side'], ['.cw:not(:has(.stage:not(.mini)))>main'], ['.cw:has(.stage:not(.mini))>main>header', '.cw:has(.stage:not(.mini))>main>:is(.under,.fpage,.asked)'], ['.stage:not(.mini)>.ctl'], ['.stage.shows:not(.mini)>.tiles'], ['.whos'], ['.tbar']];
function boxes(): Box[] {
  const whole = ROOT.hasAttribute('data-full'), bar = ROOT.hasAttribute('data-tiny') && innerHeight <= 190;
  return (bar ? [['.stage.tiny']] : whole ? [] : OF).flatMap(l => {
    const r = l.flatMap(s => [...document.querySelectorAll<HTMLElement>(s)]).filter(e => e.offsetWidth && e.offsetHeight);
    if (!r.length) return [];
    const at = r.map(e => e.getBoundingClientRect()), x = Math.min(...at.map(a => a.left)), y = Math.min(...at.map(a => a.top)), w = Math.max(...at.map(a => a.right)) - x, h = Math.max(...at.map(a => a.bottom)) - y;
    return [[x, y, w, h, Math.min(parseFloat(getComputedStyle(r[0]).borderTopLeftRadius) || 0, w / 2, h / 2)] as Box];
  });
}

const HELD = 'button,input,textarea,select,a,video,canvas,[role=button],[role=slider],[role=separator],.bub,.msgs,.sheet,.menu,.devs,.pingc';
/** There is no strip to take the window by: any bare spot of the glass is one, and filled or put back by a double press. */
const take = (e: PointerEvent) => {
  const t = e.target as HTMLElement;
  if (e.button || !ROOT.dataset.pieces || !t.closest?.('.cw') || t.closest(HELD) || t.closest('.stage.mini,.tile,.scr')) return;
  const w = getCurrentWindow();
  if (e.detail === 2) w.toggleMaximize().catch(() => {}); else w.startDragging().catch(() => {});
};

/** Whether the window stands in pieces now: when it was chosen, and at first wherever Windows can blur behind them. */
export function usePieces(look: Arrange['look']) {
  const [can, setCan] = useState(false), on = look ? look === 'pieces' : can, soon = useRef(() => {});
  useEffect(() => { invoke<boolean>('call_panes', { panes: [], ask: true }).then(v => setCan(v === true), () => {}); }, []);
  useLayoutEffect(() => {
    if (!on) return;
    ROOT.dataset.pieces = can ? 'glass' : 'stone';
    reframe();
    let was = '', next = 0;
    const lay = () => {
      next = 0;
      const now = boxes(), k = JSON.stringify([now, devicePixelRatio]);
      if (k === was) return;
      was = k;
      // (the whole screen is the call's: a speck outside the window keeps it a window of pieces)
      invoke<boolean>('call_panes', { panes: now.length ? now : [[-9, -9, 1, 1, 0]], ask: false }).then(v => { if (ROOT.dataset.pieces) ROOT.dataset.pieces = v === true ? 'glass' : 'stone'; }, () => {});
    };
    const sizes = new ResizeObserver(() => { next ||= requestAnimationFrame(lay); });
    // (what is new is looked at as well; an element that is looked at already is told of once more, and that is what lays them anew)
    soon.current = () => { sizes.disconnect(); [ROOT, ...document.querySelectorAll('.cw,.cw>*,main>*,.stage>*')].forEach(e => sizes.observe(e)); };
    soon.current();
    addEventListener('pointerdown', take);
    return () => { soon.current = () => {}; cancelAnimationFrame(next); sizes.disconnect(); removeEventListener('pointerdown', take); delete ROOT.dataset.pieces; invoke('call_panes', { panes: [], ask: false }).then(reframe, () => {}); };
  }, [on, can]);
  useLayoutEffect(() => soon.current());
  return on;
}
