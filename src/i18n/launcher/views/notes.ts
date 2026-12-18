// The words of src/launcher/views/notes.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    notes: 'Notlar', todo: 'Yapılacaklar', back: 'Geri', phNotes: 'Notlarda ara ya da yeni not yaz…', phTodo: 'Yeni görev ekle…',
    newNote: 'Yeni not', add: 'Ekle', open: 'Düzenle', done: 'Tamamla', undo: 'Geri al', del: 'Sil', again: 'Silmek için tekrar bas', pin: 'Sabitle', unpin: 'Sabitlemeyi kaldır',
    empty: 'Henüz not yok. Yaz ve ↵ ile kaydet, ya da Moon’a “not al …” de.', emptyTodo: 'Liste boş. Bir görev yaz ve ↵, ya da Moon’a “yapılacaklara … ekle” de.',
    finished: 'Tamamlanan', open_: 'Açık', words: (n: number) => `${n} kelime`, edited: 'Düzenlendi', clear: 'Tamamlananları temizle', untitled: 'Boş not',
    today: 'Bugün', tomorrow: 'Yarın', overdue: 'Gecikti', count: (a: number, b: number) => `${a} açık · ${b} tamamlandı`, ncount: (n: number) => `${n} not`, pinned: 'Sabit',
    mnTitle: 'Notların MoonNotes’ta', mnText: 'Launcher’da “not …” yazdığın ya da Moon’a söylediğin her not MoonNotes’taki Gelen kutusu’na eklenir; aradığında burada da çıkar.', mnOpen: 'MoonNotes’u aç', mnMove: (n: number) => `Buradaki ${n} notu taşı`, mnMoved: (n: number) => (n ? `${n} not MoonNotes’a taşındı` : 'Taşınamadı: MoonNotes yanıt vermedi'),
  },
  en: {
    notes: 'Notes', todo: 'To-do', back: 'Back', phNotes: 'Search notes or type a new one…', phTodo: 'Add a task…',
    newNote: 'New Note', add: 'Add', open: 'Edit', done: 'Complete', undo: 'Undo', del: 'Delete', again: 'Press again to delete', pin: 'Pin', unpin: 'Unpin',
    empty: 'No notes yet. Type and press ↵ to save one, or tell Moon “take a note …”.', emptyTodo: 'Nothing to do. Type a task and press ↵, or tell Moon “add … to my to-do list”.',
    finished: 'Completed', open_: 'Open', words: (n: number) => `${n} words`, edited: 'Edited', clear: 'Clear Completed', untitled: 'Empty note',
    today: 'Today', tomorrow: 'Tomorrow', overdue: 'Overdue', count: (a: number, b: number) => `${a} open · ${b} done`, ncount: (n: number) => `${n} notes`, pinned: 'Pinned',
    mnTitle: 'Your notes are in MoonNotes', mnText: 'Every note you type here as “note …” or tell Moon lands in the Inbox in MoonNotes, and your searches find it here too.', mnOpen: 'Open MoonNotes', mnMove: (n: number) => `Move the ${n} Notes Here`, mnMoved: (n: number) => (n ? `${n} notes moved to MoonNotes` : 'Could not move them: MoonNotes did not answer'),
  },
};
