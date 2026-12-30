import { existsSync, readFileSync } from 'node:fs';
import { test, expect, open, toPage } from './tauri';
import type { Page } from '@playwright/test';

const saved = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look') || '{}'));
const WALL = 'C:/Windows/Web/Wallpaper/ThemeD/img32.jpg';
const wall = existsSync(WALL) ? { wallpaper_thumb: 'data:image/jpeg;base64,' + readFileSync(WALL).toString('base64') } : {};
/** `$env:SHOTS=1` also writes a picture of each step to test-results/glass. */
const shot = async (page: Page, name: string, sel = '.gl') => { if (process.env.SHOTS) await page.locator(sel).first().screenshot({ path: `test-results/glass/${name}.png` }); };

test('the glass is set on a piece of it: ready ones, every knob, its colour, and back', async ({ page }) => {
  await open(page, 'settings', { size: [1100, 1400], answers: wall });
  await toPage(page, 'Appearance');
  const lab = page.locator('.gl');
  await expect(lab).toHaveCount(0);
  await page.getByRole('radio', { name: /^Liquid glass/ }).click();
  await lab.getByRole('button', { name: 'Balanced' }).click();
  await expect.poll(() => saved(page)).toMatchObject({ material: 'glass', finish: { clear: 0.7, refract: 0.65, blur: 20 } });
  await expect(lab.getByRole('button', { name: 'Balanced' })).toHaveAttribute('aria-pressed', 'true');
  await shot(page, 'dark-regular');

  // every knob reaches the page's own filter at once
  const filter = () => page.locator('.gl-pane').evaluate(el => { const id = getComputedStyle(el).backdropFilter.match(/#([^")]+)/)?.[1]; return document.getElementById(id ?? '')?.outerHTML ?? ''; });
  await expect.poll(filter).toContain('scale="44"');
  // the edge parts the colours: red goes further than green, blue less far
  expect(await filter()).toContain('scale="48.6"');
  expect(await filter()).toContain('scale="39.4"');
  await lab.getByLabel('Colour fringe').fill('0');
  await expect.poll(filter).not.toContain('scale="48.6"');
  await lab.getByLabel('Bending at the edge').fill('0');
  await expect.poll(filter).not.toContain('feDisplacementMap');
  await lab.getByLabel('Blur').fill('0');
  await expect.poll(filter).toContain('stdDeviation="0"');
  await lab.getByLabel('Clearness').fill('95');
  await expect.poll(async () => (await saved(page)).finish).toMatchObject({ refract: 0, blur: 0, clear: 0.95 });

  for (const [name, file] of [['Clear', 'dark-clear'], ['Frosted', 'dark-frosted'], ['Coloured', 'dark-tinted']] as const) { await lab.getByRole('button', { name, exact: true }).click(); await shot(page, file); }
  expect((await saved(page)).stone).toBe('#2a4fae');
  await lab.getByRole('button', { name: 'White' }).click();
  await shot(page, 'dark-on-white');

  await lab.getByRole('button', { name: 'Light', exact: true }).click();
  await expect.poll(async () => (await saved(page)).material).toBe('crystal');
  await lab.getByRole('button', { name: 'Your wallpaper' }).click();
  await lab.getByRole('button', { name: 'Balanced' }).click();
  await shot(page, 'light-regular');
  await lab.getByRole('button', { name: 'Clear', exact: true }).click();
  await lab.getByRole('button', { name: 'Black' }).click();
  await shot(page, 'light-on-black');
  await lab.getByRole('button', { name: 'Back to the glass’s own' }).click();
  await expect.poll(async () => (await saved(page)).finish).toEqual({});
});

test('the piece of glass is moved by hand and by the arrows, and stays in its picture', async ({ page }) => {
  await open(page, 'settings', { size: [1100, 1400], answers: wall });
  await toPage(page, 'Appearance');
  await page.getByRole('radio', { name: /^Liquid glass/ }).click();
  const card = page.locator('.gl-card'), stage = page.locator('.gl-stage');
  await page.waitForTimeout(500);
  const a = (await card.boundingBox())!;
  await page.mouse.move(a.x + 40, a.y + 40);
  await page.mouse.down();
  await page.mouse.move(a.x - 900, a.y + 60, { steps: 6 });
  await page.mouse.up();
  const b = (await card.boundingBox())!, s = (await stage.boundingBox())!;
  expect(b.x).toBeLessThan(a.x - 40);
  expect(b.x).toBeGreaterThanOrEqual(s.x);
  await card.focus();
  await page.keyboard.press('ArrowRight');
  await expect.poll(async () => (await card.boundingBox())!.x).toBeGreaterThan(b.x + 8);
});

test('a theme or liquid glass: one leaves nothing of the other, and each comes back as it was', async ({ page }) => {
  const look = { v: 2, material: 'ceramic', stone: '#efe2df', finish: { radius: 13 }, notch: 'card' };
  await page.addInitScript(l => { localStorage.setItem('fm.more.look', '1'); if (!localStorage.getItem('fm.look')) localStorage.setItem('fm.look', l); }, JSON.stringify(look));
  const w = await open(page, 'settings', { size: [1100, 1400], answers: { ...wall, winshell_status: { dock: { enabled: true, opaque: true } } } });
  await toPage(page, 'Appearance');
  const mats = page.locator('.st-mat'), kind = (n: RegExp) => page.getByRole('radio', { name: n });
  await expect(kind(/^Stone/)).toHaveAttribute('aria-checked', 'true');
  await expect(mats).toHaveCount(6);
  await shot(page, 'kind-theme', '.gk');

  await kind(/^Liquid glass/).click();
  await expect.poll(() => saved(page)).toMatchObject({ material: 'crystal', notch: 'glass' });
  await expect(mats).toHaveCount(2);
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'winshell_set_dock').map(c => c.args)).toEqual([{ patch: { opaque: false } }]);
  await page.locator('.gl').getByRole('button', { name: 'Frosted' }).click();
  await shot(page, 'kind-glass', '.gk');

  await kind(/^Stone/).click();
  await expect.poll(() => saved(page)).toMatchObject(look);
  await expect(page.locator('.gl')).toHaveCount(0);
  await kind(/^Liquid glass/).click();
  await expect.poll(() => saved(page)).toMatchObject({ material: 'crystal', finish: { blur: 46 } });
});

test('the launcher keeps the corners of its look on every material', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'frost' })));
  const w = await open(page, 'launcher', { size: [810, 534], answers: { frame_look: { room: 30, liquid: true } } });
  const last = async () => (await w.calls()).filter(c => c.cmd === 'frame_look').map(c => c.args as { clear: boolean; glass: { refract: number; sigma: number } | null }).at(-1);
  await expect.poll(last).toMatchObject({ clear: false, glass: { refract: 0, fringe: 0 } });
  await expect(page.locator('html')).toHaveAttribute('data-frame', 'own');
  await w.emit('liquid', true);
  await expect(page.locator('html')).toHaveAttribute('data-frosted', '1');
  await expect(page.locator('html')).not.toHaveAttribute('data-liquid', '1');
  await expect.poll(() => page.locator('.lch').evaluate(el => getComputedStyle(el).backgroundColor)).toBe('rgba(0, 0, 0, 0)');
  // the usual stone is so little clear that nothing has to work behind it: it is simply solid
  await w.answer('frame_look', { room: 30, liquid: false });
  await w.emit('fm-pref', { k: 'look', v: JSON.stringify({ v: 2, material: 'moonstone' }) });
  await expect.poll(last).toMatchObject({ clear: false, glass: null });
  await expect.poll(() => page.locator('.lch').evaluate(el => getComputedStyle(el).backgroundColor)).toMatch(/^rgb\(/);
  expect(await page.locator('.lch').evaluate(el => getComputedStyle(el).borderTopLeftRadius)).toBe('18px');
});

test('a window of liquid glass lets go of its own pane once the glass is behind it, and takes it back when that fails', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'glass' })));
  const w = await open(page, 'launcher', { size: [810, 534], answers: { frame_look: { room: 30, liquid: true } } });
  const bg = () => page.locator('.lch').evaluate(el => getComputedStyle(el).backgroundImage + getComputedStyle(el).backgroundColor);
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'frame_look').map(c => c.args as { glass: { refract: number } | null; radius: number }).at(-1)).toMatchObject({ glass: { refract: 0.65, fringe: 0.35, reflect: 0.8 }, radius: 24 });
  expect(await bg()).toContain('0.62');
  await w.emit('liquid', true);
  await expect.poll(bg).toBe('nonergba(0, 0, 0, 0)');
  await w.emit('liquid', false);
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'frame_look').map(c => (c.args as { glass: unknown }).glass).at(-1)).toBeNull();
  await expect.poll(bg).toContain('0.62');
});

test('the words on the glass read over white, black and the wallpaper, whatever ready glass it is', async ({ page }) => {
  await open(page, 'settings', { size: [1100, 1400], answers: wall });
  await toPage(page, 'Appearance');
  await page.getByRole('radio', { name: /^Liquid glass/ }).click();
  const lab = page.locator('.gl'), pane = page.locator('.gl-pane');
  /** The worst contrast of the pane's words with what is really on the screen behind them. */
  const worst = async () => {
    const box = (await pane.boundingBox())!, words = await pane.evaluate(el => {
      const at = el.getBoundingClientRect();
      const out = [...el.querySelectorAll('b,span')].map(e => { const r = e.getBoundingClientRect(); return { ink: getComputedStyle(e).color, x: r.x - at.x, y: r.y - at.y, w: r.width, h: r.height }; });
      (el as HTMLElement).style.color = 'transparent';
      for (const e of el.querySelectorAll<HTMLElement>('b,span')) e.style.color = 'transparent';
      return out;
    });
    await page.waitForTimeout(120);
    const png = (await page.screenshot({ clip: box })).toString('base64');
    await pane.evaluate(el => { for (const e of [el as HTMLElement, ...el.querySelectorAll<HTMLElement>('b,span')]) e.style.color = ''; });
    return page.evaluate(async ([png, words]) => {
      const img = new Image(); img.src = 'data:image/png;base64,' + png; await img.decode();
      const c = document.createElement('canvas'); c.width = img.width; c.height = img.height;
      const g = c.getContext('2d', { willReadFrequently: true })!; g.drawImage(img, 0, 0);
      const lin = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
      const lum = (r: number, gg: number, b: number) => 0.2126 * lin(r / 255) + 0.7152 * lin(gg / 255) + 0.0722 * lin(b / 255);
      return words.map(w => {
        const [r, gg, b] = w.ink.match(/[\d.]+/g)!.map(Number), ink = w.ink.startsWith('color') ? lum(r * 255, gg * 255, b * 255) : lum(r, gg, b);
        const d = g.getImageData(Math.round(w.x), Math.round(w.y), Math.max(1, Math.round(w.w)), Math.max(1, Math.round(w.h))).data;
        let least = 21;
        for (let i = 0; i < d.length; i += 28) { const l = lum(d[i], d[i + 1], d[i + 2]); least = Math.min(least, (Math.max(l, ink) + 0.05) / (Math.min(l, ink) + 0.05)); }
        return Math.round(least * 10) / 10;
      });
    }, [png, words] as const);
  };
  const faint: string[] = [];
  for (const tone of ['Dark', 'Light']) {
    await lab.getByRole('button', { name: tone, exact: true }).click();
    for (const ready of ['Clear', 'Balanced', 'Frosted', 'Coloured', 'Quiet']) {
      await lab.getByRole('button', { name: ready, exact: true }).click();
      for (const ground of ['Your wallpaper', 'White', 'Black']) {
        await lab.getByRole('button', { name: ground, exact: true }).click();
        const [title, sub] = await worst();
        if (title < 4.5 || sub < 3) faint.push(`${tone} ${ready} on ${ground}: ${title} / ${sub}`);
      }
    }
  }
  expect(faint).toEqual([]);
});

test('a window of liquid glass is one piece: its title bar, its cards and its fields let the same glass through', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'glass' })));
  const w = await open(page, 'settings', { size: [1100, 860] });
  const ground = (sel: string) => page.locator(sel).first().evaluate(el => { const s = getComputedStyle(el); return s.backgroundImage + s.backgroundColor; });
  const solid = async (sel: string) => { const g = await ground(sel); return /rgb\(/.test(g) || /url\(/.test(g); };
  await toPage(page, 'Shortcuts');
  expect(await solid('.card')).toBe(true);
  await w.emit('liquid', true);
  for (const sel of ['body', '.tbar', '.set', 'nav > button.on', '.card', '.find']) await expect.poll(() => solid(sel), sel).toBe(false);

  await page.getByRole('button', { name: 'Minimise' }).click();
  await page.getByRole('button', { name: 'Fill the screen, or back' }).click();
  await page.getByRole('button', { name: 'Close the window' }).click();
  expect((await w.calls()).map(c => c.cmd).filter(c => /window\|(minimize|toggle_maximize|close)/.test(c))).toEqual(['plugin:window|minimize', 'plugin:window|toggle_maximize', 'plugin:window|close']);
  // Windows drew none: without the glass the strip is still of the window's own stone
  await w.emit('liquid', false);
  await expect.poll(() => ground('body')).not.toBe('nonergba(0, 0, 0, 0)');
  expect(await ground('.tbar')).toBe('nonergba(0, 0, 0, 0)');
});
