// The short tours: shown on the first visit, gone with one press, opened again from Settings ▸ Guide.
import { expect, test, type Page } from '@playwright/test';
import { SNAP } from './callers';
import { PLAY } from './plays';
import { open } from './tauri';

const card = (p: Page) => p.locator('.tour:not(.wait)');
const kept = (p: Page) => p.evaluate(() => JSON.parse(localStorage.getItem('fm.tours') ?? '{}') as Record<string, unknown>);

/** Walks a tour to its end: every step has words, points at something there and lies inside the window. */
async function walk(page: Page, name: string, steps: number) {
  const seen: string[] = [];
  for (let i = 0; i < steps; i++) {
    await expect(card(page)).toBeVisible();
    const t = await card(page).locator('b').innerText();
    expect(seen).not.toContain(t);
    seen.push(t);
    const c = (await card(page).boundingBox())!, r = (await page.locator('.tour-ring').boundingBox())!, v = page.viewportSize()!;
    expect(c.x >= 0 && c.y >= 0 && c.x + c.width <= v.width && c.y + c.height <= v.height, `${name} ${t}`).toBe(true);
    expect(r.width).toBeGreaterThan(8);
    if (process.env.OUT) { await page.waitForTimeout(250); await page.screenshot({ path: `${process.env.OUT}/tour-${name}-${i + 1}.png` }); }
    await card(page).locator('.tour-go').click();
  }
  await expect(page.locator('.tour')).toHaveCount(0);
}

test('the launcher opens its list for the tour, and closes it after', async ({ page }) => {
  await open(page, 'launcher', { tours: true, size: [760, 480], answers: { apps_list: [{ name: 'Notepad', id: 'np', uses: 0 }, { name: 'Paint', id: 'pt', uses: 0 }] } });
  await walk(page, 'launcher', 4);
  await expect(page.locator('.lch.bare')).toHaveCount(1);
  expect((await kept(page)).launcher).toBe('done');
});

test('typing goes on under the tour and ends it for good; Esc ends the tour before anything else', async ({ page }) => {
  const app = await open(page, 'launcher', { tours: true, size: [760, 480] });
  await expect(card(page)).toBeVisible();
  await page.keyboard.type('no');
  await expect(page.locator('.tour')).toHaveCount(0);
  await expect(page.locator('.sbar input')).toHaveValue('no');
  await page.locator('.sbar input').fill('');
  await expect(page.locator('.lch.bare')).toHaveCount(1);
  await expect(page.locator('.tour')).toHaveCount(0);
  expect((await kept(page)).launcher).toBe('done');
  await app.emit('fm-tour', 'launcher');
  await expect(card(page)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('.tour')).toHaveCount(0);
  expect((await app.calls()).filter(c => c.cmd === 'launcher_hide')).toEqual([]);
});

// The window goes back to its bar by itself when it is hidden (hide_launcher). With the tour still open the page has to ask for
// the room again when it is shown, or the card and the results are cut off for good.
test('closed and opened again with the tour still there, the launcher asks for its room again', async ({ page }) => {
  const app = await open(page, 'launcher', { tours: true, size: [760, 480] });
  await expect(card(page)).toBeVisible();
  const fits = async () => (await app.calls()).filter(c => c.cmd === 'launcher_fit').map(c => (c.args as { open: boolean }).open);
  const before = (await fits()).length;
  await app.emit('launcher-hide', null);
  await app.emit('launcher-show', null);
  await expect.poll(async () => (await fits()).length).toBeGreaterThan(before);
  await page.waitForTimeout(400);
  expect((await fits()).at(-1)).toBe(true);
  await page.keyboard.type('no');
  await page.waitForTimeout(400);
  expect((await fits()).at(-1)).toBe(true);
});

test('the ring lies around the search box also when the launcher stands free in its window', async ({ page }) => {
  await open(page, 'launcher', { tours: true, size: [810, 534] });
  await page.evaluate(() => { const r = document.documentElement; r.dataset.frame = 'own'; r.style.setProperty('--room', '30px'); });
  await expect.poll(async () => {
    const box = (await page.locator('.sbar input').boundingBox())!, ring = (await page.locator('.tour-ring').boundingBox())!;
    return [box.x > 30, Math.round(box.x - ring.x), Math.round(box.y - ring.y)];
  }).toEqual([true, 4, 4]);
});

test('a window too small for the card shows no piece of it, and shows it once there is room', async ({ page }) => {
  await open(page, 'launcher', { tours: true, size: [760, 72] });
  await page.waitForTimeout(1800);
  await expect(card(page)).toHaveCount(0);
  await expect(page.locator('.tour-ring')).toHaveCount(0);
  await page.setViewportSize({ width: 760, height: 480 });
  await expect(card(page)).toBeVisible();
  await expect(card(page).locator('.tour-dots i').first()).toHaveClass('on');
});

for (const [win, size, steps, answers] of [
  ['settings', [1100, 800], 4, {}],
  ['call', [1180, 760], 3, { call_state: SNAP }],
  ['chat', [1000, 700], 3, {}],
  ['play', [1180, 760], 3, PLAY],
] as [string, [number, number], number, Record<string, unknown>][])
  test(`${win}: shown once`, async ({ page }) => {
    await open(page, win, { tours: true, size, answers });
    await walk(page, win, steps);
    await page.reload();
    await expect(page.locator('.slab').first()).toBeVisible();
    await page.waitForTimeout(400);
    await expect(page.locator('.tour')).toHaveCount(0);
  });

test('from the guide: a tour again, and none of the new ones', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1100, 900] });
  await page.locator('nav [data-k="guide"]').click();
  await expect(page.getByRole('switch', { name: 'Show tips in a new window' })).toHaveAttribute('aria-checked', 'false');
  if (process.env.OUT) { await page.waitForTimeout(400); await page.screenshot({ path: process.env.OUT + '/tour-guide.png' }); }
  await page.locator('.tours').getByRole('button', { name: 'MoonCall' }).click();
  await page.locator('.tours').getByRole('button', { name: 'Clipboard history' }).click();
  const calls = (await app.calls()).filter(c => c.cmd === 'call_open' || c.cmd === 'hotkey_try').map(c => [c.cmd, c.args]);
  expect(calls).toEqual([['call_open', { conv: null }], ['hotkey_try', { cmd: 'clip' }]]);
  expect(await kept(page)).toEqual({ off: true, call: 'again', clip: 'again' });
  await page.getByRole('switch', { name: 'Show tips in a new window' }).click();
  expect((await kept(page)).off).toBe(false);
});
