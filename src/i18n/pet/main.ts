// The words of src/pet/main.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).
// A line is given the moon's phase and the time, for the lines that say them.

export const T = {
  tr: {
    hello: ['Merhaba!', 'Selam! Buradayım.', 'Ay ışığı seninle olsun.'],
    lines: [(moon: string) => `Bugün gökyüzünde ${moon.toLocaleLowerCase('tr')} var.`, (_: string, time: string) => `Saat ${time}.`, () => 'Win tuşuna bas, ne istersen yaz.', () => 'Tab ile bana bir şey sor.', () => 'Biraz yürüyeceğim.', () => 'Hey, gıdıklanıyor!', () => 'Su içmeyi unutma.', () => 'Biraz esneyelim mi?'],
    sleep: 'Uyut', wake: 'Uyandır', walkOn: 'Gezinsin', walkOff: 'Yerinde dursun', hide: 'Gizle', dock: 'Notch’a yerleş', earsOn: '“Hey Moon” dinlensin', earsOff: '“Hey Moon” dinlemeyi kapat', settings: 'Ayarlar', launcher: 'Launcher’ı aç', morning: 'Günaydın!', back: 'Hoş geldin!',
  },
  en: {
    hello: ['Hi there!', 'Hello! I live here now.', 'Moonlight be with you.'],
    lines: [(moon: string) => `Tonight’s sky: ${moon.toLowerCase()}.`, (_: string, time: string) => `It’s ${time}.`, () => 'Press Win and type anything.', () => 'Press Tab to ask me something.', () => 'Going for a little walk.', () => 'Hey, that tickles!', () => 'Remember to drink some water.', () => 'Time for a stretch?'],
    sleep: 'Sleep', wake: 'Wake up', walkOn: 'Let it wander', walkOff: 'Stay put', hide: 'Hide', dock: 'Live in the notch', earsOn: 'Listen for “Hey Moon”', earsOff: 'Stop listening for “Hey Moon”', settings: 'Settings', launcher: 'Open launcher', morning: 'Good morning!', back: 'Welcome back!',
  },
};
