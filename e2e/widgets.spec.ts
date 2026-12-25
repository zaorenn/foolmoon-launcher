// MoonWidgets: the page in Settings that puts them on the desktop, the workshop that makes them,
// and the desktop window that draws them.
import { expect, open, test, SETTINGS, toPage } from './tauri';

const weather = { place: 'İzmir, Republic of Türkiye', temp: 21.4, feels: 20, humidity: 55, wind: 9, code: 2, text: 'Parçalı bulutlu', day: true, days: [{ date: '2026-12-22', code: 2, text: '', max: 23, min: 14, rain: 10 }, { date: '2026-12-23', code: 61, text: '', max: 17, min: 11, rain: 80 }] };
const track = { app: 'Spotify.exe', title: 'Clair de Lune', artist: 'Debussy', album: '', playing: true, pos: 60_000, dur: 300_000, at: Date.now() };
const todo = { id: 't1', text: 'Buy milk', done: false, due: null, created: 1, done_at: null };
const answers = { weather_now: weather, media_now: { track, cover: null }, todos_list: [todo], settings_get: { ...SETTINGS, widgets: true } };
const text = (t: string, more = {}) => ({ k: 'text', x: 10, y: 10, w: 140, h: 30, t, size: 14, ...more });
const item = (key: string, layers: unknown[], more = {}) => ({ key, x: 40, y: 40, z: 1, spec: { v: 1, id: key, name: key, size: 's', skin: 'night', layers }, ...more });
const desk = (...items: unknown[]) => JSON.stringify({ v: 1, items });

async function settings(page: import('@playwright/test').Page, stored?: string, lang: 'tr' | 'en' = 'en') {
  if (stored) await page.addInitScript(v => { if (!localStorage.getItem('fm.widgets')) localStorage.setItem('fm.widgets', v); }, stored);
  await page.addInitScript(() => { location.hash ||= '#widgets'; });
  const w = await open(page, 'settings', { lang, answers, size: [1000, 760] });
  await page.locator('nav').getByRole('button', { name: lang === 'tr' ? 'Widget’lar' : 'Widgets' }).click();
  await expect(page.locator('.wpage')).toBeVisible();
  return w;
}
const kept = (page: import('@playwright/test').Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.widgets') || '{"items":[]}').items as { key: string; x: number; y: number; z: number; spec: { name: string; skin: string; layers: { t?: string; x: number }[] } }[]);

test('what stood on the desktop in Rainmeter is moved in, and that can be undone', async ({ page }) => {
  const skins = [{ name: 'illustro\\Clock', kind: 'clock', x: 300, y: 200 }, { name: 'Odd\\Bars', kind: '', x: 0, y: 0 }];
  await page.addInitScript(() => { location.hash ||= '#widgets'; });
  await open(page, 'settings', { lang: 'en', answers: { ...answers, movein_widgets: skins }, size: [1000, 760] });
  await page.locator('nav').getByRole('button', { name: 'Widgets' }).click();
  const row = page.locator('.wp-move');
  await expect(row).toContainText('Move in from Rainmeter: 1 widget');
  await expect(row).toContainText('nothing like: Odd\\Bars');
  await row.getByRole('button', { name: 'Move' }).click();
  expect((await kept(page)).map(p => [p.spec.name, p.x, p.y])).toEqual([['Time and day', 300, 200]]);
  await expect(row).toHaveCount(0);
  await page.locator('.wp-bar').getByRole('button', { name: /Undo|Bring/ }).click();
  expect(await kept(page)).toHaveLength(0);
});

test('a ready-made widget goes on the desktop with one press, dressed in the theme picked, and can be moved, resized and removed', async ({ page }) => {
  const w = await settings(page);
  await page.locator('.wp-skins').getByRole('button', { name: 'Neon' }).click();
  await page.getByRole('button', { name: 'Add Weather', exact: true }).click();
  let k = await kept(page);
  expect(k).toHaveLength(1);
  expect(k[0].spec).toMatchObject({ name: 'Weather', skin: 'neon' });
  const at = k[0].x;
  await expect(page.locator('.wp-stage .wp-w')).toHaveText(/İzmir21°/);
  await page.locator('.wp-stage .wp-w').focus();
  await page.keyboard.press('ArrowLeft');
  k = await kept(page);
  expect(k[0].x).toBe(at - 8);
  const b = (await page.locator('.wp-stage .wp-w').boundingBox())!;
  await page.mouse.move(b.x + 10, b.y + 10);
  await page.mouse.down();
  await page.mouse.move(b.x - 150, b.y + 90, { steps: 4 });
  await page.mouse.up();
  k = await kept(page);
  expect(k[0].x).toBeLessThan(at - 150);
  expect(k[0].y % 8).toBe(0);
  await page.getByRole('slider', { name: 'Size' }).fill('150');
  expect((await kept(page))[0].z).toBe(1.5);
  await page.getByRole('button', { name: 'Remove' }).click();
  expect(await kept(page)).toHaveLength(0);
  expect((await w.calls()).some(c => c.cmd === 'widgets_show')).toBe(false);
});

test('a layout replaces what is there and one press brings it back', async ({ page }) => {
  await settings(page, desk(item('mine', [text('keep me')])));
  await page.getByRole('button', { name: 'Orchard' }).click();
  expect((await kept(page)).length).toBeGreaterThan(3);
  await page.locator('.wp-bar').getByRole('button', { name: 'Undo' }).click();
  expect((await kept(page)).map(k => k.key)).toEqual(['mine']);
});

test('the workshop: a new widget gets parts and live text, is undone a step, saved, shared as a code and opened from one', async ({ page }) => {
  const w = await settings(page);
  await page.getByRole('button', { name: 'New widget' }).click();
  await page.getByLabel('Name').fill('Harbour');
  await page.getByLabel('Add a part').selectOption('ring');
  await expect(page.locator('.wk-list button')).toHaveCount(2);
  await page.getByLabel('What it shows').selectOption('battery');
  await page.locator('.wk-head').getByRole('button', { name: 'Undo' }).click();
  await expect(page.getByLabel('What it shows')).toHaveValue('day');
  await page.locator('.wk-list button').first().click();
  await page.getByLabel('Text', { exact: true }).fill('Now: ');
  await page.getByLabel('Insert live text').selectOption('temp');
  await expect(page.locator('.wk-card .wg-text')).toHaveText('Now: 21°');
  await page.locator('.wk-head').getByRole('button', { name: 'Save' }).click();
  await expect(page.locator('.wp-item')).toHaveCount(1);
  await page.getByRole('button', { name: 'Harbour: Share' }).click();
  await expect(page.getByRole('dialog', { name: 'Card' }).locator('.pc-name')).toContainText('Harbour');
  await page.waitForTimeout(600);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/card-widget.png` });
  await page.getByRole('button', { name: 'Copy only the code' }).click();
  const code = JSON.stringify((await w.calls()).map(c => c.args)).match(/foolmoon:\/\/widget\/[\w-]+/)![0];
  await page.keyboard.press('Escape');
  await page.getByLabel('A widget you were sent').fill('hello');
  await page.getByRole('button', { name: 'Open', exact: true }).click();
  await expect(page.getByRole('alert')).toHaveText('This is not a widget code.');
  await page.getByLabel('A widget you were sent').fill(code);
  await page.getByRole('button', { name: 'Open', exact: true }).click();
  await expect(page.getByLabel('Name')).toHaveValue('Harbour');
  await page.getByRole('button', { name: 'Cancel' }).click();
  await page.locator('.mk-tags').getByRole('button', { name: 'Mine' }).click();
  await page.getByRole('button', { name: 'Harbour: Delete' }).click();
  await page.getByRole('button', { name: 'Harbour: Delete it?' }).click();
  await expect(page.locator('.wp-item')).toHaveCount(0);
});

test('nothing on the page is wider than it, in both languages and in the workshop', async ({ page }) => {
  await settings(page, desk(item('a', [text('{time}')])), 'tr');
  const over = () => page.evaluate(() => { const m = document.querySelector('main')!; return m.scrollWidth - m.clientWidth; });
  expect(await over()).toBeLessThanOrEqual(0);
  await page.locator('.wp-stage .wp-w').focus();
  await page.getByRole('button', { name: 'Düzenle', exact: true }).click();
  await expect(page.locator('.wk-canvas')).toBeVisible();
  expect(await over()).toBeLessThanOrEqual(0);
});

test('the desktop: cut to its widgets, whole while one is carried, and following Settings', async ({ page }) => {
  await page.addInitScript(v => { if (!localStorage.getItem('fm.widgets')) localStorage.setItem('fm.widgets', v); }, desk(item('a', [text('{track}')]), item('b', [{ k: 'todos', x: 10, y: 10, w: 140, h: 100 }], { x: 400 })));
  const w = await open(page, 'widgets', { lang: 'en', answers, size: [1280, 720] });
  await expect(page.locator('.wd').first()).toHaveText('Clair de Lune');
  const shapes = async () => (await w.calls()).filter(c => c.cmd === 'widgets_shape').map(c => c.args as { rects: { x: number }[]; whole?: boolean });
  await expect.poll(async () => (await shapes()).at(-1)?.rects.map(r => r.x)).toEqual([40, 400]);
  await page.mouse.move(80, 150);
  await page.mouse.down();
  await page.mouse.move(180, 250, { steps: 4 });
  expect((await shapes()).at(-1)).toMatchObject({ whole: true });
  await page.mouse.up();
  await expect.poll(async () => (await shapes()).at(-1)?.rects.map(r => r.x)).toEqual([144, 400]);
  await page.getByRole('button', { name: 'Buy milk: done' }).click();
  await expect.poll(async () => (await w.calls()).find(c => c.cmd === 'todo_save')?.args).toMatchObject({ todo: { id: 't1', done: true } });
  await w.emit('fm-pref', { k: 'widgets', v: desk(item('c', [text('only me')])) });
  await expect(page.locator('.wd')).toHaveText(['only me']);
});

test('liquid glass on the desktop is the live one, on every widget; beside a theme there is none', async ({ page }) => {
  await page.addInitScript(v => { localStorage.setItem('fm.widgets', v); localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'glass' })); }, desk(item('a', [text('one')]), item('b', [text('two')], { x: 400 })));
  const w = await open(page, 'widgets', { lang: 'en', answers, size: [1280, 720] });
  const asked = async () => (await w.calls()).filter(c => c.cmd === 'widgets_glass').map(c => c.args as { panes: { x: number; r: number }[]; dark: boolean }).at(-1);
  await expect.poll(async () => (await asked())?.panes.map(p => [p.x, p.r])).toEqual([[40, 30], [400, 30]]);
  // until its first picture is there the page shows the wallpaper through a pane of its own
  await expect(page.locator('.wg-pane')).toHaveCount(2);
  await w.emit('liquid', true);
  await expect(page.locator('.wg-pane, .wg-wall, .wg-bg, .wg-glass')).toHaveCount(0);
  // carried, the glass goes along
  await page.mouse.move(80, 150);
  await page.mouse.down();
  await page.mouse.move(180, 250, { steps: 4 });
  await expect.poll(async () => (await asked())?.panes[0].x).toBe(140);
  await page.mouse.up();
  await w.emit('fm-pref', { k: 'look', v: JSON.stringify({ v: 2, material: 'ceramic' }) });
  await expect.poll(async () => (await asked())?.panes).toEqual([]);
  await expect(page.locator('.wg-bg')).toHaveCount(2);
});

test('covered by a window, the meters stop asking; seen again, they ask at once', async ({ page }) => {
  await page.addInitScript(v => localStorage.setItem('fm.widgets', v), desk(item('a', [{ k: 'ring', x: 10, y: 10, w: 100, h: 100, v: 'cpu' }])));
  await page.clock.install();
  const w = await open(page, 'widgets', { lang: 'en', answers, size: [1280, 720] });
  const asked = async () => (await w.calls()).filter(c => c.cmd === 'sys_stats').length;
  await expect.poll(asked).toBeGreaterThan(0);
  await page.clock.runFor(7000);
  const n = await asked();
  expect(n).toBeGreaterThan(2);
  await w.emit('widgets-rest', true);
  await page.clock.runFor(30_000);
  expect(await asked()).toBeLessThanOrEqual(n + 1);
  const m = await asked();
  await w.emit('widgets-rest', false);
  await expect.poll(asked).toBeGreaterThan(m);
});

test('widgets others made are tried from the store like any other', async ({ page }) => {
  const code = 'foolmoon://widget/' + Buffer.from(JSON.stringify({ v: 1, id: 'own-1', name: 'Harbour', size: 's', skin: 'smoke', layers: [{ k: 'dial', x: 30, y: 30, w: 100, h: 100 }] })).toString('base64url');
  const w = await open(page, 'settings', { size: [1000, 760], answers: { store_list: [] } });
  await toPage(page, 'Widgets');
  await page.getByRole('button', { name: 'Store', exact: true }).click();
  await expect(page.locator('.mk-note')).toContainText('Nothing here yet');
  const good = (id: string, by: string, c: string) => ({ id: id.repeat(36), kind: 'widget', name: 'Harbour', about: 'Noon at sea', by, code: c, tags: [], likes: 2, uses: 1, liked: false, mine: false, hidden: false });
  await w.answer('store_list', [good('1', 'Ada', code), good('2', '', 'foolmoon://widget/aGk')]);
  await page.getByRole('button', { name: 'Most used' }).click();
  await expect(page.locator('.wp-item')).toHaveCount(1);
  await expect(page.locator('.wp-cap')).toContainText('Ada');
  await page.locator('.wp-item').scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/widgets-people.png` });
  await page.locator('.wp-pick').click();
  await expect(page.locator('.wp-w')).toHaveCount(1);
  expect((await w.calls()).find(c => c.cmd === 'store_mark')!.args).toEqual({ id: '1'.repeat(36), what: 'use', on: true });
});
