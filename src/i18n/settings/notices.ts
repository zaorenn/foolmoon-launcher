// The words of src/settings/notices.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    lead: 'Bildirimler notch’ta tek listede toplanır; oradan cevaplanır, ertelenir, susturulur. Hiçbiri bu bilgisayardan çıkmaz.',
    chats: 'Sohbet mesajları', chatsSub: 'WhatsApp, Discord, Telegram ve benzerlerinden gelenler notch’ta kart olarak görünür. Yalnız bellekte tutulur.',
    codes: 'Doğrulama kodları', codesSub: 'E-posta, tarayıcı ya da mesajla gelen tek kullanımlık kod çentikte çıkar, bir dokunuşla kopyalanır. Bunun için öteki uygulamaların bildirimlerinde de kod aranır; bu bilgisayardan dışarı çıkmaz.',
    all: 'Bütün uygulamalar', allSub: 'E-posta, takvim, indirme… Windows’un bildirim merkezine gelen her şey listede durur, kart olarak gelmez. Moon’a “bildirimlerimi oku” diyebilirsin.',
    phone: 'Telefonun bildirimleri', phoneSub: 'Telefonunu bir kez eşle; bildirimleri buraya gelir, cevabın telefondan gider.', phoneGo: 'Cihazlar',
    closeTitle: 'Yakınların', closeTitleSub: 'Odak süresindeyken de kart olarak gelir. Sunum sırasında onlar da bekler.', closeNone: 'Kimse seçilmedi. Mesaj kartındaki ••• düğmesinden ya da aşağıdan ekleyebilirsin.',
    quietTitle: 'Susturulanlar', quietTitleSub: 'Listede durur ama kart olarak gelmez, sayıya eklenmez.', quietNone: 'Susturulan yok.',
    whole: 'uygulamanın tümü', until: (t: string) => `${t} saatine kadar`, remove: 'Çıkar', hear: 'Sesini aç', add: 'Ekle', asClose: 'Yakın', asQuiet: 'Sustur', person: 'Kişi ya da grup adı', personOpt: 'Kişi (boşsa uygulamanın tümü)', app: 'Uygulama',
    laterTitle: 'Sonraya bırakılanlar', laterTitleSub: 'Saati gelince kart olarak geri gelir; FoolMoon arada kapanmış olsa da.', laterNone: 'Bekleyen yok. Bir bildirimi listede sola sürüklersen 1 saat sonra yine gelir.', now: 'Şimdi getir', forget: 'Vazgeç',
  },
  en: {
    lead: 'Notifications gather in one list in the notch, to be answered, put off or silenced there. None of them leaves this PC.',
    chats: 'Chat messages', chatsSub: 'What comes from WhatsApp, Discord, Telegram and the like shows as a card in the notch. Kept in memory only.',
    codes: 'One-time codes', codesSub: 'A code that comes by e-mail, in the browser or as a message is shown in the notch and copied with one press. For this the other apps’ notifications are searched for a code too; nothing leaves this PC.',
    all: 'Every app', allSub: 'Mail, calendar, downloads… whatever comes to Windows’ notification centre waits in the list, without a card. You can ask Moon to “read my notifications”.',
    phone: 'Your phone’s notifications', phoneSub: 'Pair your phone once; its notifications come here, and your answers go out from it.', phoneGo: 'Devices',
    closeTitle: 'People close to you', closeTitleSub: 'They come as a card during a focus session too. In a presentation they wait like the rest.', closeNone: 'Nobody yet. Add them with the ••• button on a message, or below.',
    quietTitle: 'Silenced', quietTitleSub: 'They wait in the list, without a card and without being counted.', quietNone: 'Nobody is silenced.',
    whole: 'the whole app', until: (t: string) => `until ${t}`, remove: 'Remove', hear: 'Hear again', add: 'Add', asClose: 'Close', asQuiet: 'Silence', person: 'A person’s or group’s name', personOpt: 'Person (empty: the whole app)', app: 'App',
    laterTitle: 'Put off', laterTitleSub: 'They come back as a card at their time, also when FoolMoon was closed in between.', laterNone: 'Nothing waits. Drag a notification to the left in the list and it comes back in an hour.', now: 'Bring it back now', forget: 'Forget it',
  },
};
