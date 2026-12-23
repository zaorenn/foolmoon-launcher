// The words of src/settings/devices.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    title: 'Ay Köprüsü', lead: 'Telefonun ve diğer bilgisayarların, bu bilgisayarın yanında.',
    p1: 'Telefon bildirimlerini notch’tan gör ve cevapla', p2: 'Dosya, fotoğraf ve pano iki tarafta', p3: 'Telefonu touchpad ve klavye yap, müziğini yönet',
    safe: 'Her şey ev ağında, cihazlar arasında şifreli gider; hiçbir sunucudan geçmez. Yalnız eşleştirdiğin cihazlar bağlanabilir.',
    on: 'Köprü', onSub: 'Eşleştirdiğin cihazlar bu bilgisayarı ağda bulabilsin', turnOn: 'Köprüyü aç', turning: 'Açılıyor…',
    need: 'Köprü, MoonFiles ile çalışır.', install: 'MoonFiles’ı kur', installing: 'Kuruluyor…',
    addTitle: 'Cihaz ekle', aPhone: 'Telefon', aPc: 'Bilgisayar', c1: 'Diğer bilgisayara FoolMoon’u kur, orada da Ayarlar ▸ Cihazlar’dan köprüyü aç', c2: 'İki bilgisayar aynı ağda olsun, ikisinde de “Görün”e bas', c3: 'Aşağıda “Yakındakiler”de çıkınca “Eşleştir”e bas, iki ekrandaki altı rakamı karşılaştır', s1: 'Telefona Ay Köprüsü uygulamasını kur', s2: 'Telefon ve bilgisayar aynı Wi-Fi’da olsun', s3: 'Uygulamada “Bilgisayar ekle”ye dokun, bu kodu okut', getApp: 'Uygulamayı indir', copyLink: 'Bağlantıyı kopyala', copied: 'Kopyalandı', qr: 'Eşleştirme karekodu', noAddress: 'Bu bilgisayar bir ağa bağlı değil.',
    mine: 'Cihazların', none: 'Henüz eşleştirilmiş cihaz yok.', near: 'Yakındakiler', nearSub: 'Aynı ağda, eşleştirilmemiş cihazlar', pair: 'Eşleştir', pairing: 'İki ekrandaki kodu karşılaştır',
    here: 'bağlı', away: 'ağda değil', charging: 'şarjda', files: 'Dosya gönder', clip: 'Panoyu gönder', page: 'Tarayıcıdaki sayfayı orada aç', ring: 'Çaldır', ringOff: 'Sustur', forget: 'Eşleşmeyi kaldır', forgetSure: 'Kaldırılsın mı?', keep: 'Vazgeç', sent: (n: number) => (n === 1 ? 'Dosya gönderildi' : `${n} dosya gönderildi`), clipSent: 'Pano gönderildi', noClip: 'Panoda yazı yok',
    remote: 'Cihazlarım bu bilgisayarı kullanabilsin', remoteSub: 'Eşleştirdiğin telefon touchpad ve klavye olur, uzaktan Moon’a iş söyler; yanındaki bilgisayarının faresi ve klavyesi buraya geçebilir. Kapalıyken hiçbiri burada tuşa basamaz.',
    clips: 'Pano bilgisayarlarımda ortak olsun', clipsSub: 'Burada kopyaladığın metin, eşleştirdiğin bilgisayarlarda da yapıştırılabilir. Parola yöneticisinden kopyaladıkların hiçbir cihaza gitmez.',
    everyone: 'On dakika herkese görün', everyoneSub: 'Eşleştirilmemiş cihazlar bu bilgisayarı on dakika boyunca görür', show: 'Görün', shown: 'On dakika görünür',
    name: (n: string) => `Bu bilgisayarın adı: ${n}`,
  },
  en: {
    title: 'Moon Bridge', lead: 'Your phone and your other PCs, side by side with this one.',
    p1: 'See and answer the phone’s notifications in the notch', p2: 'Files, photos and the clipboard on both sides', p3: 'The phone as a touchpad and keyboard, and its music from here',
    safe: 'Everything stays on your home network, encrypted between the devices; no server is involved. Only devices you paired can connect.',
    on: 'Bridge', onSub: 'Let the devices you paired find this PC on the network', turnOn: 'Turn the bridge on', turning: 'Turning on…',
    need: 'The bridge works through MoonFiles.', install: 'Install MoonFiles', installing: 'Installing…',
    addTitle: 'Add a device', aPhone: 'Phone', aPc: 'PC', c1: 'Install FoolMoon on the other PC and turn the bridge on there too, in Settings ▸ Devices', c2: 'Have both PCs on the same network and press “Show” on both', c3: 'When it appears under “Nearby” below, press “Pair” and compare the six digits on both screens', s1: 'Install Moon Bridge on the phone', s2: 'Have the phone and the PC on the same Wi-Fi', s3: 'Tap “Add a computer” in the app and scan this code', getApp: 'Get the app', copyLink: 'Copy the link', copied: 'Copied', qr: 'Pairing QR code', noAddress: 'This PC is not on a network.',
    mine: 'Your devices', none: 'No device is paired yet.', near: 'Nearby', nearSub: 'On the same network, not paired', pair: 'Pair', pairing: 'Compare the code on both screens',
    here: 'connected', away: 'not on the network', charging: 'charging', files: 'Send files', clip: 'Send clipboard', page: 'Open the browser’s page there', ring: 'Ring it', ringOff: 'Stop', forget: 'Unpair', forgetSure: 'Unpair it?', keep: 'Keep it', sent: (n: number) => (n === 1 ? 'The file was sent' : `${n} files were sent`), clipSent: 'Clipboard sent', noClip: 'No text on the clipboard',
    remote: 'Let my devices use this PC', remoteSub: 'A phone you paired becomes a touchpad and keyboard and can tell Moon what to do from afar, and the mouse and keyboard of your PC beside this one can cross over. While this is off none of them can press a key here.',
    clips: 'One clipboard for my PCs', clipsSub: 'Text you copy here can be pasted on the PCs you paired. What you copy from a password manager goes to no device.',
    everyone: 'Show to everyone for ten minutes', everyoneSub: 'Devices that are not paired see this PC for ten minutes', show: 'Show', shown: 'Shown for ten minutes',
    name: (n: string) => `This PC’s name: ${n}`,
  },
};
