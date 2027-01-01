// The sound board: short sounds played into the call, a few made here and as many of one's own as one likes. They go out beside
// the voice, also while the microphone is off; then nothing of the microphone goes with them (rtc.ts, gate.ts).
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { MADE, make } from './noises';
import { T } from './parts';
import type { Call } from './rtc';
import './board.css';

type Own = { id: string; name: string };
/** What was heard once is kept ready. */
const READY = new Map<string, AudioBuffer>();
async function sound(id: string, own: boolean): Promise<AudioBuffer> {
  const had = READY.get(id);
  if (had) return had;
  const b = own ? await new OfflineAudioContext(1, 1, 48_000).decodeAudioData(await invoke<ArrayBuffer>('board_sound', { id })) : await make(id);
  READY.set(id, b);
  return b;
}

export function Board({ call }: { call: Call }) {
  const [open, setOpen] = useState(false);
  const [own, setOwn] = useState<Own[]>([]);
  const [bad, setBad] = useState('');
  const [plays, setPlays] = useState('');
  const box = useRef<HTMLSpanElement>(null);
  const load = () => invoke<Own[]>('board_list').then(l => setOwn(l ?? []), () => {});
  useEffect(() => { if (open) { load(); setBad(''); } }, [open]);
  const play = (id: string, mine: boolean) => {
    if (plays === id) { call.play(null); return; }
    setBad('');
    sound(id, mine).then(b => { if (call.play(b, () => setPlays(p => (p === id ? '' : p)))) setPlays(id); else setBad(T.sbNo); }, () => setBad(T.vBad));
  };
  const add = () => { invoke<string[]>('board_add').then(l => { if (l?.length) setBad(T.sbNot(l.join(', '))); load(); }, e => setBad(String(e))); };
  const key = (id: string, name: string, mine = false) => (
    <span key={id} className="sb1">
      <button type="button" className={plays === id ? 'on' : ''} aria-pressed={plays === id} title={name} onClick={() => play(id, mine)}><Ic n={plays === id ? 'stop' : 'note'} size={15} /><b>{name}</b></button>
      {mine && <button type="button" className="sbx" title={T.sbOut} aria-label={`${T.sbOut}: ${name}`} onClick={() => { READY.delete(id); invoke('board_remove', { id }).then(load, () => {}); }}><Ic n="x" sw={2} size={11} /></button>}
    </span>
  );
  return (
    <span className="devw" ref={box} onBlur={e => { if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) setOpen(false); }} onKeyDown={e => { if (e.key === 'Escape' && open) { e.stopPropagation(); setOpen(false); box.current?.querySelector('button')?.focus(); } }}>
      <button className={'cbtn' + (plays ? ' on' : '')} data-n={T.sSnd} aria-expanded={open} title={T.sbTitle} aria-label={T.sbTitle} onClick={() => setOpen(o => !o)}><Ic n="note" size={18} /></button>
      {open && <span className="devs board" role="group" aria-label={T.sbTitle}>
        <span className="sbg">{MADE.map(id => key(id, T.sbMade[id]))}{own.map(o => key(o.id, o.name, true))}</span>
        <button type="button" className="act" onClick={add}><Ic n="plus" sw={2} size={13} />{T.sbAdd}</button>
        <small>{T.sbSub}</small>
        {bad && <p className="bad" role="alert">{bad}</p>}
      </span>}
    </span>
  );
}
