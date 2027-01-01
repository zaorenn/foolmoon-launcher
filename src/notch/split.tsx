// Two things at once: the song stays in the resting notch, and the timer or the download breaks off it as a drop of its own beside it.
import { motion } from 'motion/react';
import type { ReactNode, Ref } from 'react';
import './split.css';

export function SplitIsle({ box, radius, label, spring, still, open, children }: { box: Ref<HTMLDivElement>; radius: number; label: string; spring: object; still: () => void; open: () => void; children: ReactNode }) {
  return (
    <motion.div ref={box} className="side-pager isle split" role="button" tabIndex={-1} aria-label={label} title={label} style={{ borderRadius: radius }}
      onClick={e => { e.stopPropagation(); open(); }} initial={{ x: -44, scaleX: 1.25, opacity: 0.4 }} animate={{ x: 0, scaleX: 1, opacity: 1 }} exit={{ x: -44, scaleX: 1.25, opacity: 0 }} transition={spring} onAnimationComplete={still}>
      {children}
    </motion.div>
  );
}
