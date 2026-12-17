// The words of src/launcher/views/shots.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    chip: 'Ekran görüntüleri', ph: 'Görüntüdeki yazıya göre ara…', all: 'Tüm uygulamalar', today: 'Bugün', yesterday: 'Dün', latest: 'Az önce',
    paste: 'Yapıştır', copy: 'Panoya kopyala', edit: 'Üzerine çiz', words: 'Yazısını kopyala', pin: 'Ekrana iğnele', open: 'Aç', reveal: 'Klasörde göster',
    asGrid: 'Küçük resimlerle göster', asList: 'Liste olarak göster', take: 'Yeni görüntü al', del: 'Geri Dönüşüm Kutusu’na at', deleted: 'Geri Dönüşüm Kutusu’na atıldı',
    size: 'Boyut', weight: 'Dosya', name: 'Ad', reading: 'Görüntüdeki yazı okunuyor…', read: (n: number) => `${n} satır yazı kopyalandı`, noWords: 'Görüntüde yazı bulunamadı',
    loading: 'Yükleniyor…', none: (q: string) => `“${q}” geçen bir görüntü yok.`, empty: 'Henüz ekran görüntüsü yok. Win+Shift+S ile bir tane al.', items: (n: number) => `${n} görüntü`,
    unreadable: 'Bu resim açılamadı.',
  },
  en: {
    chip: 'Screenshots', ph: 'Search by the words on them…', all: 'All Apps', today: 'Today', yesterday: 'Yesterday', latest: 'Just Now',
    paste: 'Paste', copy: 'Copy to Clipboard', edit: 'Draw on It', words: 'Copy Its Text', pin: 'Pin to the Screen', open: 'Open', reveal: 'Show in Folder',
    asGrid: 'Show as Grid', asList: 'Show as List', take: 'Take a New One', del: 'Move to Recycle Bin', deleted: 'Moved to the Recycle Bin',
    size: 'Size', weight: 'File', name: 'Name', reading: 'Reading the text on it…', read: (n: number) => `${n} line${n === 1 ? '' : 's'} of text copied`, noWords: 'No text found on it',
    loading: 'Loading…', none: (q: string) => `No screenshot with “${q}” on it.`, empty: 'No screenshots yet. Take one with Win+Shift+S.', items: (n: number) => `${n} screenshot${n === 1 ? '' : 's'}`,
    unreadable: 'This picture couldn’t be opened.',
  },
};
