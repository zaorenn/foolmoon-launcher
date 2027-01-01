// The words of the pet's studio (src/pet/studio.tsx), in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    figure: {
      sub: 'Üç boyutlu, canlı bir yoldaş.', build: 'Kim olsun', him: 'Erkek', her: 'Kız', halo: 'Halka', ears: 'Kedi kulağı', name: 'Luno',
      inks: { main: 'Ceket', suit: 'Pantolon ve iç giysi', cloth: 'Zırh ve yelek', trim: 'Metal', lining: 'Astar', locks: 'Saç', light: 'Işık' },
      own: 'Kendi 3B karakterin', bring: 'FBX, VRM ya da GLB ekle', ownSub: 'Dosyayı seç ya da pencereye bırak. İskeletli bir FBX yeter; yanındaki resimlerini kendisi bulur. Yalnız bu bilgisayarda kalır, paketle paylaşılmaz.', back: 'Bizim karaktere dön', bad: 'Bu dosyada insan iskeleti bulunamadı ya da dosya okunamadı.', big: 'Dosya çok büyük (en çok 80 MB).', none: 'Bu bilgisayar 3B karakteri çizemedi.',
      cost: 'Çizim petlerden daha çok bellek ve ekran kartı kullanır. Dururken yavaş çizilir; sen uzaktayken ve tam ekran uygulamada durur.',
    },
    luna: 'Kendi yoldaşın Luna’da. Burada istediğin gibi dene; Luna açılınca yanına taşınır.',
    title: 'Pet stüdyosu', open: 'Kendi petini yap', openSub: (n: string) => `Yalnız parçalarıyla ${n} farklı pet çıkar; renkler ve ölçüler ayrıca.`, edit: 'Petini değiştir',
    name: 'Adı', unnamed: 'Mochi', surprise: 'Şaşırt beni', save: 'Benim petim bu', saved: (n: string) => `${n} artık seninle.`, starts: 'Birinden başla', tricks: 'Neler yapar', own: 'Kendi çizimini getir', ownSub: 'Saydam zeminli bir PNG, WebP ya da GIF en güzeli. Zıplar, uyur, dans eder.', ownBad: 'Bu resim açılamadı.', close: 'Kapat', ways: { figure: '3B karakter', made: 'Parçalardan yap', drawn: 'Kendin çiz' },
    together: (days: number, pats: number) => `${days} gündür birliktesiniz · ${pats} kez sevdin`,
    mind: {
      title: 'Kendi sözleriyle konuşsun', sub: 'Petin söylediklerini bu bilgisayardaki yapay zekâ yazar, sana göre. Sağ tıklayıp ona yazabilirsin; son konuştuklarınızı hatırlar. Hiçbiri bu bilgisayardan çıkmaz.',
      about: 'Kim olsun, seni nasıl tanısın?', ph: 'Örnek: Biraz ukala ama sevecen. Adım Deniz, kahveyi ve yağmuru severim.', forget: 'Konuştuklarınızı unut',
    },
    habits: {
      title: 'Alışkanlıklarımı öğrensin', sub: 'Sık yaptığın şeyi fark eder ve “ben yapayım mı?” diye sorar. Yalnız bu bilgisayarda, şifreli durur; yapay zekâ ve internet kullanmaz.', none: 'Henüz bir şey öğrenmedi. Bir şeyi üç ayrı günde art arda yapman yeter.', wipe: 'Öğrendiklerini unut', forget: 'Unut', state: 'Ne yapsın', ask: 'Sorsun', always: 'Hep yapsın', never: 'Sormasın',
      line: { app: (w: string, a: string) => `${a} → ${w}`, song: (w: string, a: string) => `${a} → “${w}”`, music: (_: string, a: string) => `${a} → müzik`, focus: (_: string, a: string) => `${a} → 25 dakika odak`, break: (_: string, __: string) => 'Uzun çalışınca mola', dark: (_: string, __: string) => 'Gece olunca koyu mod' },
    },
    words: { round: 'Yuvarlak', egg: 'Yumurta', bean: 'Fasulye', pear: 'Armut', square: 'Kare', drop: 'Damla', ghost: 'Hayalet', cloud: 'Bulut', chibi: 'Küçük insan', none: 'Yok', cat: 'Kedi', fox: 'Tilki', bunny: 'Tavşan', bear: 'Ayı', dog: 'Köpek', horns: 'Boynuz', antenna: 'Anten', leaf: 'Yaprak', shine: 'Parlak', dot: 'Nokta', big: 'Kocaman', sleepy: 'Uykulu', star: 'Yıldız', button: 'Düğme', anime: 'Anime', visor: 'Vizör', smile: 'Gülümseme', fang: 'Sivri diş', tiny: 'Minik', beak: 'Gaga', open: 'Açık', blush: 'Al yanak', freckles: 'Çil', hearts: 'Kalpler', belly: 'Açık göbek', mask: 'Maske', spots: 'Benekler', stripes: 'Çizgiler', patch: 'Yama', stars: 'Yıldızlar', moon: 'Ay', puff: 'Ponpon', dragon: 'Ejderha', comet: 'Kuyruklu yıldız', angel: 'Melek', bat: 'Yarasa', fairy: 'Peri', crown: 'Taç', beanie: 'Bere', party: 'Parti şapkası', halo: 'Hale', witch: 'Cadı şapkası', flower: 'Çiçek', phones: 'Kulaklık', cap: 'Şapka', bow: 'Fiyonk', sprout: 'Filiz', scarf: 'Atkı', bowtie: 'Papyon', bell: 'Çan', cape: 'Pelerin', pendant: 'Kolye', bob: 'Küt', long: 'Uzun', twin: 'Çift kuyruk', pony: 'At kuyruğu', short: 'Kısa', spiky: 'Dikenli', buns: 'Topuz', curly: 'Kıvırcık', dress: 'Elbise', hoodie: 'Kapüşonlu', uniform: 'Üniforma', kimono: 'Kimono', overalls: 'Tulum', robe: 'Cüppe', bubbles: 'Baloncuklar', sparks: 'Kıvılcımlar', wave: 'El salla', dance: 'Dans et', spin: 'Dön', flip: 'Takla', roll: 'Yuvarlan', stretch: 'Esne', eat: 'Ye', read: 'Oku', work: 'Çalış', peek: 'Gizlice bak', sneeze: 'Hapşır', love: 'Sevgi', sing: 'Şarkı söyle', cheer: 'Sevin', shy: 'Utan', wiggle: 'Kıpırda' } as Record<string, string>,
    groups: { body: 'Gövde', face: 'Yüz', wear: 'Giysi', colour: 'Renk', soul: 'Huy' },
    parts: { body: 'Gövde', ears: 'Kulak', eyes: 'Göz', mouth: 'Ağız', cheeks: 'Yanak', coat: 'Desen', tail: 'Kuyruk', wings: 'Kanat', hat: 'Baş', neck: 'Boyun', hair: 'Saç', outfit: 'Kıyafet', aura: 'Çevresi' },
    inks: { fur: 'Tüy ya da ten', soft: 'İkinci renk', wear: 'Giysi', eye: 'Göz', mane: 'Saç' }, sizes: { wide: 'Genişlik', tall: 'Boy', gap: 'Göz arası', look: 'Göz boyu' },
    tempers: { calm: ['Sakin', 'Çok oturur, az konuşur'], playful: ['Oyuncu', 'Zıplar, döner, dans eder'], curious: ['Meraklı', 'Etrafa bakar, yeni şeyler sorar'], sleepy: ['Uykucu', 'Fırsat buldukça kestirir'], cheeky: ['Yaramaz', 'Takılır, saklanır, sürpriz yapar'] },
  },
  en: {
    figure: {
      sub: 'A living companion in three dimensions.', build: 'Who', him: 'Boy', her: 'Girl', halo: 'Halo', ears: 'Cat ears', name: 'Luno',
      inks: { main: 'Coat', suit: 'Trousers and suit', cloth: 'Armour and vest', trim: 'Metal', lining: 'Lining', locks: 'Hair', light: 'Light' },
      own: 'A 3D character of your own', bring: 'Add an FBX, VRM or GLB', ownSub: 'Choose the file or drop it on the window. An FBX with a skeleton is enough; the pictures beside it are found. It stays on this PC and is not shared with the pack.', back: 'Back to our character', bad: 'This file has no human skeleton, or it could not be read.', big: 'The file is too large (80 MB at most).', none: 'This PC could not draw the 3D character.',
      cost: 'It uses more memory and graphics power than a drawn pet. It is drawn slowly while it stands, and stops while you are away or an app fills the screen.',
    },
    luna: 'A companion of your own is part of Luna. Try everything here; it moves in when Luna is open.',
    title: 'Pet studio', open: 'Make a pet of your own', openSub: (n: string) => `Its parts alone make ${n} different pets; colours and sizes come on top.`, edit: 'Change your pet',
    name: 'Name', unnamed: 'Mochi', surprise: 'Surprise me', save: 'This one is mine', saved: (n: string) => `${n} lives with you now.`, starts: 'Begin with one', tricks: 'What it does', own: 'Bring your own drawing', ownSub: 'A PNG, WebP or GIF with a clear background is best. It hops, sleeps and dances.', ownBad: 'This picture could not be opened.', close: 'Close', ways: { figure: '3D character', made: 'Put it together', drawn: 'Draw it yourself' },
    together: (days: number, pats: number) => `Together for ${days} days · petted ${pats} times`,
    mind: {
      title: 'Speaks its own words', sub: 'The AI on this PC writes what your pet says, for you. Right-click it to write to it; it remembers what you last talked about. None of it leaves this PC.',
      about: 'Who is it, and what should it know about you?', ph: 'For example: A little smug but loving. My name is Deniz, I like coffee and rain.', forget: 'Forget what we said',
    },
    habits: {
      title: 'Learns my habits', sub: 'It notices what you often do and asks “shall I?”. Kept sealed on this PC only; no AI and no internet.', none: 'Nothing learned yet. Doing one thing after another on three different days is enough.', wipe: 'Forget everything', forget: 'Forget', state: 'What it does', ask: 'Ask me', always: 'Always do it', never: 'Never ask',
      line: { app: (w: string, a: string) => `${a} → ${w}`, song: (w: string, a: string) => `${a} → “${w}”`, music: (_: string, a: string) => `${a} → music`, focus: (_: string, a: string) => `${a} → 25 minutes of focus`, break: (_: string, __: string) => 'A break after long work', dark: (_: string, __: string) => 'Dark mode at night' },
    },
    words: { round: 'Round', egg: 'Egg', bean: 'Bean', pear: 'Pear', square: 'Square', drop: 'Drop', ghost: 'Ghost', cloud: 'Cloud', chibi: 'Chibi', none: 'None', cat: 'Cat', fox: 'Fox', bunny: 'Bunny', bear: 'Bear', dog: 'Dog', horns: 'Horns', antenna: 'Antenna', leaf: 'Leaf', shine: 'Shiny', dot: 'Dots', big: 'Big', sleepy: 'Sleepy', star: 'Star', button: 'Buttons', anime: 'Anime', visor: 'Visor', smile: 'Smile', fang: 'Fang', tiny: 'Tiny', beak: 'Beak', open: 'Open', blush: 'Blush', freckles: 'Freckles', hearts: 'Hearts', belly: 'Belly', mask: 'Mask', spots: 'Spots', stripes: 'Stripes', patch: 'Patch', stars: 'Stars', moon: 'Moon', puff: 'Puff', dragon: 'Dragon', comet: 'Comet', angel: 'Angel', bat: 'Bat', fairy: 'Fairy', crown: 'Crown', beanie: 'Beanie', party: 'Party hat', halo: 'Halo', witch: 'Witch hat', flower: 'Flower', phones: 'Headphones', cap: 'Cap', bow: 'Bow', sprout: 'Sprout', scarf: 'Scarf', bowtie: 'Bow tie', bell: 'Bell', cape: 'Cape', pendant: 'Pendant', bob: 'Bob', long: 'Long', twin: 'Twin tails', pony: 'Ponytail', short: 'Short', spiky: 'Spiky', buns: 'Buns', curly: 'Curly', dress: 'Dress', hoodie: 'Hoodie', uniform: 'Uniform', kimono: 'Kimono', overalls: 'Overalls', robe: 'Robe', bubbles: 'Bubbles', sparks: 'Sparks', wave: 'Wave', dance: 'Dance', spin: 'Spin', flip: 'Flip', roll: 'Roll', stretch: 'Stretch', eat: 'Eat', read: 'Read', work: 'Work', peek: 'Peek', sneeze: 'Sneeze', love: 'Love', sing: 'Sing', cheer: 'Cheer', shy: 'Be shy', wiggle: 'Wiggle' } as Record<string, string>,
    groups: { body: 'Body', face: 'Face', wear: 'Clothes', colour: 'Colour', soul: 'Temper' },
    parts: { body: 'Body', ears: 'Ears', eyes: 'Eyes', mouth: 'Mouth', cheeks: 'Cheeks', coat: 'Coat', tail: 'Tail', wings: 'Wings', hat: 'Head', neck: 'Neck', hair: 'Hair', outfit: 'Outfit', aura: 'Around it' },
    inks: { fur: 'Fur or skin', soft: 'Second colour', wear: 'Clothes', eye: 'Eyes', mane: 'Hair' }, sizes: { wide: 'Width', tall: 'Height', gap: 'Between the eyes', look: 'Size of the eyes' },
    tempers: { calm: ['Calm', 'Sits a lot, says little'], playful: ['Playful', 'Hops, spins and dances'], curious: ['Curious', 'Looks around, asks things'], sleepy: ['Sleepy', 'Naps whenever it can'], cheeky: ['Cheeky', 'Teases, hides, surprises'] },
  },
};
