// The words of src/notch/recap.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    title: 'Sen yokken', span: (a: string, b: string, m: number) => `${a} – ${b} · ${m < 60 ? `${m} dk` : `${Math.floor(m / 60)} sa${m % 60 ? ` ${m % 60} dk` : ''}`}`,
    close: 'Kapat', open: 'Konuşmayı aç', call: 'Seni aradı', calls: (n: number) => `${n} kez aradı`, messages: (n: number) => `${n} mesaj`,
    agent: 'MoonAgent bitirdi', alarm: 'Alarm çaldı', waited: 'Bunu bekliyordun', timer: 'Süre doldu', download: 'İndi', downloads: (n: number) => `${n} dosya indi`, more: (n: number) => `ve ${n} şey daha`,
  },
  en: {
    title: 'While you were away', span: (a: string, b: string, m: number) => `${a} – ${b} · ${m < 60 ? `${m} min` : `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} min` : ''}`}`,
    close: 'Close', open: 'Open the conversation', call: 'Called you', calls: (n: number) => `Called ${n} times`, messages: (n: number) => `${n} messages`,
    agent: 'MoonAgent finished', alarm: 'Alarm rang', waited: 'You were waiting for it', timer: 'Time is up', download: 'Downloaded', downloads: (n: number) => `${n} files downloaded`, more: (n: number) => `and ${n} more`,
  },
};
