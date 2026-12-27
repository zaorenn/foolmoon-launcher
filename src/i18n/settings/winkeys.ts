// The words of src/settings/winkeys.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    title: 'Windows kısayollarının yerine', lead: 'Bu tuşlara Windows yerine FoolMoon yanıt verir. Kapattığın tuş Windows’a geri döner; klavye izleme kapalıyken hepsi Windows’undur.',
    what: { start: 'Windows’un Başlat menüsü ve araması hiç açılmaz, yerine FoolMoon’unki gelir. FoolMoon kapanınca ya da çökünce Windows’unki geri döner', hold: 'Biraz basılı tut: MoonFiles’ın Başlat menüsü (kısa basış launcher’ı açar)', snap: 'Ekrandan bir bölge ya da pencere al', print: 'Print Screen ile aynısı', full: 'Tüm ekranı hemen al', words: 'Ekrandaki yazıyı seçip kopyala', color: 'Ekrandan renk al', film: 'Ekranı kaydet, ikinci basışta durdur', draw: 'Canlı ekranın üstüne çiz: kalem, ok, kutu, ışık', clip: 'Pano geçmişini aç', emoji: 'Emoji ara', files: 'MoonFiles’ı aç' },
    card: 'Görüntü alınca kart göster', cardSub: 'Sağ altta birkaç saniye durur: üzerine çiz, yazısını kopyala, ekrana iğnele ya da bir uygulamaya sürükle.',
    replay: 'Son 5 dakikayı hazır tut', replaySub: 'Ana ekran ve bilgisayarın sesi bu bilgisayarda dönüp duran bir kayıtta tutulur, eskisi silinir. “Son 30 saniyeyi kaydet” deyince video olur. Açıkken çentikte görünür, en çok 1 GB yer tutar; ekranda parola gibi gizli şeyler varsa onlar da içindedir.', luna: 'Luna’da',
    keep: 'Görüntüleri sakla', keepSub: 'Windows’un Ekran Görüntüleri klasörüne PNG olarak yazılır. Kapalıysa yalnızca panoya kopyalanır.',
  },
  en: {
    title: 'In Place of Windows’ Shortcuts', lead: 'FoolMoon answers these instead of Windows. One you switch off goes back to Windows; with the keyboard hook off, all of them do.',
    what: { start: 'Windows’ own Start and search never open; FoolMoon’s come instead. Windows’ are back as soon as FoolMoon closes or crashes', hold: 'Hold for a moment: MoonFiles’ Start menu (a short press opens the launcher)', snap: 'Take a part of the screen or a window', print: 'The same with Print Screen', full: 'Take the whole screen at once', words: 'Select and copy text on the screen', color: 'Pick a color from the screen', film: 'Record the screen; press again to stop', draw: 'Draw over the live screen: pen, arrow, box, light', clip: 'Open the clipboard history', emoji: 'Search emoji', files: 'Open MoonFiles' },
    card: 'Show a card after a capture', cardSub: 'It stays at the bottom right for a few seconds: draw on it, copy its text, pin it to the screen or drag it into an app.',
    replay: 'Hold the last 5 minutes ready', replaySub: 'Your main screen and the PC’s sound go round in a recording on this PC, and the oldest is deleted. Say “save the last 30 seconds” and it becomes a video. While it is on the notch shows it, and it takes up to 1 GB; anything private on the screen, such as a password, is in it too.', luna: 'With Luna',
    keep: 'Keep the pictures', keepSub: 'They are saved as PNG in Windows’ Screenshots folder. When off, a capture is only copied.',
  },
};
