import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useGlass } from '../ui/glass';
import { Ic } from '../ui/icons';
import { composing, loose } from '../ui/text';

/** One action: shown in the Ctrl+K panel and the bottom-left menu, runnable by its shortcut. */
export type Act = {
  id: string;
  title: string;
  icon: string;
  keys?: string[];
  /** Starts a new group (a divider is drawn above it). */
  sep?: boolean;
  /** Shown checked, for on/off settings. */
  on?: boolean;
  run: () => void;
};

const norm = loose;

/** "Ctrl+Shift+C"-style name for a key event, matching Act.keys joined with "+". */
export function comboOf(e: KeyboardEvent | React.KeyboardEvent) {
  const k = e.key === 'Enter' ? '↵' : e.key === ',' ? ',' : e.key.length === 1 ? e.key.toUpperCase() : e.key;
  return [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', k].filter(Boolean).join('+');
}
/** Alt+1…9 (top row or keypad) as a number, or 0. AltGr, which Windows sends as Ctrl+Alt, is not it. */
export const altDigit = (e: React.KeyboardEvent | KeyboardEvent) => {
  const m = /^(?:Digit|Numpad)([1-9])$/.exec(e.code);
  return m && e.altKey && !e.ctrlKey && !e.shiftKey && !e.metaKey ? Number(m[1]) : 0;
};
/** The `data-n` of the first row of a list that can be seen. */
export const firstInView = (el: HTMLElement | null) => {
  if (!el) return 0;
  const edge = el.getBoundingClientRect().top + 6;
  const first = [...el.querySelectorAll<HTMLElement>('[data-n]')].find(r => r.getBoundingClientRect().bottom > edge);
  return first ? Number(first.dataset.n) : 0;
};
export const matches = (a: Act, combo: string) => !!a.keys && a.keys.join('+') === combo;

export function Keys({ keys }: { keys: string[] }) {
  return <span className="keys">{keys.map((k, i) => <span key={i} className="kb">{k}</span>)}</span>;
}

/**
 * Floating action list anchored above the footer, Raycast style: title on top, groups split by
 * dividers, shortcut chips on the right, a filter field at the bottom that has the focus.
 */
export function Menu({ title, acts, side, onClose, search, at }: { title: string; acts: Act[]; side: 'left' | 'right'; onClose: () => void; search: string; at?: { x: number; y: number } }) {
  const [f, setF] = useState('');
  const [sel, setSel] = useState(0);
  const inp = useRef<HTMLInputElement>(null);
  const shown = useMemo(() => (f ? acts.filter(a => norm(a.title).includes(norm(f))) : acts), [f, acts]);
  const box = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<React.CSSProperties | undefined>(undefined);
  useEffect(() => { inp.current?.focus(); }, []);
  useGlass(box);
  // Right-click: open at the cursor, flipped or nudged so it stays inside the window.
  useLayoutEffect(() => {
    if (!at || !box.current) return;
    const r = box.current.getBoundingClientRect();
    // (within the launcher itself: its window can be larger, see launcher.css)
    const own = document.getElementById('root')!.getBoundingClientRect();
    const W = own.width, H = own.height, m = 8, x = at.x - own.left, y = at.y - own.top;
    const left = Math.min(Math.max(m, x), W - r.width - m);
    const top = y + r.height + m > H ? Math.max(m, y - r.height) : y;
    setPos({ left, top, right: 'auto', bottom: 'auto', transformOrigin: 'top left', visibility: 'visible' });
  }, [at]);
  useEffect(() => { setSel(0); }, [f]);
  const run = (a?: Act) => { if (!a) return; onClose(); a.run(); };
  const key = (e: React.KeyboardEvent) => {
    if (composing(e)) return;
    const c = comboOf(e);
    if (e.key === 'ArrowDown') { e.preventDefault(); setSel(s => (s + 1) % Math.max(1, shown.length)); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); setSel(s => (s - 1 + shown.length) % Math.max(1, shown.length)); }
    else if (e.key === 'Escape' || c === 'Ctrl+K') { e.preventDefault(); e.stopPropagation(); onClose(); }
    else if (c === '↵') { e.preventDefault(); run(shown[sel]); }
    else { const hit = acts.find(a => matches(a, c)); if (hit && (e.ctrlKey || e.altKey)) { e.preventDefault(); run(hit); } }
  };
  return (
    <>
      <div className="scrim" onMouseDown={onClose} onContextMenu={e => { e.preventDefault(); onClose(); }} />
      <div ref={box} className={'menu rimmed ' + side + (at ? ' at' : '')} style={pos} role="menu" onKeyDown={key}>
        <div className="mt">{title}</div>
        <div className="mlist">
          {shown.map((a, i) => (
            <div key={a.id}>
              {a.sep && i > 0 && !f && <div className="msep" />}
              <div className={'mrow' + (i === sel ? ' s' : '')} onMouseMove={() => sel !== i && setSel(i)} onClick={() => run(a)} role="menuitem">
                <Ic n={a.icon} sw={1.8} />
                <span className="mn">{a.title}</span>
                {a.on !== undefined && <span className={'tg' + (a.on ? ' on' : '')} />}
                {a.keys && <Keys keys={a.keys} />}
              </div>
            </div>
          ))}
          {!shown.length && <div className="mnone">—</div>}
        </div>
        <input ref={inp} className="msearch" value={f} onChange={e => setF(e.target.value)} placeholder={search} spellCheck={false} />
      </div>
    </>
  );
}
