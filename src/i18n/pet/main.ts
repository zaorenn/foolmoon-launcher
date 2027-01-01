// The words of src/pet/main.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).
// A line is given the moon's phase and the time, for the lines that say them.

export const T = {
  tr: {
    hello: ['Merhaba!', 'Selam! Buradayım.', 'Ay ışığı seninle olsun.'],
    lines: [(moon: string) => `Bugün gökyüzünde ${moon.toLocaleLowerCase('tr')} var.`, (_: string, time: string) => `Saat ${time}.`, () => 'Win tuşuna bas, ne istersen yaz.', () => 'Tab ile bana bir şey sor.', () => 'Biraz yürüyeceğim.', () => 'Hey, gıdıklanıyor!', () => 'Su içmeyi unutma.', () => 'Biraz esneyelim mi?'],
    sleep: 'Uyut', wake: 'Uyandır', walkOn: 'Gezinsin', walkOff: 'Yerinde dursun', hide: 'Gizle', dock: 'Notch’a yerleş', earsOn: '“Hey Moon” dinlensin', earsOff: '“Hey Moon” dinlemeyi kapat', settings: 'Ayarlar', launcher: 'Launcher’ı aç', morning: 'Günaydın!', newYear: 'Yeni yılın kutlu olsun!', back: 'Hoş geldin!',
    trick: 'Bir numara yap', talk: 'Onunla konuş', talkTo: (n: string) => (n ? `${n} seni dinliyor…` : 'Seni dinliyorum…'), focus: '25 dakika odaklan', focusLabel: 'Odak', focusOn: 'Birlikte çalışalım!', days: (n: number) => `${n} gündür birlikteyiz!`, downloaded: (n: string) => `İndi: ${n}`,
    ask: 'Petin bir önerisi var', yes: 'Olur', no: 'Şimdi değil', always: 'Hep yap', never: 'Sorma', watch: 'Bak şimdi ne yapacağım!', asEver: 'Her zamanki gibi, hallediyorum!', noOk: 'Tamam, sonra.', neverOk: 'Tamam, bunu bir daha sormam.',
    offers: {
      app: (what: string, after: string) => (after ? `${after} açınca hep ${what} açıyorsun. Ben açayım mı?` : `Bu saatte hep ${what} açıyorsun. Ben açayım mı?`),
      song: (what: string, after: string) => (after ? `${after} açınca hep “${what}” çalıyorsun. Açayım mı?` : `“${what}” zamanı mı? Açayım mı?`),
      music: (_: string, after: string) => (after ? `${after} açınca müzik dinliyorsun. Sevdiğin bir şey açayım mı?` : 'Bu saatte müzik dinliyorsun. Açayım mı?'),
      focus: (_: string, after: string) => (after ? `${after} açınca hep odaklanıyorsun. 25 dakikayı başlatayım mı?` : 'Odak zamanı mı? 25 dakikayı başlatayım mı?'),
      break: (_: string, __: string) => 'Uzun zamandır çalışıyorsun. 5 dakika mola verelim mi?',
      dark: (_: string, __: string) => 'Gece oldu, ekran çok parlak. Koyu moda geçeyim mi?',
    },
    tempers: { calm: ['Ne güzel, sakin bir gün.', 'Buradayım, acele yok.'], playful: ['Bak ne yapacağım!', 'Oynayalım mı?'], curious: ['Şu ne acaba?', 'Bugün ne yapıyoruz?'], sleepy: ['Beş dakika daha…', 'Burası çok yumuşak.'], cheeky: ['Ben bir şey yapmadım!', 'Fareni gördüm, benimdir.'] },
  },
  en: {
    hello: ['Hi there!', 'Hello! I live here now.', 'Moonlight be with you.'],
    lines: [(moon: string) => `Tonight’s sky: ${moon.toLowerCase()}.`, (_: string, time: string) => `It’s ${time}.`, () => 'Press Win and type anything.', () => 'Press Tab to ask me something.', () => 'Going for a little walk.', () => 'Hey, that tickles!', () => 'Remember to drink some water.', () => 'Time for a stretch?'],
    sleep: 'Sleep', wake: 'Wake up', walkOn: 'Let it wander', walkOff: 'Stay put', hide: 'Hide', dock: 'Live in the notch', earsOn: 'Listen for “Hey Moon”', earsOff: 'Stop listening for “Hey Moon”', settings: 'Settings', launcher: 'Open launcher', morning: 'Good morning!', newYear: 'Happy New Year!', back: 'Welcome back!',
    trick: 'Do a trick', talk: 'Talk to it', talkTo: (n: string) => (n ? `${n} is listening…` : 'I am listening…'), focus: 'Focus for 25 minutes', focusLabel: 'Focus', focusOn: 'Let’s work together!', days: (n: number) => `${n} days together!`, downloaded: (n: string) => `Downloaded: ${n}`,
    ask: 'Your pet has an idea', yes: 'Yes', no: 'Not now', always: 'Always', never: 'Never', watch: 'Watch this!', asEver: 'As always. On my way!', noOk: 'All right, later.', neverOk: 'All right, I won’t ask that again.',
    offers: {
      app: (what: string, after: string) => (after ? `After ${after} you always open ${what}. Shall I?` : `You always open ${what} around now. Shall I?`),
      song: (what: string, after: string) => (after ? `With ${after} you always play “${what}”. Shall I?` : `Time for “${what}”? Shall I play it?`),
      music: (_: string, after: string) => (after ? `You like music with ${after}. Shall I play something you love?` : 'You like music around now. Shall I play some?'),
      focus: (_: string, after: string) => (after ? `After ${after} you always focus. Shall I start 25 minutes?` : 'Time to focus? Shall I start 25 minutes?'),
      break: (_: string, __: string) => 'You have been at it for a long time. Five minutes off?',
      dark: (_: string, __: string) => 'It is night and the screen is bright. Shall I go dark?',
    },
    tempers: { calm: ['What a nice, quiet day.', 'I am here. No hurry.'], playful: ['Watch what I can do!', 'Shall we play?'], curious: ['What is that over there?', 'What are we doing today?'], sleepy: ['Five more minutes…', 'It is so soft here.'], cheeky: ['It was not me!', 'I saw your mouse. It is mine now.'] },
  },
};
