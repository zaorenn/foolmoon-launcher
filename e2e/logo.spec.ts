// The logo wears what the windows are made of, and changes with them while the page is open.
import { test, expect, open } from './tauri';

test('the logo follows the material and the colour', async ({ page }) => {
  const w = await open(page, 'settings', { size: [1000, 700] });
  const src = () => page.locator('.brand .logo').getAttribute('src'), plain = await src();
  // as when it is changed in another window
  const put = async (l: object) => { const v = JSON.stringify({ v: 2, ...l }); await page.evaluate(v => localStorage.setItem('fm.look', v), v); await w.emit('fm-pref', { k: 'look', v }); };
  await put({ material: 'grain' });
  await expect.poll(src).not.toBe(plain);
  const grain = await src();
  expect(decodeURIComponent(grain!)).toContain('feTurbulence');
  await put({ material: 'ceramic', accent: '#3E8E9C' });
  await expect.poll(src).not.toBe(grain);
  expect(await page.locator('.brand .logo').evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth > 0)).toBe(true);
});
