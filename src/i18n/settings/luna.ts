// The words of src/settings/luna.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).
export const TEXT = {
  tr: {
    page: 'Luna', title: 'Luna', sub: 'FoolMoon’un en özenli görünümleri ve hareketleri.',
    soon: 'Luna henüz satışta değil. Bir deneme kodun varsa bir hafta boyunca ücretsiz açılır.',
    on: 'Luna açık', maker: 'FoolMoon’u sen yapıyorsun: Luna sende hep açık.', days: (n: number) => `${n} gün kaldı`, hours: (n: number) => `${n} saat kaldı`, over: 'Denemen bitti. Seçtiklerin duruyor; Luna yeniden açılınca geri gelirler.',
    grain: 'Gren', grainSub: 'Siyah film dokusunun içinde yanan rengin. Pencereler, çentik ve logo.',
    notch: 'Çentik animasyonları', notchSub: 'Müzik, vuruş, şarj, açılış ve sekme geçişi.',
    voice: 'Dikte animasyonları', voiceSub: 'Sesinin çizgisi ve çentiğin çevresi.',
    see: 'Göster', code: 'Deneme kodun', ph: 'LUNA-…', use: 'Aç', opened: 'Luna bir hafta açık. İyi eğlenceler!',
    makeT: 'Arkadaşına deneme kodu ver', makeSub: 'Her kod, kullanıldığı andan başlayarak Luna’yı 7 gün açar. 30 gün içinde kullanılmalı.', make: 'Yeni kod üret', copy: 'Kopyala', copied: 'Kopyalandı',
    warn: 'Her kişiye ayrı kod ver. Kodlar bir bilgisayarda bir kez çalışır; ama arkadaşın aynı kodu başkasına verirse onda da çalışır.',
    locked: 'Luna’da', ended: 'Gren Luna’da. Şimdilik Aytaşı görünüyor.',
  },
  en: {
    page: 'Luna', title: 'Luna', sub: 'FoolMoon’s most careful looks and movements.',
    soon: 'Luna is not on sale yet. With a trial code it opens free for a week.',
    on: 'Luna is open', maker: 'You make FoolMoon: Luna is always open for you.', days: (n: number) => `${n} ${n === 1 ? 'day' : 'days'} left`, hours: (n: number) => `${n} ${n === 1 ? 'hour' : 'hours'} left`, over: 'Your trial is over. What you chose is kept, and comes back when Luna opens again.',
    grain: 'Film grain', grainSub: 'Your colour burning inside black film. Windows, notch and logo.',
    notch: 'Notch animations', notchSub: 'Music, beats, charging, opening and going from tab to tab.',
    voice: 'Dictation animations', voiceSub: 'The line of your voice, and what goes round the notch.',
    see: 'Show me', code: 'Your trial code', ph: 'LUNA-…', use: 'Open', opened: 'Luna is open for a week. Have fun!',
    makeT: 'Give a friend a trial code', makeSub: 'Each code opens Luna for 7 days from the moment it is used. It has to be used within 30 days.', make: 'Make a new code', copy: 'Copy', copied: 'Copied',
    warn: 'Give everyone a code of their own. A code works once on a PC, but if your friend passes it on it works for the next person too.',
    locked: 'With Luna', ended: 'Film grain is part of Luna. Moonstone is shown for now.',
  },
};
