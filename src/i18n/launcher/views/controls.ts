// The words of src/launcher/views/controls.tsx (what the app in front can do), in Turkish and English. Both languages need the same keys.

export const T = {
  tr: {
    title: (a: string) => a || 'Uygulama', back: 'Geri', ph: 'Düğme, sekme ya da menü ara…', reading: 'Düğmeler okunuyor…', none: 'Sonuç yok', empty: 'Bu uygulamada basılacak bir şey bulunamadı.',
    kind: { button: 'Düğme', check: 'Seçenek', combo: 'Liste', link: 'Bağlantı', menu: 'Menü', radio: 'Seçenek', tab: 'Sekme' } as Record<string, string>,
  },
  en: {
    title: (a: string) => a || 'App', back: 'Back', ph: 'Search a button, tab or menu…', reading: 'Reading the buttons…', none: 'No results', empty: 'Nothing to press was found in this app.',
    kind: { button: 'Button', check: 'Check box', combo: 'List', link: 'Link', menu: 'Menu', radio: 'Option', tab: 'Tab' } as Record<string, string>,
  },
};
