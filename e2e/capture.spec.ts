// What comes after a capture: the list of screenshots, the window for drawing on one, and the
// switches for the Windows shortcuts FoolMoon answers.
import { test, expect, open, toPage } from './tauri';
import type { Page } from '@playwright/test';

const SIZE: [number, number] = [750, 474];
const now = Date.now();
/** "A minute ago" is still today when the tests run right after midnight. */
const today = (ago: number) => Math.max(Math.floor((now + 10_800_000) / 86_400_000) * 86_400_000 - 10_800_000, now - ago);
const shot = (name: string, x: object = {}) => ({ path: `C:\\Shots\\${name}.png`, name, time: today(60_000), size: 240_000, w: 400, h: 240, app: '', text: '', read: true, ...x });
const SHOTS = [
  shot('Chrome 1', { app: 'Chrome', text: 'Flight TK1981\nGate B12, boarding 18:45' }),
  shot('Terminal 1', { app: 'Terminal', text: 'error: Access is denied. (os error 5)', time: today(120_000) }),
  shot('Ekran 3', { time: now - 3 * 86_400_000, read: false }),
];
/** A 400 × 240 picture: the left half blue, the right half white with thin black lines. */
const picture = (page: Page) => page.evaluate(() => {
  const c = document.createElement('canvas');
  c.width = 400; c.height = 240;
  const g = c.getContext('2d')!;
  g.fillStyle = '#2040c0'; g.fillRect(0, 0, 200, 240);
  g.fillStyle = '#fff'; g.fillRect(200, 0, 200, 240);
  g.fillStyle = '#000'; for (let x = 200; x < 400; x += 4) g.fillRect(x, 0, 2, 240);
  return c.toDataURL('image/png').split(',')[1];
});
const ran = async (w: Awaited<ReturnType<typeof open>>, cmd: string) => (await w.calls()).filter(c => c.cmd === cmd);

async function list(page: Page, answers: Record<string, unknown> = {}) {
  const file = { __file: await picture(page) };
  const w = await open(page, 'launcher', { size: SIZE, answers: { shots_list: SHOTS, shot_image: file, ...answers } });
  await expect(async () => { await w.emit('launcher-open', 'shots'); await expect(page.locator('.chip')).toHaveText('Screenshots', { timeout: 300 }); }).toPass();
  return w;
}

test('a screenshot is found by the words on it, seen large, and pasted, read or drawn on', async ({ page }) => {
  const w = await list(page, { shot_words: 2 });
  await expect(page.locator('.row')).toHaveCount(3);
  await expect(page.locator('.sec')).toHaveText(['Today', /.+/]);
  // unread pictures are read only while the list is open
  expect((await ran(w, 'shots_watch')).at(-1)?.args).toEqual({ open: true });
  await page.locator('.sbar input').fill('gate b12');
  await expect(page.locator('.row')).toHaveCount(1);
  await expect(page.locator('.shfound')).toContainText('Gate B12, boarding 18:45');
  await expect.poll(() => page.locator('.shbig canvas').evaluate((c: HTMLCanvasElement) => [c.width > 100, ...c.getContext('2d')!.getImageData(5, 5, 1, 1).data])).toEqual([true, 32, 64, 192, 255]);
  await page.keyboard.press('Control+t');
  await expect(page.locator('.foot .toast')).toHaveText('2 lines of text copied');
  expect((await ran(w, 'shot_words'))[0].args).toEqual({ path: SHOTS[0].path });
  await page.keyboard.press('Enter');
  expect((await ran(w, 'shot_paste'))[0].args).toEqual({ path: SHOTS[0].path });
  await page.keyboard.press('Control+e');
  expect((await ran(w, 'shot_mark'))[0].args).toEqual({ path: SHOTS[0].path });
  await page.locator('.sbar input').fill('zzz');
  await expect(page.locator('.empty')).toContainText('zzz');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(page.locator('.chip')).toHaveCount(0);
  expect((await ran(w, 'shots_watch')).at(-1)?.args).toEqual({ open: false });
});

test('only one app’s, as a wall of pictures, and the one just taken comes first', async ({ page }) => {
  const w = await list(page, { shots_wish: SHOTS[1].path });
  await expect(page.locator('.row').first()).toContainText('Terminal');
  await expect(page.locator('.sec').first()).toHaveText('Just Now');
  await page.locator('.dd').selectOption('Chrome');
  await expect(page.locator('.row')).toHaveCount(1);
  await page.locator('.dd').selectOption('');
  await page.locator('.sbar input').focus();
  await page.keyboard.press('Control+g');
  await expect(page.locator('.cell')).toHaveCount(3);
  const b = (await page.locator('.cell').first().boundingBox())!;
  expect(b.width).toBeGreaterThan(150);
  expect(Math.abs(b.width / b.height - 1.6)).toBeLessThan(0.05);
  await page.keyboard.press('Control+x');
  expect((await ran(w, 'shot_delete'))[0].args).toEqual({ path: SHOTS[1].path });
  await page.keyboard.press('Control+g');
  await expect(page.locator('.row')).toHaveCount(3);
});

async function mark(page: Page, answers: Record<string, unknown> = {}) {
  const file = { __file: await picture(page) };
  const w = await open(page, 'mark', { size: [760, 460], answers: { mark_path: 'C:\\Shots\\Görüntü 1.png', shot_image: file, shot_save: 'C:\\Shots\\Görüntü 1 - marked.png', ...answers } });
  const c = page.locator('.mkpic canvas');
  await expect(c).toBeVisible();
  const b = (await c.boundingBox())!;
  const at = (x: number, y: number): [number, number] => [b.x + x * b.width / 400, b.y + y * b.height / 240];
  const drag = async (a: [number, number], z: [number, number]) => { await page.mouse.move(...at(...a)); await page.mouse.down(); await page.mouse.move(...at((a[0] + z[0]) / 2, (a[1] + z[1]) / 2)); await page.mouse.move(...at(...z)); await page.mouse.up(); };
  const px = (x: number, y: number) => c.evaluate((c: HTMLCanvasElement, [x, y]) => [...c.getContext('2d')!.getImageData(x, y, 1, 1).data].slice(0, 3), [x, y]);
  return { w, c, at, drag, px };
}

test('what is drawn is on the picture, can be taken back and put again', async ({ page }) => {
  const { drag, px } = await mark(page);
  await drag([40, 40], [140, 40]);
  expect(await px(80, 40)).toEqual([224, 38, 45]);
  await page.keyboard.press('b');
  await page.keyboard.press('3');
  await drag([20, 80], [160, 200]);
  expect(await px(20, 140)).toEqual([255, 255, 255]);
  expect(await px(90, 140)).toEqual([32, 64, 192]);
  await page.keyboard.press('Control+z');
  expect(await px(20, 140)).toEqual([32, 64, 192]);
  await page.keyboard.press('Control+y');
  expect(await px(20, 140)).toEqual([255, 255, 255]);
  // a click that did not move draws nothing
  await drag([60, 220], [60, 220]);
  await page.getByRole('button', { name: 'Undo' }).click();
  expect(await px(20, 140)).toEqual([32, 64, 192]);
});

test('what is covered is gone from the saved picture, which is as large as what was cut out', async ({ page }) => {
  const { w, drag, px } = await mark(page);
  await page.getByRole('radio', { name: 'Hide' }).click();
  await drag([210, 20], [390, 200]);
  const same = await px(230, 60);
  // the thin lines are one flat colour now, the same each time it is painted
  expect(await px(231, 61)).toEqual(same);
  expect(await px(232, 60)).toEqual(same);
  expect(same[0]).toBeGreaterThan(60);
  expect(same[0]).toBeLessThan(200);
  await page.keyboard.press('t');
  await page.locator('.mkpic canvas').click({ position: { x: 30, y: 60 } });
  await page.locator('.mkpic textarea').fill('Burası');
  await page.keyboard.press('Enter');
  await page.keyboard.press('c');
  await drag([100, 40], [300, 140]);
  await expect(page.locator('.mkpic')).toHaveCSS('width', /^(200|199\.\d+|200\.\d+)px$/);
  await page.keyboard.press('Control+s');
  await expect(page.locator('.mknote')).toHaveText('Saved and copied');
  const save = (await ran(w, 'shot_save'))[0] as unknown as { headers: Record<string, string> };
  expect(decodeURIComponent(save.headers['x-from'])).toBe('C:\\Shots\\Görüntü 1.png');
  const out = await page.evaluate(async () => {
    const all = (window as unknown as { __fm: { calls: { cmd: string; args: unknown }[] } }).__fm.calls;
    const b = await createImageBitmap(new Blob([all.find(c => c.cmd === 'shot_save')!.args as Uint8Array<ArrayBuffer>]));
    const c = document.createElement('canvas');
    c.width = b.width; c.height = b.height;
    const g = c.getContext('2d')!;
    g.drawImage(b, 0, 0);
    return [b.width, b.height, ...g.getImageData(130, 20, 1, 1).data.slice(0, 3)];
  });
  expect(out).toEqual([200, 100, ...same]);
  await page.keyboard.press('Escape');
  expect(await ran(w, 'mark_close')).toHaveLength(1);
});

test('each Windows shortcut has its switch, and what happens to a picture is chosen there', async ({ page }) => {
  const w = await open(page, 'settings', { size: [900, 900] });
  await toPage(page, 'Shortcuts');
  const row = page.locator('.krow', { hasText: 'Open the clipboard history' });
  await expect(row.locator('.kb')).toHaveText(['Win', 'V']);
  await row.locator('.sw').click();
  await expect.poll(async () => ((await ran(w, 'settings_set')).at(-1)?.args as { value?: { win_keys?: unknown } })?.value?.win_keys).toEqual({ clip: false });
  await page.locator('.field', { hasText: 'Keep the pictures' }).locator('.sw').click();
  await expect.poll(async () => ((await ran(w, 'settings_set')).at(-1)?.args as { value?: { snap_no_file?: boolean } })?.value?.snap_no_file).toBe(true);
  const held = page.locator('.field', { hasText: 'Hold the last 5 minutes ready' });
  await expect(held).toContainText('password');
  await held.locator('.sw').click();
  await expect.poll(async () => ((await ran(w, 'settings_set')).at(-1)?.args as { value?: { replay?: boolean } })?.value?.replay).toBe(true);
});

test('the last minutes are Luna’s: without it the switch is a button that leads there', async ({ page }) => {
  await open(page, 'settings', { size: [900, 900], answers: { luna_state: { has: false, maker: false, forever: false, left: 0, tried: false, account: true } } });
  await toPage(page, 'Shortcuts');
  const held = page.locator('.field', { hasText: 'Hold the last 5 minutes ready' });
  await expect(held.locator('.sw')).toHaveCount(0);
  await held.getByRole('button', { name: 'With Luna' }).click();
  await expect(page.locator('.luna-parts')).toContainText('The last 5 minutes ready');
});

test('private parts of a picture are found and covered with one press, and can be taken back one by one', async ({ page }) => {
  const { w, px } = await mark(page, { shot_private: [[210, 20, 60, 40], [300, 100, 60, 40]] });
  const [a, b] = [await px(230, 40), await px(320, 120)];
  await page.getByRole('button', { name: 'Hide private info' }).click();
  await expect(page.locator('.mknote')).toContainText('2 parts covered');
  expect((await ran(w, 'shot_private'))[0].args).toEqual({ path: 'C:\\Shots\\Görüntü 1.png' });
  expect(await px(230, 40)).not.toEqual(a);
  expect(await px(320, 120)).not.toEqual(b);
  // again finds nothing that is not covered already
  await page.keyboard.press('s');
  await expect(page.locator('.mknote')).toContainText('Nothing private found');
  await page.keyboard.press('Control+z');
  expect(await px(320, 120)).toEqual(b);
  expect(await px(230, 40)).not.toEqual(a);
});
