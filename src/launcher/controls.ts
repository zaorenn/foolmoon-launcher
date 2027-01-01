import { loose } from '../ui/text';

/** Something the app in front can do (src-tauri/src/controls.rs). */
export type Control = { id: string; name: string; path: string; keys: string; kind: string };

/** Those with every word in them; one that begins with what was typed comes first. */
export function pick(items: Control[], q: string) {
  const want = loose(q.trim()), words = want.split(/\s+/).filter(Boolean);
  const rank = (c: Control) => { const n = loose(c.name); return n === want ? 0 : n.startsWith(want) ? 1 : n.includes(want) ? 2 : 3; };
  return items.filter(c => { const hay = loose(`${c.path} ${c.name}`); return words.every(w => hay.includes(w)); }).sort((a, b) => (want ? rank(a) - rank(b) : 0)).slice(0, 120);
}
