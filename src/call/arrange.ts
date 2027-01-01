// How MoonCall's window is laid out: what one chose of it, and how that is kept. (Widths and heights are in sizes.ts.)
export const CARDS = ['who', 'music', 'photos', 'tools'] as const;
export type Card = (typeof CARDS)[number];
export type Arrange = {
  /** One whole window, or pieces of glass on the desktop; '' while nobody chose. */
  look: '' | 'whole' | 'pieces';
  /** Messages in bubbles, one's own at the right; or lines under each other. */
  talk: 'bubble' | 'line';
  /** Where the conversation stands during a call. */
  call: 'side' | 'below';
  /** Which side the list is on. */
  list: 'left' | 'right';
  room: 'wide' | 'tight';
  /** The cards about whom one talks to, in this order; `off` are put away. */
  cards: Card[];
  off: Card[];
};
export const FRESH: Arrange = { look: '', talk: 'bubble', call: 'side', list: 'left', room: 'wide', cards: [...CARDS], off: [] };

const one = <V extends string>(v: unknown, of: readonly V[], or: V): V => (of.includes(v as V) ? (v as V) : or);
const some = (v: unknown): Card[] => (Array.isArray(v) ? [...new Set(v.filter((c): c is Card => CARDS.includes(c)))] : []);

export function readArrange(raw: string | null): Arrange {
  let v: Partial<Record<keyof Arrange, unknown>> = {};
  try { v = JSON.parse(raw ?? '{}') ?? {}; } catch { /* as it was at first */ }
  const cards = some(v.cards);
  return {
    look: one(v.look, ['', 'whole', 'pieces'], FRESH.look), talk: one(v.talk, ['bubble', 'line'], FRESH.talk), call: one(v.call, ['side', 'below'], FRESH.call), list: one(v.list, ['left', 'right'], FRESH.list), room: one(v.room, ['wide', 'tight'], FRESH.room),
    // a card that is new since then comes last
    cards: [...cards, ...CARDS.filter(c => !cards.includes(c))], off: some(v.off),
  };
}
/** `c` one place further up. */
export const lift = (cards: Card[], c: Card) => { const i = cards.indexOf(c), l = [...cards]; if (i > 0) [l[i - 1], l[i]] = [l[i], l[i - 1]]; return l; };
