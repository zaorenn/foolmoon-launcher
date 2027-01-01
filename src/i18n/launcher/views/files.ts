// The words of src/launcher/views/files.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    chip: 'Dosya ara', sticky: 'Not yapıştır', inVideo: 'Videonun içinde ara', ph: 'Dosya adı ya da içinde geçen bir söz…', byName: 'Adında geçenler', inside: 'İçinde geçenler', open: 'Aç', reveal: 'Klasörde göster', copyPath: 'Yolu kopyala', copyFile: 'Dosyayı kopyala', copyName: 'Adı kopyala',
    trash: 'Geri dönüşüm kutusuna taşı', again: 'Taşımak için tekrar bas', notMoved: (n: string) => `${n} taşınamadı: açık ya da korumalı olabilir`, reindex: 'Dizini yenile', where: 'Konum', size: 'Boyut', modified: 'Değiştirilme', kind: 'Tür', folder: 'Klasör', file: 'Dosya',
    indexing: (n: number) => `Dizinleniyor… şimdiye kadar ${n.toLocaleString('tr-TR')} dosya`, ready: (n: number) => `${n.toLocaleString('tr-TR')} dosya dizinde`, hint: 'Aramak için yazmaya başla.',
    none: (q: string) => `“${q}” ile eşleşen dosya yok.`, notYet: (q: string) => `“${q}” henüz bulunamadı. Dizinleme bitince arama kendiliğinden yenilenir.`,
    whole: 'Tüm bilgisayarda · Everything', getAll: 'Tüm bilgisayarda ara', getAllTip: 'Everything’i (voidtools, ücretsiz) kurar; her diskteki her dosya anında bulunur. Windows önce izin ister.', installing: 'Everything kuruluyor… Windows izin isteyebilir', loading: 'Everything dizinini yüklüyor…', installed: 'Everything hazır: artık tüm bilgisayarda arıyor',
  },
  en: {
    chip: 'Search Files', sticky: 'Stick a Note', inVideo: 'Search Inside the Video', ph: 'A file’s name, or words it says…', byName: 'By name', inside: 'Says it inside', open: 'Open', reveal: 'Show in Folder', copyPath: 'Copy Path', copyFile: 'Copy File', copyName: 'Copy Name',
    trash: 'Move to Recycle Bin', again: 'Press again to move', notMoved: (n: string) => `Couldn’t move ${n}: it may be open or protected`, reindex: 'Rebuild Index', where: 'Where', size: 'Size', modified: 'Modified', kind: 'Kind', folder: 'Folder', file: 'File',
    indexing: (n: number) => `Indexing… ${n.toLocaleString('en-US')} files so far`, ready: (n: number) => `${n.toLocaleString('en-US')} files indexed`, hint: 'Start typing to search.',
    none: (q: string) => `No files match “${q}”.`, notYet: (q: string) => `Nothing for “${q}” yet. The search runs again when indexing finishes.`,
    whole: 'Whole PC · Everything', getAll: 'Search the whole PC', getAllTip: 'Installs Everything (voidtools, free); every file on every drive is found at once. Windows asks for permission first.', installing: 'Installing Everything… Windows may ask for permission', loading: 'Everything is loading its index…', installed: 'Everything is ready: searches now cover the whole PC',
  },
};
