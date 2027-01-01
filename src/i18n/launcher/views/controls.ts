// The words of src/launcher/views/controls.tsx (what the app in front can do), in Turkish and English. Both languages need the same keys.

export const T = {
  tr: {
    title: (a: string) => a || 'Uygulama', back: 'Geri', ph: 'Düğme, sekme ya da menü ara…', phPoint: 'Neyi arıyorsun? karanlık modu aç, PDF olarak kaydet…', where: 'Yerini göster', keys: '↵ basar · ⇧↵ yerini gösterir', keysPoint: '↵ yerini gösterir · ⇧↵ basar', describe: 'Bu adda bir düğme yok. ↵ ile yerini Moon arasın; düğmeyi ekranda işaretler.', reading: 'Düğmeler okunuyor…', none: 'Sonuç yok', empty: 'Bu uygulamada basılacak bir şey bulunamadı.',
    kind: { button: 'Düğme', check: 'Seçenek', combo: 'Liste', link: 'Bağlantı', menu: 'Menü', radio: 'Seçenek', tab: 'Sekme' } as Record<string, string>,
  },
  en: {
    title: (a: string) => a || 'App', back: 'Back', ph: 'Search a button, tab or menu…', phPoint: 'What are you looking for? turn on dark mode, save as PDF…', where: 'Show Where', keys: '↵ presses · ⇧↵ shows where', keysPoint: '↵ shows where · ⇧↵ presses', describe: 'No button has that name. Press ↵ and Moon looks for it; the button is marked on the screen.', reading: 'Reading the buttons…', none: 'No results', empty: 'Nothing to press was found in this app.',
    kind: { button: 'Button', check: 'Check box', combo: 'List', link: 'Link', menu: 'Menu', radio: 'Option', tab: 'Tab' } as Record<string, string>,
  },
};
