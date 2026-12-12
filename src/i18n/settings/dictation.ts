// The words of src/settings/dictation.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    gain: 'Hassasiyet', gainSub: 'Sesin cılız geliyorsa artır, uzaktaki sesleri de duyuyorsa azalt.',
    mic: 'Mikrofon', noMic: 'Mikrofon bulunamadı', micFix: 'Ses ayarları', sysMic: (n: string) => `Windows varsayılanı (${n})`, test: 'Dene', testing: 'Konuş…', heard: 'Ses geliyor', silent: 'Ses gelmedi: başka bir mikrofon seç ya da sesini aç.',
    winMic: 'Windows konuşma tanıma her zaman Windows’un varsayılan mikrofonunu kullanır; seçtiğin mikrofon Whisper ile çalışır.',
    win: 'Windows konuşma tanıma', noLang: 'Konuşma dili yüklü değil', addLang: 'Dil ekle',
    whisper: 'Whisper (çevrimdışı)', ready: 'Kurulu', get: (s: string) => `Kur${s ? ' · ' + s : ''}`, getting: 'İndiriliyor',
    uses: (e: string) => `Dikte şu an ${e === 'whisper' ? 'Whisper' : 'Windows konuşma tanıma'} ile çalışıyor.`,
    check: 'Yeniden denetle', blocked: 'Dikte için bir konuşma motoru gerekiyor: Whisper’ı kur ya da Windows’a bir konuşma dili ekle.', noMicNow: 'Mikrofon olmadan dikte çalışmaz.',
  },
  en: {
    gain: 'Sensitivity', gainSub: 'Turn it up if you come through faint, down if it picks up sounds from across the room.',
    mic: 'Microphone', noMic: 'No microphone found', micFix: 'Sound settings', sysMic: (n: string) => `Windows default (${n})`, test: 'Test', testing: 'Speak…', heard: 'Hearing you', silent: 'Nothing came through: pick another microphone or turn it up.',
    winMic: 'Windows speech recognition always uses the Windows default microphone; the one picked here is used with Whisper.',
    win: 'Windows speech recognition', noLang: 'No speech language installed', addLang: 'Add a language',
    whisper: 'Whisper (offline)', ready: 'Installed', get: (s: string) => `Install${s ? ' · ' + s : ''}`, getting: 'Downloading',
    uses: (e: string) => `Dictation is using ${e === 'whisper' ? 'Whisper' : 'Windows speech recognition'}.`,
    check: 'Check again', blocked: 'Dictation needs a speech engine: install Whisper or add a Windows speech language.', noMicNow: 'Dictation needs a microphone.',
  },
};

export const Q = {
  tr: {
    ready: 'Çevrimdışı dikte hazır', get: (s: string) => `Çevrimdışı dikteyi kur${s ? ' · ' + s : ''}`, getting: 'İndiriliyor',
    need: 'Bu bilgisayarda Windows konuşma dili yok, dikte için Whisper gerekiyor. Tek tıkla kurulur, sonra internet istemez.',
    better: 'İstersen Whisper’ı kur: internetsiz çalışır ve Türkçede daha isabetlidir.',
    busy: 'Bu bileşen zaten kuruluyor.',
  },
  en: {
    ready: 'Offline dictation is ready', get: (s: string) => `Set up offline dictation${s ? ' · ' + s : ''}`, getting: 'Downloading',
    need: 'This PC has no Windows speech language, so dictation needs Whisper. One click installs it; after that no internet is needed.',
    better: 'You can also install Whisper: it works offline and is more accurate.',
    busy: 'This component is already installing.',
  },
};

export const W = {
  tr: {
    words: 'Uyandırma sözü', wordsSub: (n: string) => `${n} zaten çalışır. İstersen başka bir söz ekle (örn. Jarvis); virgülle birden fazla yazabilirsin.`, ph: 'Kendi uyandırma sözün',
    test: 'Uyandırmayı dene', testSub: 'Teste bas, sonra uyandırma sözünü söyle. Duyduklarını burada görürsün; test sırasında hiçbir şey yapılmaz.',
    start: 'Test et', stop: 'Bitir', listening: 'Dinliyor… şimdi söyle', woke: 'Uyandı', no: 'Uyandırma sözü yok', then: (r: string) => `ardından: “${r}”`,
    whisper: 'Whisper dinliyor, ses bu bilgisayardan çıkmaz.', windows: 'Windows konuşma tanıma dinliyor.', and: ' ve ',
  },
  en: {
    words: 'Wake word', wordsSub: (n: string) => `${n} already work. Add another word if you like (e.g. Jarvis); separate several with commas.`, ph: 'Your own wake word',
    test: 'Try the wake word', testSub: 'Press Test, then say the wake word. What it hears shows up here; nothing is acted on during the test.',
    start: 'Test', stop: 'Finish', listening: 'Listening… say it now', woke: 'Woke up', no: 'No wake word', then: (r: string) => `then: “${r}”`,
    whisper: 'Whisper listens; no audio leaves this PC.', windows: 'Windows speech recognition listens.', and: ' and ',
  },
};
