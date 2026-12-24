// What was set for the microphone (settings), as it is kept.
/** `at`: the loudness (dB) from which on it is heard; null: chosen by itself, after how the room sounds. */
import { heldKey } from './ptt';
export type Voicing = { on: boolean; at: number | null; gain: number };
export const LOW = -70, HIGH = -15;
export function voicing(get: (k: string) => string | null = k => localStorage.getItem(k)): Voicing {
  const num = (k: string, lo: number, hi: number) => { const v = get(k), n = v === null || v === '' ? NaN : Number(v); return Number.isFinite(n) ? Math.min(hi, Math.max(lo, n)) : null; };
  // with push to talk the key decides, not the loudness
  return { on: get('call.gate') !== '0' && !heldKey(get), at: num('call.gateat', LOW, HIGH), gain: num('call.gain', 0, 2) ?? 1 };
}
