// The words of src/settings/packs.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    grp: 'Temalar ve petler', sub: 'Bir .moonpack dosyası bir renk teması, bir pet ya da ikisini birden taşır. Dosyayı bu pencereye sürükle ya da seç; kendi görünümünü de tek dosya olarak paylaşabilirsin.',
    empty: 'Henüz eklenmiş bir paket yok.', theme: 'Tema', pet: (n: string) => `Pet: ${n}`,
    useTheme: 'Temayı kullan', themeOn: 'Tema açık', usePet: 'Peti kullan', petOn: 'Pet açık', remove: 'Kaldır', sure: 'Kaldırılsın mı?',
    add: 'Paket ekle', addSub: 'Ya da bir .moonpack dosyasını bu pencereye bırak.', open: 'Dosya seç…', drop: 'Paketi eklemek için bırak',
    exp: 'Dışa aktar', expSub: 'Şu anki tema, renkler, notch stili ve seçili pet tek bir .moonpack dosyasına yazılır.', save: 'Kaydet…', name: 'Paketin adı',
    added: (n: string) => `${n} eklendi`, saved: 'Paket kaydedildi', notPack: 'Yalnızca .moonpack dosyaları eklenebilir.',
  },
  en: {
    grp: 'Themes and pets', sub: 'A .moonpack file carries a colour theme, a pet, or both. Drag one onto this window or pick it; you can share your own look as a single file too.',
    empty: 'No packs added yet.', theme: 'Theme', pet: (n: string) => `Pet: ${n}`,
    useTheme: 'Use theme', themeOn: 'Theme on', usePet: 'Use pet', petOn: 'Pet on', remove: 'Remove', sure: 'Remove it?',
    add: 'Add a pack', addSub: 'Or drop a .moonpack file on this window.', open: 'Choose file…', drop: 'Drop to add the pack',
    exp: 'Export', expSub: 'The current theme, colours, notch style and chosen pet are written to one .moonpack file.', save: 'Save…', name: 'Pack name',
    added: (n: string) => `${n} added`, saved: 'Pack saved', notPack: 'Only .moonpack files can be added.',
  },
};
