/**
 * The pages of FoolMoon's own Settings, found from the launcher by their name or by what one would look for there ("grain", "pet", "rozet").
 * Settings' own search looks through the same words (src/settings/main.tsx). Windows' own pages are found the same way, as its Start menu does.
 */
import { S } from '../i18n/launcher/pages';
import { PLACES, WIN } from '../i18n/launcher/winpages';
import { loose } from '../ui/text';

export type Page = keyof typeof S.tr.page;
/** Other words people look for a page with, in either language. */
export const PAGE_WORDS: Record<Page, string> = {
  general: 'language dil startup başlangıç açılış yedek backup',
  market: 'mağaza tema preset önayar store theme skin rice',
  look: 'theme tema renk colour color dark mode koyu grain gren cam glass yazı tipi font pet evcil avatar',
  notch: 'dynamic island ada çentik lyrics şarkı sözü',
  dock: 'taskbar görev çubuğu alt bar bottom bar',
  widgets: 'desktop gadget masaüstü saat hava takvim araç clock calendar',
  moon: 'ajan agent yapay zeka ai model gpt ollama lm studio api anahtar key',
  speech: 'voice ses oku read aloud',
  voice: 'dikte dictation mikrofon microphone hey moon whisper sesimi tanı',
  cmds: 'voice command sesli komut',
  links: 'mcp connector bağlantı gmail takvim calendar',
  notices: 'notification mesaj message whatsapp telegram discord sustur mute snooze ertele remind',
  devices: 'phone telefon android bridge köprü pair eşleştir qr karekod kumanda touchpad pc bilgisayar bağla connect ferry',
  call: 'friends arkadaş mesaj message chat sohbet görüntülü video voice sesli arama ekran paylaş screen share discord',
  windows: 'snap hizala yerleştir layout düzen start menu başlat',
  keys: 'hotkey shortcut kısayol tuş klavye keyboard',
  search: 'index dizin everything klasör folder',
  comps: 'indir download install kur kaldır remove',
  privacy: 'gizli hidden offline çevrimdışı görünmez invisible local yerel güvenlik security private',
  trophies: 'etiket tag rozet badge başarım achievement ödül reward trophy kupa seviye level puan points kozmetik cosmetic',
  luna: 'üyelik membership satın al buy premium',
  guide: 'tur tour yardım help öğren learn',
  about: 'sürüm version güncelle update lisans licence',
};
type Own = { id: string; name: { tr: string; en: string }; hay: string[] };
const own = (id: string, tr: string, en: string, words: string): Own => ({ id, name: { tr, en }, hay: loose(`${tr} ${en} ${words}`).split(/[\s&:-]+/) });
const OURS = (Object.keys(PAGE_WORDS) as Page[]).map(id => own(id, S.tr.page[id], S.en.page[id], PAGE_WORDS[id]));
const WINDOWS = WIN.map(p => own(...p)), THERE = PLACES.map(p => own(...p));
/** "settings" in a question says where to look, not what for: "notch ayarları". */
const WHERE = /^(?:ayar(?:lar)?i?|settings?|foolmoon|windows)$/;
export type Found = { id: string; title: string; s: number };

/** The pages meant by the words, each with how surely: 3 by its name (a little more for all that was typed), 2.6 by a word further on in it, 1.5 by another word for it. At most three. */
function among(list: Own[], said: string[], words: string[], l: 'tr' | 'en'): Found[] {
  const where = words.length < said.length;
  const at = (p: Own) => { const n = loose(p.name[l]); return n.startsWith(said.join(' ')) ? 3.1 : n.startsWith(words.join(' ')) ? 3 : words.every(w => n.split(/[\s&:-]+/).some(h => h.startsWith(w))) ? 2.6 : words.every(w => p.hay.some(h => h.startsWith(w))) ? 1.5 : 0; };
  return list.map(p => ({ id: p.id, title: p.name[l], s: at(p) })).filter(p => p.s).map(p => (where ? { ...p, s: p.s + 2 } : p)).sort((a, b) => b.s - a.s).slice(0, 3);
}
/** FoolMoon's own pages, Windows', and its places for what is typed. "settings" alone is FoolMoon's first page: Windows' own Settings is an app and found as one. */
export function pagesFor(q: string, l: 'tr' | 'en'): { ours: Found[]; windows: Found[]; places: Found[] } {
  const said = loose(q.trim()).split(/[\s&:-]+/).filter(Boolean), words = said.filter(w => !WHERE.test(w)), where = words.length < said.length;
  if (!words.length) return { ours: said.some(w => w !== 'windows') ? [{ id: 'general', title: S[l].page.general, s: 3 }] : [], windows: [], places: [] };
  if (!where && words.join('').length < 3) return { ours: [], windows: [], places: [] };
  return { ours: among(OURS.filter(p => p.id !== 'general' || where), said, words, l), windows: among(WINDOWS, said, words, l), places: where ? [] : among(THERE, said, words, l) };
}
