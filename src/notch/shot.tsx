import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, on, clip as clips } from '../ui/bridge';

export type Shot = { id: string; src: string; w: number; h: number };

/** A picture just copied, for eight seconds (longer while the pointer is on it). */
export function useShot() {
  const [shot, setShot] = useState<Shot | null>(null);
  const timer = useRef(0);
  const hold = (held: boolean) => { clearTimeout(timer.current); if (!held) timer.current = window.setTimeout(() => setShot(null), 8000); };
  useEffect(() => {
    const un = on<{ id: string; w: number; h: number }>('shot', p => {
      clips.image(p.id).then(src => { if (src) { setShot({ ...p, src }); hold(false); } }, () => {});
    });
    return () => { clearTimeout(timer.current); un.then(f => f()); };
  }, []);
  return { shot, hold, drop: () => setShot(null) };
}

/** Its small picture on the notch: drag it into an app or a folder, click to open, or run OCR to copy its text. */
export function ShotChip({ shot, hold, drop, tip, ocrTip }: { shot: Shot; hold: (held: boolean) => void; drop: () => void; tip: string; ocrTip: string }) {
  const start = useRef<{ x: number; y: number; dragged: boolean } | null>(null);
  const [ocrBusy, setOcrBusy] = useState(false);
  const file = () => invoke<string | null>('clip_file', { id: shot.id });
  const runOcr = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (ocrBusy) return;
    setOcrBusy(true);
    invoke<string>('clip_ocr', { id: shot.id }).then(() => drop(), () => setOcrBusy(false));
  };
  return (
    <span className="shotw" onMouseEnter={() => hold(true)} onMouseLeave={() => hold(false)}>
      <button className="shot" title={tip} aria-label={tip}
        onClick={e => e.stopPropagation()}
        onPointerDown={e => { e.stopPropagation(); if (e.button === 0) start.current = { x: e.clientX, y: e.clientY, dragged: false }; }}
        onPointerMove={e => {
          const s = start.current;
          if (!s || s.dragged || !(e.buttons & 1) || Math.hypot(e.clientX - s.x, e.clientY - s.y) <= 5) return;
          s.dragged = true;
          file().then(path => { if (path) return invoke('shelf_drag', { paths: [path] }); }).then(drop, () => {});
        }}
        onPointerUp={() => { const s = start.current; start.current = null; if (s && !s.dragged) file().then(path => { if (path) return api.open(path); }).then(drop, () => {}); }}>
        <img src={shot.src} alt="" draggable={false} />
      </button>
      <button className="shot-ocr" title={ocrTip} aria-label={ocrTip} disabled={ocrBusy} onClick={runOcr}>
        {ocrBusy ? '…' : 'T'}
      </button>
    </span>
  );
}
