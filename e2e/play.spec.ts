// MoonPlay's window: the library, one game with its saves and prices, the shops' offers, the followed games and the downloads.
import { expect, open, test } from './tauri';
import { LIB, PLAY as A } from './plays';

const said = async (o: Awaited<ReturnType<typeof open>>, cmd: string) => (await o.calls()).filter(c => c.cmd === cmd).map(c => c.args);

test('the library shows every shop, is sorted, filtered and searched', async ({ page }) => {
  await open(page, 'play', { lang: 'tr', answers: A, size: [1180, 760] });
  const names = () => page.locator('.covers button > b').allTextContents();
  await expect.poll(names).toEqual(['Alan Wake 2', 'Hollow Knight', 'Hades', 'Celeste']);
  await page.getByRole('button', { name: 'En çok oynanan' }).click();
  expect(await names()).toEqual(['Hades', 'Hollow Knight', 'Alan Wake 2', 'Celeste']);
  await page.getByRole('button', { name: /^Kurulu/ }).click();
  expect(await names()).toEqual(['Hollow Knight', 'Alan Wake 2']);
  await page.getByRole('button', { name: /^Gizlenenler/ }).click();
  expect(await names()).toEqual(['Gizli Oyun']);
  await page.getByRole('button', { name: /^Hepsi/ }).click();
  await page.keyboard.press('Control+f');
  await page.keyboard.type('hol kni');
  expect(await names()).toEqual(['Hollow Knight']);
  await page.keyboard.press('Escape');
  expect((await names()).length).toBe(4);
});

test('a game is played, marked, backed up, taken back and priced', async ({ page }) => {
  const o = await open(page, 'play', { lang: 'tr', answers: A, size: [1180, 760] });
  await page.locator('.covers').getByRole('button', { name: 'Hollow Knight' }).click();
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
  await page.locator('.nowbar').click();
  await expect(page.locator('.game .live')).toBeVisible();
  await expect(page.locator('.game').getByRole('button', { name: 'Geri dön' }).first()).toBeDisabled();
  await page.locator('.covers').getByRole('button', { name: 'Hades' }).click();
  await page.locator('.game').getByRole('button', { name: 'İndir ve kur' }).click();
  expect(await said(o, 'play_do')).toEqual([{ id: 'steam:3', what: 'install' }]);
  await expect(page.locator('.game .mpbox')).toHaveCount(1);
});

test('the deals, a search in all shops and the followed games', async ({ page }) => {
  await open(page, 'play', { lang: 'tr', answers: A, size: [1180, 760] });
  await page.getByRole('button', { name: 'İndirimler' }).click();
  await expect(page.locator('.gifts li')).toHaveCount(2);
  await expect(page.locator('.deals li')).toHaveCount(2);
  await expect(page.locator('.deals li').nth(1)).toContainText('Kütüphanende');
  await page.locator('.chips').getByRole('button', { name: 'GOG' }).click();
  await expect(page.locator('.deals li')).toHaveCount(1);
  await page.getByRole('textbox', { name: 'Bütün mağazalarda oyun ara' }).fill('hades');
  await page.locator('.hits button').click();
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
  o = await open(page, 'play', { lang: 'en', answers: { ...A, play_list: { ...LIB, games: [], wish: [], hidden: [] }, play_deals: { __err: 'The shops could not be reached; check the internet connection.' } }, size: [720, 480] });
  await expect(page.getByText('No games were found on this PC')).toBeVisible();
  await page.getByRole('button', { name: 'Deals' }).click();
  await expect(page.getByText(/could not be reached/)).toBeVisible();
  await page.getByRole('button', { name: 'Try again' }).click();
  expect((await said(o, 'play_deals')).length).toBe(2);
});
