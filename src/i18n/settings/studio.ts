// The words of src/settings/studio.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

import type { MaterialId } from '../../ui/material';

/** The word a material goes by: `grain` is already the slider's. */
export const wordOf = (m: MaterialId) => (m === 'grain' ? 'film' : m);
export const TEXT = {
  tr: {
    title: 'Malzeme', sub: 'Bütün FoolMoon pencereleri aynı malzemeden kesilir. Bir taş seç, ışığı çevir, dokusunu ayarla; değişiklik her pencerede o anda görünür.',
    moonstone: 'Ay taşı', glass: 'Likit cam', frost: 'Buzlu cam', obsidian: 'Obsidyen', ceramic: 'Seramik', titanium: 'Titanyum', paper: 'Kâğıt', crystal: 'Açık cam', film: 'Gren',
    light: 'Işığın yönü', lightSub: 'Ayı halkanın çevresinde sürükle ya da ok tuşlarını kullan.',
    depth: 'Derinlik', soft: 'Yumuşaklık', gloss: 'Parlaklık', grain: 'Doku', glow: 'Işıma', clear: 'Saydamlık', blur: 'Bulanıklık', corner: 'Köşe',
    own: 'Malzemenin kendi ayarı', looks: 'Hazır görünümler',
    radius: 'Notch köşe yuvarlaklığı', radiusSub: 'Köşeli bir çubuktan tam kapsüle kadar.',
    search: 'Uygulama, dosya, hesap…', row1: 'Takvim', row2: '250 USD', press: 'Aç',
    shareTitle: 'Görünümünü paylaş', shareSub: 'Kısa bir kod olarak kopyala ya da sana gelen kodu yapıştır.',
    namePh: 'Görünümün adı', copyCode: 'Kodu kopyala', copied: 'Kod kopyalandı', savePack: 'Paketlere kaydet', savedLocal: (n: string) => `${n} paketlere kaydedildi`,
    cardBtn: 'Resim olarak indir', cardDone: 'Resim indirildi', pastePh: 'foolmoon://pack/… kodu', applyCode: 'Uygula', imported: (n: string) => `${n} uygulandı`,
  },
  en: {
    title: 'Material', sub: 'Every FoolMoon window is cut from the same material. Pick a stone, turn the light, set its texture; each window follows as you do.',
    moonstone: 'Moonstone', glass: 'Liquid glass', frost: 'Frosted glass', obsidian: 'Obsidian', ceramic: 'Ceramic', titanium: 'Titanium', paper: 'Paper', crystal: 'Light glass', film: 'Film grain',
    light: 'Where the light comes from', lightSub: 'Drag the moon around the ring, or use the arrow keys.',
    depth: 'Depth', soft: 'Softness', gloss: 'Gloss', grain: 'Texture', glow: 'Glow', clear: 'Clearness', blur: 'Blur', corner: 'Corners',
    own: 'Back to the material’s own', looks: 'Ready-made looks',
    radius: 'Notch corners', radiusSub: 'From a square bar to a full capsule.',
    search: 'Apps, files, sums…', row1: 'Calendar', row2: '250 USD', press: 'Open',
    shareTitle: 'Share your look', shareSub: 'Copy it as a short code, or paste one you were given.',
    namePh: 'Name of your look', copyCode: 'Copy the code', copied: 'Code copied', savePack: 'Save to packs', savedLocal: (n: string) => `${n} saved to packs`,
    cardBtn: 'Download a picture', cardDone: 'Picture downloaded', pastePh: 'foolmoon://pack/… code', applyCode: 'Apply', imported: (n: string) => `${n} applied`,
  },
};
