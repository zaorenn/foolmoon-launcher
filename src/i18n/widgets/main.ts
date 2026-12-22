// The words on the widgets themselves (src/widgets), in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    hello: ['İyi geceler', 'Günaydın', 'İyi günler', 'İyi akşamlar'], half: ['ÖÖ', 'ÖS'],
    nothing: 'Şu an bir şey çalmıyor', noTasks: 'Yapılacak bir şey yok', noWeather: 'Hava alınamadı', noBattery: 'Pil yok',
    prev: 'Önceki', play: 'Çal ya da durdur', next: 'Sonraki', done: (t: string) => `${t}: bitti`,
    names: {
      dial: 'Akrepli saat', digits: 'Saat ve gün', bigtime: 'Büyük saat', stack: 'Üst üste', seconds: 'Saniye halkası', lcdclock: 'Dijital saat', world: 'Dünya saatleri',
      today: 'Bugün', month: 'Takvim', datemonth: 'Gün ve takvim', yeardots: 'Yılın günleri', countdown: 'Geri sayım', dayring: 'Günün geçeni',
      now: 'Hava', days: 'Birkaç günlük hava', plainweather: 'Yalın hava', rings: 'Bilgisayar halkaları', meters: 'Bilgisayar çubukları', terminal: 'Komut satırı', battery: 'Pil',
      cover: 'Albüm kapağı', player: 'Çalan şarkı', todo: 'Bugünün işleri', todolist: 'Yapılacaklar', moonphase: 'Ayın evresi', moonnight: 'Ay ve saat',
      hello: 'Selam', press: 'Gazete', note: 'Not', morning: 'Sabah panosu',
    } as Record<string, string>,
    on: { newyear: 'Yılbaşı', note: 'Bugün tek bir şeyi iyi yap.', istanbul: 'İstanbul', london: 'Londra', tokyo: 'Tokyo' } as Record<string, string>,
  },
  en: {
    hello: ['Good night', 'Good morning', 'Good afternoon', 'Good evening'], half: ['AM', 'PM'],
    nothing: 'Nothing is playing', noTasks: 'Nothing to do', noWeather: 'No weather right now', noBattery: 'No battery',
    prev: 'Previous', play: 'Play or pause', next: 'Next', done: (t: string) => `${t}: done`,
    names: {
      dial: 'Clock with hands', digits: 'Time and day', bigtime: 'Large time', stack: 'Stacked', seconds: 'Ring of seconds', lcdclock: 'Digital watch', world: 'World clocks',
      today: 'Today', month: 'Calendar', datemonth: 'Day and calendar', yeardots: 'Days of the year', countdown: 'Countdown', dayring: 'Day so far',
      now: 'Weather', days: 'Weather for days', plainweather: 'Plain weather', rings: 'Computer rings', meters: 'Computer bars', terminal: 'Command line', battery: 'Battery',
      cover: 'Album cover', player: 'Now playing', todo: 'Tasks for today', todolist: 'To do', moonphase: 'Moon phase', moonnight: 'Moon and time',
      hello: 'Hello', press: 'Newspaper', note: 'Note', morning: 'Morning board',
    } as Record<string, string>,
    on: { newyear: 'New Year', note: 'Do one thing well today.', istanbul: 'Istanbul', london: 'London', tokyo: 'Tokyo' } as Record<string, string>,
  },
};
