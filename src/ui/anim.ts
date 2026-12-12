// How much the windows may move: the Look setting, made calmer still when Windows asks for less motion.

import { useEffect, useState } from 'react';
import { getLook } from './look';

export type Anim = 'full' | 'reduced' | 'off';

const calm = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : null;

export function animLevel(): Anim {
  // before a window has put its look on the page, the stored one
  const a = document.documentElement.dataset.anim ?? getLook().anim;
  if (a === 'off') return 'off';
  if (a === 'reduced' || calm?.matches) return 'reduced';
  return 'full';
}

/** Follows the level as it changes, from Settings or from Windows, without a reload. */
export function onAnim(fn: (a: Anim) => void) {
  let last = animLevel();
  const check = () => { const a = animLevel(); if (a !== last) { last = a; fn(a); } };
  const mo = new MutationObserver(check);
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-anim'] });
  calm?.addEventListener('change', check);
  return () => { mo.disconnect(); calm?.removeEventListener('change', check); };
}

export function useAnim(): Anim {
  const [a, setA] = useState(animLevel);
  useEffect(() => { setA(animLevel()); return onAnim(setA); }, []);
  return a;
}
