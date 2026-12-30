import type { Hero } from './hero';

/** What a pack keeps of a 3D pet: our own character's looks, or the name of a figure on this PC's shelf. */
export type Figure = Partial<Hero> & { hero: 1; file?: string; temper?: string };
export const figureOf = (recipe: unknown): Figure | null => (recipe && typeof recipe === 'object' && (recipe as Figure).hero === 1 ? (recipe as Figure) : null);
