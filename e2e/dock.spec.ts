import type { Page } from '@playwright/test';
import { ANSWERS, test, expect, open } from './tauri';

const shot = (page: Page, name: string) => (process.env.FM_SHOTS ? page.locator('.ws-stage').screenshot({ path: `${process.env.FM_SHOTS}/${name}.png` }) : undefined);
const page0 = async (page: Page, answers: Record<string, unknown> = {}) => {
  await page.addInitScript(() => { location.hash = '#dock'; });
  const w = await open(page, 'settings', { lang: 'en', size: [1180, 900], answers });
  await page.locator('.ws-stage').waitFor();
  return w;
};
const pull = async (page: Page, sel: string, dx: number, dy: number) => {
  const b = (await page.locator(sel).first().boundingBox())!;
  const x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x + dx / 2, y + dy / 2, { steps: 4 }); await page.mouse.move(x + dx, y + dy, { steps: 4 }); await page.mouse.up();
};

test('the FoolMoon look stands as three capsules in the middle and is sent whole', async ({ page }) => {
  const w = await page0(page);
  await page.locator('.ws-stcard', { hasText: 'FoolMoon' }).first().click();
  const isl = page.locator('.ws-st-isl');
  await expect(isl).toHaveCount(3);
  const stage = (await page.locator('.ws-stage').boundingBox())!;
  await expect.poll(async () => { const a = (await isl.nth(0).boundingBox())!, b = (await isl.nth(1).boundingBox())!; return Math.round(b.x - a.x - a.width); }).toBeLessThan(12);
  const a = (await isl.nth(0).boundingBox())!, c = (await isl.nth(2).boundingBox())!;
  expect(Math.abs((a.x + c.x + c.width) / 2 - (stage.x + stage.width / 2))).toBeLessThan(3);
  await expect(page.locator('.ws-st-handle')).toBeVisible();
  await expect(page.locator('.ws-st-dot.bar')).toHaveCount(1);
  await shot(page, 'dock-foolmoon');
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  const sent = (await w.calls()).filter(x => x.cmd === 'winshell_set_dock').at(-1)!.args as { patch: Record<string, unknown> };
  expect(sent.patch).toMatchObject({ leftCentre: true, rightCentre: true, gap: 12, float: 12, rim: 40, iconStyle: 'line', runningMark: 'bar', handle: true, startIcon: 'moon' });
});

test('the islands are carried together, apart and spaced by hand', async ({ page }) => {
  await page0(page);
  await page.locator('.ws-stcard', { hasText: 'Liquid Capsules' }).click();
  await shot(page, 'dock-liquid');
  await expect(page.locator('.ws-stage')).toHaveClass(/lc rc/);
  await pull(page, '.ws-st-isl:last-child', 90, 0);
  await expect(page.locator('.ws-stage')).not.toHaveClass(/ rc/);
  await pull(page, '.ws-st-isl:last-child', -90, 0);
  await expect(page.locator('.ws-stage')).toHaveClass(/lc rc/);
  const width = async () => (await page.locator('.ws-st-isl').nth(1).boundingBox())!.x - (await page.locator('.ws-st-isl').nth(0).boundingBox())!.x;
  const before = await width();
  await page.locator('.ws-st-isl.apps').hover({ position: { x: 18, y: 8 } });
  await pull(page, '.ws-st-gap', -24, 0);
  await expect.poll(width).toBeGreaterThan(before + 8);
  await page.locator('.ws-st-isl.apps').hover({ position: { x: 18, y: 8 } });
  await pull(page, '.ws-st-float', 0, -20);
  await expect(page.getByLabel('Distance from the edge')).toHaveValue('22');
});

test('a button beside the clock can be put away, and only what changed is sent', async ({ page }) => {
  const w = await page0(page);
  await page.locator('.ws-chip', { hasText: 'Sound' }).click();
  await expect(page.locator('.ws-st-tray svg')).toHaveCount(2);
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  const sent = (await w.calls()).filter(x => x.cmd === 'winshell_set_dock').at(-1)!.args as { patch: Record<string, unknown> };
  expect(sent.patch).toEqual({ statusHidden: ['volume'] });
});

test('Start wears what was chosen: squares, the moon or a picture', async ({ page }) => {
  const w = await page0(page, { winshell_pick_start: 'C:/pics/ship.png' });
  const start = page.locator('.ws-st-btn.go');
  await expect(start.locator('.ws-st-four')).toHaveCount(1);
  await page.getByRole('button', { name: 'Moon', exact: true }).last().click();
  await expect(start.locator('svg')).toHaveCount(1);
  await page.getByRole('button', { name: 'Your own picture…' }).click();
  await expect(page.locator('small', { hasText: 'ship.png' })).toBeVisible();
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  const sent = (await w.calls()).filter(x => x.cmd === 'winshell_set_dock').at(-1)!.args as { patch: Record<string, unknown> };
  expect(sent.patch).toEqual({ startIcon: 'C:/pics/ship.png' });
});

test('what is changed on MoonFiles\' own page shows here at once, and what was changed here and not applied stays', async ({ page }) => {
  const w = await page0(page);
  const ws = structuredClone(ANSWERS.winshell_status) as { dock: Record<string, unknown> };
  const seconds = page.getByRole('switch', { name: /Seconds in the clock/ }), grow = page.getByRole('switch', { name: /Middle click closes/ });
  await grow.scrollIntoViewIfNeeded();
  await grow.click();
  const was = await seconds.getAttribute('aria-checked');
  await w.answer('winshell_status', { ...ws, dock: { ...ws.dock, clockSeconds: was !== 'true', reserve: false } });
  await w.emit('winshell-file', null);
  await expect(seconds).not.toHaveAttribute('aria-checked', was!);
  await expect(page.getByRole('switch', { name: /Windows do not go under/ })).toHaveAttribute('aria-checked', 'false');
  await expect(grow).toHaveAttribute('aria-checked', 'true');
  // only that one is sent
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  const sent = (await w.calls()).filter(x => x.cmd === 'winshell_set_dock').at(-1)!.args as { patch: Record<string, unknown> };
  expect(sent.patch).toEqual({ previewMiddleClose: true });
});

test('with an older MoonFiles the preview keeps to what it draws, and says why', async ({ page }) => {
  const ws = structuredClone(ANSWERS.winshell_status) as Record<string, unknown>;
  const app = { id: 'moonfiles', name: 'MoonFiles', installed: true, newer: true, version: '1.4.0-beta.4', running: true, memory: 0, latest: { version: '1.4.0-beta.5' }, why: '', error: '', retired: false };
  const w = await page0(page, { winshell_status: { ...ws, moonfilesInstalled: true, dockLacks: ['startMoon', 'rightCentre', 'handle', 'float', 'rim', 'iconStyle', 'runningMark', 'wearTheme', 'media', 'startNames', 'startBand', 'startPlates', 'startCols', 'startIcons', 'startHeight', 'startHeadings', 'panelCards', 'panelEdge', 'sliderThick', 'mediaCover', 'calDense', 'calBar', 'clockLine', 'clockPlate', 'startLayout', 'startPlaces', 'panelCorner', 'panelForm', 'iconPlate', 'trayCols'] }, family_page: { apps: [app], checking: false, checked: Date.now(), key: false, task: false } });
  await expect(page.locator('.ws-old')).toBeVisible();
  await page.locator('.ws-stcard', { hasText: 'Liquid Shelf' }).click();
  await expect(page.locator('.ws-stage')).not.toHaveClass(/ rc|ic-mono/);
  await expect(page.locator('.ws-st-dot.bar')).toHaveCount(0);
  await expect(page.locator('.ws-st-btn.go .ws-st-four')).toHaveCount(1);
  await expect(page.getByLabel('Distance from the edge')).toHaveCount(0);
  await shot(page, 'dock-old');
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  const sent = (await w.calls()).filter(x => x.cmd === 'winshell_set_dock').at(-1)!.args as { patch: Record<string, unknown> };
  for (const k of ['rightCentre', 'rim', 'iconStyle', 'runningMark', 'float', 'startIcon']) expect(sent.patch).not.toHaveProperty(k);
  await page.getByRole('button', { name: 'Update MoonFiles' }).click();
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'family_install')).toBe(true);
});

/** A dock whose settings would draw over any look, as it is found on a PC that was tuned for speed. */
const TUNED = { performance: true, barAppTheme: true, backdropHideMaximized: true, thinWhenMaximized: true, sideSame: false, reserve: false, maximizedBackdrop: 'merge_bar', startIcon: 'C:/pics/ship.png', iconStyle: 'own' };
const tuned = () => { const ws = structuredClone(ANSWERS.winshell_status) as { dock: Record<string, unknown> }; return { ...ws, moonfilesInstalled: true, dockGlass: { dark: true, stone: '#191919' }, dock: { ...ws.dock, ...TUNED } }; };
const sentLast = async (w: Awaited<ReturnType<typeof page0>>) => ((await w.calls()).filter(x => x.cmd === 'winshell_set_dock').at(-1)!.args as { patch: Record<string, unknown> }).patch;

test('every look is applied as the preview shows it: nothing set before draws over it', async ({ page }) => {
  test.slow(); // every look there is, one after another
  const status = tuned(), w = await page0(page, { winshell_status: status, winshell_set_dock: status });
  const cards = page.locator('.ws-stcard'), n = await cards.count(), seen = new Set<string>();
  expect(n).toBeGreaterThan(25);
  for (let i = 0; i < n; i++) {
    await cards.nth(i).click();
    await expect(cards.nth(i)).toHaveClass(/ on/);
    const bar = await cards.nth(i).locator('.dkp.full').count() > 0;
    // the card, the preview and what is sent say the same
    await expect(page.locator(bar ? '.ws-st-bar' : '.ws-st-isl.apps')).toBeVisible();
    seen.add(await page.locator(bar ? '.ws-st-bar' : '.ws-st-isl.apps').evaluate(e => getComputedStyle(e).backgroundColor));
    await page.locator('.ws-applybar .btn:not(.ghost)').click();
    const p = await sentLast(w);
    expect(p).toMatchObject({ performance: false, barAppTheme: false, backdropHideMaximized: false, sideSame: true });
    if (bar) { expect(p).toMatchObject({ backdropAlways: true, reserve: true }); expect(p.maximizedBackdrop ?? 'merge_bar').not.toBe('off'); }
    else expect(p).toMatchObject({ maximizedBackdrop: 'off', thinWhenMaximized: false });
    // (the made-up engine answers with the old state: the next look starts from there)
  }
  expect(seen.size).toBeGreaterThan(18);
});

test('the preview shows what the settings really do: the light mode is solid, and one bar needs its room', async ({ page }) => {
  const status = tuned();
  await page0(page, { winshell_status: { ...status, dock: { ...status.dock, backdropAlways: true, opaque: false, opacity: 100 } } });
  // chosen as one bar, but with no room kept MoonFiles draws islands
  await expect(page.locator('.ws-st-isl')).toHaveCount(3);
  await expect(page.locator('.ws-st-isl.apps')).toHaveCSS('background-color', 'rgb(28, 28, 30)');
  await page.getByRole('button', { name: 'Full bar', exact: true }).click();
  await expect(page.locator('.ws-st-bar')).toBeVisible();
  await page.getByRole('switch', { name: /Windows do not go under/ }).click();
  await expect(page.locator('.ws-st-isl')).toHaveCount(3);
});

test('a look leaves the logos alone when that was chosen', async ({ page }) => {
  const status = tuned(), w = await page0(page, { winshell_status: status, winshell_set_dock: status });
  await page.getByRole('switch', { name: 'Leave my logos alone' }).click();
  const card = page.locator('.ws-stcard', { hasText: 'FoolMoon' }).first();
  await expect(card.locator('.dkp.lines')).toHaveCount(0);
  await card.click();
  await expect(card).toHaveClass(/ on/);
  await expect(page.locator('.ws-stage')).not.toHaveClass(/ic-line/);
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  const p = await sentLast(w);
  expect(p).not.toHaveProperty('startIcon');
  expect(p).not.toHaveProperty('iconStyle');
  expect(p).toMatchObject({ tint: '#0b0a0c', handle: true });
  // kept for the next time
  expect(await page.evaluate(() => localStorage.getItem('fm.dockKeepLogos'))).toBe('1');
});

test('the Start menu is shaped by hand: pulled wider, its parts pressed off, and only that is sent', async ({ page }) => {
  const status = { ...structuredClone(ANSWERS.winshell_status) as object, moonfilesInstalled: true };
  const w = await page0(page, { winshell_status: status });
  const panel = page.locator('.sl-panel');
  await panel.scrollIntoViewIfNeeded();
  const was = (await panel.boundingBox())!, side = (await page.locator('.sl-panel .sl-grip.side').boundingBox())!;
  await page.mouse.move(side.x + side.width / 2, side.y + 40);
  await page.mouse.down();
  await page.mouse.move(side.x + 62, side.y + 40, { steps: 6 });
  await page.mouse.up();
  await expect(page.locator('.sl-panel .sl-grip.side')).toHaveAttribute('aria-valuenow', '8');
  await expect.poll(async () => (await panel.boundingBox())!.width).toBeGreaterThan(was.width + 30);
  await page.getByRole('slider', { name: 'Icon size' }).first().focus();
  await page.keyboard.press('ArrowRight');
  await page.locator('.sl-flip', { hasText: 'Apps on cards' }).click();
  if (process.env.FM_SHOTS) await page.locator('.sl').screenshot({ path: `${process.env.FM_SHOTS}/dock-start.png` });
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  expect(await sentLast(w)).toEqual({ startCols: 8, startIcons: 105, startPlates: true });
});

test('a ready menu changes the layout only, and the parts of the panels are pressed in the drawing', async ({ page }) => {
  const status = { ...structuredClone(ANSWERS.winshell_status) as object, moonfilesInstalled: true };
  const w = await page0(page, { winshell_status: status });
  await page.locator('.sl').scrollIntoViewIfNeeded();
  await page.locator('.sl-part[data-part=mediaCover]').click();
  await page.locator('.sl-part[data-part=sliderThick]').first().click();
  await expect(page.locator('.sl-media.cover')).toHaveCount(1);
  if (process.env.FM_SHOTS) await page.locator('.sl').screenshot({ path: `${process.env.FM_SHOTS}/dock-panels.png` });
  await page.locator('.sl-style', { hasText: 'Side List' }).click();
  await expect(page.locator('.sl-list')).toHaveCount(1);
  await expect(page.locator('.sl-style.on')).toHaveText('Side List');
  if (process.env.FM_SHOTS) await page.locator('.sl-styles').screenshot({ path: `${process.env.FM_SHOTS}/dock-menus.png` });
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  // (the style puts the two parts pressed before it back, and says nothing of the bar)
  expect(await sentLast(w)).toEqual({ startLayout: 1, startBand: false });
});

test('a layout is picked from its picture, and the look that is worn stays', async ({ page }) => {
  const w = await page0(page);
  await page.locator('.ws-stcard', { hasText: 'Red Lacquer' }).click();
  await page.locator('.ws-lay', { hasText: 'All in the middle' }).click();
  await expect(page.locator('.ws-lay.on')).toHaveText('All in the middle');
  await page.locator('.ws-lay', { hasText: 'One bar' }).click();
  await expect(page.locator('.ws-lay.on')).toHaveText('One bar');
  await page.locator('.ws-lay').first().scrollIntoViewIfNeeded();
  await shot(page, 'dock-layouts');
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  const sent = (await w.calls()).filter(x => x.cmd === 'winshell_set_dock').at(-1)!.args as { patch: Record<string, unknown> };
  expect(sent.patch).toMatchObject({ backdropAlways: true, tint: '#a81f2b', opaque: true });
});
