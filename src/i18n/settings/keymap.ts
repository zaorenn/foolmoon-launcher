// The words of src/settings/keymap.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    title: 'Boşta duran tuşlara iş ver', lead: 'Caps Lock gibi az kullandığın bir tuş, dokununca başka, basılı tutunca başka bir şey olsun. Aşağıdan tuşunu seç; klavyende bastığın tuş resimde yanar.',
    tap: 'Dokununca', hold: 'Basılı tutunca', same: 'Kendisi', none: 'Hiçbir şey', keys: 'Başka bir tuş', moon: 'FoolMoon', sys: 'Sistem', desks: 'Masalar',
    holds: { '': 'Aynısı', ctrl: 'Ctrl', alt: 'Alt', shift: 'Shift', all: 'Ctrl+Alt+Shift' } as Record<string, string>,
    names: { CapsLock: 'Caps Lock', ScrollLock: 'Scroll Lock', Pause: 'Pause', Insert: 'Insert', NumLock: 'Num Lock', Menu: 'Menü tuşu', RightCtrl: 'Sağ Ctrl', RightShift: 'Sağ Shift' } as Record<string, string>,
    to: { Escape: 'Esc', Backspace: 'Geri silme', Delete: 'Delete', Enter: 'Enter', Tab: 'Tab', Home: 'Home', End: 'End', PageUp: 'Page Up', PageDown: 'Page Down', CapsLock: 'Caps Lock', PrintScreen: 'Print Screen' } as Record<string, string>,
    ready: 'Hazır', find: 'Arama', escCtrl: 'Esc ve Ctrl', back: 'Geri silme', off: 'Kapalı', clear: 'Eski haline döndür', board: 'Klavye', talk: 'Bu tuş konuşarak yazmada kullanılıyor',
    said: (tap: string, hold: string) => (hold ? `Dokununca ${tap}, basılı tutunca ${hold}.` : `Basınca ${tap}.`), plain: 'Kendi işini yapıyor.',
    shift: 'Shift ile birlikte basınca yine kendisidir.', mods: 'Ctrl, Alt, Shift ya da Win ile birlikte basınca yine kendisidir.', free: 'Seçilebilir', did: 'İş verilmiş',
  },
  en: {
    title: 'Give idle keys a job', lead: 'Let a key you hardly use, like Caps Lock, be one thing when tapped and another when held. Pick your key below; the keys you press on your keyboard light up in the picture.',
    tap: 'When tapped', hold: 'When held', same: 'Itself', none: 'Nothing', keys: 'Another key', moon: 'FoolMoon', sys: 'System', desks: 'Desks',
    holds: { '': 'The same', ctrl: 'Ctrl', alt: 'Alt', shift: 'Shift', all: 'Ctrl+Alt+Shift' } as Record<string, string>,
    names: { CapsLock: 'Caps Lock', ScrollLock: 'Scroll Lock', Pause: 'Pause', Insert: 'Insert', NumLock: 'Num Lock', Menu: 'Menu key', RightCtrl: 'Right Ctrl', RightShift: 'Right Shift' } as Record<string, string>,
    to: { Escape: 'Esc', Backspace: 'Backspace', Delete: 'Delete', Enter: 'Enter', Tab: 'Tab', Home: 'Home', End: 'End', PageUp: 'Page Up', PageDown: 'Page Down', CapsLock: 'Caps Lock', PrintScreen: 'Print Screen' } as Record<string, string>,
    ready: 'Ready-made', find: 'Search', escCtrl: 'Esc and Ctrl', back: 'Backspace', off: 'Off', clear: 'Back to how it was', board: 'Keyboard', talk: 'This key is taken by dictation',
    said: (tap: string, hold: string) => (hold ? `Tapped: ${tap}. Held: ${hold}.` : `Pressed: ${tap}.`), plain: 'It does what it always did.',
    shift: 'With Shift it is itself again.', mods: 'With Ctrl, Alt, Shift or Win it is itself again.', free: 'Can be picked', did: 'Has a job',
  },
};
