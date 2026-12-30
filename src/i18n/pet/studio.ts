// The words of the pet's studio (src/pet/studio.tsx), in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    title: 'Pet stüdyosu', open: 'Kendi petini yap', openSub: (n: string) => `Yalnız parçalarıyla ${n} farklı pet çıkar; renkler ve ölçüler ayrıca.`, edit: 'Petini değiştir',
    name: 'Adı', unnamed: 'Mochi', surprise: 'Şaşırt beni', save: 'Benim petim bu', saved: (n: string) => `${n} artık seninle.`, starts: 'Birinden başla', tricks: 'Neler yapar', own: 'Kendi çizimini getir', ownSub: 'Saydam zeminli bir PNG, WebP ya da GIF en güzeli. Zıplar, uyur, dans eder.', ownBad: 'Bu resim açılamadı.', close: 'Kapat', ways: { made: 'Parçalardan yap', drawn: 'Kendin çiz' },
    together: (days: number, pats: number) => `${days} gündür birliktesiniz · ${pats} kez sevdin`,
    habits: {
      title: 'Alışkanlıklarımı öğrensin', sub: 'Sık yaptığın şeyi fark eder ve “ben yapayım mı?” diye sorar. Yalnız bu bilgisayarda, şifreli durur; yapay zekâ ve internet kullanmaz.', none: 'Henüz bir şey öğrenmedi. Bir şeyi üç ayrı günde art arda yapman yeter.', wipe: 'Öğrendiklerini unut', forget: 'Unut', state: 'Ne yapsın', ask: 'Sorsun', always: 'Hep yapsın', never: 'Sormasın',
      line: { app: (w: string, a: string) => `${a} → ${w}`, song: (w: string, a: string) => `${a} → “${w}”`, music: (_: string, a: string) => `${a} → müzik`, focus: (_: string, a: string) => `${a} → 25 dakika odak`, break: (_: string, __: string) => 'Uzun çalışınca mola', dark: (_: string, __: string) => 'Gece olunca koyu mod' },
    },
    groups: { body: 'Gövde', face: 'Yüz', wear: 'Giysi', colour: 'Renk', soul: 'Huy' },
    parts: { body: 'Gövde', ears: 'Kulak', eyes: 'Göz', mouth: 'Ağız', cheeks: 'Yanak', coat: 'Desen', tail: 'Kuyruk', wings: 'Kanat', hat: 'Baş', neck: 'Boyun', hair: 'Saç', outfit: 'Kıyafet', aura: 'Çevresi' },
    inks: { fur: 'Tüy ya da ten', soft: 'İkinci renk', wear: 'Giysi', eye: 'Göz', mane: 'Saç' }, sizes: { wide: 'Genişlik', tall: 'Boy', gap: 'Göz arası', look: 'Göz boyu' },
    tempers: { calm: ['Sakin', 'Çok oturur, az konuşur'], playful: ['Oyuncu', 'Zıplar, döner, dans eder'], curious: ['Meraklı', 'Etrafa bakar, yeni şeyler sorar'], sleepy: ['Uykucu', 'Fırsat buldukça kestirir'], cheeky: ['Yaramaz', 'Takılır, saklanır, sürpriz yapar'] },
  },
  en: {
    title: 'Pet studio', open: 'Make a pet of your own', openSub: (n: string) => `Its parts alone make ${n} different pets; colours and sizes come on top.`, edit: 'Change your pet',
    name: 'Name', unnamed: 'Mochi', surprise: 'Surprise me', save: 'This one is mine', saved: (n: string) => `${n} lives with you now.`, starts: 'Begin with one', tricks: 'What it does', own: 'Bring your own drawing', ownSub: 'A PNG, WebP or GIF with a clear background is best. It hops, sleeps and dances.', ownBad: 'This picture could not be opened.', close: 'Close', ways: { made: 'Put it together', drawn: 'Draw it yourself' },
    together: (days: number, pats: number) => `Together for ${days} days · petted ${pats} times`,
    habits: {
      title: 'Learns my habits', sub: 'It notices what you often do and asks “shall I?”. Kept sealed on this PC only; no AI and no internet.', none: 'Nothing learned yet. Doing one thing after another on three different days is enough.', wipe: 'Forget everything', forget: 'Forget', state: 'What it does', ask: 'Ask me', always: 'Always do it', never: 'Never ask',
      line: { app: (w: string, a: string) => `${a} → ${w}`, song: (w: string, a: string) => `${a} → “${w}”`, music: (_: string, a: string) => `${a} → music`, focus: (_: string, a: string) => `${a} → 25 minutes of focus`, break: (_: string, __: string) => 'A break after long work', dark: (_: string, __: string) => 'Dark mode at night' },
    },
    groups: { body: 'Body', face: 'Face', wear: 'Clothes', colour: 'Colour', soul: 'Temper' },
    parts: { body: 'Body', ears: 'Ears', eyes: 'Eyes', mouth: 'Mouth', cheeks: 'Cheeks', coat: 'Coat', tail: 'Tail', wings: 'Wings', hat: 'Head', neck: 'Neck', hair: 'Hair', outfit: 'Outfit', aura: 'Around it' },
    inks: { fur: 'Fur or skin', soft: 'Second colour', wear: 'Clothes', eye: 'Eyes', mane: 'Hair' }, sizes: { wide: 'Width', tall: 'Height', gap: 'Between the eyes', look: 'Size of the eyes' },
    tempers: { calm: ['Calm', 'Sits a lot, says little'], playful: ['Playful', 'Hops, spins and dances'], curious: ['Curious', 'Looks around, asks things'], sleepy: ['Sleepy', 'Naps whenever it can'], cheeky: ['Cheeky', 'Teases, hides, surprises'] },
  },
};
