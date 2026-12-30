// Grain: its light goes along with the notch, and a clear one lets the desktop through behind its light and specks.
import { test, expect, open, toPage } from './tauri';

const wear = (page: import('@playwright/test').Page, finish = {}) => page.addInitScript(f => { localStorage.setItem('fm.luna', '1'); localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'grain', notch: 'grain', anim: 'full', finish: f })); }, finish);
type Glass = { sigma: number; refract: number; density: number } | null;

test('the light in the notch grows with it, never goes out on the way, and is the same picture before and after', async ({ page }) => {
  await wear(page);
  const w = await open(page, 'notch', { size: [820, 560] });
  await expect(page.locator('.pill .silkn')).toBeVisible();
  await page.evaluate(() => {
    const seen: { notch: number; light: number; right: number; both: boolean; none: boolean }[] = [];
    (window as unknown as { seen: typeof seen }).seen = seen;
    const look = () => {
      const p = document.querySelector('.pill')!.getBoundingClientRect(), still = document.querySelector('.silkn>i')!, live = document.querySelector('.silkn>canvas'), s = getComputedStyle(still).visibility === 'visible', b = (live ?? still).getBoundingClientRect();
      seen.push({ notch: p.width, light: b.width, right: Math.min(b.right - p.right, b.bottom - p.bottom, p.left - b.left, p.top - b.top), both: s && !!live, none: !s && !live });
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  await expect(async () => { await w.emit('notch-keys'); await expect(page.locator('.pager')).toBeVisible({ timeout: 500 }); }).toPass();
  await expect(page.locator('.silkn>canvas')).toHaveCount(1);
  await expect(page.locator('.silkn>canvas')).toHaveCount(0, { timeout: 4000 });
  await page.keyboard.press('Escape');
  await page.waitForTimeout(1200);
  const seen = await page.evaluate(() => (window as unknown as { seen: { notch: number; light: number; right: number; both: boolean; none: boolean }[] }).seen);
  const grew = (k: 'notch' | 'light') => Math.max(...seen.map(s => s[k])) / Math.min(...seen.map(s => s[k]));
  expect(grew('notch')).toBeGreaterThan(2); expect(grew('light')).toBeLessThan(1.6);
  // it covers all of the notch in every frame, by one picture and not by two
  expect(Math.min(...seen.map(s => s.right))).toBeGreaterThan(-1);
  expect(seen.some(s => s.both || s.none)).toBe(false);
});

test('clear grain is frosted glass under the light, in the launcher and in the notch; without it nothing is behind', async ({ page, context }) => {
  await wear(page, { clear: 0.4 });
  const l = await open(page, 'launcher', { answers: { frame_look: { room: 24, liquid: true } } });
  const asked = async (w: typeof l, cmd: string) => (await w.calls()).filter(c => c.cmd === cmd).at(-1)?.args as { glass: Glass } | undefined;
  await expect.poll(async () => (await asked(l, 'frame_look'))?.glass).toMatchObject({ refract: 0, density: 0.6 });
  await l.emit('liquid', true);
  await expect(page.locator('html')).toHaveAttribute('data-frosted', /.*/);
  // dark places of the light are open, its bright ones are not
  const alpha = await page.evaluate(async () => {
    const i = new Image(); i.src = /url\("(data:image\/webp[^"]+)/.exec(document.documentElement.style.getPropertyValue('--wash'))![1]; await i.decode();
    const c = document.createElement('canvas'); c.width = 64; c.height = 40; const g = c.getContext('2d')!; g.drawImage(i, 0, 0, 64, 40);
    const a = [...g.getImageData(0, 0, 64, 40).data].filter((_, n) => n % 4 === 3); return [Math.min(...a), Math.max(...a)];
  });
  expect(alpha[0]).toBeLessThan(10); expect(alpha[1]).toBeGreaterThan(200);
  const p2 = await context.newPage(); await wear(p2, { clear: 0.4 });
  const n = await open(p2, 'notch', { size: [820, 560] });
  await n.emit('liquid', true);
  await expect.poll(async () => (await asked(n, 'notch_glass'))?.glass).toMatchObject({ refract: 0, density: 0.6 });
  await expect(p2.locator('.pill[data-live]')).toHaveCount(1);
  expect(await p2.locator('.pill').evaluate(e => getComputedStyle(e).backgroundImage + getComputedStyle(e).backgroundColor)).toBe('nonergba(0, 0, 0, 0)');
  // the PC cannot draw it: whole stone, never a hole one reads through
  await n.emit('liquid', false);
  await expect(p2.locator('.pill[data-live]')).toHaveCount(0);
  expect(await p2.locator('.pill').evaluate(e => getComputedStyle(e).backgroundColor)).toMatch(/^rgb\(/);
});

test('grain has the same clearness to pull as every other material', async ({ page }) => {
  await wear(page);
  await open(page, 'settings', { size: [1000, 900] });
  await toPage(page, 'Appearance');
  await page.getByRole('button', { name: 'Advanced' }).click();
  const s = page.locator('.st-slide', { hasText: 'Clear' }).locator('input');
  await expect(s).toHaveValue('0');
  await s.fill('40');
  await expect.poll(() => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look')!).finish.clear)).toBe(0.4);
  await expect.poll(() => page.evaluate(() => document.documentElement.style.getPropertyValue('--pane'))).toMatch(/99$/);
});
