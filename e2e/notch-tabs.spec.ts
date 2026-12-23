// The open notch's tabs: the user's order, the Clipboard and Focus tabs, 1…9, and what the notch opens on.
import { test, expect, open } from './tauri';

const CLIPS = [
  { id: 'a', kind: 'text', text: 'Toplantı cuma 10:00', files: [], w: 0, h: 0, app: 'Slack', time: 3, pinned: false, copies: 1 },
  { id: 'b', kind: 'color', text: '#e5484d', files: [], w: 0, h: 0, app: 'Figma', time: 2, pinned: false, copies: 1 },
  { id: 'c', kind: 'files', text: '', files: ['C:\\a.txt', 'C:\\b.txt'], w: 0, h: 0, app: 'Explorer', time: 1, pinned: false, copies: 1 },
];

async function opened(page: import('@playwright/test').Page, look?: object, answers: Record<string, unknown> = {}) {
  if (look) await page.addInitScript(l => localStorage.setItem('fm.look', l), JSON.stringify({ v: 2, ...look }));
  const w = await open(page, 'notch', { size: [680, 460], answers: { clip_list: CLIPS, ...answers } });
  await expect(async () => {
    await w.emit('notch-keys');
    await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
  }).toPass();
  return w;
}

test('the tabs follow the order the user gave them, and 1…9 go straight to one', async ({ page }) => {
  await opened(page, { tabs: ['weather', 'clip', 'now', 'agent', 'focus'], weather: true, shelf: false });
  await expect(page.locator('.pager .pg')).toHaveCount(6);
  await expect(page.locator('.pager .pg').nth(0)).toHaveAttribute('aria-label', 'Weather');
  await expect(page.locator('.pager .pg').nth(1)).toHaveAttribute('aria-label', 'Clipboard');
  await page.keyboard.press('2');
  await expect(page.locator('.pill')).toHaveClass(/\bclip\b/);
  await page.keyboard.press('6');
  await expect(page.locator('.pill')).toHaveClass(/\bfocus\b/);
});

test('the Clipboard tab lists the last copies and a click pastes one where the cursor is', async ({ page }) => {
  const w = await opened(page);
  await page.getByRole('button', { name: 'Clipboard', exact: true }).click();
  await expect(page.locator('.clipp .crow')).toHaveCount(3);
  await expect(page.locator('.clipp .crow').nth(2)).toContainText('2 files');
  await page.locator('.clipp .crow').first().click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'clip_paste').map(c => (c.args as { id: string }).id)).toEqual(['a']);
});

test('the Focus tab starts a session where the ruler is let go', async ({ page }) => {
  const w = await opened(page);
  await page.getByRole('button', { name: 'Focus', exact: true }).click();
  // the notch grows into the tab first: measure the ruler once it has settled
  await page.waitForTimeout(700);
  const r = await page.locator('.ruler').boundingBox();
  // from 5 minutes, dragged to the seventh mark: 40 (25 is where it starts)
  await page.mouse.move(r!.x + 2, r!.y + r!.height / 2);
  await page.mouse.down();
  await page.mouse.move(r!.x + r!.width * (6 / 11), r!.y + r!.height / 2, { steps: 6 });
  await expect(page.locator('.fbig b')).toHaveText('40');
  await page.mouse.up();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'timer_start').map(c => (c.args as { duration: string }).duration)).toEqual(['40m']);
});

test('closed and opened again, the notch opens on the focus session that runs', async ({ page }) => {
  const w = await opened(page, undefined, { timers_list: [{ id: 3, label: 'Focus', ends: Date.now() + 600_000, secs: 1500 }] });
  await page.keyboard.press('Escape');
  // it settles on a tab a moment after it closes
  await page.waitForTimeout(1000);
  await w.emit('notch-keys');
  await expect(page.locator('.pill')).toHaveClass(/\bfocus\b/, { timeout: 3000 });
  await expect(page.locator('.fruns li')).toHaveCount(1);
});

test('the size setting draws the notch larger and the area that takes clicks grows with it', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, notchScale: 1.2 })));
  const w = await open(page, 'notch', { size: [680, 520] });
  await expect.poll(() => page.evaluate(() => document.documentElement.style.zoom)).toBe('1.2');
  const pill = (await page.locator('.pill').boundingBox())!;
  const hits = (await w.calls()).filter(c => c.cmd === 'notch_hit').map(c => c.args as { x: number; w: number });
  const last = hits.at(-1)!;
  // what Rust is told matches what is drawn, to a pixel
  expect(Math.abs(last.w - pill.width)).toBeLessThan(2);
  expect(Math.abs(last.x - pill.x)).toBeLessThan(2);
});
