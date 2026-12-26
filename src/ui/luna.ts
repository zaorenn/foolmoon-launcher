// Whether what belongs to Luna can be used on this PC (src-tauri/src/luna.rs). Nothing is sold yet; a code opens it for a week.
import { useSyncExternalStore } from 'react';
import { lunaOpen, onWorn } from './look';

export type LunaState = { has: boolean; maker: boolean; /** Seconds left of a code. */ left: number; tried: boolean };
export const useLuna = () => useSyncExternalStore(onWorn, lunaOpen);
/** Settings opens its Luna page. */
export const toLuna = () => { window.dispatchEvent(new Event('luna-page')); };
