import { AnimatePresence, motion } from 'motion/react';
import { useRef } from 'react';
import { fold } from '../ui/text';

/** A word on screen. `k` stays the same while the word does, so only real changes animate. */
type W = { k: string; w: string; kind: 'keep' | 'new' | 'fix' };

const norm = (w: string) => fold(w).replace(/[^\p{L}\p{N}]+/gu, '');

/**
 * Lines the new guess up with the words already shown (longest common run of words). Words that
 * stay keep their key; a word that replaces one the recognizer dropped is a correction; words
 * past the end are new.
 */
export function align(prev: W[], next: string[], seq: { n: number }): W[] {
  const a = prev.map(p => norm(p.w)), b = next.map(norm);
  const n = a.length, m = b.length;
  const dp = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1));
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) dp[i][j] = a[i] && a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
  const out: W[] = [];
  let i = 0, j = 0, dropped = 0;
  while (j < m) {
    if (i < n && a[i] && a[i] === b[j]) { out.push({ k: prev[i].k, w: next[j], kind: 'keep' }); i++; j++; dropped = 0; }
    else if (i < n && dp[i + 1][j] >= dp[i][j + 1]) { i++; dropped++; }
    else { out.push({ k: 'w' + seq.n++, w: next[j], kind: dropped > 0 || i < n ? 'fix' : 'new' }); if (dropped) dropped--; j++; }
  }
  return out;
}

/**
 * What is being said, word by word: new words rise in out of a blur, a word the recognizer
 * changes its mind about flashes as it is corrected, and a word it takes back drifts away.
 */
export function LiveWords({ text }: { text: string }) {
  const shown = useRef<W[]>([]);
  const last = useRef('');
  const seq = useRef({ n: 0 });
  if (text !== last.current) {
    last.current = text;
    shown.current = text ? align(shown.current, text.split(/\s+/).filter(Boolean), seq.current) : [];
  }
  return (
    <span className="lw">
      <AnimatePresence initial={false} mode="popLayout">
        {shown.current.map((w, i) => (
          <motion.span
            key={w.k}
            layout="position"
            className={'lwd' + (w.kind === 'fix' ? ' fx' : '')}
            initial={w.kind === 'fix' ? { opacity: 0, y: -7, scale: 0.92 } : { opacity: 0, y: 6, filter: 'blur(4px)' }}
            animate={{ opacity: 1, y: 0, scale: 1, filter: 'blur(0px)' }}
            exit={{ opacity: 0, y: 7, filter: 'blur(3px)', transition: { duration: 0.22 } }}
            transition={{ type: 'spring', stiffness: 520, damping: 38 }}
          >
            {/* a real space after each word, for a screen reader and a copy: the gap on screen is the
                margin, and a space at the end of an inline block is not drawn */}
            {w.w}{i < shown.current.length - 1 ? ' ' : ''}
          </motion.span>
        ))}
      </AnimatePresence>
    </span>
  );
}
