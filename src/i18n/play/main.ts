// The words of MoonPlay (src/play/*), in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    lib: 'Oyunlarım', store: 'Mağaza', wish: 'Takip ettiklerim', loads: 'İndirmeler',
    find: 'Oyunlarında ara', findAll: 'Bütün mağazalarda oyun ara', clear: 'Aramayı temizle',
    all: 'Hepsi', here: 'Kurulu', fav: 'Favoriler', never: 'Hiç oynanmamış', hidden: 'Gizlenenler', shops: 'Mağazalar', groups: 'Oyunlar',
    sort: 'Sırala', byLast: 'Son oynanan', byTime: 'En çok oynanan', byName: 'Ada göre', bySize: 'Boyuta göre',
    play: 'Oyna', install: 'İndir ve kur', remove: 'Kaldır', folder: 'Klasörünü aç', page: 'Mağaza sayfası', now: 'Şu an oynanıyor', favOn: 'Favorilere ekle', favOff: 'Favorilerden çıkar', hide: 'Listede gizle', unhide: 'Listeye geri al', close: 'Kapat',
    started: (n: string) => `${n} açılıyor`, sent: (s: string) => `${s} açıldı; kurulumu oradan sürdür`,
    unsure: 'Steam bu oyunun kapağını bu bilgisayarda tutuyor. Hepsi senin olmayabilir; Steam bunu yazmıyor.',
    naming: (n: number) => `${n} oyunun adı Steam mağazasından öğreniliyor`,
    hours: (h: string) => `${h} saat`, mins: (n: number) => `${n} dk`, noTime: 'Henüz oynanmadı', last: 'Son oynama', time: 'Toplam süre', size: 'Kapladığı yer', shop: 'Mağaza', week: 'Son iki hafta', weekOf: (s: string) => `Son iki haftada ${s}`, weekNone: 'Son iki haftada oynadıkların burada görünecek',
    goOn: 'Kaldığın yerden', lastOn: (d: string) => `Son oynama: ${d}`, more: 'Kayıtlar ve fiyatlar', moreFar: 'Ayrıntılar', pickOne: 'Bana bir oyun seç', mostYours: 'En çok oynadıkların', forgot: 'Uzun zamandır açmadıkların', allGames: 'Bütün oyunların', everyShop: 'Bütün mağazalar',
    none: 'Bu listede oyun yok', noneFind: 'Bu adla bir oyunun yok. Mağaza sekmesinde bütün mağazalarda arayabilirsin.', noneSub: 'Başka bir liste seç ya da aramayı değiştir.',
    empty: 'Bu bilgisayarda oyun bulunamadı', emptySub: 'Steam, Epic, GOG, Xbox, EA, Ubisoft, Battle.net, Riot, Rockstar, Amazon ve itch kendiliğinden tanınır. Birinden oyun kurduğunda burada görünür; giriş yapman gerekmez.',
    today: 'bugün', yesterday: 'dün', ago: (n: number) => `${n} gün önce`,
    // saves
    saves: 'Oyun kayıtları', savesSub: 'Kopyalar bu bilgisayarda durur', copy: 'Şimdi yedekle', copied: 'Kayıtlar yedeklendi', same: 'Son yedekten beri değişen bir şey yok', back: 'Geri dön', backAsk: 'Bu kayda dönülsün mü? Şimdiki halinin de bir kopyası alınır.', backDone: 'Kayıt geri yüklendi', drop: 'Bu kopyayı sil', dropAsk: 'Bu kopya kalıcı olarak silinsin mi?', yes: 'Evet', no: 'Vazgeç',
    kinds: { auto: 'Oyundan çıkınca', hand: 'Sen aldın', before: 'Geri dönmeden önce' } as Record<string, string>, where: 'Kayıt klasörü', pick: 'Klasörü seç', guess: 'Bulunan klasöre dön', noPlace: 'Kayıt klasörü bulunamadı. Oyunun kayıtlarını nereye yazdığını biliyorsan seç.', noCopies: 'Henüz kopya yok',
    // prices
    prices: 'Fiyatlar', priceLooks: 'Mağazalara soruluyor', someSilent: 'Bazı mağazalar yanıt vermedi', noPrices: 'Bu oyun hiçbir mağazada satılmıyor', free: 'Ücretsiz', best: 'En ucuzu', us: 'ABD fiyatı', usSub: 'Bu mağaza ülkenin fiyatını dışarıya vermiyor; sayfasında farklı olabilir.', low: (p: string, d: string) => `Şimdiye kadarki en düşük fiyat ${p} (${d}, ABD)`, lowNow: 'Şu anki fiyat şimdiye kadarki en düşük fiyat', until: (d: string) => `${d} tarihine kadar`, silent: (s: string) => `Yanıt vermeyen: ${s}`, toShop: (s: string) => `${s} sayfasını aç`,
    follow: 'Fiyatını takip et', unfollow: 'Takibi bırak', target: 'Bu fiyata inince haber ver', targetSub: 'Boş bırakırsan her yeni düşüşte haber verilir', save: 'Kaydet', wishNone: 'Takip ettiğin oyun yok', wishNoneSub: 'Bir oyunu ara ve fiyatını takip et. Ucuzlayınca notch haber verir.', waits: 'Fiyatı soruluyor', aim: (p: string) => `Hedef ${p}`,
    gifts: 'Epic’te bu hafta ücretsiz', soon: (d: string) => `${d} günü ücretsiz olacak`, shopsLook: 'Mağazalara bakılıyor', lists: 'Listeler', onSale: 'İndirimde', top: 'Çok satanlar', fresh: 'Yeni çıkanlar', priceMost: 'En çok ne kadar', anyPrice: 'Her fiyat', upTo: (p: string) => `${p} ve altı`, andMore: (n: number) => `${n} mağaza daha`, onlyHere: 'Başka mağazada bulunamadı', noneShop: 'Bu fiyata oyun bulunamadı', moreGames: 'Daha fazla oyun', passOnly: 'Xbox yalnızca PC Game Pass listesini veriyor. Fiyatlar, oyunu satın almak içindir.', results: (q: string) => `“${q}” için sonuçlar`, noResults: 'Bu adla bir oyun bulunamadı', again: 'Yeniden dene', from: 'Fiyatlar mağazaların kendisinden ve CheapShark’tan gelir', own: 'Kütüphanende', byOff: 'İndirim oranı', byPrice: 'Fiyat', byPick: 'Öne çıkanlar',
    // downloads
    loadsNone: 'Şu an inen oyun yok', loadsNoneSub: 'Mağazaların indirdiği oyunlar burada ve notch’ta görünür.', states: { active: 'İniyor', paused: 'Duraklatıldı', waiting: 'Sırada', finishing: 'Kuruluyor' } as Record<string, string>, about: 'Epic ilerlemesini yazmıyor; diskte ölçülen yaklaşık değer', of: (a: string, b: string) => `${a} / ${b}`, openShop: (s: string) => `${s} içinde aç`,
    // the switches
    setup: 'Ayarlar', copies: 'Oyundan çıkınca kayıtları yedekle', copiesSub: 'Her oyunun son 10 kopyası tutulur', shared: 'Arkadaşlarım ne oynadığımı görsün', sharedSub: 'MoonCall’daki arkadaşların görür; kapalıyken hiçbir şey gönderilmez',
  },
  en: {
    lib: 'My games', store: 'Shop', wish: 'Following', loads: 'Downloads',
    find: 'Search your games', findAll: 'Search games in every shop', clear: 'Clear the search',
    all: 'All', here: 'Installed', fav: 'Favourites', never: 'Never played', hidden: 'Hidden', shops: 'Shops', groups: 'Games',
    sort: 'Sort', byLast: 'Last played', byTime: 'Most played', byName: 'By name', bySize: 'By size',
    play: 'Play', install: 'Download and install', remove: 'Uninstall', folder: 'Open its folder', page: 'Shop page', now: 'Playing now', favOn: 'Add to favourites', favOff: 'Remove from favourites', hide: 'Hide from the list', unhide: 'Put back in the list', close: 'Close',
    started: (n: string) => `Starting ${n}`, sent: (s: string) => `${s} is open; go on with the install there`,
    unsure: 'Steam keeps this game’s cover on this PC. Not all of these may be yours; Steam does not write that down.',
    naming: (n: number) => `Asking the Steam shop for the names of ${n} games`,
    hours: (h: string) => `${h} hours`, mins: (n: number) => `${n} min`, noTime: 'Not played yet', last: 'Last played', time: 'Time played', size: 'Space it takes', shop: 'Shop', week: 'Last two weeks', weekOf: (s: string) => `${s} in the last two weeks`, weekNone: 'What you play in the next two weeks shows here',
    goOn: 'Where you left off', lastOn: (d: string) => `Last played: ${d}`, more: 'Saves and prices', moreFar: 'Details', pickOne: 'Pick a game for me', mostYours: 'Your most played', forgot: 'Not opened for a long time', allGames: 'All your games', everyShop: 'All shops',
    none: 'No games in this list', noneFind: 'You have no game of this name. The Shop tab searches every shop.', noneSub: 'Choose another list or change the search.',
    empty: 'No games were found on this PC', emptySub: 'Steam, Epic, GOG, Xbox, EA, Ubisoft, Battle.net, Riot, Rockstar, Amazon and itch are recognised by themselves. A game you install from one of them shows here; no sign-in is needed.',
    today: 'today', yesterday: 'yesterday', ago: (n: number) => `${n} days ago`,
    saves: 'Saved games', savesSub: 'The copies stay on this PC', copy: 'Back up now', copied: 'The saves were backed up', same: 'Nothing changed since the last backup', back: 'Go back', backAsk: 'Go back to this save? The present one is copied first.', backDone: 'The save was put back', drop: 'Delete this copy', dropAsk: 'Delete this copy for good?', yes: 'Yes', no: 'Cancel',
    kinds: { auto: 'After playing', hand: 'Made by you', before: 'Before going back' } as Record<string, string>, where: 'Save folder', pick: 'Choose the folder', guess: 'Use the folder that was found', noPlace: 'The save folder was not found. Choose it if you know where the game saves.', noCopies: 'No copies yet',
    prices: 'Prices', priceLooks: 'Asking the shops', someSilent: 'Some shops did not answer', noPrices: 'No shop sells this game', free: 'Free', best: 'Cheapest', us: 'US price', usSub: 'This shop does not tell your country’s price; its page may show another one.', low: (p: string, d: string) => `Lowest price ever ${p} (${d}, US)`, lowNow: 'The price now is the lowest ever', until: (d: string) => `Until ${d}`, silent: (s: string) => `No answer from ${s}`, toShop: (s: string) => `Open the ${s} page`,
    follow: 'Follow its price', unfollow: 'Stop following', target: 'Tell me at this price', targetSub: 'Leave it empty to hear of every new low', save: 'Save', wishNone: 'You follow no games', wishNoneSub: 'Search for a game and follow its price. The notch tells you when it gets cheaper.', waits: 'Asking for its price', aim: (p: string) => `Target ${p}`,
    gifts: 'Free on Epic this week', soon: (d: string) => `Free on ${d}`, shopsLook: 'Looking at the shops', lists: 'Lists', onSale: 'On sale', top: 'Best sellers', fresh: 'New', priceMost: 'At most', anyPrice: 'Any price', upTo: (p: string) => `${p} or less`, andMore: (n: number) => `${n} more shops`, onlyHere: 'Not found in another shop', noneShop: 'No game was found at this price', moreGames: 'More games', passOnly: 'Xbox only tells the list of PC Game Pass. The prices are for buying the game.', results: (q: string) => `Results for “${q}”`, noResults: 'No game of this name was found', again: 'Try again', from: 'Prices come from the shops themselves and from CheapShark', own: 'In your library', byOff: 'Discount', byPrice: 'Price', byPick: 'Highlights',
    loadsNone: 'No game is downloading', loadsNoneSub: 'Games the shops are downloading show here and in the notch.', states: { active: 'Downloading', paused: 'Paused', waiting: 'Waiting', finishing: 'Installing' } as Record<string, string>, about: 'Epic does not write down its progress; measured on the disk, so only about right', of: (a: string, b: string) => `${a} of ${b}`, openShop: (s: string) => `Open in ${s}`,
    setup: 'Settings', copies: 'Back up saves after playing', copiesSub: 'The last 10 copies of each game are kept', shared: 'Friends see what I play', sharedSub: 'Your MoonCall friends see it; nothing is sent while this is off',
  },
};
