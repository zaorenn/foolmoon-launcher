// The words of src/launcher/views/clipboard.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    chip: 'Pano geçmişi', ph: 'Panoda ara…', all: 'Tümü', text: 'Metin', link: 'Bağlantı', code: 'Kod', color: 'Renk', image: 'Görsel', files: 'Dosya', pinned: 'Sabitlenenler',
    today: 'Bugün', yesterday: 'Dün', older: 'Daha eski', paste: 'Yapıştır', copy: 'Panoya kopyala', pin: 'Sabitle', unpin: 'Sabitlemeyi kaldır', del: 'Sil', clear: 'Sabitlenmeyenlerin hepsini sil',
    again: 'Tümünü silmek için tekrar bas', openLink: 'Bağlantıyı aç', openFile: 'Dosyayı aç', reveal: 'Klasörde göster', source: 'Kaynak', type: 'Tür', chars: 'Karakter', words: 'Kelime', copied: 'Kopyalanma', time: 'Zaman',
    size: 'Boyut', empty: 'Pano geçmişi boş. Bir şey kopyaladığında burada görünür.', items: (n: number) => `${n} öğe`, count: (n: number) => `${n} kez`,
    pause: 'Geçmişi 15 dakika duraklat', resume: 'Geçmişi sürdür', paused: (t: string) => `Duraklatıldı · ${t} itibarıyla yeniden kaydeder`,
    diff: 'Bununla karşılaştır', diffEnd: 'Karşılaştırmayı bitir', diffNow: 'Öbür metni seç: farkı yanda görünür', diffSame: 'İki metin aynı.',
    ocr: 'Metni çıkar (OCR)', reading: 'Görseldeki metin okunuyor…', read: (n: number) => `${n} satır metin panoya kopyalandı`, noText: 'Görselde metin bulunamadı',
    none: (q: string) => `“${q}” geçen bir kayıt yok.`, noneKind: 'Bu türde bir kayıt yok.',
    busy: 'Pano başka bir uygulamada açık. Birazdan yeniden dene.', gone: 'Bu kayıt artık geçmişte yok.', notSaved: 'Değişiklik kaydedilemedi.',
  },
  en: {
    chip: 'Clipboard History', ph: 'Search clipboard…', all: 'All', text: 'Text', link: 'Link', code: 'Code', color: 'Color', image: 'Image', files: 'File', pinned: 'Pinned',
    today: 'Today', yesterday: 'Yesterday', older: 'Older', paste: 'Paste', copy: 'Copy to Clipboard', pin: 'Pin', unpin: 'Unpin', del: 'Delete', clear: 'Delete All Unpinned',
    again: 'Press again to delete all', openLink: 'Open Link', openFile: 'Open File', reveal: 'Show in Folder', source: 'Source', type: 'Type', chars: 'Characters', words: 'Words', copied: 'Copied', time: 'Time',
    size: 'Size', empty: 'Clipboard history is empty. Copy something and it shows up here.', items: (n: number) => `${n} item${n === 1 ? '' : 's'}`, count: (n: number) => `${n}×`,
    pause: 'Pause History for 15 Minutes', resume: 'Resume History', paused: (t: string) => `Paused until ${t}`,
    diff: 'Compare with This', diffEnd: 'End the Comparison', diffNow: 'Pick the other text: what differs shows beside it', diffSame: 'The two texts are the same.',
    ocr: 'Extract Text (OCR)', reading: 'Reading the text in the image…', read: (n: number) => `${n} line${n === 1 ? '' : 's'} of text copied`, noText: 'No text found in the image',
    none: (q: string) => `Nothing copied matches “${q}”.`, noneKind: 'Nothing of this kind has been copied.',
    busy: 'Another app has the clipboard open. Try again in a moment.', gone: 'This entry is no longer in the history.', notSaved: 'The change could not be saved.',
  },
};
