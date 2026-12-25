/** What one message holds (crates/mooncall wire.rs, TEXT). */
export const ONE = 4000;
/** What may be written at once: it goes as as many messages as it takes. */
export const MOST = 12_000;

/** A long text as messages of at most `size`: cut at the end of a line, else between two words, else where it is full. */
export function split(text: string, size = ONE): string[] {
  const out: string[] = [];
  let rest = text.trim();
  while (rest.length > size) {
    // (the one character after it may be the break itself)
    const head = rest.slice(0, size + 1), half = size / 2;
    let at = head.lastIndexOf('\n');
    if (at < half) at = Math.max(at, head.search(/\s\S*$/));
    if (at < half) {
      at = size;
      // not through the middle of an emoji
      const c = rest.charCodeAt(at - 1);
      if (c >= 0xd800 && c < 0xdc00) at--;
    }
    out.push(rest.slice(0, at).trimEnd());
    rest = rest.slice(at).trimStart();
  }
  if (rest) out.push(rest);
  return out;
}
