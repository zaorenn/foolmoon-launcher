// The preview and the apply buttons are in sight wherever the page is, in a large window and in the smallest.
import { test, expect, open, toPage } from './tauri';

for (const [w, h] of [[1180, 900], [960, 720], [760, 520]]) test(`the preview and its buttons stay while the page goes by (${w}×${h})`, async ({ page }) => {
  await open(page, 'settings', { size: [w, h] });
  for (const [name, sel, keep] of [['Taskbar', '.ws-play', '.ws-stage'], ['Notch', '.nl-desk', '.nl-air']]) {
    await toPage(page, name);
    await page.locator(keep).waitFor();
    if (name === 'Taskbar') await page.locator('.ws-stcard', { hasText: 'Liquid Shelf' }).click();
    const seen = await page.evaluate(async ([sel, keep]) => {
      const m = document.querySelector('main')!, out: { top: number; bottom: number; cut: number; box: number; bar: number; under: boolean }[] = [];
      const start = m.querySelector(sel)!.getBoundingClientRect().top + m.scrollTop - 34;
      for (let y = start; ; y = Math.min(y + 450, m.scrollHeight - m.clientHeight)) {
        m.scrollTop = y; await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
        const k = m.querySelector(keep)!.getBoundingClientRect(), b = m.querySelector(sel) as HTMLElement, bar = m.querySelector('.ws-applybar .btn:not(.ghost)')?.getBoundingClientRect();
        const cut = parseFloat(/([\d.]+)px 0 round/.exec(b.style.clipPath)?.[1] ?? '0');
        // just under the picture lies the page, not the box that went by
        const at = document.elementFromPoint(k.left + 40, k.bottom + 30);
        out.push({ top: k.top, bottom: k.bottom, cut, box: b.offsetHeight - k.height, bar: bar ? bar.bottom : 0, under: !b.contains(at) });
        if (y >= m.scrollHeight - m.clientHeight - 1) return out;
      }
    }, [sel, keep]);
    for (const [i, s] of seen.entries()) {
      expect(s.top, `${name} ${i}`).toBeGreaterThanOrEqual(30); expect(s.bottom, `${name} ${i}`).toBeLessThan(h - 120);
      if (i > 1) { expect(Math.abs(s.cut - s.box)).toBeLessThan(2); expect(s.under, `${name} ${i}`).toBe(true); }
      if (name === 'Taskbar') { expect(s.bar).toBeGreaterThan(h - 90); expect(s.bar).toBeLessThan(h - 12); }
    }
    if (process.env.S) for (const [i, q] of [0.12, 0.6, 1].entries()) { await page.evaluate(q => { const m = document.querySelector('main')!; m.scrollTop = q * (m.scrollHeight - m.clientHeight); }, q); await page.waitForTimeout(350); await page.screenshot({ path: `${process.env.S}/pin-${w}-${name}-${i}.png` }); }
  }
});

test('the keyboard finds a piece that went by, and the buttons do what they say from the foot of the page', async ({ page }) => {
  const w = await open(page, 'settings', { size: [960, 720] });
  await toPage(page, 'Taskbar');
  await page.locator('.ws-stcard', { hasText: 'Liquid Shelf' }).click();
  await page.evaluate(() => { const m = document.querySelector('main')!; m.scrollTop = m.scrollHeight; });
  await page.locator('.ws-play .tb-shelves button').first().evaluate((b: HTMLElement) => b.focus({ preventScroll: true }));
  await expect.poll(() => page.locator('.ws-play').evaluate((e: HTMLElement) => e.style.clipPath)).toBe('');
  await page.evaluate(() => { const m = document.querySelector('main')!; m.scrollTop = m.scrollHeight; });
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  expect((await w.calls()).some(c => c.cmd === 'winshell_set_dock')).toBe(true);
});
