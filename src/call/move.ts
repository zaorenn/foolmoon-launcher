/** A file on its way: how far, and how fast (bytes a second, evened out). */
export type Move = { at: number; size: number; v?: number; t?: number };
export function moved(was: Move | undefined, at: number, size: number, now: number): Move {
  if (!was?.t || at < was.at) return { at, size, t: now };
  const s = (now - was.t) / 1000;
  if (s < 0.05) return { ...was, at };
  const v = (at - was.at) / s;
  return { at, size, t: now, v: was.v === undefined ? v : was.v * 0.75 + v * 0.25 };
}
