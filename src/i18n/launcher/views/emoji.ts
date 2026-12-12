// The words of src/launcher/views/emoji.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    chip: 'Emoji', ph: 'Emoji ara… (ör. kalp, ateş, gülen)', recent: 'Son kullanılanlar', paste: 'Yapıştır', copy: 'Panoya kopyala', copyName: 'Adını kopyala',
    none: (q: string) => `“${q}” için emoji bulunamadı. Türkçe ya da İngilizce bir kelime dene.`,
    groups: ['İfadeler ve duygular', 'İnsanlar ve vücut', '', 'Hayvanlar ve doğa', 'Yiyecek ve içecek', 'Seyahat ve yerler', 'Etkinlikler', 'Nesneler', 'Semboller', 'Bayraklar'],
    tones: ['Varsayılan ten', 'Açık ten', 'Orta açık ten', 'Orta ten', 'Orta koyu ten', 'Koyu ten'],
  },
  en: {
    chip: 'Emoji', ph: 'Search emoji… (e.g. heart, fire, smile)', recent: 'Recently Used', paste: 'Paste', copy: 'Copy to Clipboard', copyName: 'Copy Name',
    none: (q: string) => `No emoji for “${q}”. Try another word, in English or Turkish.`,
    groups: ['Smileys & Emotion', 'People & Body', '', 'Animals & Nature', 'Food & Drink', 'Travel & Places', 'Activities', 'Objects', 'Symbols', 'Flags'],
    tones: ['Default skin tone', 'Light', 'Medium-light', 'Medium', 'Medium-dark', 'Dark'],
  },
};
