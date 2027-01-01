// Whether what belongs to Luna can be used on this PC (src-tauri/src/luna.rs). A code opens it, or having bought it.
import { useSyncExternalStore } from 'react';
import { askLuna, lunaOpen, onWorn, type Early } from './look';
import { settings } from './bridge';

export type LunaState = { has: boolean; /** This account can have codes made. */ maker: boolean; forever: boolean; /** Seconds left: of what was paid for, a trial or a code. */ left: number; tried: boolean; /** The free week is still there. */ trial?: boolean; /** What was paid for is running. */ paid?: boolean; /** Seconds left in which it can be given back. */ back?: number; /** Open on as many PCs as one account may have; not on this one. */ full?: boolean; /** Signed in. */ account: boolean; /** Days of Luna in all, gaps left out. */ days?: number; /** Eight hex digits that are this account's own: its card's markings. */ card?: string; /** Bought in the first month it was sold. */ first?: boolean; /** Signing in also takes the code of an authenticator app. */ second?: boolean };
export const useLuna = (what: Early = 'grain') => useSyncExternalStore(onWorn, () => lunaOpen(what));
/** Settings opens its Luna page. */
export const toLuna = () => { window.dispatchEvent(new Event('luna-page')); };
/** Does it where Luna is open; elsewhere Settings opens its Luna page. Asked now, so that the first press of its owner counts. */
export const withLuna = async (what: Early, go: () => unknown) => { if (lunaOpen(what) || await askLuna() || lunaOpen(what)) return go(); return settings.open('luna'); };
