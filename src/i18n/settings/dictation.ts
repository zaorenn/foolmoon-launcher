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
    whisper: 'Whisper dinliyor, ses bu bilgisayardan çıkmaz.', small: 'Küçük dinleyici adını bekliyor; Whisper yalnız adı duyulunca uyanır. Ses bu bilgisayardan çıkmaz.',
    ear: 'Hafif dinleme', earSub: 'Şimdi Whisper adını duymak için hep yüklü bekliyor ve ekran kartında 1 GB kadar yer tutuyor. Küçük dinleyici işlemcide çalışır, kartta hiç yer tutmaz; Whisper yalnız adı duyulunca uyanır.', earGet: 'İndir (32 MB)', windows: 'Windows konuşma tanıma dinliyor.', and: ' ve ',
  },
  en: {
    words: 'Wake word', wordsSub: (n: string) => `${n} already work. Add another word if you like (e.g. Jarvis); separate several with commas.`, ph: 'Your own wake word',
    test: 'Try the wake word', testSub: 'Press Test, then say the wake word. What it hears shows up here; nothing is acted on during the test.',
    start: 'Test', stop: 'Finish', listening: 'Listening… say it now', woke: 'Woke up', no: 'No wake word', then: (r: string) => `then: “${r}”`,
    whisper: 'Whisper listens; no audio leaves this PC.', small: 'The small listener waits for the name; Whisper wakes only when it hears it. No audio leaves this PC.',
    ear: 'Light listening', earSub: 'Now Whisper stays loaded to hear its name and holds about 1 GB of the graphics card. The small listener works on the processor and holds none of it; Whisper wakes only when the name is heard.', earGet: 'Download (32 MB)', windows: 'Windows speech recognition listens.', and: ' and ',
  },
};

/** Only the user's own voice is answered (dictation.tsx: MyVoice). */
export const M = {
  tr: {
    title: 'Yalnız benim sesim', sub: 'Dört cümle söyle, sesini tanısın. Sonra tuşa basmadan söylenenlerde yalnız sana cevap verir.',
    note: 'Sesin kaydedilmez; yalnız onu tarif eden sayılar bu bilgisayarda şifreli durur ve konuştukça seni daha iyi tanır. Bu bir kilit değil: sesine çok benzeyen biri ya da sesinin kaydı geçebilir. “Dur” herkesten dinlenir.',
    teach: 'Sesimi tanıt', again: 'Yeniden tanıt', forget: 'Sesimi sil', sure: 'Silmek için yeniden bas', stop: 'Vazgeç', retry: 'Yeniden dene',
    step: (n: number, of: number) => `${n} / ${of} · Şimdi bunu söyle`, learning: 'Sesin öğreniliyor…', done: 'Sesini tanıdım. Artık yalnız sana cevap veririm.', other: 'Başkasının sesi',
    say: ['Hey Moon, bugün hava nasıl olacak?', 'Hey Moon, müziği aç ve sesini biraz yükselt.', 'Hey Moon, akşam annemi aramamı hatırlat.', 'Hey Moon, şimdi söyleyeceklerimi yaz.'],
  },
  en: {
    title: 'Only my voice', sub: 'Say four sentences and it knows your voice. After that, what is said without a key is answered only when it is you.',
    note: 'Your voice is not recorded; only numbers that describe it are kept, encrypted on this PC, and it knows you better the more you talk. It is no lock: somebody who sounds much like you, or a recording of you, may pass. “Stop” is heard from everybody.',
    teach: 'Teach it my voice', again: 'Teach again', forget: 'Delete my voice', sure: 'Press again to delete', stop: 'Cancel', retry: 'Try again',
    step: (n: number, of: number) => `${n} of ${of} · Say this now`, learning: 'Learning your voice…', done: 'I know your voice now. I answer only you.', other: 'Somebody else’s voice',
    say: ['Hey Moon, what will the weather be like today?', 'Hey Moon, open my music and turn it up a little.', 'Hey Moon, remind me to call my mother in the evening.', 'Hey Moon, write down what I am about to say.'],
  },
};

/** The word book, the thinking sounds and the history (dictation.tsx: WordBook, DictHistory). */
export const B = {
  tr: {
    book: 'Kelime defteri', bookSub: 'İsimler, markalar, terimler: dikte bunları senin yazdığın gibi yazar, bir harf yanlış duysa bile. Whisper da onları bekler.',
    add: 'Kelime ekle', addHint: 'Yaz, Enter’a bas', remove: (w: string) => `${w} kelimesini sil`, none: 'Defter boş. Sık söylediğin bir isimle başla.',
    fillers: 'Düşünme seslerini at', fillersSub: '“ııı”, “eee”, “hmm” yazıya geçmez; “e, ne oldu” ve “ıhı” gibi gerçek sözler kalır.',
    history: 'Dikte geçmişi', historySub: 'Son 50 dikte yalnızca bu bilgisayarda saklanır. Tıklayınca kopyalanır.',
    keep: 'Geçmişi sakla', empty: 'Henüz dikte yok.', copied: 'Kopyalandı', clear: 'Hepsini sil', forget: 'Sil', toAgent: 'MoonAgent’a', typed: 'Yazıldı',
  },
  en: {
    book: 'Word book', bookSub: 'Names, brands, terms: dictation spells them your way, even when it hears a letter off. Whisper expects them too.',
    add: 'Add a word', addHint: 'Type, press Enter', remove: (w: string) => `Remove ${w}`, none: 'The book is empty. Start with a name you say often.',
    fillers: 'Leave out thinking sounds', fillersSub: '“um”, “uh”, “hmm” are not written; real words like “eh” stay.',
    history: 'Dictation history', historySub: 'The last 50 dictations are kept on this PC only. Click one to copy it.',
    keep: 'Keep history', empty: 'Nothing dictated yet.', copied: 'Copied', clear: 'Delete all', forget: 'Delete', toAgent: 'To MoonAgent', typed: 'Typed',
  },
};
