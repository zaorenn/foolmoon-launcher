// Made-up friends, a group and a conversation for MoonCall's window.
export const ME = 'a'.repeat(64), ELIF = 'b'.repeat(64), CAN = 'c'.repeat(64), ROOM = 'd'.repeat(32);
export const t0 = Date.UTC(2026, 11, 22, 9, 0);
export const friend = (id: string, name: string, hue: number, more = {}) => ({ id, name, nick: '', hue, seen: t0, blocked: false, muted: false, live: { way: 'direct', ms: 18 }, last: null, unread: 0, ...more });
export const SNAP = {
  on: true, runs: true, folder: 'C:\\Users\\someone\\Downloads\\MoonCall', online: true,
  me: { id: ME, name: 'Serra', hue: 224 }, ways: { helpers: 'free', own: '', hide: false },
  friends: [friend(ELIF, 'Elif', 350, { last: { id: '3', from: ELIF, at: t0 + 180_000, text: 'Akşam konuşalım mı?' }, unread: 1 }), friend(CAN, 'Can', 95, { live: null })],
  groups: [{ id: ROOM, name: 'Film gecesi', owner: ELIF, joined: false, muted: false, members: [{ id: ME, name: 'Serra', hue: 224, joined: false, live: null }, { id: ELIF, name: 'Elif', hue: 350, joined: true, live: { way: 'direct', ms: 18 } }], last: null, unread: 0 }],
  invites: [], waiting: [], call: null, ringing: null, moving: [],
};
/** A group whose call goes on without this PC. */
export const GOING = { ...SNAP, groups: [{ ...SNAP.groups[0], joined: true, going: 2 }] };
export const PAGE = [
  { id: '1', at: t0, text: 'Selam! https://github.com/zaorenn adresine bak.', to: [ELIF], got: [ELIF], seen: [ELIF] },
  { id: '2', from: ELIF, at: t0 + 60_000, file: { name: 'kurulum.exe', size: 12_400_000, way: 'offered', danger: true } },
  { id: '3', from: ELIF, at: t0 + 180_000, text: 'Akşam konuşalım mı?', re: '1', react: { [ME]: '👍' } },
  { id: '4', from: ELIF, at: t0 + 240_000, call: { kind: 'missed', secs: 0 } },
];
/** A widget as its code carries it (src/widgets/spec.ts). */
export const WIDGET = { v: 1, id: 'own-1', name: 'Ay saati', size: 's', skin: 'smoke', layers: [{ k: 'text', x: 16, y: 56, w: 128, h: 48, t: '{time}', size: 40, weight: 600, align: 'c', font: 'display' }] };
export const LOOK_PACK = { moonpack: 2, name: 'Bakır Gece', author: 'Elif', theme: { base: 'new', colors: { acc: '#D98A3A' }, look: { accent: '#D98A3A', material: 'frost', stone: '#2a1d12' } } };
export const thing = (id: string, kind: string, name: string, more = {}) => ({ id, by: ELIF, who: 'Elif', hue: 350, at: t0, kind, name, about: '', size: 0, code: '', danger: false, mine: false, canRemove: false, new: false, path: null, has: [], wanted: false, got: null, ...more });
/** What a pool has: one of each kind, one on this PC, one on its way. */
export const POOL = [
  thing('p1', 'file', 'Tatil planı.pdf', { size: 2_400_000, has: ['Elif', 'Can'], new: true }),
  thing('p2', 'look', 'Bakır Gece', { code: 'foolmoon://pack/x', about: 'Sıcak renkler, buzlu cam' }),
  thing('p3', 'note', 'Oda kuralları', { code: 'Yayın saatinde sessiz olalım.\nMüzik listesi herkese açık.', by: ME, who: 'Serra', hue: 224, mine: true, canRemove: true }),
  thing('p4', 'link', 'Film listesi', { code: 'https://letterboxd.com/films/' }),
  thing('p5', 'file', 'oyun-kurulum.exe', { size: 88_000_000, danger: true, has: ['Elif'] }),
  thing('p6', 'file', 'konser.mp4', { size: 200_000_000, has: ['Can'], wanted: true, got: 84_000_000 }),
  thing('p7', 'file', 'liste.txt', { size: 4_000, path: 'C:\\Users\\someone\\Downloads\\MoonCall\\Film gecesi\\liste.txt' }),
];
export const DO = { __by: 'what.do', map: { pool: POOL, 'room-code': 'MOON-GRUP-AAAA-BBBB', page: PAGE, invite: 'MOON-AAAA-BBBB-CCCC', check: '12345 67890 12345 67890 12345 67890', say: { id: '9', at: t0, text: 'x', to: [ELIF] } } };
