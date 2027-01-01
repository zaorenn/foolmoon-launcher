// The words of src/launcher/views/tidy.tsx (İndirilenleri düzenle), in Turkish and English. Both languages need the same keys.

export const T = {
  tr: {
    title: 'İndirilenleri düzenle', back: 'Geri', looking: 'Klasöre bakılıyor…', none: 'İndirilenler zaten düzenli.', go: (n: number) => `${n} dosyayı yerleştir`, working: 'Yerleştiriliyor…',
    done: (n: number, left: number) => `${n} dosya yerini buldu${left ? `, ${left} dosya açık olduğu için kaldı` : ''}.`, undo: 'Geri al', files: (n: number) => `${n} dosya`, more: (n: number) => `ve ${n} dosya daha`,
    note: 'Dosyalar İndirilenler içindeki klasörlere gider. Yeni inenler ve tanınmayan türler yerinde kalır.',
  },
  en: {
    title: 'Tidy Downloads', back: 'Back', looking: 'Looking at the folder…', none: 'Downloads is in order already.', go: (n: number) => (n === 1 ? 'Put 1 File Away' : `Put ${n} Files Away`), working: 'Putting them away…',
    done: (n: number, left: number) => `${n} ${n === 1 ? 'file' : 'files'} put away${left ? `, ${left} left because a program has ${left === 1 ? 'it' : 'them'} open` : ''}.`, undo: 'Undo', files: (n: number) => (n === 1 ? '1 file' : `${n} files`), more: (n: number) => `and ${n} more`,
    note: 'Files go to folders inside Downloads. What has just come and kinds that are not known stay where they are.',
  },
};
