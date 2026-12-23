// "@elif geliyorum" in the launcher: who is written to, and what. "@" alone lists friends; "Elif: geliyorum" works
// without it. No window in here, so it is tested by itself (tests/topal.test.ts).
import { loose } from '../ui/text';

export type Named = { id: string; name: string };
export type To<P extends Named> = {
  /** Friends are asked for by name: the rest of what the launcher finds stays out of the way. */
  at: boolean;
  /** What is typed of the name, while it is not a whole one yet. */
  part: string;
  pal?: P;
  text: string;
};

const words = (s: string) => s.trim().split(/\s+/).filter(Boolean);
const bare = (w: string) => loose(w).replace(/[:,]+$/, '');

export function toPal<P extends Named>(raw: string, pals: P[]): To<P> | null {
  if (!pals.length) return null;
  const at = raw.startsWith('@'), body = at ? raw.slice(1) : raw;
  const w = words(body);
  if (!at && !/^\S[^:]*:/.test(raw)) return null;
  // the longest name wins: "Ada Su" before "Ada"
  const hits = pals.map(p => ({ p, n: words(p.name) })).filter(({ n }) => {
    if (!n.length || w.length < n.length || !n.every((x, i) => bare(w[i]) === loose(x))) return false;
    // without the @ only a colon right after the name says that somebody is meant
    return at || /:$/.test(w[n.length - 1]);
  }).sort((a, b) => b.n.length - a.n.length);
  const hit = hits[0];
  if (!hit) return at ? { at, part: loose(body.trim()), text: '' } : null;
  const text = body.trimStart().replace(new RegExp(`^(?:\\S+(?:\\s+|$)){${hit.n.length}}`), '').trim();
  // the whole name of one may be the start of another's: both are shown until something follows
  if (!text && at && !/\s$/.test(raw)) return { at, part: loose(body.trim()), text: '' };
  return { at, part: '', pal: hit.p, text };
}
