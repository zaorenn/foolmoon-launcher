// Lens: the frozen screen, a part drawn around, and what can be done with it.
import { test, expect, open } from './tauri';

/** A grey picture of the screen; the window shows it at half its size, like a 200% display. */
const PIXEL = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=';
const SHOT = { url: PIXEL, w: 2000, h: 1280 };
const SIZE: [number, number] = [1000, 640];

async function draw(page: import('@playwright/test').Page, from: [number, number], to: [number, number]) {
  await page.mouse.move(...from);
  await page.mouse.down();
  await page.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2, { steps: 4 });
  await page.mouse.move(...to, { steps: 4 });
  await page.mouse.up();
}

test('a part drawn around is read in the screen’s own pixels, its text shown and copied', async ({ page }) => {
  const w = await open(page, 'lens', { size: SIZE, answers: { lens_shot: SHOT, lens_act: 'Error 0x80070005\nAccess is denied.' } });
  await expect(page.locator('.ln-hint')).toContainText('Draw around what you want to search');
  // the window comes up only once the picture is on it
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'lens_ready')).toBe(true);
  await draw(page, [300, 200], [100, 100]);
  await expect(page.locator('.ln-sel.set')).toHaveCSS('width', '200px');
  const bar = page.locator('.ln-bar.on');
  await expect(bar).toBeVisible();
  await expect(bar.locator('input')).toBeFocused();
  // the bar sits under the part, inside the screen
  const b = (await bar.boundingBox())!;
  expect(b.y).toBeGreaterThan(200);
  expect(b.x + b.width).toBeLessThanOrEqual(1000);
  await bar.getByRole('button', { name: 'Copy text' }).click();
  await expect(bar.locator('.ln-out p')).toHaveText('Error 0x80070005\nAccess is denied.');
  await expect(bar.locator('.ln-ok')).toHaveText('Copied to the clipboard');
  const act = (await w.calls()).find(c => c.cmd === 'lens_act');
  expect(act?.args).toEqual({ action: 'text', rect: { x: 200, y: 200, w: 400, h: 200 }, ask: null });
  await page.keyboard.press('Escape');
  expect((await w.calls()).some(c => c.cmd === 'lens_close')).toBe(true);
});

test('a question goes to MoonAgent with the part; a click picks nothing; a failure is said in the bar', async ({ page }) => {
  const w = await open(page, 'lens', { size: SIZE, answers: { lens_shot: SHOT, lens_act: '' } });
  await expect(page.locator('.ln-hint')).toBeVisible();
  // a click is not a part
  await page.mouse.click(500, 300);
  await expect(page.locator('.ln-sel')).toHaveCount(0);
  await expect(page.locator('.ln-hint')).toBeVisible();
  // near the bottom the bar goes over the part
  await draw(page, [600, 520], [900, 620]);
  const bar = page.locator('.ln-bar.on');
  await expect(bar).toHaveClass(/\bup\b/);
  expect((await bar.boundingBox())!.y + (await bar.boundingBox())!.height).toBeLessThan(520);
  await bar.locator('input').fill('how much is this in euros?');
  await bar.locator('input').press('Enter');
  await expect.poll(async () => (await w.calls()).find(c => c.cmd === 'lens_act')?.args).toEqual({ action: 'ask', rect: { x: 1200, y: 1040, w: 600, h: 200 }, ask: 'how much is this in euros?' });
  await w.answer('lens_act', { __err: 'No text found here. Try asking MoonAgent about it.' });
  await bar.getByRole('button', { name: 'Translate' }).click();
  await expect(bar.locator('.ln-out.error')).toHaveText('No text found here. Try asking MoonAgent about it.');
  // drawing again starts over
  await draw(page, [100, 100], [200, 180]);
  await expect(page.locator('.ln-out')).toHaveCount(0);
});

test('Lens opens fresh each time it is called', async ({ page }) => {
  const w = await open(page, 'lens', { size: SIZE, answers: { lens_shot: SHOT } });
  await draw(page, [100, 100], [300, 200]);
  await page.locator('.ln-bar.on input').fill('half typed');
  await w.emit('lens-new');
  await expect(page.locator('.ln-sel')).toHaveCount(0);
  await expect(page.locator('.ln-hint')).toBeVisible();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'lens_shot').length).toBe(2);
});

test('typing before drawing asks MoonAgent about the whole screen', async ({ page }) => {
  const w = await open(page, 'lens', { size: SIZE, answers: { lens_shot: SHOT, lens_act: '' } });
  const whole = page.locator('.ln-hint input');
  await expect(whole).toBeFocused();
  await expect(page.locator('.ln-hint .ln-send')).toBeDisabled();
  await page.keyboard.type('what is wrong with this page?');
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await w.calls()).find(c => c.cmd === 'lens_act')?.args).toEqual({ action: 'ask', rect: { x: 0, y: 0, w: 2000, h: 1280 }, ask: 'what is wrong with this page?' });
  // a failure is said under the box
  await w.answer('lens_act', { __err: 'No model is running.' });
  await page.keyboard.press('Enter');
  await expect(page.locator('.ln-werr')).toHaveText('No model is running.');
});

test('translate, copy picture, put on shelf and search each do their own thing with the part', async ({ page }) => {
  // the copy button writes to a stand-in clipboard, never the PC's own
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'clipboard', { value: { writeText: (t: string) => { (window as unknown as { copied: string }).copied = t; return Promise.resolve(); } } });
  });
  const w = await open(page, 'lens', { size: SIZE, answers: { lens_shot: SHOT, lens_act: 'Erişim reddedildi.' } });
  await draw(page, [100, 100], [300, 200]);
  const bar = page.locator('.ln-bar.on');
  const last = () => w.calls().then(c => c.filter(x => x.cmd === 'lens_act').at(-1)?.args as { action: string });
  // a translation is shown and copied only when asked
  await bar.getByRole('button', { name: 'Translate' }).click();
  await expect(bar.locator('.ln-out p')).toHaveText('Erişim reddedildi.');
  expect((await last()).action).toBe('translate');
  await bar.locator('.ln-out .ln-act').click();
  await expect(bar.locator('.ln-ok')).toHaveText('Copied to the clipboard');
  expect(await page.evaluate(() => (window as unknown as { copied: string }).copied)).toBe('Erişim reddedildi.');
  // the picture is copied, or put on the notch's shelf, and the bar says which
  await w.answer('lens_act', '');
  await bar.getByRole('button', { name: 'Copy picture' }).click();
  await expect(bar.locator('.ln-out.note')).toHaveText('Copied to the clipboard');
  expect((await last()).action).toBe('copy');
  await bar.getByRole('button', { name: 'Put on shelf' }).click();
  await expect(bar.locator('.ln-out.note')).toHaveText('On the notch’s shelf');
  expect((await last()).action).toBe('shelf');
  // a web search puts Lens away itself: the bar shows nothing of its own
  await bar.getByRole('button', { name: 'Search the web' }).click();
  await expect.poll(async () => (await last()).action).toBe('search');
  await expect(bar.locator('.ln-out')).toHaveCount(0);
});
