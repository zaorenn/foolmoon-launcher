// MoonCall's friends and groups as the notch and the launcher list them.
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { learn } from './looks';
import { nameOf, type Snap, type Status } from './parts';

export type Pal = { id: string; name: string; hue: number; on: boolean; group: boolean; status?: Status | null; unread: number; fresh: number; going: number; /** Who writes in a group, by id. */ names?: Record<string, string> };
/** Who can be reached: friends that are here first, then the groups, then the rest. */
export function usePals(): Pal[] {
  const [list, set] = useState<Pal[]>([]);
  useEffect(() => {
    let t = 0, live = true;
    const load = () => invoke<Snap | null>('call_state').then(s => {
      if (!live) return;
      if (!s?.runs) return set([]);
      learn(s);
      set([
        ...(s.friends ?? []).filter(f => !f.blocked).map(f => ({ id: f.id, name: nameOf(f), hue: f.hue, on: !!f.live, group: false, status: f.live ? f.status : null, unread: f.unread, fresh: f.pool?.new ?? 0, going: 0 })),
        ...(s.groups ?? []).filter(g => g.joined).map(g => ({ id: g.id, name: g.name, hue: 0, on: g.members.some(m => m.id !== s.me?.id && m.live), group: true, unread: g.unread, fresh: g.pool?.new ?? 0, going: g.going ?? 0, names: Object.fromEntries(g.members.map(m => [m.id, m.name])) })),
      ].sort((a, b) => Number(b.on) - Number(a.on) || Number(a.group) - Number(b.group) || a.name.localeCompare(b.name)));
    }, () => {});
    load();
    const un = on<{ t: string }>('call', e => { if (['state', 'friend', 'msg', 'pool', 'call', 'room-in'].includes(e.t)) { clearTimeout(t); t = window.setTimeout(load, 200); } });
    return () => { live = false; clearTimeout(t); un.then(f => f()); };
  }, []);
  return list;
}
