// How large the parts of MoonCall's window are, as it is kept.
export type Sizes = { list: number; people: number; chat: number; stage: number };
/** 0: as tall as fits what is in it. */
export const FIRST: Sizes = { list: 268, people: 268, chat: 380, stage: 0 };
export const ENDS: Record<keyof Sizes, [number, number]> = { list: [190, 440], people: [190, 440], chat: [300, 900], stage: [200, 1600] };
export const fit = (k: keyof Sizes, n: number) => Math.round(Math.min(ENDS[k][1], Math.max(ENDS[k][0], n)));

export function readSizes(raw: string | null): Sizes {
  const s = { ...FIRST };
  try {
    const v = JSON.parse(raw ?? '{}') as Partial<Sizes> | null;
    for (const k of Object.keys(FIRST) as (keyof Sizes)[]) { const n = v?.[k]; if (typeof n === 'number' && Number.isFinite(n) && n > 0) s[k] = fit(k, n); }
  } catch { /* as they were at first */ }
  return s;
}
