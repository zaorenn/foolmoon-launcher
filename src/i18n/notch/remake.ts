// The words of src/notch/remake.tsx and src/notch/found.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    look: 'Görünüm', widget: 'Widget', tryIt: 'Dene',
    head: (n: number) => (n > 1 ? 'Hepsini dönüştür' : 'Dönüştür'), only: 'Bunu dönüştür', all: 'Vazgeç, hepsi', stop: 'Durdur',
    way: { jpg: 'JPG', png: 'PNG', pdf: 'PDF', small: 'Küçült', gif: 'GIF', mp4: 'MP4', mp3: 'MP3', m4a: 'M4A', wav: 'WAV', flac: 'FLAC' } as Record<string, string>,
    tip: { jpg: 'JPG resim olarak', png: 'PNG resim olarak', pdf: 'Resimler tek bir PDF’te, her biri bir sayfa', small: 'Aynısı, göndermesi kolay boyda', gif: 'İlk yarım dakikası, sessiz ve kendi kendine oynayan', mp4: 'Her yerde açılan MP4', mp3: 'Yalnızca sesi, MP3', m4a: 'M4A ses', wav: 'WAV ses', flac: 'FLAC ses' } as Record<string, string>,
    making: (w: string) => `${w} hazırlanıyor…`, made: (n: number) => (n > 1 ? `${n} dosya hazır, rafta` : 'Hazır, rafta'),
  },
  en: {
    look: 'Look', widget: 'Widget', tryIt: 'Try It',
    head: (n: number) => (n > 1 ? 'Convert all' : 'Convert'), only: 'Convert this one', all: 'Never mind, all of them', stop: 'Stop',
    way: { jpg: 'JPG', png: 'PNG', pdf: 'PDF', small: 'Smaller', gif: 'GIF', mp4: 'MP4', mp3: 'MP3', m4a: 'M4A', wav: 'WAV', flac: 'FLAC' } as Record<string, string>,
    tip: { jpg: 'As a JPG picture', png: 'As a PNG picture', pdf: 'The pictures in one PDF, a page each', small: 'The same, easy to send', gif: 'The first half minute, silent, playing by itself', mp4: 'As MP4, which opens everywhere', mp3: 'Only the sound, as MP3', m4a: 'As M4A sound', wav: 'As WAV sound', flac: 'As FLAC sound' } as Record<string, string>,
    making: (w: string) => `Making ${w}…`, made: (n: number) => (n > 1 ? `${n} files ready, on the shelf` : 'Ready, on the shelf'),
  },
};
