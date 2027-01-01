// The words of src/launcher/views/teach.tsx (Göster, öğrensin), in Turkish and English. Both languages need the same keys.

export const T = {
  tr: {
    title: 'Göster, öğrensin', back: 'Geri', show: 'Yeni iş göster', run: 'Yap', name: 'Adı', steps: (n: number) => `${n} adım`, without: (n: number) => `${n}. adımı çıkar`, del: 'Sil', sure: 'Silinsin mi?',
    say: (n: string) => `“${n}” demen ya da yazman da yeter.`, none: '“Yeni iş göster”e bas, işi bir kez yap, ✓ ile bitir. Sonra FoolMoon aynısını yapar.',
    note: 'Parolalar kaydedilmez, o adımda sen yazarsın. İş sürerken Esc durdurur.',
  },
  en: {
    title: 'Show Me Once', back: 'Back', show: 'Show a New Job', run: 'Do It', name: 'Name', steps: (n: number) => (n === 1 ? '1 step' : `${n} steps`), without: (n: number) => `Leave Out Step ${n}`, del: 'Delete', sure: 'Delete it?',
    say: (n: string) => `Saying or typing “${n}” does it too.`, none: 'Press “Show a New Job”, do it once and end with ✓. FoolMoon then does the same.',
    note: 'Passwords are not kept, you type them yourself. Esc stops a job that runs.',
  },
};
