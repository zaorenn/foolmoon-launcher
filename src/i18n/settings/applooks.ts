// The words of src/settings/applooks.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    grp: 'Uygulamaya özel görünüm',
    sub: 'Her uygulama ortak görünümü izler. İstediğin uygulama için doğrudan malzeme ve vurgu rengi seçebilirsin; Launcher’ın kendi görünümü değişmez.',
    shared: 'Ortak görünüm', own: 'Kendi görünümü', give: 'Launcher görünümünü ver', back: 'Ortağa dön', colour: 'Kendi rengi', material: 'Malzeme',
    none: 'Henüz başka bir FoolMoon uygulaması kurulmamış.',
    given: (n: string) => `${n} artık kendi görünümünde`, gone: (n: string) => `${n} ortak görünüme döndü`,
  },
  en: {
    grp: 'A look for each app',
    sub: 'Every app follows the shared look. Pick a material and accent colour directly for any app without changing the launcher’s own look.',
    shared: 'Shared look', own: 'Its own look', give: 'Copy launcher look', back: 'Back to shared', colour: 'Its own colour', material: 'Material',
    none: 'No other FoolMoon app is installed yet.',
    given: (n: string) => `${n} now wears its own look`, gone: (n: string) => `${n} follows the shared look again`,
  },
};
