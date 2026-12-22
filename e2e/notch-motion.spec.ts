// The notch while it moves: the liquid drawn behind it stays under it, and it stays in its place, at every size setting.
import { test, expect, open } from './tauri';

for (const scale of [0.85, 1, 1.2]) for (const place of ['island', 'top']) {
  test(`nothing of the notch is left beside it while it opens and closes (size ${scale}, ${place})`, async ({ page }) => {
    await page.addInitScript(([s, p]) => localStorage.setItem('fm.look', JSON.stringify({ v: 2, notchScale: s, place: p, notch: 'pill', hideApps: false })), [scale, place] as const);
    const w = await open(page, 'notch', { size: [820, 560] });
    await expect(page.locator('.pill')).toBeVisible();
    await page.waitForTimeout(400);
    await page.evaluate(() => {
      const seen: { body: number; side: number; body_n: number }[] = [];
      (window as unknown as { seen: typeof seen }).seen = seen;
      const look = () => {
        const p = document.querySelector('.pill')!.getBoundingClientRect(), b = document.querySelector('.goo rect')?.getBoundingClientRect();
        const g = b?.width ? b : null; // (just added, it has no size yet)
        const out = g ? Math.max(p.left - g.left, p.top - g.top, g.right - p.right, g.bottom - p.bottom) : 0;
        seen.push({ body: out, side: Math.abs((p.left + p.right) / 2 - innerWidth / 2), body_n: g ? 1 : 0 });
        requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    });
    await expect(async () => { await w.emit('notch-keys'); await expect(page.locator('.pager')).toBeVisible({ timeout: 500 }); }).toPass();
    for (const k of ['2', '1', '3']) { await page.keyboard.press(k); await page.waitForTimeout(350); }
    await page.keyboard.press('Escape');
    await page.waitForTimeout(900);
    const seen = await page.evaluate(() => (window as unknown as { seen: { body: number; side: number; body_n: number }[] }).seen);
    expect(seen.filter(s => s.body_n).length).toBeGreaterThan(5);
    expect(Math.max(...seen.map(s => s.body))).toBeLessThan(3);
    expect(Math.max(...seen.map(s => s.side))).toBeLessThan(3);
  });
}
