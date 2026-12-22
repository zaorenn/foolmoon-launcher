// The words of src/mark/main.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    tools: 'Araçlar', arrow: 'Ok', box: 'Kutu', pen: 'Kalem', text: 'Yazı', hide: 'Gizle', crop: 'Kırp', ink: 'Renk ve kalınlık',
    red: 'Kırmızı', black: 'Siyah', white: 'Beyaz', sizes: ['İnce', 'Orta', 'Kalın'], undo: 'Geri al', redo: 'Yinele',
    save: 'Kaydet ve kopyala', saved: 'Kaydedildi ve kopyalandı', failed: 'Resim kaydedilemedi.', picture: 'Ekran görüntüsü',
    hush: 'Gizli bilgileri kapat', hushTip: 'Parola, kart, IBAN, kimlik no, telefon, e-posta ve anahtarları bulup kapatır', looking: 'Aranıyor…',
    hushed: (n: number) => `${n} yer kapatıldı. Paylaşmadan önce bir de sen bak.`, nothing: 'Gizli bir şey bulunamadı. Yine de bir bak.',
  },
  en: {
    tools: 'Tools', arrow: 'Arrow', box: 'Box', pen: 'Pen', text: 'Text', hide: 'Hide', crop: 'Crop', ink: 'Color and width',
    red: 'Red', black: 'Black', white: 'White', sizes: ['Thin', 'Medium', 'Thick'], undo: 'Undo', redo: 'Redo',
    save: 'Save and Copy', saved: 'Saved and copied', failed: 'The picture couldn’t be saved.', picture: 'Screenshot',
    hush: 'Hide private info', hushTip: 'Finds passwords, cards, IBANs, ID and phone numbers, emails and keys, and covers them', looking: 'Looking…',
    hushed: (n: number) => `${n} ${n === 1 ? 'part' : 'parts'} covered. Look it over before you share.`, nothing: 'Nothing private found. Look it over anyway.',
  },
};
