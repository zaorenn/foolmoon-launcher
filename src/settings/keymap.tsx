// Settings ▸ Shortcuts ▸ Idle keys: a key hardly used is another one, a modifier, or a job of FoolMoon's (src-tauri/src/keymap.rs).
// The picture is the keyboard; what is pressed on the real one lights up in it, so a new job is seen working at once.
import { useEffect, useState, type CSSProperties } from 'react';
import { type KeyJob, type Settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { TEXT } from '../i18n/settings/keymap';
import type { Cmd } from './corners';
import './keymap.css';

/** A key: what the browser calls it, its width, what stands on it, and its name when it may have a job. */
type K = [code: string, w: number, face?: string, name?: string] | number;
const f = (a: number, b: number): K[] => Array.from({ length: b - a + 1 }, (_, i) => [`F${a + i}`, 1, `F${a + i}`, `F${a + i}`] as K);
const l = (s: string): K[] => s.split(' ').map(c => [c, 1] as K);
const keys = (s: string) => l([...s].map(c => 'Key' + c).join(' '));
const ROWS: K[][] = [
  [['Escape', 1, 'Esc'], 0.68, ...f(1, 4), 0.66, ...f(5, 8), 0.66, ...f(9, 12), 0.3, ['PrintScreen', 1, 'PrtSc'], ['ScrollLock', 1, 'ScrLk', 'ScrollLock'], ['Pause', 1, 'Pause', 'Pause']],
  [...l('Backquote Digit1 Digit2 Digit3 Digit4 Digit5 Digit6 Digit7 Digit8 Digit9 Digit0 Minus Equal'), ['Backspace', 2, '⌫'], 0.3, ['Insert', 1, 'Ins', 'Insert'], ['Home', 1], ['NumLock', 1, 'Num', 'NumLock']],
  [['Tab', 1.5, 'Tab'], ...keys('QWERTYUIOP'), ...l('BracketLeft BracketRight'), ['Backslash', 1.5], 0.3, ['Delete', 1, 'Del'], ['End', 1], ['PageDown', 1]],
  [['CapsLock', 1.8, 'Caps', 'CapsLock'], ...keys('ASDFGHJKL'), ...l('Semicolon Quote'), ['Enter', 2.2, '↵'], 3.3],
  [['ShiftLeft', 2.3, 'Shift'], ...keys('ZXCVBNM'), ...l('Comma Period Slash'), ['ShiftRight', 2.7, 'Shift', 'RightShift'], 1.3, ['ArrowUp', 1, '↑'], 1],
  [['ControlLeft', 1.3, 'Ctrl'], ['MetaLeft', 1.2, '⊞'], ['AltLeft', 1.2, 'Alt'], ['Space', 6.4], ['AltRight', 1.2, 'AltGr'], ['ContextMenu', 1.3, '☰', 'Menu'], ['ControlRight', 2.4, 'Ctrl', 'RightCtrl'], 0.3, ['ArrowLeft', 1, '←'], ['ArrowDown', 1, '↓'], ['ArrowRight', 1, '→']],
];
const TO = ['Escape', 'Backspace', 'Delete', 'Enter', 'Tab', 'Home', 'End', 'PageUp', 'PageDown', 'CapsLock', 'PrintScreen'];
const HOLDS = ['', 'ctrl', 'alt', 'shift', 'all'];

export function Keymap({ L, s, save, cmds }: { L: 'tr' | 'en'; s: Settings; save: (n: Settings) => unknown; cmds: Cmd[] }) {
  const T = TEXT[L];
  const [sel, setSel] = useState('CapsLock');
  const [lit, setLit] = useState<string[]>([]);
  useEffect(() => {
    const down = (e: KeyboardEvent) => setLit(x => (x.includes(e.code) ? x : [...x.slice(-5), e.code]));
    const up = (e: KeyboardEvent) => setLit(x => x.filter(c => c !== e.code));
    const off = () => setLit([]);
    addEventListener('keydown', down, true); addEventListener('keyup', up, true); addEventListener('blur', off);
    return () => { removeEventListener('keydown', down, true); removeEventListener('keyup', up, true); removeEventListener('blur', off); };
  }, []);
  const jobs = s.keymap ?? {}, job: KeyJob = jobs[sel] ?? { tap: '', hold: '' };
  const talks = (k: string) => k === s.dict_key || k === s.agent_key;
  const name = (k: string) => T.names[k] ?? k;
  const put = (j: KeyJob) => {
    const keymap = { ...jobs };
    if (j.tap || j.hold) keymap[sel] = j; else delete keymap[sel];
    save({ ...s, keymap });
  };
  const said = (tap: string) => (!tap ? name(sel) : tap === 'none' ? T.none : tap.startsWith('key:') ? T.to[tap.slice(4)] ?? tap.slice(4) : cmds.find(c => c.id === tap)?.title ?? tap);
  /** What stands on a key with a job: as short as can be. */
  const mark = (j: KeyJob) => (j.hold ? { ctrl: 'Ctrl', alt: 'Alt', shift: 'Shift', all: '⌃⌥⇧' }[j.hold] : j.tap === 'none' ? '—' : j.tap === 'key:Backspace' ? '⌫' : j.tap === 'key:Escape' ? 'Esc' : '');
  const ready: [string, KeyJob][] = [[T.escCtrl, { tap: 'key:Escape', hold: 'ctrl' }], [T.find, { tap: 'launcher', hold: '' }], [T.back, { tap: 'key:Backspace', hold: '' }], [T.off, { tap: 'none', hold: '' }]];
  const group = (label: string, l: Cmd[]) => l.length > 0 && <optgroup label={label}>{l.map(c => <option key={c.id} value={c.id}>{c.title}</option>)}</optgroup>;

  return (
    <section className="km">
      <div className="grp">{T.title}</div>
      <p className="lead">{T.lead}</p>
      <div className="km-board" role="group" aria-label={T.board}>
        {ROWS.map((r, y) => (
          <div className="km-row" key={y}>
            {r.map((k, x) => {
              if (typeof k === 'number') return <s key={x} style={{ '--w': k } as CSSProperties} />;
              const [code, w, face, id] = k, j = id ? jobs[id] : undefined, on = lit.includes(code) ? ' lit' : '';
              if (!id || talks(id)) return <i key={x} className={on.trim()} style={{ '--w': w } as CSSProperties} title={id ? T.talk : undefined}>{face}</i>;
              return (
                <button key={x} type="button" className={(j ? 'did' : '') + (sel === id ? ' on' : '') + on} style={{ '--w': w } as CSSProperties} aria-pressed={sel === id} title={`${name(id)} · ${j ? T.did : T.free}`} aria-label={name(id)} onClick={() => setSel(id)}>
                  <b>{face}</b>{j && (mark(j) ? <small>{mark(j)}</small> : <Ic n={cmds.find(c => c.id === j.tap)?.icon ?? 'dot'} sw={2.2} size={10} />)}
                </button>
              );
            })}
          </div>
        ))}
      </div>
      <div className="km-job">
        <header><b>{name(sel)}</b><span>{jobs[sel] ? T.said(said(job.tap), job.hold ? T.holds[job.hold] : '') : T.plain}</span></header>
        <div className="km-ready" role="group" aria-label={T.ready}>
          {ready.map(([n, j]) => { const is = job.tap === j.tap && job.hold === j.hold; return <button key={n} type="button" className={'chip' + (is ? ' on' : '')} aria-pressed={is} onClick={() => put(is ? { tap: '', hold: '' } : j)}>{n}</button>; })}
        </div>
        <div className="km-two">
          <label><span>{T.tap}</span>
            <select className="inp" value={job.tap} aria-label={T.tap} onChange={e => put({ ...job, tap: e.target.value })}>
              <option value="">{T.same}</option><option value="none">{T.none}</option>
              <optgroup label={T.keys}>{TO.filter(k => k !== sel).map(k => <option key={k} value={'key:' + k}>{T.to[k]}</option>)}</optgroup>
              {group(T.moon, cmds.filter(c => !c.id.startsWith('sys:') && !c.id.startsWith('desk')))}
              {group(T.sys, cmds.filter(c => c.id.startsWith('sys:')))}
              {group(T.desks, cmds.filter(c => c.id.startsWith('desk')))}
            </select>
          </label>
          <div><span>{T.hold}</span><div className="seg" role="group" aria-label={T.hold}>{HOLDS.map(h => <button key={h} type="button" aria-pressed={job.hold === h} className={job.hold === h ? 'on' : ''} onClick={() => put({ ...job, hold: h })}>{T.holds[h]}</button>)}</div></div>
        </div>
        <footer><small>{sel === 'CapsLock' ? T.shift : T.mods}</small>{jobs[sel] && <button type="button" className="btn ghost sm" onClick={() => put({ tap: '', hold: '' })}><Ic n="undo" sw={1.9} size={13} />{T.clear}</button>}</footer>
      </div>
    </section>
  );
}
