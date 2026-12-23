// The words of src/settings/sharecard.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    title: 'Kart', sub: 'Bu resim görünümün kendisini taşır. Sohbete yapıştır; karşındaki resmi FoolMoon’a bıraksın.', close: 'Kapat',
    by: (n: string) => `${n} yaptı`, look: 'Masaüstü görünümü', widget: 'Widget', how: 'Bu resmi Ayarlar’a bırak, dene', qr: 'Kartın kodu', long: 'Bu, karekoda sığmayacak kadar uzun; resmin dosyasında taşınıyor.',
    copy: 'Resmi kopyala', copied: 'Kart kopyalandı, istediğin yere yapıştır', save: 'Kaydet', saved: 'Resimler ▸ FoolMoon klasörüne kaydedildi', code: 'Yalnız kodu kopyala', codeCopied: 'Kod kopyalandı', wall: 'Duvar kâğıdım görünsün',
    shelf: 'Topluluk rafına koy', shelfSub: 'FoolMoon’un GitHub sayfası dolu bir formla açılır; orada gönderdiğinde herkes görür. Bakıldıktan sonra rafa girer. Resim ve duvar kâğıdın gitmez, yalnız kodu gider.', about: 'Bir cümleyle anlat (isteğe bağlı)', go: 'GitHub’da gönder',
    drop: 'Kartı bırak', dropSub: 'İçindeki görünüm ya da widget denemen için açılır',
  },
  en: {
    title: 'Card', sub: 'This picture carries the look itself. Paste it in a chat; whoever gets it lets it go on FoolMoon.', close: 'Close',
    by: (n: string) => `Made by ${n}`, look: 'A desktop look', widget: 'A widget', how: 'Let this picture go on Settings to try it', qr: 'The card’s code', long: 'This one is too long for a QR code; the picture’s file carries it.',
    copy: 'Copy the picture', copied: 'The card is copied; paste it anywhere', save: 'Save', saved: 'Saved in Pictures ▸ FoolMoon', code: 'Copy only the code', codeCopied: 'Code copied', wall: 'Show my wallpaper',
    shelf: 'Put it on the community shelf', shelfSub: 'FoolMoon’s page on GitHub opens with the form filled in; what you send there is public, and goes on the shelf after a look at it. The picture and your wallpaper are not sent, only the code.', about: 'Say it in a sentence (optional)', go: 'Send on GitHub',
    drop: 'Let the card go', dropSub: 'The look or widget in it opens for you to try',
  },
};
