// The words of src/notch/live.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    siteBack: 'Geri', siteReload: 'Yenile', siteGo: 'Adres yaz', sitePrivate: 'Gizli sayfa',
    stop: 'Kaydı bitir', meetStop: 'Ses kaydını bitir ve yazıya dök', meetFailed: 'Kaydedilemedi', meetWork: 'Ses kaydı yazıya dökülüyor', pct: (n: number) => `%${n}`, mins: '5 dk', replay: 'Ana ekranın son 5 dakikası hazır tutuluyor. Son 30 saniyeyi kaydetmek için tıkla', back: 'Fare ve klavye orada. Dönmek için geri it ya da Ctrl+Alt+Backspace',
    short: { off: (n: string) => `${n} izin vermiyor`, lost: (n: string) => `${n} yanıt vermedi` },
    why: { off: (n: string) => `${n} bilgisayarında Ayarlar ▸ Cihazlar’dan “Cihazlarım bu bilgisayarı kullanabilsin”i aç`, lost: (n: string) => `${n} ağda değil ya da uykuda` },
  },
  en: {
    siteBack: 'Back', siteReload: 'Reload', siteGo: 'Write an address', sitePrivate: 'Private page',
    stop: 'Stop recording', meetStop: 'End the sound recording and write it down', meetFailed: 'Not recorded', meetWork: 'The sound recording is being written down', pct: (n: number) => `${n}%`, mins: '5 min', replay: 'The last 5 minutes of your main screen are held ready. Click to save the last 30 seconds', back: 'The mouse and keyboard are there. Push back or press Ctrl+Alt+Backspace to return',
    short: { off: (n: string) => `${n} doesn’t allow it`, lost: (n: string) => `${n} didn’t answer` },
    why: { off: (n: string) => `On ${n}, turn on “Let my devices use this PC” in Settings ▸ Devices`, lost: (n: string) => `${n} is off the network or asleep` },
  },
};
