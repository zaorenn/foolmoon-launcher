// The words of src/settings/update.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    family: 'Diğer FoolMoon uygulamaları', familySub: 'Dosya gezgini, tarayıcı, görev yöneticisi: kur, güncelle, kaldır', familyOpen: 'Uygulamaları aç',
    title: 'Güncellemeler', check: 'Şimdi denetle', checking: 'Denetleniyor…', install: (v: string) => `${v} sürümüne güncelle`,
    ready: (v: string) => `FoolMoon ${v} çıktı. Güncelle’ye basınca indirilir, doğrulanır ve kurulur; FoolMoon kapanıp yeni sürümüyle açılır. Ayarların ve sohbetlerin kalır.`,
    readyBeta: (v: string) => `Beta: FoolMoon ${v} çıktı. Herkese gelmeden önceki sürüm; arada bir hata çıkabilir. Güncelle’ye basınca indirilir, doğrulanır ve kurulur.`,
    held: (v: string) => `FoolMoon ${v} birkaç gün içinde bilgisayar bilgisayar dağıtılıyor; sıra buna gelince notch’ta haber verilir. Beklemek istemezsen Şimdi denetle’ye bas.`,
    beta: 'Beta sürümlerini de al', betaSub: 'Yeni sürümler herkese çıkmadan önce gelir; arada bir hata çıkabilir. Şu an bir beta kullanıyorsan, kapalıyken de kararlı sürüm çıkana kadar yeni betalar sana haber verilir.',
    leaveBeta: 'Bir sonraki kararlı sürümde betadan çık', leaveBetaSub: 'Açıkken yeni betalar önerilmez; bir sonraki kararlı sürüm çıktığında ona geçersin.',
    upToDate: (when: string) => `Güncel. Son denetim: ${when}.`, never: 'Yeni sürümler GitHub’dan denetlenir.', failed: (e: string) => `Denetlenemedi: ${e}`,
    loading: (n: number) => `İndiriliyor… %${n}`, cancel: 'İptal', restarting: 'Kuruluyor; FoolMoon birazdan yeniden açılacak.', notes: 'Bu sürümde',
    auto: 'Güncellemeleri kendiliğinden denetle', autoSub: 'Açılıştan bir dakika sonra ve altı saatte bir GitHub’a sorar; yeni sürüm çıkınca notch’ta haber verir. Sen basmadan hiçbir şey indirilmez.',
  },
  en: {
    family: 'Other FoolMoon Apps', familySub: 'File manager, browser, task manager: install, update, remove', familyOpen: 'Open Apps',
    title: 'Updates', check: 'Check now', checking: 'Checking…', install: (v: string) => `Update to ${v}`,
    ready: (v: string) => `FoolMoon ${v} is out. Update downloads it, checks it and installs it; FoolMoon closes and comes back as the new version. Your settings and conversations stay.`,
    readyBeta: (v: string) => `Beta: FoolMoon ${v} is out. It comes before everyone gets it, so something may break now and then. Update downloads it, checks it and installs it.`,
    held: (v: string) => `FoolMoon ${v} is going out a few PCs at a time over the next days; the notch says so when it is this one’s turn. Press Check now to get it today.`,
    beta: 'Get beta versions too', betaSub: 'New versions arrive before everyone gets them; something may break now and then. While you are on a beta you hear of the next ones even with this off, until a stable version is out.',
    leaveBeta: 'Exit beta at the next stable release', leaveBetaSub: 'When on, newer betas are skipped until the next stable release is published.',
    upToDate: (when: string) => `Up to date. Last checked ${when}.`, never: 'New versions are checked on GitHub.', failed: (e: string) => `Couldn’t check: ${e}`,
    loading: (n: number) => `Downloading… ${n}%`, cancel: 'Cancel', restarting: 'Installing; FoolMoon will be back in a moment.', notes: 'In this version',
    auto: 'Check for updates by itself', autoSub: 'Asks GitHub a minute after start and every six hours, and says so in the notch when a new version is out. Nothing downloads until you press Update.',
  },
};
