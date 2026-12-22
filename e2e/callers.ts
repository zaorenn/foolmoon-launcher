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
export const DO = { __by: 'what.do', map: { page: PAGE, invite: 'MOON-AAAA-BBBB-CCCC', check: '12345 67890 12345 67890 12345 67890', say: { id: '9', at: t0, text: 'x', to: [ELIF] } } };
