/**
 * Text matching that works the same for Turkish and English (the twin of text.rs in Rust).
 * `toLowerCase` turns "İ" into "i" plus a combining dot, and the Turkish locale turns "I" into
 * "ı"; either way "INSTAGRAM" or "İSTANBUL" stops matching what the user meant. Here every I, İ,
 * ı and i is the same letter. For comparing only, never for showing.
 */
export const fold = (s: string) => s.replace(/[İIı]/g, 'i').toLowerCase().replace(/\u0307/g, '');

/** `fold`, with accents dropped as well, so "sut" finds "süt" and "cafe" finds "café". */
export const loose = (s: string) => fold(s).normalize('NFD').replace(/[\u0300-\u036f]/g, '');

/**
 * What was typed, for the patterns that know words by their letters: "ŞİFRE 20" and "100 DOLAR KAÇ LİRA" with Caps Lock on, or a first
 * word with a capital ("İngilizce merhaba"); a pattern's own "i" takes İ for no letter of it. As long as what was typed, so that a text
 * in it is taken from there as it was. Turkish capitals are known by the letters only Turkish has.
 */
export const uncap = (s: string) => (/\p{Ll}/u.test(s) ? s.replace(/^\P{L}*\p{L}+/u, w => w.replace(/İ/g, 'i')) : /[İÇŞĞÜÖ]/.test(s) ? s.replace(/İ/g, 'i').replace(/I/g, 'ı').toLowerCase() : s.toLowerCase());

/**
 * A key pressed while an input method (Japanese, Chinese, Korean…) is still putting a word together:
 * its Enter picks the word and its arrows move through the choices, so it is not a command.
 */
export const composing = (e: KeyboardEvent | { nativeEvent: KeyboardEvent }) => {
  const n = 'nativeEvent' in e ? e.nativeEvent : e;
  return n.isComposing || n.keyCode === 229;
};

/**
 * What microphones, cameras and speakers are called, short enough for a list: Windows says
 * "Headset Microphone (CORSAIR HS80 Headset)", and only the part in brackets tells anything, as long
 * as no two of them share it.
 */
export function deviceNames(names: string[]): string[] {
  const inner = names.map(n => /\(((?:[^()]|\([^()]*\))+)\)\s*$/.exec(n)?.[1].trim() ?? n);
  return names.map((n, i) => brief(inner[i].length > 3 && inner.filter(x => x === inner[i]).length === 1 ? inner[i] : n, 44));
}
export const brief = (s: string, n: number) => (s.length > n ? s.slice(0, n - 1).trimEnd() + '…' : s);
