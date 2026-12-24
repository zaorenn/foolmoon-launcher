// Moving in from Rainmeter (src-tauri/src/movein.rs): one of our widgets for each of its skins, in the same place.
import { preset, named } from './presets';
import { MAX_ITEMS, settle, type Placed } from './spec';

export type Skin = { name: string; kind: string; x: number; y: number };
const AS: Record<string, string> = { clock: 'digits', date: 'today', weather: 'now', pc: 'rings', battery: 'battery', music: 'player', note: 'note' };
export const known = (s: Skin) => s.kind in AS;

/** `ratio`: physical pixels in one of the page's; `W` and `H` the desktop in the page's. Those we have nothing like are left out. */
export function moved(skins: Skin[], ratio: number, W: number, H: number, T: Parameters<typeof named>[1], stamp: string): Placed[] {
  return skins.filter(known).slice(0, MAX_ITEMS).map((s, i) => settle({ key: `${stamp}-${i}`, spec: named(preset(AS[s.kind]), T), x: s.x / ratio, y: s.y / ratio, z: 1 }, W, H));
}
