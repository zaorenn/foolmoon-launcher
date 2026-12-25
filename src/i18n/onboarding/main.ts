// The words of src/onboarding/main.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    rightAlt: 'Sağ Alt', rightCtrl: 'Sağ Ctrl',
    tagline: 'Windows tuşuna yeni bir anlam.', begin: 'Başla', next: 'Devam', back: 'Geri', skip: 'Atla', finish: 'FoolMoon’u aç',
    lookT: 'Dil ve tema', lookS: 'FoolMoon her pencerede aynı dili ve tonu kullanır. Sonra Ayarlar’dan değiştirebilirsin.',
    langSys: 'Sistem', blood: 'Kızıl vurgular, sıcak bir gece.', newm: 'Gümüş vurgular, sakin bir gece.', pvT: 'Gizlilik', pvS: 'Dışarısı seni ne kadar görsün? Ay ne kadar saklanırsa, sen de o kadar saklanırsın.', pvNote: 'Hesap açman gerekmez. FoolMoon seni izlemez, kullanımını kimseye göndermez. Sonra Ayarlar ▸ Gizlilik’ten değiştirebilirsin.', stepNames: ['Giriş', 'Görünüm', 'Gizlilik', 'Windows tuşu', 'MoonAgent', 'Dikte', 'Hazır'], close: 'Kapat', demoQ: 'spo', demoApp: 'Uygulama', demoSettings: 'Ayarlar',
    winT: 'Windows tuşu', winS: 'Tek basış launcher’ı açar. Win+E, Win+Shift+S gibi tüm kısayollar eskisi gibi çalışır; Başlat menüsü için Ctrl+Esc.',
    winOn: 'Windows tuşu launcher’ı açsın', winOff: 'Kapalıyken Alt+Space kullanılır.', hookNote: 'Bunun için sistem genelinde bir klavye kancası kullanılır; tuşlar hiçbir yere kaydedilmez ya da gönderilmez.',
    agentT: 'MoonAgent', agentS: 'Bilgisayarındaki yerel bir modelle çalışan asistan. Launcher’da Tab’a bas, iste: YouTube’da çal, dosyaları taşı, videoyu MP3’e çevir…',
    scanning: 'Yerel model sunucuları aranıyor…', none: 'Başka bir model programı yok, sorun değil: yukarıdaki önerilen modeli indir, gerisini FoolMoon halleder. LM Studio ya da Ollama kullanıyorsan onları da kendisi bulur. Model başka bir bilgisayarda çalışıyorsa ya da kendi API anahtarını kullanmak istersen, adresini Ayarlar ▸ MoonAgent’tan ekle.', startSrv: 'Sunucuyu başlat', running: 'Çalışıyor', ready: 'Hazır, gerekince açılır', stopped: 'Kapalı', noModels: 'Model indirilmemiş', pick: 'Varsayılan model', rescan: 'Yeniden tara', ownKey: 'Kendi API anahtarını kullan', ownKeyTip: 'OpenAI, Anthropic, Gemini, OpenRouter, Groq gibi bir servisi anahtarınla eklemek için Ayarlar ▸ MoonAgent’ı açar', get: 'İndir',
    voiceT: 'Bas, konuş, bırak', voiceS: 'Tuşu basılı tutarken konuş; bıraktığında yazı odaktaki uygulamaya yazılır. Shift ile birlikte tutarsan MoonAgent’a sorulur.',
    tryIt: 'Dene: buraya tıkla, tuşu basılı tut ve konuş', off: 'Kapalı', voiceNote: 'Whisper yoksa dikte Windows konuşma tanımayı kullanır; bunun için Gizlilik ▸ Konuşma ▸ Çevrimiçi konuşma tanıma açık olmalı.',
    wake: 'Uyuyan aya basılı tut: uyansın ve FoolMoon açılsın.', doneT: 'Hazırsın.', doneS: 'FoolMoon artık arka planda, bir tuş uzağında. Bilmen gereken kısayollar bunlar.', autostart: 'Oturum açınca başlat',
    k1: 'Launcher', k2: 'MoonAgent’a sor', k3: 'Dikte', k4: 'MoonAgent’a sesle sor', k5: 'Eylemler', k6: 'Pano geçmişi',
  },
  en: {
    rightAlt: 'Right Alt', rightCtrl: 'Right Ctrl',
    tagline: 'A new meaning for the Windows key.', begin: 'Begin', next: 'Continue', back: 'Back', skip: 'Skip', finish: 'Open FoolMoon',
    lookT: 'Language and theme', lookS: 'FoolMoon uses one language and tone across every window. You can change both later in Settings.',
    langSys: 'System', blood: 'Red accents, a warm night.', newm: 'Silver accents, a calm night.', pvT: 'Privacy', pvS: 'How much should the outside see of you? The more the moon hides, the more you do.', pvNote: 'You need no account. FoolMoon does not track you and tells nobody how you use it. You can change this later in Settings ▸ Privacy.', stepNames: ['Intro', 'Look', 'Privacy', 'Windows key', 'MoonAgent', 'Dictation', 'Ready'], close: 'Close', demoQ: 'spo', demoApp: 'App', demoSettings: 'Settings',
    winT: 'The Windows key', winS: 'A single press opens the launcher. Every shortcut like Win+E or Win+Shift+S keeps working; Ctrl+Esc opens Start.',
    winOn: 'Windows key opens the launcher', winOff: 'When off, use Alt+Space.', hookNote: 'This uses a system-wide keyboard hook; keys are never stored or sent anywhere.',
    agentT: 'MoonAgent', agentS: 'An assistant running on a local model on your PC. Press Tab in the launcher and ask: play something on YouTube, move files, turn a video into an MP3…',
    scanning: 'Looking for local model servers…', none: 'No other model app is needed: download the suggested model above and FoolMoon does the rest. If you use LM Studio or Ollama, it finds them too. If your model runs on another computer, or you want to use your own API key, add its endpoint in Settings ▸ MoonAgent.', startSrv: 'Start server', running: 'Running', ready: 'Ready, starts when needed', stopped: 'Stopped', noModels: 'No models downloaded', pick: 'Default model', rescan: 'Scan again', ownKey: 'Use your own API key', ownKeyTip: 'Opens Settings ▸ MoonAgent to add a service such as OpenAI, Anthropic, Gemini, OpenRouter or Groq with your key', get: 'Get',
    voiceT: 'Hold, speak, release', voiceS: 'Speak while holding the key; when you let go, the text is typed into the focused app. Hold Shift too and it goes to MoonAgent.',
    tryIt: 'Try it: click here, hold the key and speak', off: 'Off', voiceNote: 'Without Whisper, dictation uses Windows speech recognition, which needs Privacy ▸ Speech ▸ Online speech recognition turned on.',
    wake: 'Hold the sleeping moon: it wakes, and FoolMoon opens.', doneT: 'You’re set.', doneS: 'FoolMoon now waits in the background, one key away. These are the keys worth knowing.', autostart: 'Launch at login',
    k1: 'Launcher', k2: 'Ask MoonAgent', k3: 'Dictate', k4: 'Ask MoonAgent by voice', k5: 'Actions', k6: 'Clipboard history',
  },
};
