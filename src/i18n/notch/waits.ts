// The words of src/notch/waits.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    waits: 'Bekliyor', make: 'Bir şeyi bekle', what: 'Ne olunca?', then: 'Ne yapayım?', back: 'Geri', drop: 'Beklemeyi bırak', go: 'Bekle', idle: (n: number) => `${n} şey bekleniyor`,
    download: 'İndirmeler bitince', closed: 'Bir program kapanınca', quiet: 'Bir program işini bitirince', song: 'Çalan bitince', friend: 'Arkadaşın gelince', message: 'Biri yazınca', battery: 'Pil dolunca ya da azalınca', net: 'İnternet gelince', phone: 'Telefonun gelince', spot: 'Ekranın bir yeri değişince',
    pick: { download: 'İndirmeler bitince', closed: 'Program kapanınca', quiet: 'Program işini bitirince', song: 'Şu an çalan bitince', friend: 'Arkadaşın gelince', message: 'Biri yazınca', battery: 'Pil dolunca, azalınca', net: 'İnternet gelince', phone: 'Telefonun gelince', spot: 'Ekranda bir yer değişince' } as Record<string, string>,
    quietTip: 'Bir render, dışa aktarma ya da derleme: program işlemciyi bırakınca', anyone: 'Kim olursa', who: 'Kim? Boş bırakırsan herkes', word: 'Hangi kelime? Boş bırakırsan her değişiklik',
    acts: { '': 'Haber ver', shutdown: 'Bilgisayarı kapat', sleep: 'Uyut', lock: 'Kilitle' } as Record<string, string>, other: 'Başka…', otherPh: 'Örn: müziği durdur · Spotify’ı aç',
    said: { closed: (n: string) => `${n} kapanınca`, quiet: (n: string) => `${n} işini bitirince`, song: (n: string) => `“${n}” bitince`, friend: (n: string) => `${n} gelince`, message: (n: string) => (n ? `${n} yazınca` : 'Biri yazınca'), spot: (n: string) => (n ? `Seçeceğin yerde “${n}” yazınca` : 'Seçeceğin yer değişince'), battery: (n: number, up: boolean) => (n === 100 ? 'Pil dolunca' : up ? `Pil %${n} olunca` : `Pil %${n} kalınca`) },
    ok: 'Tamam', stop: 'Vazgeç', now: 'Şimdi', left: (n: number) => `${n} sn`, none: 'Açık program yok',
  },
  en: {
    waits: 'Waiting', make: 'Wait for something', what: 'When?', then: 'Then what?', back: 'Back', drop: 'Stop waiting', go: 'Wait', idle: (n: number) => (n === 1 ? 'Waiting for one thing' : `Waiting for ${n} things`),
    download: 'When the downloads are done', closed: 'When a program closes', quiet: 'When a program is done working', song: 'When what plays is over', friend: 'When a friend comes online', message: 'When somebody writes', battery: 'When the battery fills or runs low', net: 'When the internet is back', phone: 'When your phone is near', spot: 'When a part of the screen changes',
    pick: { download: 'Downloads are done', closed: 'A program closes', quiet: 'A program is done', song: 'What plays is over', friend: 'A friend is online', message: 'Somebody writes', battery: 'Battery full or low', net: 'Internet is back', phone: 'Your phone is near', spot: 'The screen changes' } as Record<string, string>,
    quietTip: 'A render, an export, a build: when the program lets go of the processor', anyone: 'Anybody', who: 'Who? Leave it empty for anybody', word: 'Which word? Leave it empty for any change',
    acts: { '': 'Tell me', shutdown: 'Shut down', sleep: 'Sleep', lock: 'Lock' } as Record<string, string>, other: 'Something else…', otherPh: 'e.g. pause the music · open Spotify',
    said: { closed: (n: string) => `When ${n} closes`, quiet: (n: string) => `When ${n} is done working`, song: (n: string) => `When “${n}” is over`, friend: (n: string) => `When ${n} comes online`, message: (n: string) => (n ? `When ${n} writes` : 'When somebody writes'), spot: (n: string) => (n ? `When the place you choose says “${n}”` : 'When the place you choose changes'), battery: (n: number, up: boolean) => (n === 100 ? 'When the battery is full' : up ? `When the battery reaches ${n}%` : `When the battery is down to ${n}%`) },
    ok: 'OK', stop: 'Stop', now: 'Now', left: (n: number) => `${n} s`, none: 'No program is open',
  },
};
