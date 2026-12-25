// The words of the profile others can find, and of asking to be friends (src/call/people.tsx). Both languages need the same keys.
export const T = {
  tr: {
    title: 'Kullanıcı adın', off: 'Seni kimse arayarak bulamaz. Bir kullanıcı adı seçersen, adını tam yazan kişi MoonCall profilini görür ve arkadaşlık isteği gönderebilir.',
    on: 'Adını tam yazan kişi profilini görür. Listelenmez, kimseye önerilmezsin. Arkadaş olmadan kimse sana yazamaz, arayamaz.',
    ph: 'kullaniciadi', name: 'Kullanıcı adı', go: 'Aç', save: 'Kaydet', change: 'Değiştir', cancel: 'Vazgeç', copy: 'Kopyala', copied: 'Kopyalandı', stop: 'Kapat', stopSure: 'Silinsin mi?',
    stopSub: 'Profilin sunucudan silinir. Arkadaşların kalır.', asks: 'Arkadaşlık isteği alabileyim', asksSub: 'Kapalıyken profilin bulunur ama istek gönderilemez.',
    signIn: 'Kullanıcı adı için FoolMoon hesabına giriş yap.', toAccount: 'Hesabı aç', needCall: 'Profilin MoonCall’daki profilindir. Önce MoonCall’ı aç.', toCall: 'MoonCall ayarları', toPrivacy: 'Gizlilik ayarları', quiet: (h: string) => 'Gizlilik seviyen yüzünden seni kimse arayarak bulamıyor.' + (h ? ` @${h} adı, Dolunay’a dönünce geri gelir.` : ''),
    blocked: 'Engellediklerin', unblock: 'Engeli kaldır',
    addTitle: 'Kullanıcı adıyla ekle', addSub: 'Adı tam yaz. Benzer adlar gösterilmez.', find: 'Bul', nobody: 'Bu adla kimse yok. Harfleri kontrol et.', self: 'Bu sensin.',
    ask: 'Arkadaşlık isteği gönder', asked: 'İstek gönderildi', askedSub: 'Kabul ederse ikiniz de çevrimiçiyken listene gelir.', closed: 'İstek almıyor', block: 'Engelle', blockSure: 'Engellensin mi?', isBlocked: 'Engelledin',
    wants: (h: string) => `@${h} · arkadaşın olmak istiyor`, yes: 'Kabul et', no: 'Reddet', later: 'Kabul edildi. İkiniz de çevrimiçiyken listene gelir.', gone: 'Bu istek artık geçerli değil.',
    e: { form: 'En az 3 karakter olmalı: a-z harfleri, rakamlar, nokta ve alt çizgi. Türkçe harf kullanılamaz.', taken: 'Bu ad alınmış.', soon: 'Adını haftada bir kez değiştirebilirsin.', often: 'Çok sık denedin. Biraz bekle.', profile: 'Önce kendine bir kullanıcı adı seç ki karşındaki kimin istediğini görsün.', none: 'Bu adla kimse yok.', closed: 'Şu an arkadaşlık isteği almıyor.', quiet: 'Gizlilik seviyen istek göndermeye kapalı. Önce Dolunay’a geç.', other: 'Olmadı. Yeniden dene.' } as Record<string, string>,
  },
  en: {
    title: 'Your username', off: 'Nobody can find you by searching. Choose a username, and whoever types it in full sees your MoonCall profile and can ask to be your friend.',
    on: 'Whoever types your name in full sees your profile. You are not listed or suggested to anybody. Nobody can write to you or call you without being your friend.',
    ph: 'username', name: 'Username', go: 'Turn on', save: 'Save', change: 'Change', cancel: 'Cancel', copy: 'Copy', copied: 'Copied', stop: 'Turn off', stopSure: 'Delete it?',
    stopSub: 'Your profile is deleted from the server. Your friends stay.', asks: 'Receive friend requests', asksSub: 'While this is off you can be found, but not asked.',
    signIn: 'Sign in to your FoolMoon account to have a username.', toAccount: 'Open account', needCall: 'Your profile is the one in MoonCall. Turn MoonCall on first.', toCall: 'MoonCall settings', toPrivacy: 'Privacy settings', quiet: (h: string) => 'Your privacy level keeps anybody from finding you.' + (h ? ` The name @${h} comes back with Full Moon.` : ''),
    blocked: 'People you blocked', unblock: 'Unblock',
    addTitle: 'Add by username', addSub: 'Type the name in full. Similar names are not shown.', find: 'Find', nobody: 'Nobody has this name. Check the spelling.', self: 'This is you.',
    ask: 'Send a friend request', asked: 'Request sent', askedSub: 'If they accept, they show in your list once you are both online.', closed: 'Takes no requests', block: 'Block', blockSure: 'Block them?', isBlocked: 'You blocked them',
    wants: (h: string) => `@${h} · wants to be your friend`, yes: 'Accept', no: 'Decline', later: 'Accepted. They show in your list once you are both online.', gone: 'This request is no longer open.',
    e: { form: 'Use at least 3 characters: a-z, digits, dots and underscores.', taken: 'This name is taken.', soon: 'You can change your name once a week.', often: 'Too many tries. Wait a little.', profile: 'Choose a username of your own first, so they can see who is asking.', none: 'Nobody has this name.', closed: 'They take no friend requests right now.', quiet: 'Your privacy level keeps friend requests closed. Go to Full Moon first.', other: 'That did not work. Try again.' } as Record<string, string>,
  },
};
