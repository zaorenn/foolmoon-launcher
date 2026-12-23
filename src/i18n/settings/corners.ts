// The words of src/settings/corners.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    title: 'Ekran köşeleri', lead: 'Fareyi köşeye götürüp bir an beklet, o köşenin işi yapılsın. Kutudan bir işi tutup köşeye at ya da önce köşeyi, sonra işi seç.',
    at: { tl: 'Sol üst köşe', tr: 'Sağ üst köşe', bl: 'Sol alt köşe', br: 'Sağ alt köşe' } as Record<string, string>, none: 'Boş', box: 'Köşelere verilecek işler',
    screen: 'Ekran', moon: 'FoolMoon', apps: 'Uygulamalar', desks: 'Masalar', clear: 'Boşalt', tryIt: 'Dene', wait: 'Ne kadar beklesin?', waits: { 120: 'Kısa', 250: 'Orta', 600: 'Uzun' } as Record<number, string>,
    sub: 'Bir şey sürüklerken, oyunda ve tam ekran filmde köşeler çalışmaz. İki ekranın birleştiği yer köşe sayılmaz.',
  },
  en: {
    title: 'Screen corners', lead: 'Push the pointer into a corner and leave it there for a moment, and the corner does its job. Throw a job from the box at a corner, or pick the corner first and then the job.',
    at: { tl: 'Top left corner', tr: 'Top right corner', bl: 'Bottom left corner', br: 'Bottom right corner' } as Record<string, string>, none: 'Empty', box: 'Jobs for the corners',
    screen: 'Screen', moon: 'FoolMoon', apps: 'Apps', desks: 'Desks', clear: 'Empty it', tryIt: 'Try it', wait: 'How long is a moment?', waits: { 120: 'Short', 250: 'Medium', 600: 'Long' } as Record<number, string>,
    sub: 'They rest while you drag something, in games and over a film that fills the screen. Where two screens meet is no corner.',
  },
};
