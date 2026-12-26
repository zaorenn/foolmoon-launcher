// What the windows are made of, for a component that draws it by itself (the logo, the pet): it draws again when the look changes.
import { useSyncExternalStore } from 'react';
import { onWorn, worn } from './look';
import type { Resolved } from './material';

let last: Pick<Resolved, 'material' | 'tokens'> = worn(), key = '';
const now = () => {
  const x = worn(), k = [x.material, x.tokens.accent, x.tokens.ink1].join();
  if (k !== key) { key = k; last = x; }
  return last;
};
export const useWorn = () => useSyncExternalStore(onWorn, now);
