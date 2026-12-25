import { test, expect, open, toPage } from './tauri';

const saved = (page: import('@playwright/test').Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look') || '{}'));

test('a ready look dresses the notch whole, and one press brings back what was there', async ({ page }) => {
  await open(page, 'settings', { size: [1100, 1500] });
  await toPage(page, 'Notch');
  await expect(page.locator('.nl-look')).toHaveCount(22);
  const before = await saved(page);
  await page.locator('.nl-look', { hasText: 'Blueprint' }).click();
  await page.locator('.nl-look', { hasText: 'Neon Sign' }).click();
  await expect(page.locator('.nl-look.on')).toHaveText(/Neon Sign/);
  await expect.poll(() => saved(page)).toMatchObject({ notchGlow: 1, notchEdge: 'double', notchPattern: 'none', notchFace: 'tech', place: 'island' });
  // the big preview wears it too
  await expect(page.locator('.nl-desk .ndeco.e-double')).toHaveCount(1);
  await page.getByRole('button', { name: 'Back to how it was before trying' }).click();
  await expect.poll(async () => { const l = await saved(page); return [l.notch, l.place, l.notchGlow]; }).toEqual([before.notch ?? 'card', before.place ?? 'island', 0]);
});

test('a ready dock look stays in the preview until it is applied, and brings its colour', async ({ page }) => {
  const w = await open(page, 'settings', { size: [1100, 1500], answers: { winshell_set_dock: null } });
  await toPage(page, 'Taskbar');
  const card = page.locator('.ws-stcard', { hasText: 'Red Lacquer' });
  await page.waitForTimeout(600); // the page has come in
  const at = await card.boundingBox();
  await card.click();
  await expect(card).toHaveClass(/on/);
  // the bar that offers to apply it does not push the cards from under the pointer
  expect(Math.abs((await card.boundingBox())!.y - at!.y)).toBeLessThan(2);
  // a bar is a strip at the foot of its picture, not the whole of it
  const strip = page.locator('.ws-stcard', { hasText: 'Slate Bar' }).locator('.dkp');
  expect((await strip.boundingBox())!.height).toBeLessThan(24);
  const sets = async () => (await w.calls()).filter(c => c.cmd === 'winshell_set_dock').map(c => (c.args as { patch: Record<string, unknown> }).patch);
  expect(await sets()).toHaveLength(0);
  await page.getByRole('button', { name: 'Apply Changes' }).click();
  await expect.poll(async () => (await sets())[0]).toMatchObject({ tint: '#a81f2b', opaque: true, magnify: 'full' });
});

test('the dock is set by hand on its stage: carried right and back, joined, pushed away, painted, and the star applies it', async ({ page }) => {
  const w = await open(page, 'settings', { size: [1100, 1500], answers: { winshell_set_dock: null } });
  await toPage(page, 'Taskbar');
  await page.waitForTimeout(600);
  const stage = page.locator('.ws-stage'), isl = page.locator('.ws-st-isl');
  const b = (await stage.boundingBox())!;
  const pull = async (from: import('@playwright/test').Locator, dx: number, dy: number, at = { x: 6, y: 6 }) => {
    const r = (await from.boundingBox())!;
    await page.mouse.move(r.x + at.x, r.y + at.y); await page.mouse.down(); await page.mouse.move(r.x + at.x + dx, r.y + at.y + dy, { steps: 8 }); await page.mouse.up();
  };
  const r = (await isl.nth(1).boundingBox())!;
  await pull(isl.nth(1), b.x + b.width - 30 - r.x, -70);
  await expect(stage).toHaveClass(/pos-right/);
  await page.waitForTimeout(400); // it settles
  const c = (await isl.nth(1).boundingBox())!;
  await pull(isl.nth(1), -300, b.y + b.height - 15 - c.y);
  await expect(stage).toHaveClass(/pos-bottom/);
  await page.waitForTimeout(400); // it settles
  // pushed in once Start stands beside the middle island, pushed again they are one bar
  await pull(isl.nth(0), 110, 0);
  await expect(stage).toHaveClass(/ lc/);
  await page.waitForTimeout(400); // it settles
  await pull(isl.nth(0), 110, 0);
  await expect(stage).toHaveClass(/mode-bar/);
  await page.waitForTimeout(400); // it settles
  // it hides by itself: pulled up it stays, pulled up again it comes apart
  await pull(page.locator('.ws-st-grp.apps'), 0, -70, { x: 1, y: 1 });
  await expect(page.locator('.ws-stage-hint')).toContainText('Hold the dock');
  await page.waitForTimeout(400);
  await pull(page.locator('.ws-st-grp.apps'), 0, -70, { x: 1, y: 1 });
  await expect(stage).toHaveClass(/mode-island/);
  await page.waitForTimeout(400); // it settles
  await page.locator('[data-toy="#f7e3a1"]').click();
  await expect(stage).toHaveClass(/is-light/);
  const star = (await page.locator('.ws-star').boundingBox())!;
  await page.mouse.move(star.x + star.width / 2, star.y + 10); await page.mouse.down(); await page.mouse.move(star.x + star.width / 2, star.y + 90, { steps: 6 }); await page.mouse.up();
  await expect.poll(async () => (await w.calls()).filter(x => x.cmd === 'winshell_set_dock').map(x => (x.args as { patch: unknown }).patch)).toEqual([{ tint: '#f7e3a1', autohide: false }].map(p => expect.objectContaining(p)));
});
