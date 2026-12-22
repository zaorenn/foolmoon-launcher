// The words of src/settings/daynight.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    title: 'Gündüz ve gece', titleSub: 'Gündüz bir görünüm, gece başka bir görünüm. Kendiliğinden değişir.', day: 'Gündüz', night: 'Gece', now: 'şu an açık', wear: 'Şimdi uygula',
    hint: 'Bu sayfada yaptığın değişiklik, o an hangisi açıksa onun olur.', when: 'Ne zaman değişsin', sun: 'Güneşle', hours: 'Saatle',
    sunAt: (a: string, b: string) => `Bugün ${a} ile ${b} arası gündüz.`, noSun: (a: string, b: string) => `Güneşin saatleri henüz bilinmiyor; şimdilik ${a} ile ${b} arası gündüz.`,
    from: 'Gündüzün başlangıcı', to: 'Gecenin başlangıcı', windows: 'Windows da değişsin', windowsSub: 'Windows’un ve diğer uygulamaların açık ve koyu modu da birlikte geçer.',
  },
  en: {
    title: 'Day and night', titleSub: 'One look by day and another by night. They change over by themselves.', day: 'Day', night: 'Night', now: 'on now', wear: 'Put on now',
    hint: 'What you change on this page belongs to the one that is on.', when: 'When they change', sun: 'With the sun', hours: 'By the clock',
    sunAt: (a: string, b: string) => `Today the day is from ${a} to ${b}.`, noSun: (a: string, b: string) => `The sun’s times are not known yet; until then the day is from ${a} to ${b}.`,
    from: 'The day begins', to: 'The night begins', windows: 'Windows changes too', windowsSub: 'The light and dark mode of Windows and other apps goes along.',
  },
};
