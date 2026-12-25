// MoonPlay's window: the library, one game with its saves and prices, the shops' offers, the followed games and the downloads.
import { expect, open, test } from './tauri';
import { LIB, PLAY as A, SHELF } from './plays';

const said = async (o: Awaited<ReturnType<typeof open>>, cmd: string) => (await o.calls()).filter(c => c.cmd === cmd).map(c => c.args);

/** All games, under the shelves. */
const ALL = 'section[aria-label="Bütün oyunların"] .covers';

test('the first page: the game played last fills it, and the arrows go through the others', async ({ page }) => {
  const o = await open(page, 'play', { lang: 'tr', answers: A, size: [1180, 760] });
  const stage = page.locator('.stage');
  await expect(stage.getByRole('heading')).toHaveText('Alan Wake 2');
  await page.keyboard.press('ArrowRight');
  await expect(stage.getByRole('heading')).toHaveText('Hollow Knight');
  await expect(stage).toContainText('45 saat');
  await page.keyboard.press('ArrowRight');
  await expect(stage.getByRole('button', { name: 'İndir ve kur' })).toBeVisible();
  await stage.locator('.rail').getByRole('button', { name: 'Hollow Knight' }).click();
  await stage.getByRole('button', { name: 'Oyna' }).click();
  expect(await said(o, 'play_do')).toEqual([{ id: 'steam:1', what: 'play' }]);
  await stage.getByRole('button', { name: 'Bana bir oyun seç' }).click();
  await expect(stage.getByRole('heading')).not.toHaveText('Hollow Knight');
  // the wheel over the row goes on, and at its end the page moves
  await stage.locator('.rail').getByRole('button').first().click();
  await stage.locator('.rail').hover();
  for (let i = 0; i < 6; i++) { await page.mouse.wheel(0, 100); await page.waitForTimeout(110); }
  await expect(stage.locator('.rail button').last()).toHaveAttribute('aria-pressed', 'true');
  await expect.poll(() => page.locator('main').evaluate(m => m.scrollTop)).toBeGreaterThan(0);
});

test('the library shows every shop, is sorted, filtered and searched', async ({ page }) => {
  await open(page, 'play', { lang: 'tr', answers: A, size: [1180, 760] });
  const names = () => page.locator(ALL).locator('button > b').allTextContents();
  await expect.poll(names).toEqual(['Alan Wake 2', 'Hollow Knight', 'Hades', 'Celeste']);
  await page.getByRole('button', { name: 'En çok oynanan' }).click();
  expect(await names()).toEqual(['Hades', 'Hollow Knight', 'Alan Wake 2', 'Celeste']);
  await page.getByRole('button', { name: /^Kurulu/ }).click();
  expect(await names()).toEqual(['Hollow Knight', 'Alan Wake 2']);
  await page.getByRole('button', { name: /^Gizlenenler/ }).click();
  expect(await names()).toEqual(['Gizli Oyun']);
  await page.getByRole('button', { name: /^Hepsi/ }).click();
  await page.getByRole('combobox', { name: 'Mağazalar' }).selectOption('Epic');
  expect(await names()).toEqual(['Alan Wake 2']);
  // what is typed anywhere is looked for
  await page.locator('.stage h1').click();
  await page.keyboard.type('hol kni');
  await expect(page.locator('.covers button > b')).toHaveText(['Hollow Knight']);
  await expect(page.locator('.stage')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(page.locator('.stage')).toBeVisible();
});

test('a game is played, marked, backed up, taken back and priced', async ({ page }) => {
  const o = await open(page, 'play', { lang: 'tr', answers: A, size: [1180, 760] });
  await page.locator(ALL).getByRole('button', { name: 'Hollow Knight' }).click();
  const g = page.getByRole('complementary', { name: 'Hollow Knight' });
  await expect(g.getByText('45 saat')).toBeVisible();
  await g.getByRole('button', { name: 'Oyna' }).click();
  await expect(page.getByRole('status')).toHaveText('Hollow Knight açılıyor');
  expect(await said(o, 'play_do')).toEqual([{ id: 'steam:1', what: 'play' }]);
  await g.getByRole('button', { name: 'Favorilere ekle' }).click();
  expect(await said(o, 'play_mark')).toEqual([{ id: 'steam:1', list: 'fav', on: true }]);
  // the saves: going back asks first
  await g.getByRole('button', { name: 'Geri dön' }).first().click();
  expect(await said(o, 'play_restore')).toEqual([]);
  await g.getByRole('button', { name: 'Evet' }).click();
  expect(await said(o, 'play_restore')).toEqual([{ id: 'steam:1', file: '2-hand.zip' }]);
  // the prices, the cheapest first and each in one's own money
  await expect(g.locator('.costs li')).toHaveCount(3);
  await expect(g.locator('.costs li').first()).toContainText('En ucuzu');
  await expect(g.locator('.costs li').nth(1)).toContainText('≈ ₺154,30');
  await expect(g.locator('.costs li').nth(2)).toContainText('ABD fiyatı');
  await expect(g.getByText('Yanıt vermeyen: GOG')).toBeVisible();
  await g.locator('.costs button').nth(1).click();
  expect(await said(o, 'play_shop')).toEqual([{ url: 'https://Steam.example' }]);
  await g.getByRole('button', { name: 'Fiyatını takip et' }).click();
  expect(await said(o, 'play_wish')).toEqual([{ name: 'Hollow Knight', steam: '1', art: '', target: null, off: false }]);
  await page.keyboard.press('Escape');
  await g.getByRole('button', { name: 'Kapat' }).click({ timeout: 1500 }).catch(() => {});
  await expect(g).toHaveCount(0);
});

test('a game that runs cannot be taken back, and one that is not here is installed', async ({ page }) => {
  const o = await open(page, 'play', { lang: 'tr', answers: { ...A, play_list: { ...LIB, now: { id: 'steam:1', name: 'Hollow Knight', since: Date.now() - 720_000 } } }, size: [1180, 760] });
  await expect(page.locator('.stage .live')).toBeVisible();
  await expect(page.locator('.stage').getByRole('button', { name: 'Oyna' })).toBeDisabled();
  await page.locator('.stage').getByRole('button', { name: 'Kayıtlar ve fiyatlar' }).click();
  await expect(page.locator('.game .live')).toBeVisible();
  await expect(page.locator('.game').getByRole('button', { name: 'Geri dön' }).first()).toBeDisabled();
  await page.locator(ALL).getByRole('button', { name: 'Hades' }).click();
  await page.locator('.game').getByRole('button', { name: 'İndir ve kur' }).click();
  expect(await said(o, 'play_do')).toEqual([{ id: 'steam:3', what: 'install' }]);
  await expect(page.locator('.game .mpbox')).toHaveCount(1);
});

test('the shop window: each game once, its lowest price, and every shop on a press', async ({ page }) => {
  const o = await open(page, 'play', { lang: 'tr', answers: A, size: [1180, 760] });
  await page.getByRole('button', { name: 'Mağaza', exact: true }).click();
  await expect(page.locator('.gifts li')).toHaveCount(2);
  const cards = page.locator('.window li');
  await expect(cards).toHaveCount(2);
  // the lists said Steam; Epic turned out to be cheaper when it was asked
  await expect(cards.first().locator('.best')).toHaveText('≈ ₺515,00EpicABD fiyatı−83%');
  await expect(cards.first()).toContainText('Steam ≈ ₺773,00 · Xbox ₺900,00 · 1 mağaza daha');
  await expect(cards.nth(1)).toContainText('Kütüphanende');
  expect(await said(o, 'play_fill')).toEqual([{ games: [{ name: 'Red Dead Redemption 2', steam: '11' }, { name: 'Hades', steam: '3' }] }]);
  await cards.first().getByRole('button').hover();
  await expect.poll(async () => (await said(o, 'play_glance')).length).toBe(1);
  await page.getByRole('button', { name: 'Fiyat', exact: true }).click();
  await expect(cards.first()).toContainText('Hades');
  await page.getByRole('slider').fill('3');
  await expect(cards).toHaveCount(1);
  await page.getByRole('slider').fill('11');
  await page.getByRole('button', { name: 'GOG', exact: true }).click();
  await page.getByRole('button', { name: 'Çok satanlar' }).click();
  await expect.poll(async () => (await said(o, 'play_shelf')).at(-1)).toEqual({ kind: 'top', shop: 'GOG', page: 0 });
  await cards.filter({ hasText: 'Red Dead' }).getByRole('button').click();
  await expect(page.getByRole('complementary', { name: 'Red Dead Redemption 2' }).locator('.costs li')).toHaveCount(3);
});

test('a shop that did not answer is said so and asked again in a while', async ({ page }) => {
  await page.clock.install();
  const o = await open(page, 'play', { lang: 'tr', answers: { ...A, play_fill: [{ prices: [], low: null, silent: ['Microsoft'], money: 'TRY' }, { prices: [], low: null, silent: [], money: 'TRY' }] }, size: [1180, 760] });
  await page.getByRole('button', { name: 'Mağaza', exact: true }).click();
  await page.clock.runFor(2000);
  const cards = page.locator('.window li');
  await expect(cards.first()).toContainText('Bazı mağazalar yanıt vermedi');
  await expect(cards.nth(1)).not.toContainText('yanıt vermedi');
  expect(await said(o, 'play_fill')).toHaveLength(1);
  await page.clock.runFor(46_000);
  // only the one it was silent about
  await expect.poll(async () => (await said(o, 'play_fill')).length).toBe(2);
  expect(((await said(o, 'play_fill'))[1] as { games: unknown[] }).games).toHaveLength(1);
});

test('the shops go on as one looks, and tell the same game only once', async ({ page }) => {
  const many = (from: number, n: number) => Array.from({ length: n }, (_, i) => ({ ...SHELF.list[0], key: 'oyun ' + (from + i), name: 'Oyun ' + (from + i), steam: String(1000 + from + i) }));
  const o = await open(page, 'play', { lang: 'tr', answers: { ...A, play_fill: [], play_gifts: [], play_shelf: { ...SHELF, list: many(0, 30), more: true } }, size: [1180, 760] });
  await page.getByRole('button', { name: 'Mağaza', exact: true }).click();
  await expect(page.locator('.window li')).toHaveCount(30);
  await o.answer('play_shelf', { ...SHELF, list: many(20, 30), more: false });
  await page.locator('main').evaluate(m => { m.scrollTop = m.scrollHeight; });
  await expect(page.locator('.window li')).toHaveCount(50);
  expect((await said(o, 'play_shelf')).map(a => (a as { page: number }).page)).toEqual([0, 1]);
});

test('a search in all shops, and the followed games', async ({ page }) => {
  await open(page, 'play', { lang: 'tr', answers: A, size: [1180, 760] });
  await page.getByRole('button', { name: 'Mağaza', exact: true }).click();
  await page.getByRole('textbox', { name: 'Bütün mağazalarda oyun ara' }).fill('hades');
  await page.locator('.window').getByRole('button', { name: 'Hades II' }).click();
  const g = page.getByRole('complementary', { name: 'Hades II' });
  await expect(g.getByRole('textbox')).toHaveValue('300');
  await expect(g.getByRole('button', { name: 'Oyna' })).toHaveCount(0);
  await page.getByRole('button', { name: /Takip ettiklerim/ }).click();
  await expect(page.locator('.deals li')).toContainText('Hedef 300');
});

test('downloads, settings, an empty PC and no connection', async ({ page }) => {
  let o = await open(page, 'play', { lang: 'tr', answers: { ...A, play_loads: [{ id: 'steam:3', name: 'Hades', store: 'Steam', total: 1e10, done: 4e9, state: 'active', about: false }] }, size: [1180, 760] });
  await page.getByRole('button', { name: /İndirmeler/ }).click();
  await expect(page.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '40');
  await page.getByRole('button', { name: 'Ayarlar' }).click();
  await page.getByRole('switch', { name: /ne oynadığımı/ }).click();
  expect(await said(o, 'play_set')).toEqual([{ shared: true }]);
  o = await open(page, 'play', { lang: 'en', answers: { ...A, play_list: { ...LIB, games: [], wish: [], hidden: [] }, play_gifts: [], play_shelf: { __err: 'The shops could not be reached; check the internet connection.' } }, size: [720, 480] });
  await expect(page.getByText('No games were found on this PC')).toBeVisible();
  await page.getByRole('button', { name: 'Shop', exact: true }).click();
  await expect(page.getByText(/could not be reached/)).toBeVisible();
  await page.getByRole('button', { name: 'Try again' }).click();
  expect((await said(o, 'play_shelf')).length).toBe(2);
});

test('a wallpaper program among the games is listed, but is never the game in front', async ({ page }) => {
  const paper = { id: 'steam:431960', name: 'Wallpaper Engine', store: 'Steam', installed: true, size: 1e9, minutes: 999999, last: Math.floor(Date.now() / 1000), page: '', unsure: false };
  await open(page, 'play', { lang: 'en', answers: { ...A, play_list: { ...LIB, games: [paper, ...LIB.games] } } });
  const all = page.getByRole('region', { name: 'All your games' });
  await expect(all.getByRole('button', { name: 'Wallpaper Engine' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Wallpaper Engine' })).toHaveCount(1);
  await expect(page.locator('h1')).not.toHaveText('Wallpaper Engine');
});
