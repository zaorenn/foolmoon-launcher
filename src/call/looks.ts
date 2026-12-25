// What everybody chose to look like, by their id: a picture, a second colour, what stands behind the name. The overview
// names a picture by its hash; the picture itself is asked for once. One that moves also has its first moment as a still: small
// faces move only under the pointer, and nothing moves while the window is not in front (faces.css).
import { useSyncExternalStore } from 'react';
import { invoke } from '@tauri-apps/api/core';

export type Look = { hue2?: number | null; cover?: string; edge?: string; /** What drifts over the card. */ effect?: string; /** How the name is written. */ ink?: string; /** The tags beside it, the first one everywhere. */ tags?: string[]; /** How far their moon has grown, 0 to 7. */ moon?: number | null; about?: string; /** The hashes of the picture, and of the one behind the name. */ pic?: string; back?: string };
export type Pic = { still: string; /** Empty when it does not move. */ moves: string };
export type Seen = Look & { face?: Pic; behind?: Pic };
export const COVERS = ['fade', 'stars', 'waves', 'rings', 'dawn', 'dusk', 'grid', 'silk', 'dots', 'peaks'], EDGES = ['line', 'dash', 'orbit', 'aurora', 'stars', 'pulse', 'petals', 'crown', 'ears', 'flame', 'halo', 'gems'];

const all = new Map<string, Seen>(), pics = new Map<string, Pic>(), asked = new Set<string>(), ears = new Set<() => void>();
const same = (a: Look | undefined, b: Look) => !!a && a.hue2 === b.hue2 && a.cover === b.cover && a.edge === b.edge && (a.effect ?? '') === (b.effect ?? '') && (a.ink ?? '') === (b.ink ?? '') && (a.moon ?? 0) === (b.moon ?? 0) && (a.tags ?? []).join() === (b.tags ?? []).join() && a.about === b.about && a.pic === b.pic && a.back === b.back;
const dress = (l: Look): Seen => ({ ...l, face: pics.get(l.pic ?? ''), behind: pics.get(l.back ?? '') });
const news = () => { all.forEach((l, id) => { const n = dress(l); if (n.face !== l.face || n.behind !== l.behind) all.set(id, n); }); ears.forEach(f => f()); };

/** The first moment of a picture that moves. */
async function still(url: string) {
  const i = new Image();
  i.src = url;
  await i.decode();
  const c = document.createElement('canvas');
  c.width = i.naturalWidth; c.height = i.naturalHeight;
  c.getContext('2d')!.drawImage(i, 0, 0);
  return c.toDataURL('image/png');
}
async function fetchPic(id: string) {
  if (asked.has(id)) return;
  asked.add(id);
  try {
    const b = await invoke<string | null>('call_do', { what: { do: 'picture', id } });
    if (!b) return void asked.delete(id);
    const gif = b.startsWith('R0lG'), url = `data:image/${gif ? 'gif' : 'jpeg'};base64,${b}`;
    pics.set(id, gif ? { still: await still(url), moves: url } : { still: url, moves: '' });
    news();
  } catch { /* the moon stays */ }
}
type Has = { id: string; look?: Look | null };
export function learn(s: { me?: Has; friends?: Has[] } | null) {
  let changed = false;
  for (const { id, look } of [...(s?.me ? [s.me] : []), ...(s?.friends ?? [])]) {
    if (!look) { if (all.delete(id)) changed = true; continue; }
    if (same(all.get(id), look)) continue;
    changed = true;
    all.set(id, dress(look));
    [look.pic, look.back].forEach(p => { if (p) fetchPic(p); });
  }
  if (changed) {
    const worn = new Set([...all.values()].flatMap(l => [l.pic, l.back]));
    pics.forEach((_, id) => { if (!worn.has(id)) { pics.delete(id); asked.delete(id); } });
    news();
  }
}
const listen = (f: () => void) => { ears.add(f); return () => { ears.delete(f); }; };
export const useLook = (id?: string) => useSyncExternalStore(listen, () => (id ? all.get(id) : undefined));

// a friend's film is not worth a frame of the game in front
const front = () => document.documentElement.toggleAttribute('data-back', !document.hasFocus());
addEventListener('focus', front);
addEventListener('blur', front);
