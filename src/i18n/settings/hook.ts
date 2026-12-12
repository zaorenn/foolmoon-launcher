// The words of src/settings/hook.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    title: 'Klavye kancası', kill: 'Ctrl+Alt+Shift+F12 ya da tepsi menüsü de açıp kapatır.',
    ok: 'Çalışıyor: Windows tuşu, konuşma tuşları ve kısaltmalar FoolMoon’dan geçiyor.',
    drops: (n: number) => `Windows kancayı ${n} kez düşürdü; her seferinde fark edilip geri takıldı.`,
    slow: (n: number, ms: number) => `${n} tuş geç yanıtlandı (en yavaşı ${ms} ms).`,
    off: 'Kapalı: Windows tuşu, konuşma tuşları ve kısaltmalar olduğu gibi Windows’a gidiyor. Alt+Space yine çalışır.',
    game: (g: string) => `Hile koruması çalışıyor (${g}): oyun kapanana kadar klavye Windows’ta; Windows tuşu Başlat’ı açar, konuşma tuşu çalışmaz.`,
    games: 'Hile korumalı oyunlarda da açık kalsın', gamesSub: 'Kapalıyken EasyAntiCheat, BattlEye, Vanguard ya da FACEIT çalışırken kanca kendiliğinden çekilir; oyunun tek bir tuşu bile FoolMoon’dan geçmez. Açarsan riski sen alırsın.',
  },
  en: {
    title: 'Keyboard hook', kill: 'Ctrl+Alt+Shift+F12 or the tray menu switch it too.',
    ok: 'Working: the Windows key, the talk keys and snippets go through FoolMoon.',
    drops: (n: number) => `Windows dropped the hook ${n} times; each time it was noticed and put back.`,
    slow: (n: number, ms: number) => `${n} keys were answered late (slowest ${ms} ms).`,
    off: 'Off: the Windows key, the talk keys and snippets go to Windows as they are. Alt+Space still works.',
    game: (g: string) => `An anti-cheat is running (${g}): the keyboard stays with Windows until the game closes; the Windows key opens Start and the talk key does nothing.`,
    games: 'Keep it in games with anti-cheat too', gamesSub: 'Off: while EasyAntiCheat, BattlEye, Vanguard or FACEIT runs, the hook steps aside by itself, so not a single key of the game passes through FoolMoon. Turn this on at your own risk.',
  },
};
