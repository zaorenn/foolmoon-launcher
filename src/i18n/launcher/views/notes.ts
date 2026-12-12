// The words of src/launcher/views/notes.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    notes: 'Notlar', todo: 'Yapılacaklar', back: 'Geri', phNotes: 'Notlarda ara ya da yeni not yaz…', phTodo: 'Yeni görev ekle…',
    newNote: 'Yeni not', add: 'Ekle', open: 'Düzenle', done: 'Tamamla', undo: 'Geri al', del: 'Sil', again: 'Silmek için tekrar bas', pin: 'Sabitle', unpin: 'Sabitlemeyi kaldır',
    empty: 'Henüz not yok. Yaz ve ↵ ile kaydet, ya da Moon’a “not al …” de.', emptyTodo: 'Liste boş. Bir görev yaz ve ↵, ya da Moon’a “yapılacaklara … ekle” de.',
    finished: 'Tamamlanan', open_: 'Açık', words: (n: number) => `${n} kelime`, edited: 'Düzenlendi', clear: 'Tamamlananları temizle', untitled: 'Boş not',
    today: 'Bugün', tomorrow: 'Yarın', overdue: 'Gecikti', count: (a: number, b: number) => `${a} açık · ${b} tamamlandı`, ncount: (n: number) => `${n} not`, pinned: 'Sabit',
  },
  en: {
    notes: 'Notes', todo: 'To-do', back: 'Back', phNotes: 'Search notes or type a new one…', phTodo: 'Add a task…',
    newNote: 'New Note', add: 'Add', open: 'Edit', done: 'Complete', undo: 'Undo', del: 'Delete', again: 'Press again to delete', pin: 'Pin', unpin: 'Unpin',
    empty: 'No notes yet. Type and press ↵ to save one, or tell Moon “take a note …”.', emptyTodo: 'Nothing to do. Type a task and press ↵, or tell Moon “add … to my to-do list”.',
    finished: 'Completed', open_: 'Open', words: (n: number) => `${n} words`, edited: 'Edited', clear: 'Clear Completed', untitled: 'Empty note',
    today: 'Today', tomorrow: 'Tomorrow', overdue: 'Overdue', count: (a: number, b: number) => `${a} open · ${b} done`, ncount: (n: number) => `${n} notes`, pinned: 'Pinned',
  },
};
