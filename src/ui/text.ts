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
 * A key pressed while an input method (Japanese, Chinese, Korean…) is still putting a word together:
 * its Enter picks the word and its arrows move through the choices, so it is not a command.
 */
export const composing = (e: KeyboardEvent | { nativeEvent: KeyboardEvent }) => {
  const n = 'nativeEvent' in e ? e.nativeEvent : e;
  return n.isComposing || n.keyCode === 229;
};
