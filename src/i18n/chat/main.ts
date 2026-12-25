// The words of src/chat/main.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    fresh: 'Yeni sohbet · Ctrl+N', search: 'Ara', today: 'Bugün', yesterday: 'Dün', week: 'Bu hafta', older: 'Daha eski',
    untitled: 'Yeni sohbet', empty: 'Henüz sohbet yok', noMatch: 'Eşleşen sohbet yok',
    hello: 'Ne yapalım?', helloSub: 'Yaz, mikrofona dokun ya da sesli sohbeti aç. Yarım saat konuşulmayan sohbet kapanır, sonraki soru yenisinde başlar.',
    ask: 'Moon’a yaz…', send: 'Gönder', stop: 'Durdur', rename: 'Yeniden adlandır', pin: 'Üstte tut', kept: 'Üstte duranlar', unpin: 'Üstten indir', del: 'Sil', delAsk: 'Silinsin mi?', yes: 'Sil', no: 'Vazgeç',
    thinking: 'Düşünüyor', working: 'Çalışıyor', questions: (n: number) => `${n} soru`,
    mic: 'Sesle sor', micSend: 'Bitti, gönder', listening: 'Dinliyorum', transcribing: 'Yazıya dökülüyor', busyMic: 'Moon yanıtlarken dinleyemez',
    talk: 'Sesli sohbet', talkOn: 'Sesli sohbet: her yanıttan sonra yeniden dinler', talkOff: 'Sesli sohbeti bitir', talkNote: 'Sesli sohbet açık · her yanıttan sonra dinler',
    ears: '“Hey Moon”', earsOn: 'Açık: adını duyunca dinlemeye başlar', earsOff: 'Kapalı: “Hey Moon” deyince dinlemeye başlasın',
    tries: ['Bilgisayarın durumu nasıl?', 'İndirilenler klasörünü düzenle', 'Odaklanmak için müzik aç', 'Bugün hava nasıl?'], down: 'En alta in',
    copy: 'Kopyala', copied: 'Kopyalandı', kSend: 'gönder', kNew: 'yeni sohbet', kClose: 'kapat', failed: 'Cevap alınamadı.',
    again: 'Yeniden yanıtla', edit: 'Düzenle', save: 'Markdown olarak kaydet', savedTo: 'Kaydedildi', steps: (n: number) => `${n} adım`, tps: 'token/sn',
  },
  en: {
    fresh: 'New conversation · Ctrl+N', search: 'Search', today: 'Today', yesterday: 'Yesterday', week: 'This week', older: 'Older',
    untitled: 'New conversation', empty: 'No conversations yet', noMatch: 'Nothing matches',
    hello: 'What shall we do?', helloSub: 'Type, tap the microphone or start a spoken conversation. A conversation left for half an hour is put away and the next question starts a new one.',
    ask: 'Write to Moon…', send: 'Send', stop: 'Stop', rename: 'Rename', pin: 'Keep at the top', kept: 'At the top', unpin: 'Let it go down', del: 'Delete', delAsk: 'Delete it?', yes: 'Delete', no: 'Cancel',
    thinking: 'Thinking', working: 'Working', questions: (n: number) => `${n} question${n === 1 ? '' : 's'}`,
    mic: 'Ask by voice', micSend: 'Done, send it', listening: 'Listening', transcribing: 'Writing it down', busyMic: 'Moon can’t listen while it answers',
    talk: 'Conversation', talkOn: 'Spoken conversation: listens again after every answer', talkOff: 'End the conversation', talkNote: 'Spoken conversation on · listens after every answer',
    ears: '“Hey Moon”', earsOn: 'On: starts listening when it hears its name', earsOff: 'Off: start listening on “Hey Moon”',
    tries: ["How is my PC doing?", 'Tidy up my Downloads folder', 'Play some music to focus', 'What’s the weather today?'], down: 'Jump to the latest',
    copy: 'Copy', copied: 'Copied', kSend: 'send', kNew: 'new conversation', kClose: 'close', failed: 'No answer came back.',
    again: 'Answer again', edit: 'Edit', save: 'Save as Markdown', savedTo: 'Saved', steps: (n: number) => `${n} step${n === 1 ? '' : 's'}`, tps: 'tokens/s',
  },
};
