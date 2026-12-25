// Tags, name styles and achievements as MoonCall names them (src/call/tags.tsx). Both languages need the same keys.
export const T = {
  tr: {
    title: 'Etiketler', sub: 'En çok 3 tane. İlki sohbette adının yanında durur.', mine: 'Kazandıkların', free: 'Herkese açık', none: 'Henüz kazandığın bir etiket yok. FoolMoon’u kullandıkça gelir.', most: 'En çok 3 etiket takılır. Önce birini çıkar.', all: 'Başarımlar',
    take: (n: string) => `${n} etiketini çıkar`, step: (n: number) => `${n}. kademe`, maker: 'Kurucu', makerSub: 'FoolMoon’u yapan', ink: 'İsim stili', opens: (m: string) => `${m} evresinde açılır`,
    inks: { none: 'Düz', two: 'İki renk', glow: 'Işıltı', frost: 'Buz', ember: 'Kor', shine: 'Parıltı', aurora: 'Kuzey ışığı', eclipse: 'Tutulma' } as Record<string, string>,
    tags: { gamer: 'Oyuncu', coder: 'Yazılımcı', artist: 'Çizer', music: 'Müziksever', film: 'Sinefil', reader: 'Okur', student: 'Öğrenci', night: 'Gececi', early: 'Sabahçı', coffee: 'Kahveci', chill: 'Sakin', photo: 'Fotoğrafçı', writer: 'Yazar', sport: 'Sporcu', travel: 'Gezgin', maths: 'Sayısalcı', science: 'Bilimci', chatty: 'Geveze', quiet: 'Sessiz', lazy: 'Tembel', helper: 'Yardımsever', collect: 'Koleksiyoncu', dreamer: 'Hayalperest', streamer: 'Yayıncı' } as Record<string, string>,
  },
  en: {
    title: 'Tags', sub: 'Up to 3. The first one stands beside your name in chats.', mine: 'Yours', free: 'For everybody', none: 'No tag earned yet. They come as you use FoolMoon.', most: '3 tags are the most. Take one off first.', all: 'Achievements',
    take: (n: string) => `Take off the tag ${n}`, step: (n: number) => `step ${n}`, maker: 'Maker', makerSub: 'Makes FoolMoon', ink: 'Name style', opens: (m: string) => `Opens at ${m}`,
    inks: { none: 'Plain', two: 'Two colours', glow: 'Glow', frost: 'Frost', ember: 'Ember', shine: 'Shine', aurora: 'Aurora', eclipse: 'Eclipse' } as Record<string, string>,
    tags: { gamer: 'Gamer', coder: 'Coder', artist: 'Artist', music: 'Music lover', film: 'Film buff', reader: 'Reader', student: 'Student', night: 'Night person', early: 'Early bird', coffee: 'Coffee first', chill: 'Easy-going', photo: 'Photographer', writer: 'Writer', sport: 'Sporty', travel: 'Traveller', maths: 'Numbers', science: 'Science', chatty: 'Chatty', quiet: 'Quiet', lazy: 'Lazy', helper: 'Helpful', collect: 'Collector', dreamer: 'Dreamer', streamer: 'Streamer' } as Record<string, string>,
  },
};
