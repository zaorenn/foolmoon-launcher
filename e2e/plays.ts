// A made-up library and made-up shops for MoonPlay’s window.
const now = Math.floor(Date.now() / 1000);
const G = (id: string, name: string, o: object = {}) => ({ id, name, store: id.startsWith('steam') ? 'Steam' : id.startsWith('epic') ? 'Epic' : 'Xbox', installed: false, size: 0, minutes: 0, last: 0, page: '', unsure: false, ...o });
const P = (shop: string, o: object = {}) => ({ shop, title: '', now: 48.25, was: 96.5, off: 50, cur: 'TRY', here: 48.25, url: `https://${shop}.example`, until: now + 5 * 86400, us: false, ...o });
export const LIB = {
  games: [
    G('steam:1', 'Hollow Knight', { installed: true, size: 9e9, minutes: 2700, last: now - 86400, page: 'https://store.steampowered.com/app/1' }),
    G('epic:2', 'Alan Wake 2', { installed: true, size: 9e10, minutes: 30, last: now }), G('steam:3', 'Hades', { minutes: 6100, last: now - 90 * 86400 }), G('steam:4', 'Celeste', { unsure: true }), G('xbox:5', 'Gizli Oyun'),
  ],
  naming: 0, now: null, week: [0, 0, 30, 0, 90, 0, 0, 12, 0, 0, 0, 45, 0, 20], recent: { 'steam:1': 197 }, hidden: ['xbox:5'], fav: ['steam:3'], tools: ['steam:431960'],
  wish: [{ name: 'Hades II', steam: '9', art: '', target: 300, best: P('Steam', { now: 8.99, was: 14.99, off: 40, cur: 'USD', here: 463.92 }) }], copies: true, shared: false, friends: true,
};
const PRICES = { prices: [P('Microsoft', { title: 'Hollow Knight: Voidheart Edition' }), P('Steam', { now: 2.99, was: 5.99, cur: 'USD', here: 154.3 }), P('Epic', { now: 7.5, was: 14.99, cur: 'USD', here: 387, us: true, until: 0 })], low: { now: 2.49, at: now - 9e6, here: 128 }, silent: ['GOG'], money: 'TRY' };
const R = (name: string, steam: string, prices: object[]) => ({ key: name.toLowerCase(), name, steam, art: '', prices });
/** What the shops' lists tell: each game once. */
export const SHELF = { list: [R('Red Dead Redemption 2', '11', [P('Steam', { now: 14.99, was: 59.99, off: 75, cur: 'USD', here: 773 })]), R('Hades', '3', [P('GOG', { now: 2, was: 20, off: 90, cur: 'USD', here: 103 }), P('Steam', { now: 5, was: 20, off: 75, cur: 'USD', here: 257 })])], more: false, silent: [], money: 'TRY' };
const GIFTS = [{ name: 'Sea of Stars', art: '', soon: false, from: now, until: now + 86400, url: 'https://store.epicgames.com/tr/p/x' }, { name: 'Sürpriz Oyun', art: '', soon: true, from: now + 86400, until: now + 2 * 86400, url: 'https://store.epicgames.com/tr/free-games' }];
/** The other shops, asked for the two above: Epic has the first one cheaper than its list said. */
const FILL = [{ prices: [P('Epic', { now: 9.99, was: 59.99, off: 83, cur: 'USD', here: 515, us: true }), P('Steam', { now: 14.99, was: 59.99, off: 75, cur: 'USD', here: 773 }), P('Microsoft', { here: 900, now: 900, off: 0 }), P('Fanatical', { here: 950, now: 950, off: 0 })], low: null, silent: [], money: 'TRY' }, { prices: [P('GOG', { now: 2, was: 20, off: 90, cur: 'USD', here: 103 })], low: null, silent: [], money: 'TRY' }];
const SAVES = { places: ['C:\\Users\\Ay\\AppData\\LocalLow\\Team Cherry\\Hollow Knight'], own: false, list: [{ file: '2-hand.zip', at: Date.now() - 36e5, kind: 'hand', size: 48213 }, { file: '1-auto.zip', at: Date.now() - 864e5, kind: 'auto', size: 47000 }] };
export const PLAY = { play_list: LIB, play_cover: null, play_picture: null, play_loads: [], play_prices: PRICES, play_shelf: SHELF, play_gifts: GIFTS, play_fill: FILL, play_glance: { film: null, shots: [] }, play_hero: null, play_saves: SAVES, play_save: true, play_search: { ...SHELF, list: [R('Hades II', '9', [P('Steam')])] } };
