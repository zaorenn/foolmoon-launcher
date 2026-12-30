// A file taken out of the notch with the mouse: a press that moves a few pixels becomes a drag into any other app or folder.
import { useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';

export function useDragOut(path?: string | null) {
  const from = useRef<{ x: number; y: number } | null>(null), dragged = useRef(false);
  const does = path ? {
    onPointerDown: (e: React.PointerEvent) => { dragged.current = false; from.current = e.button === 0 ? { x: e.clientX, y: e.clientY } : null; },
    onPointerMove: (e: React.PointerEvent) => {
      const s = from.current;
      if (!s || !(e.buttons & 1) || Math.hypot(e.clientX - s.x, e.clientY - s.y) <= 5) return;
      from.current = null; dragged.current = true;
      invoke('shelf_drag', { paths: [path] }).catch(() => {});
    },
    onPointerUp: () => { from.current = null; },
    // (the end of a drag is no press)
    onClickCapture: (e: React.MouseEvent) => { if (dragged.current) { dragged.current = false; e.stopPropagation(); e.preventDefault(); } },
  } : {};
  return { on: !!path, does };
}
