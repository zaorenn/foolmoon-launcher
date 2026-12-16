// The words of src/launcher/preview.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    pane: 'Önizleme', pixels: 'Piksel', pages: 'Sayfa', faces: 'Üçgen', span: 'Ölçüler', items: 'Öğe', emptyFolder: 'Boş klasör', more: (n: string) => `ve ${n} öğe daha`,
    noModel: 'Bu model çizilemedi.', model: (n: string) => `${n}, üç boyutlu model`, turn: 'Döndürmek için sürükle, yaklaşmak için tekerlek',
    noPeek: 'Peek, MoonFiles ile gelir. Uygulamalar sayfasından kurabilirsin.',
  },
  en: {
    pane: 'Preview', pixels: 'Pixels', pages: 'Pages', faces: 'Triangles', span: 'Measures', items: 'Items', emptyFolder: 'Empty folder', more: (n: string) => `and ${n} more`,
    noModel: 'This model couldn’t be drawn.', model: (n: string) => `${n}, a 3D model`, turn: 'Drag to turn it, scroll to come closer',
    noPeek: 'Peek comes with MoonFiles. You can install it from the Apps page.',
  },
};
