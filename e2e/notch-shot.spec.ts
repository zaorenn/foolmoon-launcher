// A picture just copied shows on the notch, to be dragged out or opened (src/notch/shot.tsx).
import { test, expect, open } from './tauri';

const PNG = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhWpMIQAAAABJRU5ErkJggg==';

test('it shows while the notch would be hidden over an app, and dragging it hands over a file', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 420], answers: { clip_image: PNG, clip_file: 'C:/t/shot.png' } });
  await expect(page.locator('.pill.idle')).toBeVisible();
  await w.emit('notch-front', 'app');
  await expect(page.locator('.stage.away')).toHaveCount(1);
  await w.emit('shot', { id: 'a', w: 1, h: 1 });
  const chip = page.locator('.shot');
  await expect(chip).toBeVisible();
  await expect(page.locator('.stage.away')).toHaveCount(0);
  await page.waitForTimeout(500);
  const box = (await chip.boundingBox())!;
  await page.mouse.move(box.x + 5, box.y + 5);
  await page.mouse.down();
  await page.mouse.move(box.x + 25, box.y + 10, { steps: 3 });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'shelf_drag').map(c => c.args)).toEqual([{ paths: ['C:/t/shot.png'] }]);
  await expect(chip).toHaveCount(0);
});
