// The words of src/settings/beside.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    title: 'Tek fare, tek klavye', sub: 'Diğer bilgisayarını masanda durduğu yere sürükle. Fareyi o kenardan itince imleç oraya geçer, klavye de onunla gider.',
    me: 'Bu bilgisayar', here: 'bağlı', away: 'ağda değil', keys: 'Sürükle ya da yön tuşlarıyla taşı',
    at: { none: 'yan yana değil', left: 'solda', right: 'sağda', top: 'üstte', bottom: 'altta' },
    edge: { left: 'sol', right: 'sağ', top: 'üst', bottom: 'alt' },
    drop: 'Ekranı bu bilgisayarın bir yanına bırak.',
    how: (n: string, e: string) => `Fareyi ${e} kenara dayayıp it: ${n} ekranına geçer. Aynı kenardan geri it ya da Ctrl+Alt+Backspace’e bas: geri döner.`,
    refused: (n: string) => `${n} izin vermiyor. Orada Ayarlar ▸ Cihazlar’dan “Cihazlarım bu bilgisayarı kullanabilsin”i aç.`,
  },
  en: {
    title: 'One mouse, one keyboard', sub: 'Drag your other PC to where it stands on your desk. Push the mouse over that edge and the pointer goes on there, and the keyboard with it.',
    me: 'This PC', here: 'connected', away: 'not on the network', keys: 'Drag it, or move it with the arrow keys',
    at: { none: 'not beside this PC', left: 'on the left', right: 'on the right', top: 'above', bottom: 'below' },
    edge: { left: 'left', right: 'right', top: 'top', bottom: 'bottom' },
    drop: 'Put the screen down at a side of this PC.',
    how: (n: string, e: string) => `Push the mouse against the ${e} edge and it goes over to ${n}. Push it back over the same edge, or press Ctrl+Alt+Backspace, and it comes home.`,
    refused: (n: string) => `${n} doesn’t allow it. Over there, turn on “Let my devices use this PC” in Settings ▸ Devices.`,
  },
};
