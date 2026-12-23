// The words of src/notch/inbox.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    title: 'Bildirimler', clear: 'Listeyi temizle', none: 'Yeni bildirim yok', noneSub: 'Gelenler burada durur; buradan cevaplayabilirsin.',
    offTitle: 'Bildirimlerin burada toplansın', offSub: 'Bu bilgisayarın ve telefonunun bildirimleri tek yerde; cevapla, düğmesine bas, kapat.', offPc: 'Bilgisayarın bildirimleri', offPhone: 'Telefonu bağla',
    close: 'Kapat', open: 'Uygulamada aç', openChat: 'Konuşmayı aç', reply: (n: string) => (n ? `${n} kişisine yanıt…` : 'Yanıt yaz…'), send: 'Gönder', sending: 'Gönderiliyor', sent: 'Gönderildi', answered: 'Yanıtladın', done: 'Tamam',
    code: (c: string) => `${c} kodunu kopyala`, copied: 'Kopyalandı', link: 'Bağlantıyı aç', suggest: 'Moon bir cevap önersin', thinking: 'Moon düşünüyor…',
    calling: 'Telefonun çalıyor', now: 'şimdi', min: (n: number) => `${n} dk`, more: (n: number) => `${n} tane daha`, less: 'Daralt',
    find: 'Telefonu çaldır', findOff: 'Çalmayı durdur', clip: 'Panoyu telefona gönder', noClip: 'Panoda yazı yok', charging: 'şarj oluyor', away: 'ağda değil', play: 'Çal ya da duraklat', next: 'Sonraki', prev: 'Önceki',
    sendTo: (n: string) => `${n} cihazına gönder`, fileSent: (n: string) => `${n} aldı`, failed: 'Gönderilemedi',
  },
  en: {
    title: 'Notifications', clear: 'Clear the list', none: 'Nothing new', noneSub: 'What comes stays here, ready to be answered.',
    offTitle: 'Your notifications, in one place', offSub: 'This PC’s and your phone’s together: answer them, press their buttons, put them away.', offPc: 'This PC’s notifications', offPhone: 'Connect a phone',
    close: 'Close', open: 'Open in the app', openChat: 'Open the conversation', reply: (n: string) => (n ? `Reply to ${n}…` : 'Write a reply…'), send: 'Send', sending: 'Sending', sent: 'Sent', answered: 'You answered', done: 'Done',
    code: (c: string) => `Copy the code ${c}`, copied: 'Copied', link: 'Open the link', suggest: 'Let Moon suggest an answer', thinking: 'Moon is thinking…',
    calling: 'Your phone is ringing', now: 'now', min: (n: number) => `${n} min`, more: (n: number) => `${n} more`, less: 'Less',
    find: 'Ring the phone', findOff: 'Stop ringing', clip: 'Send the clipboard to the phone', noClip: 'No text on the clipboard', charging: 'charging', away: 'not on the network', play: 'Play or pause', next: 'Next', prev: 'Previous',
    sendTo: (n: string) => `Send to ${n}`, fileSent: (n: string) => `${n} has them`, failed: 'Could not send',
  },
};
