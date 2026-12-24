// Push to talk: one key, held down, opens the microphone. The key is watched by the program (holdkey.rs), so it works behind a game.
import { invoke } from '@tauri-apps/api/core';

/** The key as Windows counts them, and what it is called. */
export type Held = { vk: number; name: string };
const KEY = 'call.ptt';

export function heldKey(get: (k: string) => string | null = k => localStorage.getItem(k)): Held | null {
  try { const h = JSON.parse(get(KEY) ?? 'null'); return h && Number.isInteger(h.vk) && h.vk > 3 && h.vk < 255 ? { vk: h.vk, name: String(h.name || h.vk) } : null; } catch { return null; }
}
export const holdKey = (h: Held | null) => { if (h) localStorage.setItem(KEY, JSON.stringify(h)); else localStorage.removeItem(KEY); };
/** The program watches this key from now on; none when no call goes on. */
export const watchKey = (h: Held | null) => { invoke('call_hold', { key: h?.vk ?? 0 }).catch(() => {}); };

type Press = { key: string; code: string; keyCode: number; location: number };
/** Which key was pressed; null for the ones that cannot be held for this. */
export function keyOf(e: Press): Held | null {
  if (e.key === 'Escape' || !e.keyCode || e.keyCode === 229) return null;
  // Shift, Ctrl and Alt: the left and the right one are two keys
  const side = { 16: 0xa0, 17: 0xa2, 18: 0xa4 }[e.keyCode];
  if (side) { const right = e.location === 2; return { vk: side + (right ? 1 : 0), name: `${{ 16: 'Shift', 17: 'Ctrl', 18: 'Alt' }[e.keyCode]} ${right ? '→' : '←'}` }; }
  const name = e.code === 'Space' ? '␣ Space' : e.key.length === 1 && e.key.trim() ? e.key.toLocaleUpperCase() : e.code || e.key;
  return { vk: e.keyCode, name };
}
/** The wheel and the two buttons on a mouse's side; not the left and the right one. */
export function buttonOf(b: number): Held | null {
  return b === 1 || b === 3 || b === 4 ? { vk: { 1: 4, 3: 5, 4: 6 }[b], name: `Mouse ${b + (b === 1 ? 2 : 1)}` } : null;
}
