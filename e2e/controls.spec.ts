// The control centre's widgets: the gallery they come from, arranging them, and what they do on the desktop.
import { expect, open, test, SETTINGS } from './tauri';

const quick = { volume: 40, muted: false, darkMode: true };
const answers = { quick_controls_get: quick, quick_volume_set: { ...quick, volume: 80 }, quick_mute_toggle: { ...quick, muted: true }, awake_state: { on: true, until: 0 }, awake_set: { on: false, until: 0 }, timers_list: [], focus_playing: false,
  media_now: { track: { app: 'x', title: 'Clair de Lune', artist: 'Debussy', album: '', playing: true, pos: 0, dur: 300_000, at: Date.now() }, cover: null }, settings_get: { ...SETTINGS, widgets: true } };
const dir = process.env.SHOTS ? 'test-results/controls' : '';
type P = import('@playwright/test').Page;
const kept = (page: P) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.widgets') || '{"items":[]}').items as { x: number; y: number; spec: { id: string; size: string; skin: string } }[]);
async function gallery(page: P, light = false, size: [number, number] = [1100, 860]) {
  await page.addInitScript(l => { location.hash ||= '#widgets'; if (l && !localStorage.getItem('fm.look')) localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'crystal' })); }, light);
  const w = await open(page, 'settings', { lang: 'en', answers, size });
  await page.locator('nav').getByRole('button', { name: 'Widgets' }).click();
  await expect(page.locator('.wp-gal')).toBeVisible();
  return w;
}

test('the gallery is searched and gone through by kind; a control is dragged to its place and taken off again', async ({ page }) => {
  await gallery(page);
  await page.getByLabel('Search widgets').fill('dark');
  await expect(page.locator('.wp-item')).toHaveCount(1);
  await page.getByLabel('Search widgets').fill('zzz');
  await expect(page.getByRole('status')).toHaveText('No widget for “zzz”.');
  await page.locator('.wp-side').getByRole('button', { name: 'Controls' }).click();
  await expect(page.locator('.wp-item')).toHaveCount(19);
  const lock = page.getByRole('button', { name: 'Add Lock', exact: true });
  await lock.scrollIntoViewIfNeeded();
  const b = (await lock.boundingBox())!;
  await page.mouse.move(b.x + 20, b.y + 20);
  await page.mouse.down();
  await page.mouse.move(b.x + 40, b.y - 20, { steps: 3 });
  // the desktop has come into sight, whatever was scrolled away
  const s = (await page.locator('.wp-stage').boundingBox())!;
  expect(s.y).toBeGreaterThanOrEqual(0);
  await page.mouse.move(s.x + s.width / 2, s.y + s.height / 2, { steps: 5 });
  if (dir) await page.screenshot({ path: `${dir}/drag.png` });
  await page.mouse.up();
  await expect.poll(async () => (await kept(page)).map(k => k.spec.id)).toEqual(['c-lock']);
  const at = (await kept(page))[0], W = await page.evaluate(() => screen.availWidth);
  expect((W - 24 - 73 - at.x) % 87).toBe(0);
  expect((at.y - 24) % 87).toBe(0);
  await expect(page.locator('.wp-carry')).toHaveCount(0);
  await page.getByRole('button', { name: 'Lock: take off' }).click();
  expect(await kept(page)).toHaveLength(0);
  await page.locator('.wp-bar').getByRole('button', { name: 'Done' }).click();
  await expect(page.locator('.wp-slots')).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem('fm.widgets.edit'))).toBe('');
});

test('a control is one slot, two or four', async ({ page }) => {
  await gallery(page);
  await page.getByRole('button', { name: 'Add Sound', exact: true }).click();
  await page.locator('.wp-one').getByRole('button', { name: '2×1' }).click();
  expect((await kept(page))[0].spec.size).toBe('b');
  await page.locator('.wp-one').getByRole('button', { name: '1×1' }).click();
  expect((await kept(page))[0].spec.size).toBe('c');
});

for (const light of [false, true]) test(`the whole centre as a layout, ${light ? 'light' : 'dark'}`, async ({ page }) => {
  await gallery(page, light);
  await page.getByRole('button', { name: 'Control centre' }).click();
  expect(await kept(page)).toHaveLength(14);
  await page.locator('.wp-bar').getByRole('button', { name: 'Arrange' }).click();
  expect(await page.evaluate(() => { const m = document.querySelector('main')!; return m.scrollWidth - m.clientWidth; })).toBeLessThanOrEqual(0);
  await page.locator('.wp-side').getByRole('button', { name: 'Controls' }).click();
  await page.locator('.wp-gal').evaluate(e => e.scrollIntoView());
  if (dir) { await page.waitForTimeout(500); await page.screenshot({ path: `${dir}/gallery-${light ? 'light' : 'dark'}.png` }); }
});

for (const light of [false, true]) test(`on the desktop they press, slide and show what is on, ${light ? 'light' : 'dark'}`, async ({ page }) => {
  await gallery(page, light);
  await page.getByRole('button', { name: 'Control centre' }).click();
  const w = await open(page, 'widgets', { lang: 'en', answers, size: [1280, 720] });
  await expect(page.locator('.wd')).toHaveCount(14);
  const calls = async (c: string) => (await w.calls()).filter(x => x.cmd === c).map(x => x.args);
  await expect(page.getByRole('button', { name: 'Stay awake' })).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: 'Stay awake' }).click();
  expect((await calls('awake_set')).at(-1)).toEqual({ minutes: null });
  await page.getByRole('button', { name: 'Lock' }).click();
  expect(await calls('quick_open_uri')).toEqual([{ kind: 'lock' }]);
  await page.getByRole('slider', { name: 'Sound' }).fill('80');
  await expect.poll(async () => (await calls('quick_volume_set')).at(-1)).toEqual({ percent: 80 });
  if (dir) { await page.waitForTimeout(400); await page.screenshot({ path: `${dir}/desk-${light ? 'light' : 'dark'}.png`, clip: { x: 880, y: 0, width: 400, height: 460 } }); }
  // carried, a button is not pressed
  const b = (await page.getByRole('button', { name: 'Lock' }).boundingBox())!;
  await page.mouse.move(b.x + 30, b.y + 30);
  await page.mouse.down();
  await page.mouse.move(b.x - 400, b.y + 200, { steps: 6 });
  await page.mouse.up();
  await page.waitForTimeout(80);
  expect(await calls('quick_open_uri')).toHaveLength(1);
  await w.emit('fm-pref', { k: 'widgets.edit', v: '1' });
  await page.getByRole('button', { name: 'Lock: Remove' }).click();
  await expect(page.locator('.wd')).toHaveCount(13);
});
