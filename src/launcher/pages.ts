/**
 * The pages of FoolMoon's own Settings, found from the launcher by their name or by what one would look for there ("grain", "pet", "rozet").
 * Settings' own search looks through the same words (src/settings/main.tsx).
 */
import { S } from '../i18n/launcher/pages';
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
const ALL = (Object.keys(PAGE_WORDS) as Page[]).map(id => ({ id, hay: loose(`${S.tr.page[id]} ${S.en.page[id]} ${PAGE_WORDS[id]}`).split(/\s+/) }));
/** "settings" in a question says where to look, not what for: "notch ayarları". */
const WHERE = /^(?:ayar(?:lar)?i?|settings?|foolmoon)$/;

/** The pages meant by `q`, each with how surely: 3 by its name, 1.5 by another word for it. At most three: the rest is a search for Settings itself. */
export function pagesFor(q: string, l: 'tr' | 'en'): { id: Page; title: string; s: number }[] {
  const said = loose(q.trim()).split(/\s+/).filter(Boolean), words = said.filter(w => !WHERE.test(w));
  if (!words.length) return said.length ? [{ id: 'general', title: S[l].page.general, s: 3 }] : [];
  const where = words.length < said.length;
  if (!where && words.join('').length < 3) return [];
  return ALL.filter(p => p.id !== 'general' || where).map(p => ({ id: p.id, title: S[l].page[p.id], s: words.every(w => loose(S[l].page[p.id]).split(/\s+/).some(h => h.startsWith(w))) ? 3 : words.every(w => p.hay.some(h => h.startsWith(w))) ? 1.5 : 0 }))
    .filter(p => p.s).map(p => (where ? { ...p, s: p.s + 2 } : p)).sort((a, b) => b.s - a.s).slice(0, 3);
}
