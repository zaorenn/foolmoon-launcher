// Whether what belongs to Luna can be used on this PC (src-tauri/src/luna.rs). Nothing is sold yet; a code opens it.
import { useSyncExternalStore } from 'react';
import { lunaOpen, onWorn, type Early } from './look';

export type LunaState = { has: boolean; /** This account can have codes made. */ maker: boolean; forever: boolean; /** Seconds left of a code. */ left: number; tried: boolean; /** Signed in. */ account: boolean };
export const useLuna = (what: Early = 'grain') => useSyncExternalStore(onWorn, () => lunaOpen(what));
/** Settings opens its Luna page. */
export const toLuna = () => { window.dispatchEvent(new Event('luna-page')); };
