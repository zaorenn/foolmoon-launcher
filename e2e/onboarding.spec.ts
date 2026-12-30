import { test, expect, open, SETTINGS } from './tauri';
import type { Page } from '@playwright/test';

const STEPS = ['Start', 'Look', 'Windows key', 'Taskbar', 'Notch', 'MoonAgent', 'Dictation', 'Privacy', 'Practice', 'Companion', 'Ready'];
const first = (more: Record<string, unknown> = {}) => ({ size: [1200, 780] as [number, number], answers: { settings_get: { ...SETTINGS, onboarded: false }, ...more } });
const top = (page: Page) => page.locator('.topn');
/** To a step by the small notch at the top, as anybody can. */
async function to(page: Page, name: string) {
  await top(page).hover();
  await top(page).getByRole('button', { name, exact: true }).click();
  await page.mouse.move(600, 770);
}
const lookOf = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look') || '{}'));

test('it begins black and red, and the picked look colours the page, the mark and the small notch', async ({ page }) => {
  await open(page, 'onboarding', first());
  await expect(page.locator('html')).toHaveAttribute('data-mat', 'moonstone');
  expect(await lookOf(page)).toMatchObject({ material: 'moonstone', notch: 'pill' });
  await to(page, 'Look');
  const balls = page.locator('.balls button');
  await expect(balls).toHaveCount(10);
  await expect(balls.first()).toHaveAttribute('aria-pressed', 'true');
  await balls.filter({ hasText: 'Low Tide' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-mat', 'glass');
  await expect(top(page)).toHaveClass(/m-glass/);
  await expect(top(page)).toContainText('Wearing Low Tide');
  // every material is offered, and a colour of one's own
  await page.locator('.mats').getByRole('button', { name: 'Porcelain' }).or(page.locator('.mats button').nth(4)).first().click();
  await page.locator('.dots .swc').nth(3).click();
  expect(await lookOf(page)).toMatchObject({ material: 'ceramic', accent: '#4F9D69', notch: 'pill' });
});

test('without Luna the grain asks for a code there, and nothing is worn', async ({ page }) => {
  const w = await open(page, 'onboarding', first({ luna_state: { has: false, maker: false, forever: false, left: 0, tried: false, account: true } }));
  await to(page, 'Look');
  await page.locator('.balls button').filter({ hasText: 'Embers' }).click();
  expect((await lookOf(page)).material).toBe('moonstone');
  await page.getByLabel('Your Luna code').fill('LUNA-abc');
  await page.locator('.code button').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'luna_use').map(c => c.args)).toEqual([{ code: 'LUNA-abc' }]);
});

test('the Windows key is learned by pressing it: short, then long', async ({ page }) => {
  const w = await open(page, 'onboarding', first());
  await to(page, 'Windows key');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'winkey_lesson').map(c => (c.args as { on: boolean }).on).at(-1)).toBe(true);
  await w.emit('win-lesson', 'down'); await w.emit('win-lesson', 'tap');
  await expect(page.locator('.minil')).toBeVisible();
  await expect(page.locator('.tries .ok')).toHaveCount(1);
  // the key on the screen does the same
  await page.locator('.bigkey').click({ delay: 600 });
  await expect(page.locator('.minis')).toBeVisible();
  await expect(page.locator('.tries .ok')).toHaveCount(2);
  await to(page, 'Look');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'winkey_lesson').map(c => (c.args as { on: boolean }).on).at(-1)).toBe(false);
});

test('the taskbar and the Start menu that were made are kept, without turning anything on', async ({ page }) => {
  const w = await open(page, 'onboarding', first());
  await to(page, 'Taskbar');
  await page.locator('.ws-stcard').nth(5).click();
  await page.locator('.tb-toy').nth(3).click();
  // (it flies to the bar and lands there)
  await expect(page.locator('.tb-toy.on')).toHaveCount(1);
  await page.getByRole('button', { name: 'Start menu', exact: true }).click();
  await page.locator('.sl-style').nth(1).click();
  await to(page, 'Notch');
  const sent = async () => (await w.calls()).filter(c => c.cmd === 'winshell_set_dock').map(c => (c.args as { patch: Record<string, unknown> }).patch);
  await expect.poll(async () => (await sent()).length).toBe(1);
  expect((await sent())[0]).toMatchObject({ tint: '#0f4347', panelCards: true, startPlaces: 2 });
  expect((await sent())[0]).not.toHaveProperty('enabled');
  // the notch is made in the same way, and the one at the top follows
  await page.locator('.nl-looks .nl-look').filter({ hasText: 'Ember' }).click();
  await expect(top(page).locator('.ndeco')).toHaveClass(/p-dawn/);
  await expect(page.locator('.tries .ok')).toHaveCount(1);
});

test('the four things of the practice desktop are done by hand', async ({ page }) => {
  await open(page, 'onboarding', first());
  await to(page, 'Practice');
  // (the little desktop comes up into its place first)
  await page.locator('.ob-play').evaluate(e => Promise.all(e.getAnimations().map(a => a.finished)));
  const desk = (await page.locator('.desk').boundingBox())!, box = async (s: string) => (await page.locator(s).boundingBox())!;
  const drag = async (s: string, dx: number, dy: number, x: number, y: number) => { const b = await box(s); await page.mouse.move(b.x + dx, b.y + dy); await page.mouse.down(); await page.mouse.move(x, y, { steps: 6 }); };
  await page.waitForTimeout(700);
  await drag('.desk-file', 32, 25, desk.x + desk.width / 2, desk.y + 60);
  await expect(page.locator('.dn-shelf')).toHaveClass(/near/);
  await page.mouse.up();
  await expect(page.locator('.desk-file')).toHaveCount(0);
  await drag('.desk-bar', 60, 14, desk.x + desk.width - 20, desk.y + 90); await page.mouse.up();
  await expect(page.locator('.desk-win')).toHaveClass(/ r$/);
  await drag('.dn-line', 30, 8, desk.x + 180, desk.y + 200); await page.mouse.up();
  await expect(page.locator('.desk-line')).toBeVisible();
  await page.locator('.desk-find input').fill('12 × 8');
  await expect(page.locator('.desk-find output')).toHaveText('96');
  await expect(page.locator('.tries .ok')).toHaveCount(4);
});

test('at the end one sentence says what was chosen, and its words lead back', async ({ page }) => {
  const w = await open(page, 'onboarding', first({ veil_get: 'half' }));
  await page.getByRole('button', { name: 'Set it up as it is' }).click();
  const deal = page.locator('.deal');
  await expect(deal).toContainText('Speak English with me, wear Blood Moon, open with the Windows key, listen while I hold Right Alt');
  await expect(deal).toContainText('Half Moon');
  await deal.getByRole('button', { name: 'Blood Moon' }).click();
  await expect(page.locator('.balls')).toBeVisible();
  expect((await w.calls()).some(c => c.cmd === 'onboarding_done')).toBe(false);
  // Enter goes on, Esc goes back
  await page.keyboard.press('Escape');
  await expect(page.getByRole('heading', { name: 'Build your own PC.' })).toBeVisible();
  for (const name of STEPS.slice(1)) { await page.keyboard.press('Enter'); await expect(top(page)).toContainText(name); }
});

test('who knows FoolMoon already sees it once, and only what they change there changes', async ({ page }) => {
  await page.addInitScript(() => { if (!localStorage.getItem('fm.look')) localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'glass', notch: 'glass', accent: '#4F9D69' })); });
  const has = { ...SETTINGS, onboarded: true, autostart: false, dict_key: 'F13', moon_provider: 'ollama', moon_model: 'mine:9b', lang: 'en' };
  const w = await open(page, 'onboarding', { size: [1200, 780], answers: { settings_get: has, moon_detect: [{ kind: 'lmstudio', name: 'LM Studio', running: true, models: ['qwen3.5-9b'] }] } });
  const was = await lookOf(page);
  await expect(page.getByRole('heading', { name: 'FoolMoon is new again.' })).toBeVisible();
  // every step looked at, nothing touched
  for (const name of STEPS.slice(1)) { await page.locator('.obf .btn.main').click(); await expect(top(page)).toContainText(name); await page.waitForTimeout(150); }
  const sent = async (cmd: string) => (await w.calls()).filter(c => c.cmd === cmd);
  expect(await sent('winshell_set_dock')).toEqual([]);
  expect(await sent('veil_set')).toEqual([]);
  // one thing changed
  await page.getByRole('switch').click();
  await page.locator('.obf .btn.main').click();
  await expect.poll(async () => (await sent('onboarding_done')).length).toBe(1);
  expect(await lookOf(page)).toEqual(was);
  const saved = (await sent('settings_set')).map(c => (c.args as { value: Record<string, unknown> }).value);
  expect(saved).toHaveLength(1);
  expect(saved[0]).toEqual({ ...has, autostart: true });
});

test('the picture rests when nothing happens', async ({ page }) => {
  test.setTimeout(45_000);
  await page.addInitScript(() => {
    const real = requestAnimationFrame.bind(window);
    (window as unknown as { frames: number }).frames = 0;
    window.requestAnimationFrame = f => real(t => { (window as unknown as { frames: number }).frames++; f(t); });
  });
  await open(page, 'onboarding', first());
  await page.waitForTimeout(12_000);
  const n = () => page.evaluate(() => (window as unknown as { frames: number }).frames), was = await n();
  await page.waitForTimeout(2000);
  expect(await n() - was).toBeLessThan(5);
});

test('a companion is made during the setup, and nobody has to', async ({ page }) => {
  const app = await open(page, 'onboarding', { size: [1080, 720], answers: { pack_save_local: { id: 'mochi-pet', name: 'Mochi (pet)' } } });
  await page.waitForTimeout(3600);
  for (const name of STEPS.slice(1, -1)) { await page.locator('.obf .btn.main').click(); await expect(top(page)).toContainText(name); await page.waitForTimeout(150); }
  await expect(page.locator('.petstudio')).toBeVisible();
  if (process.env.SHOTS) { await page.waitForTimeout(1500); await page.screenshot({ path: 'test-results/look/ob-pet.png' }); }
  await page.getByRole('tab', { name: '3D character' }).click(); await expect(page.locator('.figstudio canvas')).toBeVisible();
  if (process.env.SHOTS) { await page.waitForTimeout(1500); await page.screenshot({ path: 'test-results/look/ob-fig.png' }); }
  expect((await app.calls()).some(c => c.cmd === 'pack_save_local')).toBe(false);
  await page.getByRole('button', { name: 'This one is mine' }).click();
  await expect(page.getByText('Luno is waiting on your taskbar.')).toBeVisible();
});
