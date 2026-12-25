// The words of src/ui/tour.tsx, in Turkish and English. Both languages need the same keys, and a tour the same steps.

export const T = {
  tr: {
    next: 'İleri', skip: 'Geç', done: 'Anladım',
    title: 'Mini turlar', sub: 'Her pencerenin kısa tanıtımı. İstediğini yeniden izle.', first: 'Yeni bir pencerede ipucu göster', firstSub: 'Bir pencereyi ilk açtığında birkaç kısa ipucu çıkar.', show: 'Göster',
    tours: {
      launcher: { name: 'Launcher', steps: [
        ['Buraya yaz', 'Uygulama, dosya ya da hesap: “100 usd try”, “5 km to mi”. Sonuç yazarken gelir.'],
        ['Ok tuşlarıyla seç', 'Enter açar. Sık açtıkların zamanla üste çıkar.'],
        ['Bir sonuçla daha çok şey', 'Ctrl+K o sonuçla yapılabilecek her şeyi gösterir: yönetici olarak aç, favorilere ekle, adını kopyala.'],
        ['Menü', 'Ayarlar, tema ve bütün komutların listesi burada.'],
      ] },
      clip: { name: 'Pano geçmişi', steps: [
        ['Kopyaladıklarında ara', 'Metin, bağlantı ve resimler burada durur.'],
        ['Seç ve yapıştır', 'Enter, seçileni az önce çalıştığın pencereye yapıştırır.'],
        ['Kaybolmasın', 'Ctrl+K ile sabitleyebilir, silebilir ya da resimdeki yazıyı çıkarabilirsin.'],
      ] },
      files: { name: 'Dosya arama', steps: [
        ['Adından bir parça yeter', 'Yazdıkça bulur; Enter açar.'],
        ['Açmadan da olur', 'Ctrl+K ile göz at, klasöründe göster ya da yolunu kopyala.'],
      ] },
      shots: { name: 'Ekran görüntüleri', steps: [
        ['Aldığın bütün görüntüler', 'İçindeki yazıyla da aranır: bir faturayı tutarını yazarak bulabilirsin.'],
        ['Kullan', 'Ctrl+K ile üstüne çiz, yazısını kopyala ya da ekrana iğnele.'],
      ] },
      chat: { name: 'MoonAgent konuşmaları', steps: [
        ['Yeni konuşma', 'Konu değişince yenisini aç; MoonAgent eskisini karıştırmaz.'],
        ['Eskiler burada', 'Adından ya da son sözünden bulunur.'],
        ['İşi anlat', '“Masaüstündeki resimleri tarihe göre klasörle” gibi. Silme gibi önemli adımlarda önce sana sorar.'],
      ] },
      call: { name: 'MoonCall', steps: [
        ['Arkadaş ya da grup ekle', 'Kullanıcı adıyla ya da davet koduyla. Kabul etmeyen sana ulaşamaz, sen de ona.'],
        ['Sen', 'Ne yaptığını arkadaşlarına buradan söyle.'],
        ['Ayarlar', 'Resmin, profil efektin ve mikrofonun burada. Kurtarma anahtarını kaydet; yeni bilgisayarda konuşmaların onunla geri gelir.'],
      ] },
      play: { name: 'MoonPlay', steps: [
        ['Bütün oyunların tek yerde', 'Steam, Epic ve diğer mağazalardan. Bir oyunun sayfasında fiyatlarını yan yana görürsün.'],
        ['Doğrudan yaz', 'Bir oyunun adını yazmaya başla; önce kutuya tıklaman gerekmez.'],
        ['Kayıtların yedeği', 'Oyun kayıtlarının kopyasını tutmayı buradan açıp kapat.'],
      ] },
      settings: { name: 'Ayarlar', steps: [
        ['Ayar ara', 'Hangi sayfada olduğunu bilmen gerekmez: “ses”, “köşe” ya da “kısayol” yaz.'],
        ['Rahatça dene', 'Beğenmediğini geri al: Ctrl+Z.'],
        ['Gizlilik seviyeleri', 'Dolunaydan Yeni Aya dört seviye. Sonuncusunda FoolMoon’un bütün bağlantıları kapanır.'],
        ['Kılavuz', 'Bütün özellikler ve bu turlar burada; istediğin zaman yeniden aç.'],
      ] },
    },
  },
  en: {
    next: 'Next', skip: 'Skip', done: 'Got it',
    title: 'Short tours', sub: 'A quick look at each window. Watch any of them again.', first: 'Show tips in a new window', firstSub: 'A few short tips the first time you open a window.', show: 'Show',
    tours: {
      launcher: { name: 'Launcher', steps: [
        ['Type here', 'An app, a file or a sum: “100 usd try”, “5 km to mi”. Answers come as you type.'],
        ['Pick with the arrow keys', 'Enter opens it. What you open often moves up over time.'],
        ['More with a result', 'Ctrl+K lists everything you can do with it: run as administrator, add to favourites, copy its name.'],
        ['Menu', 'Settings, the theme and the list of all commands are here.'],
      ] },
      clip: { name: 'Clipboard history', steps: [
        ['Search what you copied', 'Text, links and pictures stay here.'],
        ['Pick and paste', 'Enter pastes it into the window you were just working in.'],
        ['Keep it', 'With Ctrl+K you can pin it, delete it or take the text out of a picture.'],
      ] },
      files: { name: 'File search', steps: [
        ['A part of the name is enough', 'It finds as you type; Enter opens it.'],
        ['Without opening it', 'With Ctrl+K you can peek at it, show it in its folder or copy its path.'],
      ] },
      shots: { name: 'Screenshots', steps: [
        ['Every picture you took', 'They are found by the words in them too: find a bill by typing its amount.'],
        ['Use it', 'With Ctrl+K you can draw on it, copy its text or pin it to the screen.'],
      ] },
      chat: { name: 'MoonAgent conversations', steps: [
        ['New conversation', 'Start one when the subject changes, so MoonAgent does not mix the two.'],
        ['The old ones are here', 'Find one by its name or by the last thing said.'],
        ['Say what you need', 'Like “put the pictures on my desktop into folders by date”. It asks you first before big steps such as deleting.'],
      ] },
      call: { name: 'MoonCall', steps: [
        ['Add a friend or a group', 'By username or with an invite code. Nobody can reach you until you accept, nor you them.'],
        ['You', 'Tell your friends what you are up to here.'],
        ['Settings', 'Your picture, profile effect and microphone are here. Save your recovery key; it brings your conversations back on a new PC.'],
      ] },
      play: { name: 'MoonPlay', steps: [
        ['All your games in one place', 'From Steam, Epic and other stores. The page of a game shows its prices side by side.'],
        ['Just type', 'Start typing the name of a game; you do not have to click the box first.'],
        ['Copies of your saves', 'Turn keeping copies of your saved games on or off here.'],
      ] },
      settings: { name: 'Settings', steps: [
        ['Search the settings', 'No need to know the page: type “sound”, “corner” or “shortcut”.'],
        ['Try things freely', 'Take back what you do not like with Ctrl+Z.'],
        ['Privacy levels', 'Four levels from Full Moon to New Moon. At the last one all of FoolMoon’s connections are closed.'],
        ['Guide', 'Every feature and these tours are here; open them again whenever you like.'],
      ] },
    },
  },
};
