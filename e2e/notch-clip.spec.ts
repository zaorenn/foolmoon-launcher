// The notch's clipboard tab: the row under the pointer or the keyboard is shown larger (src/notch/panels.tsx).
import { test, expect, open } from './tauri';

const clip = (id: string, text: string) => ({ id, kind: 'text', text, app: 'Edge', w: 0, h: 0, files: [], time: 0 });

test('arrows walk the rows, the one under them is shown with its lines, Enter pastes it', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, tabs: ['now', 'agent', 'shelf', 'weather', 'clip'] })));
  const w = await open(page, 'notch', { size: [680, 500], answers: { clip_list: [clip('a', 'first line\nsecond line'), clip('b', 'another')] } });
  await expect(async () => {
    await w.emit('notch-keys');
    await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
  }).toPass();
  await page.getByRole('button', { name: 'Clipboard', exact: true }).click();
  const rows = page.locator('.clipp .crow'), look = page.locator('.clook');
  await expect(rows).toHaveCount(2);
  // (the pointer is still where the tab was pressed, over a row)
  await page.mouse.move(0, 0);
  await rows.first().focus();
  await expect(look).toHaveText('first line\nsecond line', { useInnerText: true });
  await page.keyboard.press('ArrowDown');
  await expect(look).toHaveText('another');
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'clip_paste').map(c => c.args)).toEqual([{ id: 'b' }]);
});
