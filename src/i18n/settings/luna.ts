// The words of src/settings/luna.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).
export const TEXT = {
  tr: {
    page: 'Luna', title: 'Luna', sub: 'FoolMoon’un en özenli görünümleri ve hareketleri.',
    soon: 'Luna henüz satışta değil. Kodun varsa buradan açabilirsin.',
    on: 'Luna açık', forever: 'Luna hesabında süresiz açık.', days: (n: number) => `${n} gün kaldı`, hours: (n: number) => `${n} saat kaldı`, over: 'Denemen bitti. Seçtiklerin duruyor; Luna yeniden açılınca geri gelirler.',
    grain: 'Gren', grainSub: 'Siyah film dokusunun içinde yanan rengin. Pencereler, çentik ve logo.',
    notch: 'Çentik animasyonları', notchSub: 'Müzik, vuruş, şarj, açılış ve sekme geçişi.',
    voice: 'Dikte animasyonları', voiceSub: 'Sesinin çizgisi ve çentiğin çevresi.',
    see: 'Göster', code: 'Luna kodun', ph: 'LUNA-…', use: 'Aç', opened: 'Luna açıldı. İyi eğlenceler!', tied: 'Kod, kullandığın FoolMoon hesabına bağlanır; ondan sonra başka kimsede çalışmaz.', signIn: 'Kod hesabına bağlanır. Önce giriş yap.', toAccount: 'Hesaba git',
    first: 'Yeni özellikler önce Luna’ya gelir, sonra herkese açılır.',
    makeT: 'Arkadaşına deneme kodu ver', makeSub: 'Her kod, kullanıldığı andan başlayarak Luna’yı 7 gün açar. 30 gün içinde kullanılmalı.', make: 'Yeni kod üret', copy: 'Kopyala', copied: 'Kopyalandı',
    warn: 'Her kod tek kişiliktir: ilk kullananın hesabına bağlanır, ikinci bir kişide açılmaz. Kodu yalnız şimdi görürsün; sunucuda saklanmaz.',
    locked: 'Luna’da', ended: 'Gren Luna’da. Şimdilik Aytaşı görünüyor.',
  },
  en: {
    page: 'Luna', title: 'Luna', sub: 'FoolMoon’s most careful looks and movements.',
    soon: 'Luna is not on sale yet. If you have a code, open it here.',
    on: 'Luna is open', forever: 'Luna is open on your account, with no end.', days: (n: number) => `${n} ${n === 1 ? 'day' : 'days'} left`, hours: (n: number) => `${n} ${n === 1 ? 'hour' : 'hours'} left`, over: 'Your trial is over. What you chose is kept, and comes back when Luna opens again.',
    grain: 'Film grain', grainSub: 'Your colour burning inside black film. Windows, notch and logo.',
    notch: 'Notch animations', notchSub: 'Music, beats, charging, opening and going from tab to tab.',
    voice: 'Dictation animations', voiceSub: 'The line of your voice, and what goes round the notch.',
    see: 'Show me', code: 'Your Luna code', ph: 'LUNA-…', use: 'Open', opened: 'Luna is open. Have fun!', tied: 'A code is tied to the FoolMoon account that uses it; after that it works for nobody else.', signIn: 'The code is tied to your account. Sign in first.', toAccount: 'Go to Account',
    first: 'New things come to Luna first, and to everybody later.',
    makeT: 'Give a friend a trial code', makeSub: 'Each code opens Luna for 7 days from the moment it is used. It has to be used within 30 days.', make: 'Make a new code', copy: 'Copy', copied: 'Copied',
    warn: 'Each code is for one person: it is tied to the first account that uses it and opens for nobody else. You see it only now; the server does not keep it.',
    locked: 'With Luna', ended: 'Film grain is part of Luna. Moonstone is shown for now.',
  },
};
