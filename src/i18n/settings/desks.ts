// The words of src/settings/desks.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    title: 'Masalar', lead: 'Açık pencereleri yerleri, sekmeleri, dosyaları ve notunla birlikte sakla, tek tuşla kaldığın yerden sürdür. “İş masasını aç” ya da “ödevime dön” demen de yeter. MoonBrowser’ın bütün sekmeleri, diğer tarayıcıların açık duran sekmesi saklanır; gizli pencereler saklanmaz.',
    inside: (t: number, f: number) => [t && `${t} sekme`, f && `${f} dosya ya da klasör`].filter(Boolean).join(', '), note: 'Kaldığın yer', notePh: 'Masa açılınca göreceğin not: “3. sorudayım, kaynakça eksik”', opens: 'İçinde açılanlar', forget: (n: string) => `Çıkar: ${n}`,
    now: 'Şu an', name: 'Masanın adı', ph: 'İş, Oyun, Ders…', save: 'Kaydet', open: 'Kur', back: 'Önceki düzene dön', edit: 'Düzenle', done: 'Bitti',
    renew: 'Şu anki düzenle değiştir', renewSure: 'Değişsin mi?', del: 'Sil', delSure: 'Silinsin mi?', n: (n: number) => `${n} pencere`, none: 'Açık bir pencere yok',
    start: 'Windows açılınca kur', others: 'Diğer pencereler açık kalsın', othersSub: 'Kapalıyken masada olmayanlar simge durumuna iner, kapanmaz.',
    how: 'Pencereleri sürükle. Yana bırakınca yarım, köşeye bırakınca çeyrek, üste bırakınca tam ekran olur. Köşesinden boyutlandır, ekrandan dışarı atınca masadan çıkar.',
    feel: 'Masayla birlikte değişsin', feelSub: 'Pencerelerle birlikte ses, ışık, odak ve görünüm de ayarlanır. “Önceki düzene dön” sesi, ışığı ve görünümü de geri getirir.', volume: 'Ses düzeyi', light: 'Windows teması', asIs: 'Kalsın', pale: 'Açık', dark: 'Koyu', focus: 'Odak oturumu', no: 'Yok', min: (n: number) => `${n} dk`, look: 'FoolMoon görünümü', lookSub: 'Tema, pencere malzemesi ve çentik', lookAdd: 'Şu ankini ekle', lookAgain: 'Şu ankiyle değiştir', lookOff: 'Kaldır',
    seat: (n: string) => `${n}: ok tuşlarıyla taşı, Shift ile boyutlandır, Delete ile çıkar`, key: 'Kısayol ver',
  },
  en: {
    title: 'Desks', lead: 'Keep the open windows with their places, tabs, files and a note, and go on where you were at a press. Saying “open my work desk” or “back to my homework” does it too. All of MoonBrowser’s tabs are kept and the open tab of other browsers; private windows are not.',
    inside: (t: number, f: number) => [t && `${t} tab${t === 1 ? '' : 's'}`, f && `${f} file${f === 1 ? '' : 's'} or folder${f === 1 ? '' : 's'}`].filter(Boolean).join(', '), note: 'Where you were', notePh: 'The note you see when the desk opens: “on question 3, sources missing”', opens: 'What opens in it', forget: (n: string) => `Leave Out ${n}`,
    now: 'Right now', name: 'Name of the desk', ph: 'Work, Game, Study…', save: 'Save', open: 'Set up', back: 'Back to how it was', edit: 'Edit', done: 'Done',
    renew: 'Replace with the windows as they are', renewSure: 'Replace it?', del: 'Delete', delSure: 'Delete it?', n: (n: number) => `${n} window${n === 1 ? '' : 's'}`, none: 'No window is open',
    start: 'Set up when Windows starts', others: 'Other windows stay up', othersSub: 'While this is off, windows that are not on the desk are minimised, not closed.',
    how: 'Drag the windows. Let go at a side for half the screen, in a corner for a quarter, at the top for all of it. Size one by its corner; thrown off the screen it leaves the desk.',
    feel: 'Changes along with the desk', feelSub: 'The sound, the light, focus and the look are set with the windows. “Back to how it was” brings back the sound, the light and the look too.', volume: 'Volume', light: 'Windows theme', asIs: 'As it is', pale: 'Light', dark: 'Dark', focus: 'Focus session', no: 'None', min: (n: number) => `${n} min`, look: 'FoolMoon’s look', lookSub: 'Theme, window material and notch', lookAdd: 'Add the present one', lookAgain: 'Replace with the present one', lookOff: 'Remove',
    seat: (n: string) => `${n}: move with the arrow keys, size with Shift, take off with Delete`, key: 'Give it a shortcut',
  },
};
