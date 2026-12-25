// The words of src/launcher/views/apps.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export type Told = { role: string; more: string };
const tr: Record<string, Told> = {
  moonfiles: { role: 'Dosya gezgini', more: 'Boşluk tuşuyla her dosyaya bakar, aynı ağdaki bilgisayarlara en hızlı yoldan gönderir. Launcher’daki dosya aramasına da cevap verir.' },
  moonbrowser: { role: 'Tarayıcı', more: 'Altında Firefox’un kendi motoru çalışır. Görünüşü buradaki malzemeyi izler, uzun süre bakmadığın sekmeleri uyutur.' },
  moontask: { role: 'Görev yöneticisi', more: 'Neyin çalıştığını, ne kadar yer tuttuğunu ve neyin kapatılabileceğini gösterir.' },
  mooncall: { role: 'Arkadaşlarınla konuş', more: 'Mesaj, sesli ve görüntülü arama, ekran paylaşımı ve gruplar. Mesajlar senin bilgisayarından arkadaşınınkine gider.' },
  moonplay: { role: 'Oyunların bir arada', more: 'Steam, Epic ve öbür mağazalardaki oyunlarını tek listede toplar, buradan başlatır ve fiyatları karşılaştırır.' },
  moonhub: { role: 'Artık gerekmiyor', more: 'Yaptığı her şey bu sayfaya taşındı. Kaldırman yeterli; ayarların ve anahtarın korunur.' },
};
const en: Record<string, Told> = {
  moonfiles: { role: 'File manager', more: 'Looks into any file with the space bar and sends to computers on the same network the fastest way there is. It also answers the launcher’s file search.' },
  moonbrowser: { role: 'Browser', more: 'Runs on Firefox’s own engine. It wears the material chosen here and puts tabs you have not looked at for a while to sleep.' },
  moontask: { role: 'Task manager', more: 'Shows what is running, how much room it takes and what can be closed.' },
  mooncall: { role: 'Talk to your friends', more: 'Messages, voice and video calls, screen sharing and groups. Messages go from your PC to your friend’s.' },
  moonplay: { role: 'All your games together', more: 'Gathers your games from Steam, Epic and the other stores in one list, starts them from here and compares prices.' },
  moonhub: { role: 'No longer needed', more: 'Everything it did has moved to this page. Just remove it; your settings and your key are kept.' },
};

export const T = {
  tr: {
    told: tr, chip: 'Uygulamalar', ph: 'FoolMoon uygulaması…', none: 'Böyle bir FoolMoon uygulaması yok.',
    here: 'Bu bilgisayarda', there: 'Kurulabilir', old: 'Eskiler', inside: 'FoolMoon’la gelir', insideSub: 'FoolMoon’un içinde hazır, ayrıca indirmek gerekmez.', ready: 'Kurulu', startMenu: 'Başlat menüsü', startOn: 'Kısayolu var', startOff: 'Kısayolu yok', start: 'Başlat menüsünde dursun',
    open: 'Aç', install: 'Kur', update: (v: string) => `${v} sürümüne güncelle`, updateAll: 'Hepsini güncelle', close: 'Kapat', closeHard: 'Kaydetmeden kapat', remove: 'Kaldır', removeAgain: 'Kaldırmak için tekrar bas',
    check: 'Güncellemeleri denetle', page: 'Sürüm notlarını aç', source: 'Kaynak kodu', cancel: 'İndirmeyi durdur', taskKey: 'Ctrl+Shift+Esc ile aç', forget: 'GitHub anahtarını unut',
    version: 'Sürüm', memory: 'Bellek', health: 'Sağlık', sound: 'bu hafta hiç çökmedi', crashed: (n: number, ago: string) => `bu hafta ${n} kez çöktü, son: ${ago}`, work: (p: number) => `işlemcinin %${p < 0.1 ? '0' : p.toFixed(1).replace('.', ',')} kadarı`, size: 'İndirme', license: 'Lisans', state: 'Durum', rests: 'Kapalı', beta: 'ön sürüm',
    hidden: 'Bu uygulamanın deposu gizli. Sürümlerini görmek için depoyu okuyabilen bir GitHub anahtarı gerekir; anahtar Windows’un Kimlik Bilgisi Yöneticisi’nde saklanır.', hiddenKey: 'Kayıtlı GitHub anahtarı bu depoyu göremiyor.', keyPh: 'GitHub anahtarı', keySave: 'Kaydet', keyTry: 'Deneniyor…',
    noRelease: 'Henüz yayınlanmış bir sürümü yok.', offline: 'GitHub’a ulaşılamadı.', stillOpen: (n: string) => `${n} kapanmadı. Kaydedilmemiş bir işi olabilir.`,
    checking: 'Denetleniyor…', checked: (t: string) => `${t} denetlendi`, never: 'Henüz denetlenmedi', news: (n: number) => `${n} güncelleme var`, starting: 'Başlıyor…', fresh: 'Yenilikler', dot: 'güncelleme var',
  },
  en: {
    told: en, chip: 'Apps', ph: 'FoolMoon app…', none: 'There is no FoolMoon app like that.',
    here: 'On This PC', there: 'Available', old: 'Retired', inside: 'Comes with FoolMoon', insideSub: 'Ready inside FoolMoon, nothing more to download.', ready: 'Installed', startMenu: 'Start menu', startOn: 'Has a shortcut', startOff: 'No shortcut', start: 'Keep in the Start Menu',
    open: 'Open', install: 'Install', update: (v: string) => `Update to ${v}`, updateAll: 'Update All', close: 'Close', closeHard: 'Close Without Saving', remove: 'Uninstall', removeAgain: 'Press again to uninstall',
    check: 'Check for Updates', page: 'Open Release Notes', source: 'Source Code', cancel: 'Stop the Download', taskKey: 'Open with Ctrl+Shift+Esc', forget: 'Forget the GitHub Key',
    version: 'Version', memory: 'Memory', health: 'Health', sound: 'no crash this week', crashed: (n: number, ago: string) => `crashed ${n === 1 ? 'once' : n + ' times'} this week, last ${ago}`, work: (p: number) => `${p < 0.1 ? '0' : p.toFixed(1)}% of the processor`, size: 'Download', license: 'License', state: 'State', rests: 'Closed', beta: 'pre-release',
    hidden: 'This app’s repository is private. Seeing its releases takes a GitHub key that can read it; the key is kept in Windows’ Credential Manager.', hiddenKey: 'The saved GitHub key cannot see this repository.', keyPh: 'GitHub key', keySave: 'Save', keyTry: 'Trying…',
    noRelease: 'It has no published release yet.', offline: 'GitHub couldn’t be reached.', stillOpen: (n: string) => `${n} didn’t close. It may have unsaved work.`,
    checking: 'Checking…', checked: (t: string) => `Checked ${t}`, never: 'Not checked yet', news: (n: number) => (n === 1 ? '1 update' : `${n} updates`), starting: 'Starting…', fresh: 'What’s New', dot: 'update available',
  },
};
