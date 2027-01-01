// The words of src/launcher/views/meet.tsx (Kayıtlar), in Turkish and English. Both languages need the same keys.

export const T = {
  tr: {
    title: 'Kayıtlar', back: 'Geri', ph: 'Kayıtlarda ara ya da sor…', start: 'Kaydı başlat', stop: 'Kaydı bitir', writing: (p: number) => `Yazıya dökülüyor %${p}`,
    none: 'Henüz kayıt yok.', noneSub: 'Toplantını, dersini ya da görüşmeni kaydet. Bitince kim ne dedi, kişi kişi yazılır. Ses bu bilgisayardan çıkmaz.', ask: 'Karşındakilere kaydettiğini söylemeyi unutma.',
    noHit: 'Bunu söyleyen bir kayıt yok.', askHow: 'Konuşulanların içinde aramak için Enter’a bas. “Salı günü saat 3’te ne konuştuk?” da olur.', tell: 'Kısaca anlat', telling: 'Okunuyor…', near: 'O saatte bir şey konuşulmamış. O günün kalanı:', people: (n: number) => `${n} kişi`, who: (n: number) => `Konuşmacı ${n}`, nameIt: 'Adını yaz', sameName: 'İki kişiye aynı adı verirsen tek kişi olurlar.',
    sum: 'Özetle', summing: 'Özetleniyor…', copy: 'Kopyala', copied: 'Kopyalandı', play: 'Dinle', note: 'Nota ekle', noted: 'Nota eklendi', del: 'Sil', delAgain: 'Silmek için tekrar bas',
    untitled: 'Adsız kayıt', noWords: 'Whisper kurulu değil, o yüzden yalnız kimin ne zaman konuştuğu var. Ayarlar ▸ Bileşenler’den kurabilirsin.', silent: 'Bu kayıtta konuşma duyulmadı.',
  },
  en: {
    title: 'Recordings', back: 'Back', ph: 'Search the recordings, or ask…', start: 'Start Recording', stop: 'End Recording', writing: (p: number) => `Writing it down ${p}%`,
    none: 'No recordings yet.', noneSub: 'Record a meeting, a lesson or a talk. When it ends, who said what is written down person by person. The sound never leaves this PC.', ask: 'Remember to tell the others that you are recording.',
    noHit: 'No recording says that.', askHow: 'Press Enter to look inside what was said. “What did we talk about on Tuesday at 3?” works too.', tell: 'Tell me briefly', telling: 'Reading…', near: 'Nothing was said at that hour. The rest of that day:', people: (n: number) => `${n} ${n === 1 ? 'person' : 'people'}`, who: (n: number) => `Speaker ${n}`, nameIt: 'Type a name', sameName: 'Two people given the same name become one.',
    sum: 'Summarize', summing: 'Summarizing…', copy: 'Copy', copied: 'Copied', play: 'Listen', note: 'Add to Notes', noted: 'Added to notes', del: 'Delete', delAgain: 'Press again to delete',
    untitled: 'Untitled recording', noWords: 'Whisper is not installed, so there is only who spoke when. You can install it in Settings ▸ Components.', silent: 'No speech was heard in this recording.',
  },
};
