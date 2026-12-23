// The corners of the screen and the keys that lie idle: both are given a job in Settings.
import { test, expect, open, toPage, SETTINGS } from './tauri';

const SIZE: [number, number] = [1100, 900];
/** What was saved last; the stand-in remembers it, as the real one does. */
const did = async (w: Awaited<ReturnType<typeof open>>) => {
  const v = (await w.calls()).filter(c => c.cmd === 'settings_set').map(c => (c.args as { value: Record<string, unknown> }).value).at(-1);
  if (v) await w.answer('settings_get', v);
  return v;
};

test('a job is given to a corner by a click, thrown at another by hand, and taken away again', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { settings_get: { ...SETTINGS, corners: { tl: 'sys:desktop' } } } });
  await toPage(page, 'Windows');
  const box = page.locator('.cr');
  await box.scrollIntoViewIfNeeded();
  await expect(box.getByRole('radio', { name: 'Top left corner: Show the desktop' })).toBeVisible();
  await box.getByRole('radio', { name: 'Bottom right corner: Empty' }).click();
  await box.locator('[data-toy="sys:lock"]').click();
  await expect.poll(async () => (await did(w))?.corners).toEqual({ tl: 'sys:desktop', br: 'sys:lock' });
  await expect(box.getByRole('radio', { name: 'Bottom right corner: Lock' })).toBeVisible();
  // carried by hand it goes to the corner it is brought to, whichever is chosen
  const toy = (await box.locator('[data-toy="sys:tasks"] .tb-face').boundingBox())!, desk = (await box.locator('.cr-desk').boundingBox())!;
  await page.mouse.move(toy.x + 16, toy.y + 16);
  await page.mouse.down();
  await page.mouse.move(desk.x + desk.width / 2, desk.y + 60, { steps: 6 });
  await page.mouse.move(desk.x + desk.width - 26, desk.y + 26, { steps: 8 });
  await expect(box.locator('[data-corner=tr]')).toHaveClass(/over/);
  await page.mouse.up();
  await expect.poll(async () => (await did(w))?.corners).toMatchObject({ tr: 'sys:tasks' });
  await page.waitForTimeout(1300);
  await box.screenshot({ path: test.info().outputPath('corners.png') });
  // used on the real screen, it lights up here
  await w.emit('corner-hit', 'br');
  await expect(box.locator('[data-corner=br]')).toHaveClass(/hit/);
  await box.getByRole('button', { name: 'Long' }).click();
  await expect.poll(async () => (await did(w))?.corner_ms).toBe(600);
  await box.getByRole('radio', { name: /Top left/ }).click();
  await box.getByRole('button', { name: 'Empty it' }).click();
  await expect.poll(async () => Object.keys((await did(w))?.corners as object).sort()).toEqual(['br', 'tr']);
});

test('Caps Lock becomes Esc and Ctrl, and the picture shows the keys that are pressed', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { settings_get: { ...SETTINGS, dict_key: 'RightCtrl', keymap: { Insert: { tap: 'none', hold: '' } } } } });
  await toPage(page, 'Shortcuts');
  const km = page.locator('.km');
  await expect(km.locator('header')).toContainText('It does what it always did');
  await km.getByRole('button', { name: 'Esc and Ctrl' }).click();
  await expect.poll(async () => (await did(w))?.keymap).toEqual({ Insert: { tap: 'none', hold: '' }, CapsLock: { tap: 'key:Escape', hold: 'ctrl' } });
  await expect(km.locator('header')).toContainText('Tapped: Esc. Held: Ctrl.');
  await expect(km.getByRole('button', { name: 'Caps Lock', exact: true })).toContainText('Ctrl');
  // the key that listens for dictation is taken
  await expect(km.getByTitle('This key is taken by dictation')).toHaveText('Ctrl');
  await km.getByRole('button', { name: 'F1', exact: true }).click();
  await km.getByLabel('When tapped').selectOption('clip');
  await expect.poll(async () => ((await did(w))?.keymap as Record<string, unknown>)?.F1).toEqual({ tap: 'clip', hold: '' });
  await page.keyboard.down('KeyF');
  await expect(km.locator('.km-row .lit')).toHaveCount(1);
  await page.waitForTimeout(300);
  await km.screenshot({ path: test.info().outputPath('keymap.png') });
  await page.keyboard.up('KeyF');
  await expect(km.locator('.km-row .lit')).toHaveCount(0);
  await km.getByRole('button', { name: 'Insert', exact: true }).click();
  await km.getByRole('button', { name: 'Back to how it was' }).click();
  await expect.poll(async () => Object.keys((await did(w))?.keymap as object).sort()).toEqual(['CapsLock', 'F1']);
});
