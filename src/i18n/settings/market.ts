// The words of src/settings/market.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    lead: 'Bir masaüstü seç, kendi duvar kâğıdının üstünde gör, beğenirsen uygula. Pencereler, notch ve dock birlikte ya da ayrı ayrı değişir.',
    ready: 'Hazır', people: 'Mağaza', mine: 'Benim', all: 'Hepsi',
    tags: { dark: 'Koyu', light: 'Açık', glass: 'Cam', calm: 'Sakin', colour: 'Renkli', work: 'Çalışma' } as Record<string, string>,
    now: 'Şu anki masaüstün', nowSub: 'Aşağıdan birini seç; uygulamadan önce burada görürsün.', by: (n: string) => `${n} yaptı`,
    parts: 'Neler değişsin', win: 'Pencereler', notch: 'Notch', dock: 'Dock',
    dockNeeds: 'Dock için MoonFiles gerekli', dockOff: 'Dock kapalı; stil kaydedilir, açınca görünür',
    apply: 'Uygula', undo: 'Geri al', applied: (n: string) => `${n} uygulandı`, undone: 'Önceki görünümün geri geldi', nothing: 'En az birini seç',
    find: 'Görünüm ara', none: 'Buna uyan bir görünüm yok.',
    loading: 'Mağaza yükleniyor…',
    mineEmpty: 'Kaydettiğin görünümler burada durur.',
    shareTitle: 'Kendi masaüstünü paylaş', shareSub: 'Şu anki pencereler, notch ve dock tek bir resme sığar. Resmi alan kişi FoolMoon’a bırakıp dener. İçinde yalnızca renkler ve seçimler var; hiçbir şey çalıştırmaz.',
    name: 'Görünümün adı', author: 'Adın (isteğe bağlı)', card: 'Kart yap', keep: 'Sakla', kept: (n: string) => `${n} saklandı`,
    codeTitle: 'Sana geleni dene', codeSub: 'Gelen kartı bu pencereye bırak ya da yapıştır; kodu da buraya yazabilirsin. Sen Uygula demeden hiçbir şey değişmez.', codePh: 'foolmoon://pack/…', show: 'Göster', fromCode: 'Gelen görünüm',
  },
  en: {
    lead: 'Pick a desktop, see it over your own wallpaper, apply it if you like it. Windows, notch and dock change together or one by one.',
    ready: 'Ready-made', people: 'Store', mine: 'Mine', all: 'All',
    tags: { dark: 'Dark', light: 'Light', glass: 'Glass', calm: 'Calm', colour: 'Colourful', work: 'Work' } as Record<string, string>,
    now: 'Your desktop now', nowSub: 'Pick one below; it shows here before anything changes.', by: (n: string) => `Made by ${n}`,
    parts: 'What changes', win: 'Windows', notch: 'Notch', dock: 'Dock',
    dockNeeds: 'The dock needs MoonFiles', dockOff: 'The dock is off; its style is kept for when you turn it on',
    apply: 'Apply', undo: 'Undo', applied: (n: string) => `${n} applied`, undone: 'Your previous look is back', nothing: 'Pick at least one',
    find: 'Search looks', none: 'No look matches that.',
    loading: 'Loading the store…',
    mineEmpty: 'Looks you keep are listed here.',
    shareTitle: 'Share your desktop', shareSub: 'Your windows, notch and dock as they are now fit in one picture. Whoever gets it lets it go on FoolMoon and tries it. It holds only colours and choices; it cannot run anything.',
    name: 'Name of your look', author: 'Your name (optional)', card: 'Make a card', keep: 'Keep', kept: (n: string) => `${n} kept`,
    codeTitle: 'Try what you were given', codeSub: 'Let the card go on this window or paste it; a code goes in here. Nothing changes until you apply it.', codePh: 'foolmoon://pack/…', show: 'Show', fromCode: 'A look you were given',
  },
};
