// The words of src/settings/store.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    order: 'Sıralama', orders: { liked: 'Beğenilenler', used: 'Çok kullanılanlar', new: 'Yeniler', mine: 'Koyduklarım' } as Record<string, string>,
    more: 'Daha fazla göster', offline: 'Mağazaya ulaşılamadı. İnternetini kontrol et.', empty: 'Burada henüz bir şey yok. İlkini sen koyabilirsin.', mineEmpty: 'Mağazaya koydukların burada durur.', none: 'Buna uyan bir şey yok.',
    like: 'Beğen', liked: 'Beğendin', uses: (n: number) => `${n} kez kullanıldı`, signIn: 'Beğenmek için FoolMoon hesabına giriş yap.',
    drop: 'Mağazadan kaldır', sure: 'Kaldırılsın mı?', dropped: 'Mağazadan kaldırıldı.', hidden: 'Şikâyetler yüzünden gizli',
    report: 'Şikâyet et', why: 'Neden?', whys: { spam: 'Reklam', abuse: 'Hakaret', sexual: 'Cinsel içerik', stolen: 'Başkasının işi', other: 'Başka bir şey' } as Record<string, string>, words: 'Eklemek istediğin (isteğe bağlı)', send: 'Gönder', cancel: 'Vazgeç',
    said: { ok: 'Şikâyetin bize ulaştı. Teşekkürler.', often: 'Bugün çok fazla şikâyet gönderdin.', form: 'Şikâyet gönderilemedi.', account: 'Şikâyet için FoolMoon hesabına giriş yap.' } as Record<string, string>,
    put: { ok: 'Mağazada. Artık herkes bulabilir.', account: 'Mağazaya koymak için FoolMoon hesabına giriş yap.', profile: 'Önce hesabında bir kullanıcı adı seç. Mağazada o ad görünür.', often: 'Bugünlük sınıra geldin. Yarın yeniden dene.', there: 'Bunun aynısı zaten mağazada.', barred: 'Bu, şikâyetler yüzünden mağazadan kaldırılmıştı. Yeniden konamaz.', form: 'Bu mağazaya konamadı. Adını ve içeriğini kontrol et.', quiet: 'Gizlilik seviyen buna izin vermiyor.' } as Record<string, string>,
    ask: 'İtiraz et', asked: { ok: 'Yeniden mağazada.', wait: 'İtirazın bize ulaştı. Önce biz bakacağız.', often: 'Bugün çok fazla itiraz gönderdin.', none: 'Bu artık gizli değil. Listeyi yenile.' } as Record<string, string>,
    toAccount: 'Hesabı aç', again: 'Yeniden dene',
  },
  en: {
    order: 'Order', orders: { liked: 'Most liked', used: 'Most used', new: 'Newest', mine: 'Put in by me' } as Record<string, string>,
    more: 'Show more', offline: 'The store cannot be reached. Check your connection.', empty: 'Nothing here yet. Yours can be the first.', mineEmpty: 'What you put in the store is listed here.', none: 'Nothing matches that.',
    like: 'Like', liked: 'You like this', uses: (n: number) => (n === 1 ? 'Used once' : `Used ${n} times`), signIn: 'Sign in to your FoolMoon account to like things.',
    drop: 'Take out of the store', sure: 'Take it out?', dropped: 'It is out of the store.', hidden: 'Hidden because of reports',
    report: 'Report', why: 'Why?', whys: { spam: 'Advertising', abuse: 'Insulting', sexual: 'Sexual content', stolen: 'Somebody else’s work', other: 'Something else' } as Record<string, string>, words: 'Anything to add (optional)', send: 'Send', cancel: 'Cancel',
    said: { ok: 'Your report has reached us. Thank you.', often: 'You sent too many reports today.', form: 'The report could not be sent.', account: 'Sign in to your FoolMoon account to report.' } as Record<string, string>,
    put: { ok: 'It is in the store. Everybody can find it now.', account: 'Sign in to your FoolMoon account to put it in the store.', profile: 'Choose a username in your account first. That name is shown in the store.', often: 'That is the limit for today. Try again tomorrow.', there: 'The same one is in the store already.', barred: 'This was taken out of the store after reports. It cannot be put in again.', form: 'It could not be put in the store. Check its name and what is in it.', quiet: 'Your privacy level does not allow this.' } as Record<string, string>,
    ask: 'Ask us to look again', asked: { ok: 'It is in the store again.', wait: 'We have your request. We look at it first.', often: 'You asked too many times today.', none: 'It is not hidden any more. Refresh the list.' } as Record<string, string>,
    toAccount: 'Open account', again: 'Try again',
  },
};
