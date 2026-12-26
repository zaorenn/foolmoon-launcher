// The words of src/settings/startlab.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    hint: 'Kenarları, köşeyi ve ortadaki noktayı çek. Panellerin parçalarına bas: takvim, kapak, kaydırıcı.',
    cols: 'Bir sıradaki uygulama', colsSay: (n: number) => `Sırada ${n} uygulama`, height: 'Menünün boyu', icons: 'Simgelerin boyu', corner: 'Köşe yuvarlaklığı',
    tray: 'Tepside bir sıradaki simge', traySay: (n: number) => `Tepside ${n} simge yan yana`,
    band: 'Karşılama', names: 'Adlar', plates: 'Uygulamalar kartta', recs: 'Önerilenler', headings: 'Başlıklar',
    cards: 'Bölümler kartta', edge: 'Renkli çerçeve', thick: 'Kalın kaydırıcı', cover: 'Büyük kapak', calDense: 'Sıkı takvim', calBar: 'Renkli gün şeridi',
    layout: 'Düzen', layouts: ['Sabitlenenler', 'Liste solda', 'Liste sağda', 'Yalnız liste', 'Hepsi kutu'],
    folders: 'Klasörlerim', placesOf: ['Yok', 'Küçük düğmeler', 'Sütun'], form: 'Biçim', forms: ['Yumuşak', 'Kare', 'Yuvarlak'],
    pinned: 'Sabitlenenler', recent: 'Önerilenler', all: 'Tüm uygulamalar', search: 'Ara', notes: 'Bildirimler', song: 'Gece Yolu', artist: 'Ay Orkestrası',
    noteOf: [['Deniz', 'Akşam sekizde sizin orada mıyız?'], ['İndirme bitti', 'tasarim.zip, 84 MB'], ['Takvim', 'Toplantı 15 dakika sonra']],
    places: ['Belgeler', 'İndirilenler', 'Resimler', 'Müzik', 'Videolar', 'Masaüstü'],
    morning: 'Günaydın', day: 'İyi günler', evening: 'İyi akşamlar', night: 'İyi geceler',
    apps: ['Dosyalar', 'Tarayıcı', 'Çizim', 'Terminal', 'Sistem', 'Resimler', 'Müzik', 'Sohbet', 'Saat', 'Arşiv', 'İndirilen', 'Ayarlar'],
  },
  en: {
    hint: 'Pull the sides, the corner and the dot in the middle. Press the parts of the panels: calendar, cover, slider.',
    cols: 'Apps in a row', colsSay: (n: number) => `${n} apps in a row`, height: 'Menu height', icons: 'Icon size', corner: 'Corner roundness',
    tray: 'Tray icons in a row', traySay: (n: number) => `${n} tray icons in a row`,
    band: 'Greeting', names: 'Names', plates: 'Apps on cards', recs: 'Recommended', headings: 'Headings',
    cards: 'Sections on cards', edge: 'Colored frame', thick: 'Thick sliders', cover: 'Big cover', calDense: 'Close calendar', calBar: 'Colored weekday bar',
    layout: 'Layout', layouts: ['Pinned', 'List on the left', 'List on the right', 'Only the list', 'All as tiles'],
    folders: 'My folders', placesOf: ['None', 'Small buttons', 'Column'], form: 'Shape', forms: ['Soft', 'Square', 'Round'],
    pinned: 'Pinned', recent: 'Recommended', all: 'All apps', search: 'Search', notes: 'Notifications', song: 'Night Road', artist: 'Moon Orchestra',
    noteOf: [['Deniz', 'Are we at yours at eight tonight?'], ['Download finished', 'design.zip, 84 MB'], ['Calendar', 'Meeting in 15 minutes']],
    places: ['Documents', 'Downloads', 'Pictures', 'Music', 'Videos', 'Desktop'],
    morning: 'Good morning', day: 'Good afternoon', evening: 'Good evening', night: 'Good night',
    apps: ['Files', 'Browser', 'Drawing', 'Terminal', 'System', 'Pictures', 'Music', 'Chat', 'Clock', 'Archive', 'Downloads', 'Settings'],
  },
};
