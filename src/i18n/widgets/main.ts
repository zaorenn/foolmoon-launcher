// The words on the widgets themselves (src/widgets), in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    hello: ['İyi geceler', 'Günaydın', 'İyi günler', 'İyi akşamlar'], half: ['ÖÖ', 'ÖS'],
    nothing: 'Şu an bir şey çalmıyor', noTasks: 'Yapılacak bir şey yok', noWeather: 'Hava alınamadı', noBattery: 'Pil yok',
    isOn: 'Açık', isOff: 'Kapalı', open: 'Ayarlarını aç', muted: 'Sessiz', till: (t: string) => `Bitiş ${t}`, mins: (n: number) => `${n} dakika`, remove: 'Kaldır',
    prev: 'Önceki', play: 'Çal ya da durdur', next: 'Sonraki', done: (t: string) => `${t}: bitti`,
    names: {
      dial: 'Akrepli saat', digits: 'Saat ve gün', bigtime: 'Büyük saat', stack: 'Üst üste', seconds: 'Saniye halkası', lcdclock: 'Dijital saat', world: 'Dünya saatleri',
      today: 'Bugün', month: 'Takvim', datemonth: 'Gün ve takvim', yeardots: 'Yılın günleri', countdown: 'Geri sayım', dayring: 'Günün geçeni',
      now: 'Hava', days: 'Birkaç günlük hava', plainweather: 'Yalın hava', rings: 'Bilgisayar halkaları', meters: 'Bilgisayar çubukları', terminal: 'Komut satırı', battery: 'Pil',
      cover: 'Albüm kapağı', player: 'Çalan şarkı', todo: 'Bugünün işleri', todolist: 'Yapılacaklar', moonphase: 'Ayın evresi', moonnight: 'Ay ve saat',
      hello: 'Selam', press: 'Gazete', note: 'Not', morning: 'Sabah panosu',
      'c-volume': 'Ses', 'c-play': 'Müzik', 'c-dark': 'Karanlık mod', 'c-awake': 'Uyumasın', 'c-noise': 'Kahverengi gürültü', 'c-focus': 'Odak', 'c-timer': 'Zamanlayıcı', 'c-wifi': 'Wi‑Fi', 'c-bluetooth': 'Bluetooth', 'c-nightlight': 'Gece ışığı', 'c-display': 'Ekran ayarları',
      'c-lock': 'Kilitle', 'c-screenoff': 'Ekranı kapat', 'c-desktop': 'Masaüstünü göster', 'c-tasks': 'Görev görünümü', 'c-shot': 'Ekran görüntüsü', 'c-film': 'Ekran kaydı', 'c-words': 'Ekrandaki yazıyı al', 'c-colour': 'Renk seç',
    } as Record<string, string>,
    on: { newyear: 'Yılbaşı', note: 'Bugün tek bir şeyi iyi yap.', istanbul: 'İstanbul', london: 'Londra', tokyo: 'Tokyo' } as Record<string, string>,
  },
  en: {
    hello: ['Good night', 'Good morning', 'Good afternoon', 'Good evening'], half: ['AM', 'PM'],
    nothing: 'Nothing is playing', noTasks: 'Nothing to do', noWeather: 'No weather right now', noBattery: 'No battery',
    isOn: 'On', isOff: 'Off', open: 'Open settings', muted: 'Muted', till: (t: string) => `Until ${t}`, mins: (n: number) => `${n} minutes`, remove: 'Remove',
    prev: 'Previous', play: 'Play or pause', next: 'Next', done: (t: string) => `${t}: done`,
    names: {
      dial: 'Clock with hands', digits: 'Time and day', bigtime: 'Large time', stack: 'Stacked', seconds: 'Ring of seconds', lcdclock: 'Digital watch', world: 'World clocks',
      today: 'Today', month: 'Calendar', datemonth: 'Day and calendar', yeardots: 'Days of the year', countdown: 'Countdown', dayring: 'Day so far',
      now: 'Weather', days: 'Weather for days', plainweather: 'Plain weather', rings: 'Computer rings', meters: 'Computer bars', terminal: 'Command line', battery: 'Battery',
      cover: 'Album cover', player: 'Now playing', todo: 'Tasks for today', todolist: 'To do', moonphase: 'Moon phase', moonnight: 'Moon and time',
      hello: 'Hello', press: 'Newspaper', note: 'Note', morning: 'Morning board',
      'c-volume': 'Sound', 'c-play': 'Music', 'c-dark': 'Dark mode', 'c-awake': 'Stay awake', 'c-noise': 'Brown noise', 'c-focus': 'Focus', 'c-timer': 'Timer', 'c-wifi': 'Wi‑Fi', 'c-bluetooth': 'Bluetooth', 'c-nightlight': 'Night light', 'c-display': 'Display settings',
      'c-lock': 'Lock', 'c-screenoff': 'Screen off', 'c-desktop': 'Show desktop', 'c-tasks': 'Task view', 'c-shot': 'Screenshot', 'c-film': 'Screen recording', 'c-words': 'Copy text on screen', 'c-colour': 'Pick a colour',
    } as Record<string, string>,
    on: { newyear: 'New Year', note: 'Do one thing well today.', istanbul: 'Istanbul', london: 'London', tokyo: 'Tokyo' } as Record<string, string>,
  },
};
