// The words of MoonCall (src/call/*, its card in the notch and its page in Settings), in Turkish
// and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    // the first time
    hiTitle: 'Arkadaşlarınla doğrudan konuş', hiSub: 'Mesajlar, dosyalar ve aramalar senin bilgisayarından onların bilgisayarına gider. Hesap yok, telefon numarası yok, mesajlarını saklayan bir sunucu yok.',
    hiName: 'Arkadaşlarının göreceği ad', hiColour: 'Ayının rengi', hiOn: 'MoonCall’ı aç', hiBusy: 'Açılıyor…', hiFail: 'MoonCall açılamadı.',
    hiHow: 'Bilinmesi gerekenler',
    hi1: 'Açıkken bu bilgisayar internete bağlı durur ki arkadaşların seni bulabilsin. Kapattığında bağlantı da kapanır.',
    hi2: 'İki bilgisayar birbirini, iroh projesinin ücretsiz yardımcı sunucularıyla bulur. Yardımcılar internet adreslerinizi görür, yazdıklarınızı ve konuştuklarınızı göremez. Ayarlar’dan kendi yardımcını seçebilir ya da hiç kullanmayabilirsin.',
    hi3: 'Arkadaşların internet adresini görebilir; istersen Ayarlar’dan gizlersin.',
    hi4: 'Konuşmalar yalnızca bu bilgisayarda, Windows hesabına kilitli saklanır.',
    // the window's parts
    friends: 'Arkadaşlar', groups: 'Gruplar', dms: 'Özel mesajlar', find: 'Sohbet bul', tabOn: 'Çevrimiçi', tabAll: 'Hepsi', tabWait: 'Bekleyen', tabAdd: 'Arkadaş ekle',
    online: 'Çevrimiçi', offline: 'Çevrimdışı', joining: 'Bağlanıyor…', count: (t: string, n: number) => `${t} — ${n}`, textRooms: 'Yazı kanalları', voiceRooms: 'Ses kanalları', general: 'genel', voice: 'Sesli sohbet', inside: (n: number) => `${n} kişi içeride`,
    voiceOn: 'Ses bağlı', deafOn: 'Gelen sesi kapat', deafOff: 'Gelen sesi aç', people: 'Kişileri göster', emoji: 'Emoji', way: 'Bağlantı', toMsg: 'Mesaj yaz',
    noneOn: 'Şu an çevrimiçi kimse yok.', noneWait: 'Bekleyen bir şey yok.', noneTitle: 'Burası henüz boş', noneSub: 'MoonCall’ı kuran bir arkadaşına kod gönder. Kodu girdiğinde listende görünür ve konuşmaya başlarsınız.',
    mineTitle: '1. Kod oluştur ve gönder', mineSub: 'Kodu yalnızca davet ettiğin kişiye gönder. Bir kez, bir kişi için ve 24 saat çalışır.', make: 'Kod oluştur', theirsTitle: '2. Ya da arkadaşının kodunu yapıştır', begin: (n: string) => `${n} ile konuşmanın başlangıcı.`,
    // the list
    search: 'Ara', add: 'Yeni', addFriend: 'Arkadaş davet et', useCode: 'Davet kodum var', newRoom: 'Yeni grup', settings: 'MoonCall ayarları',
    noFriends: 'Henüz arkadaşın yok', noMatch: 'Eşleşen kimse yok', waiting: 'Kod kullanıldı, bağlanmayı bekliyor', codes: 'Bekleyen davetler', until: (s: string) => `${s} kadar geçerli`,
    you: 'Sen', here: 'burada', home: 'aynı ağda', direct: 'doğrudan bağlı', helped: 'yardımcı üzerinden', away: 'burada değil', seen: (s: string) => `son görülme ${s}`, never: 'henüz görülmedi',
    blocked: 'engelli', muted: 'sessizde', asks: 'seni bir gruba çağırıyor', goes: (n: number) => `arama sürüyor · ${n} kişi`, comeIn: 'Aramaya katıl', members: (n: number) => `${n} kişi`, dropped: 'mesaj geri alındı',
    // nothing chosen
    helloTitle: 'Kiminle konuşalım?', helloSub: 'Bir davet kodu oluşturup arkadaşına gönder ya da onun kodunu buraya yapıştır. Kod bir kez, bir kişi için ve 24 saat çalışır.',
    // codes
    inviteTitle: 'Davet kodun', inviteSub: 'Bunu yalnızca davet ettiğin kişiye gönder. Kodu alan ilk kişi arkadaşın olur; sonra kod çalışmaz.', copy: 'Kopyala', copied: 'Kopyalandı', another: 'Başka bir kod', drop: 'Kodu iptal et',
    joinTitle: 'Arkadaşının kodu', joinSub: 'Kodu yapıştır. Arkadaşının bilgisayarı da açık olduğunda bağlanırsınız.', join: 'Ekle', joined: 'Eklendi. Arkadaşın çevrimiçi olunca listende görünecek.',
    stopWaiting: 'Vazgeç',
    // people
    call: 'Ara', video: 'Görüntülü ara', details: 'Bilgiler', nick: 'Senin verdiğin ad', nickSub: 'Yalnızca sen görürsün', check: 'Güvenlik sayısı', checkSub: 'Aranıza kimsenin girmediğinden emin olmak için bu sayıyı birbirinize okuyun. İkinizde de aynıysa güvendesiniz.',
    mute: 'Sessize al', unmute: 'Sesini aç', block: 'Engelle', unblock: 'Engeli kaldır', blockSub: 'Engellenen kişi seni çevrimiçi göremez, yazamaz ve arayamaz.', remove: 'Arkadaşlıktan çıkar', removeSure: 'Konuşma da bu bilgisayardan silinir. Çıkarılsın mı?', yes: 'Evet', no: 'Vazgeç', close: 'Kapat', save: 'Kaydet',
    // groups
    roomName: 'Grubun adı', roomWho: 'Kimler olsun?', roomMake: 'Grubu kur', roomJoin: 'Katıl', roomNo: 'Katılma', roomAsk: (n: string, r: string) => `${n} seni “${r}” grubuna çağırıyor. Katılırsan gruptakilerin bilgisayarları da seninkine bağlanır.`, roomLeave: 'Gruptan ayrıl', roomLeaveSure: 'Konuşma bu bilgisayardan silinir. Ayrılalım mı?', roomAdd: 'Gruba ekle', roomOut: 'Gruptan çıkar', owner: 'kuran', invited: 'henüz katılmadı',
    // writing
    write: (n: string) => `${n} için yaz…`, send: 'Gönder', attach: 'Dosya gönder', typing: (n: string) => `${n} yazıyor`, reply: 'Yanıtla', react: 'Tepki ver', takeBack: 'Geri al', hide: 'Benden sil', more: 'Daha eskiler', start: 'Konuşmanın başı', empty: (n: string) => `${n} ile ilk mesajı sen yaz.`,
    waits: 'arkadaşın gelince gidecek', going: 'gidiyor', got: 'ulaştı', read: 'görüldü', gone: 'Bu mesaj geri alındı', today: 'Bugün', yesterday: 'Dün', dropHere: 'Göndermek için bırak', down: 'En alta in',
    // files
    fHold: 'Almak için basılı tut', fHolding: 'Bırakma…', fDanger: 'Bu dosya bir program ya da bilgisayarda değişiklik yapabilen bir dosya. Beklemiyorsan alma.', fOffered: 'yanıt bekleniyor', fAsked: 'gönderen çevrimiçi olunca başlar', fDone: 'alındı', fSent: 'gönderildi', fStopped: 'yarıda kaldı', fRefused: 'gönderilemiyor', fFailed: 'alınamadı', fShow: 'Klasörde göster', fGo: 'Devam et', fCancel: 'İptal', left: (s: string) => `${s} kaldı`,
    // calls
    nTalked: (s: string) => `Konuştunuz · ${s}`, nMissed: 'Cevapsız arama', nDeclined: 'Arama reddedildi', nBusy: 'Meşguldü', nNo: 'Cevap yok',
    rings: (n: string) => `${n} arıyor`, ringsYou: 'seni arıyor', ringsRoom: (n: string, r: string) => `${n}, ${r} grubundan arıyor`, answer: 'Yanıtla', answerIn: 'Aç', decline: 'Reddet', calling: 'Çalıyor…', connecting: 'Bağlanıyor…', broken: 'Bağlantı koptu, yeniden deneniyor…', wait: 'Yeniden bağlanıyor…',
    micOn: 'Mikrofonu aç', micOff: 'Mikrofonu kapat', camOn: 'Kamerayı aç', camOff: 'Kamerayı kapat', scrOn: 'Ekranını paylaş', scrOff: 'Paylaşımı durdur', leave: 'Aramadan çık', devices: 'Ses ve görüntü', dMic: 'Mikrofon', dCam: 'Kamera', dOut: 'Hoparlör', dAuto: 'Windows’un seçtiği', big: 'Büyüt', small: 'Küçült', showCall: 'Aramayı göster', vol: 'Ses düzeyi', theirMic: 'mikrofonu kapalı', theirScreen: (n: string) => `${n} ekranını paylaşıyor`, myScreen: 'Ekranını paylaşıyorsun',
    noMic: 'Mikrofon açılamadı. Windows Ayarları → Gizlilik → Mikrofon’dan masaüstü uygulamalarına izin verildiğinden emin ol.', noCam: 'Kamera açılamadı. Başka bir uygulama kullanıyor olabilir.', noScreen: 'Ekran paylaşılamadı.',
    // what can go wrong
    e: { code: 'Bu bir MoonCall kodu değil ya da eksik kopyalanmış.', self: 'Bu senin kendi kodun.', old: 'Bu kodun süresi dolmuş. Yenisini iste.', already: 'Bu kişi zaten arkadaşın.', many: 'Bir seferde bu kadar olabilir.', nobody: 'Bu konuşmada kimse yok.', offline: 'Şu anda çevrimiçi değil.', busy: 'Zaten bir aramadasın.', missing: 'Dosya bulunamadı.', large: 'En fazla 500 MB’lık dosya gönderilebilir.', empty: 'Dosya boş.', helped: 'Yardımcı üzerinden en fazla 25 MB alınabilir. Aynı ağdayken ya da doğrudan bağlıyken dene.', off: 'MoonCall kapalı.', over: 'Arama bitmiş.', address: 'Adres https:// ile başlamalı.', network: 'Ağ bağlantısı yok.', other: 'Olmadı, yeniden dene.' } as Record<string, string>,
    // Settings ▸ MoonCall
    sTitle: 'MoonCall', sSub: 'Arkadaşlarınla mesaj, dosya, sesli ve görüntülü arama; hesapsız ve doğrudan', sOn: 'MoonCall açık', sOnSub: 'Açıkken arkadaşların seni bulabilir ve arayabilir. Kapalıyken hiçbir bağlantı yoktur.', sOpen: 'MoonCall’ı göster', sName: 'Adın', sNameSub: 'Arkadaşların bunu görür', sColour: 'Ayının rengi',
    sWays: 'Birbirini bulma', sWaysSub: 'İki bilgisayar farklı evlerdeyken buluşmak için bir yardımcı sunucu gerekir. Yardımcı yazdıklarını ve konuştuklarını göremez.', wFree: 'Ücretsiz yardımcılar', wFreeSub: 'iroh projesinin herkese açık sunucuları', wOwn: 'Kendi yardımcım', wOwnSub: 'Kendi iroh relay sunucunun adresi', wOff: 'Yardımcı yok', wOffSub: 'Yalnızca aynı ağdaki ya da doğrudan ulaşılan bilgisayarlar', sHide: 'İnternet adresimi gizle', sHideSub: 'Her şey yardımcıdan geçer; arama kalitesi düşer, dosyalar 25 MB ile sınırlanır',
    sFolder: 'Gelen dosyalar', sFolderShow: 'Klasörü aç', sKept: 'Konuşmalar bu bilgisayarda, Windows hesabına kilitli saklanır. MoonAgent onları okumaz.', apply: 'Uygula',
  },
  en: {
    hiTitle: 'Talk to your friends directly', hiSub: 'Messages, files and calls go from your PC to theirs. No account, no phone number, and no server that keeps what you write.',
    hiName: 'The name your friends see', hiColour: 'Your moon’s colour', hiOn: 'Turn MoonCall on', hiBusy: 'Turning on…', hiFail: 'MoonCall could not be turned on.',
    hiHow: 'Good to know',
    hi1: 'While it is on, this PC stays connected to the internet so that friends can find you. Turning it off ends that too.',
    hi2: 'Two PCs find each other with the iroh project’s free helper servers. Helpers see your internet addresses, never what you write or say. In Settings you can name your own helper, or use none.',
    hi3: 'Friends can see your internet address; you can hide it in Settings.',
    hi4: 'Conversations are kept on this PC only, locked to your Windows account.',
    friends: 'Friends', groups: 'Groups', dms: 'Direct messages', find: 'Find a conversation', tabOn: 'Online', tabAll: 'All', tabWait: 'Waiting', tabAdd: 'Add a friend',
    online: 'Online', offline: 'Offline', joining: 'Connecting…', count: (t: string, n: number) => `${t} — ${n}`, textRooms: 'Text channels', voiceRooms: 'Voice channels', general: 'general', voice: 'Voice chat', inside: (n: number) => `${n} ${n === 1 ? 'person' : 'people'} inside`,
    voiceOn: 'Voice connected', deafOn: 'Silence what you hear', deafOff: 'Hear again', people: 'Show people', emoji: 'Emoji', way: 'Connection', toMsg: 'Write a message',
    noneOn: 'Nobody is online right now.', noneWait: 'Nothing is waiting.', noneTitle: 'Nobody here yet', noneSub: 'Send a code to a friend who has MoonCall. Once they enter it they show in your list and you can start talking.',
    mineTitle: '1. Make a code and send it', mineSub: 'Send it only to the person you are inviting. It works once, for one person, within 24 hours.', make: 'Make a code', theirsTitle: '2. Or paste your friend’s code', begin: (n: string) => `This is where your conversation with ${n} begins.`,
    search: 'Search', add: 'New', addFriend: 'Invite a friend', useCode: 'I have a code', newRoom: 'New group', settings: 'MoonCall settings',
    noFriends: 'No friends yet', noMatch: 'Nobody matches', waiting: 'Code used, waiting to connect', codes: 'Open invites', until: (s: string) => `valid until ${s}`,
    you: 'You', here: 'here', home: 'same network', direct: 'connected directly', helped: 'through a helper', away: 'not here', seen: (s: string) => `last seen ${s}`, never: 'not seen yet',
    blocked: 'blocked', muted: 'muted', asks: 'invites you to a group', goes: (n: number) => `a call goes on · ${n} ${n === 1 ? 'person' : 'people'}`, comeIn: 'Join the call', members: (n: number) => `${n} ${n === 1 ? 'person' : 'people'}`, dropped: 'message taken back',
    helloTitle: 'Who shall we talk to?', helloSub: 'Make an invite code and send it to a friend, or paste theirs here. A code works once, for one person, within 24 hours.',
    inviteTitle: 'Your invite code', inviteSub: 'Send it only to the person you are inviting. The first to use it becomes your friend; after that it no longer works.', copy: 'Copy', copied: 'Copied', another: 'Another code', drop: 'Cancel the code',
    joinTitle: 'Your friend’s code', joinSub: 'Paste the code. You are connected as soon as their PC is on too.', join: 'Add', joined: 'Added. Your friend shows in the list once they are online.',
    stopWaiting: 'Cancel',
    call: 'Call', video: 'Video call', details: 'Details', nick: 'The name you gave them', nickSub: 'Only you see it', check: 'Safety number', checkSub: 'To be sure nobody stands between you, read this number to each other. If it is the same for both, you are safe.',
    mute: 'Mute', unmute: 'Unmute', block: 'Block', unblock: 'Unblock', blockSub: 'Someone you block cannot see you online, write to you or call you.', remove: 'Remove friend', removeSure: 'The conversation is deleted from this PC as well. Remove them?', yes: 'Yes', no: 'Cancel', close: 'Close', save: 'Save',
    roomName: 'The group’s name', roomWho: 'Who is in it?', roomMake: 'Make the group', roomJoin: 'Join', roomNo: 'Don’t join', roomAsk: (n: string, r: string) => `${n} invites you to the group “${r}”. If you join, the PCs of everyone in it connect to yours.`, roomLeave: 'Leave the group', roomLeaveSure: 'The conversation is deleted from this PC. Leave?', roomAdd: 'Add to the group', roomOut: 'Take out', owner: 'made it', invited: 'has not joined yet',
    write: (n: string) => `Write to ${n}…`, send: 'Send', attach: 'Send a file', typing: (n: string) => `${n} is writing`, reply: 'Reply', react: 'React', takeBack: 'Take back', hide: 'Delete for me', more: 'Older messages', start: 'Where it began', empty: (n: string) => `Write the first message to ${n}.`,
    waits: 'goes out when they are here', going: 'on its way', got: 'delivered', read: 'read', gone: 'This message was taken back', today: 'Today', yesterday: 'Yesterday', dropHere: 'Drop to send', down: 'Jump to the latest',
    fHold: 'Hold to accept', fHolding: 'Keep holding…', fDanger: 'This file is a program, or can change things on your PC. Do not accept it unless you expect it.', fOffered: 'waiting for an answer', fAsked: 'starts when the sender is online', fDone: 'received', fSent: 'sent', fStopped: 'stopped part way', fRefused: 'cannot be sent', fFailed: 'could not be received', fShow: 'Show in folder', fGo: 'Go on', fCancel: 'Cancel', left: (s: string) => `${s} left`,
    nTalked: (s: string) => `You talked · ${s}`, nMissed: 'Missed call', nDeclined: 'Call declined', nBusy: 'Was busy', nNo: 'No answer',
    rings: (n: string) => `${n} is calling`, ringsYou: 'is calling you', ringsRoom: (n: string, r: string) => `${n} is calling from ${r}`, answer: 'Answer', answerIn: 'Open', decline: 'Decline', calling: 'Ringing…', connecting: 'Connecting…', broken: 'Connection lost, trying again…', wait: 'Reconnecting…',
    micOn: 'Turn the microphone on', micOff: 'Turn the microphone off', camOn: 'Turn the camera on', camOff: 'Turn the camera off', scrOn: 'Share your screen', scrOff: 'Stop sharing', leave: 'Leave the call', devices: 'Sound and picture', dMic: 'Microphone', dCam: 'Camera', dOut: 'Speakers', dAuto: 'What Windows uses', big: 'Larger', small: 'Smaller', showCall: 'Show the call', vol: 'Volume', theirMic: 'microphone is off', theirScreen: (n: string) => `${n} is sharing their screen`, myScreen: 'You are sharing your screen',
    noMic: 'The microphone could not be opened. Check in Windows Settings → Privacy → Microphone that desktop apps may use it.', noCam: 'The camera could not be opened. Another app may be using it.', noScreen: 'The screen could not be shared.',
    e: { code: 'This is not a MoonCall code, or part of it is missing.', self: 'This is your own code.', old: 'This code has run out. Ask for a new one.', already: 'You are friends already.', many: 'That is as many as there can be at once.', nobody: 'Nobody is in this conversation.', offline: 'Not online right now.', busy: 'You are in a call already.', missing: 'The file was not found.', large: 'Files up to 500 MB can be sent.', empty: 'The file is empty.', helped: 'Up to 25 MB can be received through a helper. Try again on the same network, or when connected directly.', off: 'MoonCall is off.', over: 'The call has ended.', address: 'The address has to start with https://.', network: 'There is no network.', other: 'That did not work, try again.' } as Record<string, string>,
    sTitle: 'MoonCall', sSub: 'Messages, files, voice and video calls with friends; no account, straight between PCs', sOn: 'MoonCall is on', sOnSub: 'While it is on, friends can find and call you. While it is off, there is no connection at all.', sOpen: 'Show MoonCall', sName: 'Your name', sNameSub: 'Friends see it', sColour: 'Your moon’s colour',
    sWays: 'Finding each other', sWaysSub: 'Two PCs in different homes need a helper server to meet. The helper cannot see what you write or say.', wFree: 'Free helpers', wFreeSub: 'The iroh project’s public servers', wOwn: 'My own helper', wOwnSub: 'The address of your own iroh relay', wOff: 'No helper', wOffSub: 'Only PCs in the same network, or that can be reached directly', sHide: 'Hide my internet address', sHideSub: 'Everything goes through the helper; calls lose quality and files are limited to 25 MB',
    sFolder: 'Files you receive', sFolderShow: 'Open the folder', sKept: 'Conversations are kept on this PC, locked to your Windows account. MoonAgent does not read them.', apply: 'Apply',
  },
};
