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

const CLIPS = [1, 2, 3, 4].map(i => ({ id: 'c' + i, kind: 'text', text: 'Copied ' + i, files: [], w: 0, h: 0, app: 'Notepad', time: i, pinned: false, copies: 1 }));
for (const place of ['island', 'top', 'bottom']) for (const tabsPlace of ['bottom', 'top']) {
  test(`from tab to tab nothing is stretched, and the tabs ride on the notch's edge (${place}, tabs ${tabsPlace})`, async ({ page }) => {
    await page.addInitScript(([p, t]) => localStorage.setItem('fm.look', JSON.stringify({ v: 2, place: p, tabsPlace: t, hideApps: false })), [place, tabsPlace] as const);
    const w = await open(page, 'notch', { size: [820, 660], answers: { clip_list: CLIPS } });
    await expect(page.locator('.pill')).toBeVisible();
    await expect(async () => { await w.emit('notch-keys'); await expect(page.locator('.pager')).toBeVisible({ timeout: 500 }); }).toPass();
    await page.waitForTimeout(700);
    await page.evaluate(low => {
      type Seen = { stretch: number; edge: number; tabs: number; sizes: number };
      const seen: Seen[] = [];
      (window as unknown as { seen: Seen[] }).seen = seen;
      const look = () => {
        const pill = document.querySelector<HTMLElement>('.pill')!, p = pill.getBoundingClientRect(), g = document.querySelector<HTMLElement>('.pager'), b = g?.getBoundingClientRect();
        const pulled = [...pill.querySelectorAll<HTMLElement>(':scope>.pin,.pin>*')].map(e => { const r = e.getBoundingClientRect(); return e.offsetHeight ? Math.max(Math.abs(r.width / e.offsetWidth - 1), Math.abs(r.height / e.offsetHeight - 1)) : 0; });
        seen.push({
          stretch: Math.max(...pulled),
          edge: low ? innerHeight - p.bottom : p.top,
          // how far the row of tabs is from the edge of the notch it belongs to
          tabs: b ? Math.min(Math.abs(p.bottom - b.bottom), Math.abs(b.top - p.top)) : -1,
          sizes: Math.round(p.height),
        });
        requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    }, place === 'bottom');
    const n = await page.locator('.pager .pg').count();
    for (let i = n; i > 0; i--) { await page.keyboard.press(String(i)); await page.waitForTimeout(260); }
    // turned round half way
    for (const k of ['5', '1', '5', '2']) { await page.keyboard.press(k); await page.waitForTimeout(70); }
    await page.waitForTimeout(700);
    const seen = await page.evaluate(() => (window as unknown as { seen: { stretch: number; edge: number; tabs: number; sizes: number }[] }).seen);
    expect(new Set(seen.map(s => s.sizes)).size).toBeGreaterThan(20); // it did move
    expect(Math.max(...seen.map(s => s.stretch))).toBeLessThan(0.02);
    expect(Math.max(...seen.map(s => s.edge)) - Math.min(...seen.map(s => s.edge))).toBeLessThan(1.5);
    expect(Math.max(...seen.map(s => s.tabs))).toBeLessThan(16);
    expect(seen.every(s => s.tabs >= 0)).toBe(true); // the row never goes away
  });
}

test('a tab opens at its full size with what it knew, not empty first', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, hideApps: false })));
  const w = await open(page, 'notch', { size: [820, 560], answers: { clip_list: CLIPS } });
  await expect(async () => { await w.emit('notch-keys'); await expect(page.locator('.pager')).toBeVisible({ timeout: 500 }); }).toPass();
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'clip_list')).toBe(true);
  await page.waitForTimeout(100);
  await page.evaluate(() => new MutationObserver(() => { const l = document.querySelector('.clipp'); const s = window as unknown as { first?: number }; if (l && s.first === undefined) s.first = l.querySelectorAll('.crow').length; }).observe(document.body, { subtree: true, childList: true }));
  await page.getByRole('button', { name: 'Clipboard', exact: true }).click();
  await expect(page.locator('.clipp .crow')).toHaveCount(4);
  expect(await page.evaluate(() => (window as unknown as { first?: number }).first)).toBe(4);
});
