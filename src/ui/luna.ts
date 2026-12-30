// Whether what belongs to Luna can be used on this PC (src-tauri/src/luna.rs). A code opens it, or a membership.
import { useSyncExternalStore } from 'react';
import { lunaOpen, onWorn, type Early } from './look';

export type LunaState = { has: boolean; /** This account can have codes made. */ maker: boolean; forever: boolean; /** Seconds left of a code. */ left: number; tried: boolean; /** The free week is still there. */ trial?: boolean; /** Paid for by the month or the year. */ paid?: boolean; /** Signed in. */ account: boolean };
export const useLuna = (what: Early = 'grain') => useSyncExternalStore(onWorn, () => lunaOpen(what));
/** Settings opens its Luna page. */
export const toLuna = () => { window.dispatchEvent(new Event('luna-page')); };
