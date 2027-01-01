// The words of src/settings/lunacard.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).
export const TEXT = {
  tr: {
    card: 'Luna kartı', yours: 'Kartın', edit: 'Kartını tasarla', close: 'Atölyeyi kapat', turn: 'Arkasını çevir', back: 'Önünü çevir', save: 'Resim olarak kaydet', surprise: 'Şaşırt beni',
    /** Under the big number on the back, and beside the name. */
    for: (d: number) => { const y = Math.floor(d / 365), m = Math.floor((d % 365) / 30); return d < 1 ? 'Luna' : d < 30 ? `${d} gündür Luna` : d < 365 ? `${Math.floor(d / 30)} aydır Luna` : m ? `${y} yıl ${m} aydır Luna` : `${y} yıldır Luna`; },
    unit: (d: number) => (d < 30 ? 'gün Luna' : 'ay Luna'), total: (d: number) => `Toplam ${d} gün`, first: 'İlk destekçi', new: 'Henüz Luna değil',
    metal: 'Malzeme', metals: { ceramic: 'Seramik', silver: 'Gümüş', blood: 'Koyu metal', glass: 'Buzlu cam', liquid: 'Sıvı metal', ember: 'Gren', eclipse: 'Tutulma', moonstone: 'Ay taşı' },
    at: (d: number) => (d < 365 ? `${d / 30} ay dolunca` : `${d / 365} yıl dolunca`),
    notYet: (m: string, when: string, now: string) => `${m} ${when} açılır. Burada deneyebilirsin; o güne kadar profilinde ${now} görünür.`,
    colour: 'Renk', marking: 'Desen', markings: { none: 'Düz', folds: 'Kıvrım', rosette: 'Rozet', lines: 'Yükselti', rings: 'Halkalar', craters: 'Kraterler' }, own: 'Desenin hesabından doğar; aynısı başka kimsede çıkmaz.',
    depth: 'Desen derinliği', gloss: 'Parlaklık', figure: 'Simge', figures: { moon: 'Ay', logo: 'Logo', pet: 'Yoldaşım' }, noPet: 'Kendi yoldaşını seçince burada o görünür.',
    name: 'Ad', namePh: 'Adın', line: 'Kısa söz', linePh: 'İstersen bir cümle', hand: 'Yazı', hands: { round: 'Yuvarlak', plain: 'Sade', mono: 'Daktilo' },
    sign: 'İmza', signSub: 'Fareyle ya da kalemle buraya at.', wipe: 'Sil',
    light: 'Arka ışık', scenes: { silk: 'İpek', dunes: 'Kumul', aurora: 'Kutup ışığı', nebula: 'Bulutsu', eclipse: 'Tutulma', ripples: 'Dalga', reeds: 'Nervürlü cam', calm: 'Sakin' }, lightColour: 'Işığın rengi',
    tryIt: 'Kartını şimdi hazırla. Luna’yı açınca profiline bu hâliyle geçer.', ended: 'Luna bitti, kartının ışığı söndü. Yeniden açınca aynı kart kaldığı yerden sürer.', plain: 'Ücretsiz kartın. Luna ile malzemeleri, deseni ve ışığı da seçersin.', more: 'Luna’ya bak',
    pic: 'Kartın, resim olarak', picSub: 'Kopyala ya da kaydet. Üstünde yalnızca kartta gördüklerin olur.',
  },
  en: {
    card: 'Luna card', yours: 'Your card', edit: 'Design your card', close: 'Close the workshop', turn: 'Turn it over', back: 'Turn it back', save: 'Save as a picture', surprise: 'Surprise me',
    for: (d: number) => { const n = (v: number, w: string) => `${v} ${w}${v === 1 ? '' : 's'}`, y = Math.floor(d / 365), m = Math.floor((d % 365) / 30); return d < 1 ? 'Luna' : d < 30 ? `Luna for ${n(d, 'day')}` : d < 365 ? `Luna for ${n(Math.floor(d / 30), 'month')}` : `Luna for ${n(y, 'year')}${m ? ` ${n(m, 'month')}` : ''}`; },
    unit: (d: number) => (d < 30 ? (d === 1 ? 'day of Luna' : 'days of Luna') : d < 60 ? 'month of Luna' : 'months of Luna'), total: (d: number) => `${d} ${d === 1 ? 'day' : 'days'} in all`, first: 'First supporter', new: 'Not Luna yet',
    metal: 'Made of', metals: { ceramic: 'Ceramic', silver: 'Silver', blood: 'Dark metal', glass: 'Frosted glass', liquid: 'Liquid metal', ember: 'Film grain', eclipse: 'Eclipse', moonstone: 'Moonstone' },
    at: (d: number) => (d < 365 ? `after ${d / 30} months` : `after ${d / 365} year${d > 365 ? 's' : ''}`),
    notYet: (m: string, when: string, now: string) => `${m} opens ${when}. You can try it here; until then your profile shows ${now}.`,
    colour: 'Colour', marking: 'Marking', markings: { none: 'None', folds: 'Folds', rosette: 'Rosette', lines: 'Heights', rings: 'Rings', craters: 'Craters' }, own: 'It grows out of your account; nobody else has the same one.',
    depth: 'How deep', gloss: 'Shine', figure: 'Emblem', figures: { moon: 'Moon', logo: 'Logo', pet: 'My companion' }, noPet: 'Once you have a companion of your own, it shows here.',
    name: 'Name', namePh: 'Your name', line: 'A few words', linePh: 'Anything you like', hand: 'Lettering', hands: { round: 'Round', plain: 'Plain', mono: 'Typewriter' },
    sign: 'Signature', signSub: 'Sign here with the mouse or a pen.', wipe: 'Clear',
    light: 'Light behind it', scenes: { silk: 'Silk', dunes: 'Dunes', aurora: 'Aurora', nebula: 'Nebula', eclipse: 'Eclipse', ripples: 'Ripples', reeds: 'Reeded glass', calm: 'Calm' }, lightColour: 'Colour of the light',
    tryIt: 'Make your card now. Once Luna is open it goes on your profile just like this.', ended: 'Luna is over and the light has gone out of your card. Open it again and the same card goes on from here.', plain: 'Your free card. With Luna you also choose what it is made of, its marking and its light.', more: 'See Luna',
    pic: 'Your card as a picture', picSub: 'Copy it or keep it. Only what you see on the card is in it.',
  },
};
