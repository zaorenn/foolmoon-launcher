// The words of src/launcher/views/time.tsx (Ortak zaman çizelgesi), in Turkish and English. Both languages need the same keys.

export const T = {
  tr: {
    title: 'Zaman çizelgesi', back: 'Geri', ph: 'Süz: sayfa, komut, dosya…', today: 'Bugün', yesterday: 'Dün',
    none: 'Bu gün için kayıt yok.', noneOff: 'Zaman çizelgesi kapalı: uygulamalar ne yaptığını not etmiyor.',
    keep: 'Kayıt açık', kept: 'Kayıt kapalı', keepTip: 'Yalnız bu bilgisayarda tutulur. Kapatınca kayıtlar silinir.',
    kind: { page: 'Sayfa', command: 'Komut', folder: 'Klasör', note: 'Not', download: 'İndirilen' } as Record<string, string>,
    copy: 'Kopyala', gone: 'Artık açılamıyor', copied: 'Kopyalandı',
  },
  en: {
    title: 'Timeline', back: 'Back', ph: 'Filter: page, command, file…', today: 'Today', yesterday: 'Yesterday',
    none: 'Nothing was kept for this day.', noneOff: 'The timeline is off: the apps note nothing they do.',
    keep: 'Keeping', kept: 'Not keeping', keepTip: 'Kept on this PC only. Turning it off deletes what was kept.',
    kind: { page: 'Page', command: 'Command', folder: 'Folder', note: 'Note', download: 'Downloaded' } as Record<string, string>,
    copy: 'Copy', gone: 'Can no longer be opened', copied: 'Copied',
  },
};
