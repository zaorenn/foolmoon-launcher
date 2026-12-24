// The words of src/settings/appsets.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const APPSETS_T = {
  tr: {
    find: (app: string) => `${app} ayarlarında ara`, nothing: 'Eşleşen bir ayar yok', openIn: 'Uygulamada aç', openApp: (app: string) => `${app} uygulamasını aç`,
    none: (app: string) => `${app} ayarları burada henüz yok. Uygulamayı güncelleyip bir kez açman yeterli.`,
    off: (app: string) => `${app} şu an kapalı. Yaptığın değişiklikler onu açtığında uygulanır.`,
    waits: (app: string) => `${app} açılınca uygulanır`, later: 'Uygulama yeniden açılınca geçerli olur', reset: 'Varsayılana dön',
    failed: (app: string) => `${app} ayarı kaydedilemedi.`, dock: 'Görev çubuğunun görünümünü canlı önizlemeyle ayarla',
    basics: 'En çok kullanılanlar', mine: 'Senin değiştirdiklerin', all: (n: number) => `Bütün ayarları göster (${n})`, fewer: 'Yalnızca en çok kullanılanları göster',
  },
  en: {
    find: (app: string) => `Search ${app} settings`, nothing: 'No setting matches', openIn: 'Open in the app', openApp: (app: string) => `Open ${app}`,
    none: (app: string) => `The settings of ${app} are not here yet. Update the app and open it once.`,
    off: (app: string) => `${app} is closed. What you change is applied when you open it.`,
    waits: (app: string) => `Applied when ${app} opens`, later: 'Takes effect when the app is opened again', reset: 'Back to the default',
    failed: (app: string) => `The ${app} setting was not saved.`, dock: 'Style the taskbar with a live preview',
    basics: 'Most used', mine: 'Changed by you', all: (n: number) => `Show all ${n} settings`, fewer: 'Show only the most used',
  },
};
