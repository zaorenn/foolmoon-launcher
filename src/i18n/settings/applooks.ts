// The words of src/settings/applooks.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    grp: 'Uygulamaya özel görünüm',
    sub: 'Her uygulama ortak görünümü izler. Birine kendi görünümünü vermek için yukarıda görünümü kur, sonra o uygulamada “Bunu ver”e bas; ya da yalnızca rengini seç.',
    shared: 'Ortak görünüm', own: 'Kendi görünümü', give: 'Bunu ver', back: 'Ortağa dön', colour: 'Kendi rengi',
    none: 'Henüz başka bir FoolMoon uygulaması kurulmamış.',
    given: (n: string) => `${n} artık kendi görünümünde`, gone: (n: string) => `${n} ortak görünüme döndü`,
  },
  en: {
    grp: 'A look for each app',
    sub: 'Every app follows the shared look. To give one a look of its own, set the look above, then press “Give this” on that app; or just pick its colour.',
    shared: 'Shared look', own: 'Its own look', give: 'Give this', back: 'Back to shared', colour: 'Its own colour',
    none: 'No other FoolMoon app is installed yet.',
    given: (n: string) => `${n} now wears its own look`, gone: (n: string) => `${n} follows the shared look again`,
  },
};
