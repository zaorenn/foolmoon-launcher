// The conversations in the account: whether they are kept there, how much room they take, and which are left out.
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on, settings } from '../ui/bridge';
import { clock, M, room as mb, shortDay, type Snap, nameOf } from './parts';
import './extra.css';

type Kept = { account: boolean; here: boolean; on: boolean; quiet: boolean; size: number; room: number; at: number; left: number; each: Record<string, number>; out: string[] };
const Sw = ({ on, onChange, label, off }: { on: boolean; onChange: (v: boolean) => void; label: string; off?: boolean }) => <button type="button" className="sw2" role="switch" aria-checked={on} aria-label={label} disabled={off} onClick={() => onChange(!on)}><i /></button>;

export function AccountChats({ snap, onBad }: { snap: Snap; onBad: (t: string) => void }) {
  const [k, setK] = useState<Kept | null>(null), [busy, setBusy] = useState(false), [open, setOpen] = useState(false), [sure, setSure] = useState(false), [at, setAt] = useState<{ n: number; of: number } | null>(null);
  const load = useCallback(() => { invoke<Kept | null>('cloud_chats').then(v => { if (v) setK(v); }, () => {}); }, []);
  useEffect(() => {
    load();
    addEventListener('focus', load);
    const un = on<{ n: number; of: number }>('cloud-chats', p => { setAt(p.n < p.of ? p : null); if (p.n >= p.of) load(); });
    return () => { removeEventListener('focus', load); un.then(f => f()); };
  }, [load]);
  if (!k) return null;
  const run = (cmd: string, args: Record<string, unknown>) => { onBad(''); setBusy(true); setSure(false); invoke<Kept>(cmd, args).then(setK, e => { onBad(typeof e === 'string' && e.includes(' ') ? e : M.acErr); load(); }).finally(() => setBusy(false)); };
  const why = !k.account ? M.acIn : k.quiet ? M.acQuiet : !k.here ? M.acElse : '';
  // a group's channels go with the group in the list, each by itself in the account
  const all = [...(snap.friends ?? []).map(f => ({ id: f.id, name: nameOf(f) })), ...(snap.groups ?? []).filter(g => g.joined).flatMap(g => [{ id: g.id, name: g.name }, ...(g.channels ?? []).map(c => ({ id: c.id, name: `${g.name} · ${c.name}` }))])].map(c => ({ ...c, size: k.each[c.id] ?? 0 })).sort((a, b) => b.size - a.size);
  return <>
    <div className="srow"><span><b>{M.acTitle}</b><small>{why || M.acSub}</small></span>{!k.account ? <button className="act" onClick={() => settings.open('account')}>{M.toAccount}</button> : <Sw on={k.on} off={busy || (!!why && !k.on)} label={M.acTitle} onChange={v => (v ? run('cloud_chats_set', { on: true }) : setSure(true))} />}</div>
    {at && <p role="status">{M.acMove(at.n, at.of)}</p>}
    {sure && <div className="really" role="alert"><p>{M.acOffSure}</p><button className="act" onClick={() => setSure(false)}>{M.acNo}</button><button className="act bad" onClick={() => run('cloud_chats_set', { on: false })}>{M.acOff}</button></div>}
    {k.on && k.account && <>
      <div className="srow"><span style={{ flex: 1 }}><b>{M.acUsed(mb(k.size), mb(k.room))}</b><span className="acbar" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round((k.size / k.room) * 100)} aria-label={M.acUsed(mb(k.size), mb(k.room))}><i style={{ transform: `scaleX(${Math.min(1, k.size / k.room)})` }} /></span><small>{k.at ? M.acAt(`${shortDay(k.at)} ${clock(k.at)}`) : M.acSoon}{' · '}{M.files}{k.left > 0 && ` · ${M.acLeft(k.left)}`}</small></span></div>
      <div className="srow"><span><b>{M.acWhat}</b><small>{M.acWhatSub}</small></span><button className="act" aria-expanded={open} onClick={() => setOpen(o => !o)}>{all.length - k.out.filter(o => all.some(a => a.id === o)).length} / {all.length}</button></div>
      {open && <div className="acl">{all.map(c => <div key={c.id} className="srow"><span><b>{c.name}</b>{c.size > 0 && <small>{mb(c.size)}</small>}</span><Sw on={!k.out.includes(c.id)} off={busy || !k.here} label={c.name} onChange={v => run('cloud_chats_leave', { conv: c.id, out: !v })} /></div>)}</div>}
    </>}
  </>;
}
