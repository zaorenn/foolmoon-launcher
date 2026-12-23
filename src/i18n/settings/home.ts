// The words of Settings' first page (src/settings/home.tsx), in Turkish and English.

export const TEXT = {
  tr: {
    change: 'Görünümü değiştir', looks: 'Hazır görünümler', often: 'Sık kullanılanlar', set: 'Ayarla', more: (t: string) => `${t}: bütün ayarları`,
    weight: 'FoolMoon ne kadar yer kaplasın?', uses: (mb: number) => `şu an ${mb} MB`,
    w: { light: 'Hafif', mid: 'Dengeli', full: 'Tam' } as Record<string, string>,
    wSub: {
      light: 'Kısa canlandırmalar; evcil hayvan, widget’lar ve sesle uyandırma kapalı. Kullanılmayan modeller 5 dakikada bellekten çıkar.',
      mid: 'Bütün canlandırmalar ve evcil hayvan açık, widget’lar kapalı. Modeller 10 dakikada bellekten çıkar.',
      full: 'Canlandırmalar, evcil hayvan ve widget’lar açık. Modeller bir saat bellekte kalır, hemen cevap verir.',
      own: 'Kendi seçtiğin ayarlar geçerli. Birini seçersen Ctrl+Z ile geri dönebilirsin.',
    } as Record<string, string>,
    win: 'Windows tuşu', winSub: 'Tek basışta aramayı açar', dock: 'Görev çubuğu', dockSub: 'Windows’unkinin yerine FoolMoon’unki', dockNeeds: 'MoonFiles kurulu olmalı', widgets: 'Widget’lar', widgetsSub: 'Masaüstünde saat, hava, müzik',
    msgs: 'Mesajlar çentikte', msgsSub: 'Gör ve oradan cevapla', phone: 'Telefon ve bilgisayarlar', phoneSub: 'Dosya, pano, bildirim ve kumanda', phoneHas: (h: number, n: number) => (h ? `${h} cihaz bağlı` : `${n} cihaz eşli, şu an uzakta`),
    call: 'MoonCall', callSub: 'Arkadaşlarla mesaj, arama, havuz', callFail: 'MoonCall açılamadı.', wake: '“Hey Moon”', wakeSub: 'Elini kullanmadan sor', pet: 'Moon Pet', petSub: 'Görev çubuğunda gezen ay',
    sounds: 'Sesler', soundsSub: 'Küçük dokunuş sesleri', start: 'Windows ile başla', startSub: 'Açılışta hazır olur',
    rest: 'Diğer genel ayarlar',
  },
  en: {
    change: 'Change the look', looks: 'Ready looks', often: 'Used most', set: 'Set up', more: (t: string) => `${t}: all settings`,
    weight: 'How much may FoolMoon take?', uses: (mb: number) => `${mb} MB now`,
    w: { light: 'Light', mid: 'Balanced', full: 'Full' } as Record<string, string>,
    wSub: {
      light: 'Short animations; the pet, the widgets and waking by voice are off. Unused models leave memory after 5 minutes.',
      mid: 'All animations and the pet are on, the widgets off. Models leave memory after 10 minutes.',
      full: 'Animations, the pet and the widgets are on. Models stay in memory for an hour and answer at once.',
      own: 'Your own settings are on. Pick one of these and Ctrl+Z brings yours back.',
    } as Record<string, string>,
    win: 'Windows key', winSub: 'One press opens search', dock: 'Taskbar', dockSub: 'FoolMoon’s instead of Windows’', dockNeeds: 'Needs MoonFiles', widgets: 'Widgets', widgetsSub: 'A clock, weather, music on the desktop',
    msgs: 'Messages in the notch', msgsSub: 'See them and answer there', phone: 'Phone and PCs', phoneSub: 'Files, clipboard, notifications, remote', phoneHas: (h: number, n: number) => (h ? `${h} connected` : `${n} paired, away right now`),
    call: 'MoonCall', callSub: 'Messages, calls and a pool with friends', callFail: 'MoonCall could not be turned on.', wake: '“Hey Moon”', wakeSub: 'Ask without your hands', pet: 'Moon Pet', petSub: 'A moon that walks on the taskbar',
    sounds: 'Sounds', soundsSub: 'Small sounds of touch', start: 'Start with Windows', startSub: 'Ready when you sign in',
    rest: 'Other general settings',
  },
};
