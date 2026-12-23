// A look as Discover, a gift in MoonCall and a pool's card show it: what is drawn on the small desktop.
import { invoke } from '@tauri-apps/api/core';
import { packs, type DockLook, type Pack } from '../ui/bridge';
import { getLook, pref, themePack, upgrade, type Look } from '../ui/look';
import type { StageTheme } from './stage';

export type Entry = { key: string; name: string; author: string; about: string; tags: string[]; look: Partial<Look>; theme: StageTheme; dock: DockLook | null; pack?: Pack; base?: string };
const packTheme = (p: Pack): StageTheme => ({ base: p.theme?.base === 'new' ? 'new' : 'blood', colors: p.theme?.colors ?? {} });
export const ofPack = (key: string, p: Pack, about = '', tags: string[] = []): Entry => ({ key, name: p.name, author: p.author ?? '', about, tags, look: { accent: '', stone: '', finish: {}, ...upgrade(p.theme?.look) }, theme: packTheme(p), dock: p.dock ?? null, pack: p });

const peeked = new Map<string, Promise<Entry | null>>();
/** What a share code holds, checked by the app; asked once for each code. */
export const peek = (code: string) => { let e = peeked.get(code); if (!e) peeked.set(code, (e = invoke<Pack | null>('market_peek', { code }).then(p => (p ? ofPack('code', p) : null), () => null))); return e; };

/** Something somebody gave is opened in Settings to be tried there: left where its page looks when it opens. */
export type Try = { kind: 'look' | 'widget'; code: string };
export function tryOut(t: Try) {
  localStorage.setItem('fm.try', JSON.stringify(t));
  return invoke('settings_open', { page: t.kind === 'look' ? 'market' : 'widgets' }).catch(() => {});
}
/** The same from inside Settings: the page it belongs to may be open already. */
export function offer(t: Try) {
  localStorage.setItem('fm.try', JSON.stringify(t));
  window.dispatchEvent(new Event('fm-try'));
}
/** Takes what waits for this page, now and while it stays open. */
export function onTry(kind: Try['kind'], got: (code: string) => void) {
  const look = () => {
    try {
      const t = JSON.parse(localStorage.getItem('fm.try') || 'null') as Try | null;
      if (t?.kind === kind && typeof t.code === 'string') { localStorage.removeItem('fm.try'); got(t.code); }
    } catch { localStorage.removeItem('fm.try'); }
  };
  look();
  const on = (e: StorageEvent) => { if (e.key === 'fm.try' && e.newValue) look(); };
  window.addEventListener('storage', on);
  window.addEventListener('fm-try', look);
  return () => { window.removeEventListener('storage', on); window.removeEventListener('fm-try', look); };
}

/** The look as a pack to keep, send or write to a file. */
export function buildMoonpackV2(name: string, theme: string, look: Look, author = ''): Pack {
  const tp = theme.startsWith('pack:') ? themePack() : null;
  const colors: Record<string, string> = { ...(tp?.colors ?? {}) };
  if (look.accent) { colors.acc = look.accent; delete colors.acc2; delete colors.sel; }
  if (look.stone) colors.tint = look.stone;
  if (look.notchColor) colors.notch = look.notchColor;
  const { notchEdge, notchGlow, notchPattern, notchSpring, notchFace, notchWidth, notch, notchColor, notchRadius, notchScale, tabsPlace, place, idleShow, hoverOpen, wheel, music, lyrics, musicTint, shelf, weather, sys, compact, width, font, anim, material, stone, finish } = look;
  return {
    moonpack: 2,
    name: name.trim() || tp?.name || (theme === 'new' ? 'New Moon' : 'Blood Moon'),
    author,
    theme: {
      base: tp ? tp.base : theme === 'new' ? 'new' : 'blood',
      colors,
      look: { material, ...(stone ? { stone } : {}), finish, notch, ...(notchColor ? { notchColor } : {}), notchRadius, notchScale, tabsPlace, place, idleShow, notchEdge, notchGlow, notchPattern, notchSpring, notchFace, notchWidth, hoverOpen, wheel, music, lyrics, musicTint, shelf, weather, sys, compact, width, font, anim },
    },
  };
}

/** The look that is on now, as a code to give away. */
export const myLook = async () => { const p = buildMoonpackV2('', pref.get('theme', 'blood'), getLook()); return { name: p.name, code: await packs.encodeShare(p) }; };
