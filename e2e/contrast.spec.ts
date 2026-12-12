// Windows contrast themes put the theme's few colours in place of FoolMoon's and drop shadows and
// gradients. What showed itself by a colour alone must still show: checked here with Chromium's
// forced colours, which is what WebView2 does under a contrast theme.
import { test, expect, open } from './tauri';
import type { Page } from '@playwright/test';

const SIZE: [number, number] = [900, 620];

/** The computed colour of a system colour keyword, the way the page resolves it now. */
const system = (page: Page, name: string) =>
  page.evaluate(n => {
    const p = document.createElement('i');
    p.style.background = n;
    document.body.append(p);
    const c = getComputedStyle(p).backgroundColor;
    p.remove();
    return c;
  }, name);
const bg = (page: Page, sel: string) => page.locator(sel).first().evaluate(el => getComputedStyle(el).backgroundColor);
const alpha = (c: string) => { const p = c.match(/[\d.]+/g) ?? []; return p.length > 3 ? Number(p[3]) : 1; };

test.beforeEach(async ({ page }) => {
  await page.emulateMedia({ forcedColors: 'active', colorScheme: 'dark' });
});

test('in a contrast theme a switch shows whether it is on, and the page and option chosen show', async ({ page }) => {
  await open(page, 'settings', { size: SIZE });
  const hl = await system(page, 'Highlight');
  const canvas = await system(page, 'Canvas');
  // "Windows key opens the launcher" is on and "Launch at login" off in the stand-in settings
  await expect(page.locator('.sw.on').first()).toBeVisible();
  expect(await bg(page, '.sw.on')).toBe(hl);
  expect(await bg(page, '.sw:not(.on)')).toBe(canvas);
  // the knob is drawn: it was the page colour on the page colour
  expect(await page.locator('.sw:not(.on)').first().evaluate(el => getComputedStyle(el, '::after').backgroundColor)).not.toBe(canvas);
  expect(await bg(page, 'nav button.on')).toBe(hl);
  expect(await bg(page, '.seg button.on')).toBe(hl);
  // drawn in its own colours, so no plate of the page colour hides its name
  expect(await page.locator('nav button.on').evaluate(el => getComputedStyle(el).forcedColorAdjust)).toBe('none');
});

test('in a contrast theme the letters a search matched show, and so does the row picked', async ({ page }) => {
  await open(page, 'launcher', { size: [750, 474] });
  await page.locator('.sbar input').fill('not');
  const m = page.locator('.row.s > b mark').first();
  await expect(m).toBeVisible();
  expect(await m.evaluate(el => getComputedStyle(el).backgroundColor)).toBe(await system(page, 'Mark'));
  expect(await m.evaluate(el => getComputedStyle(el).color)).toBe(await system(page, 'MarkText'));
  expect(await page.locator('.row.s').first().evaluate(el => getComputedStyle(el).outlineColor)).toBe(await system(page, 'Highlight'));
});

test('in a contrast theme only the tasks done carry a tick', async ({ page }) => {
  const now = Date.now();
  const w = await open(page, 'launcher', {
    size: [750, 474],
    answers: { todos_list: [{ id: 't1', text: 'Call the dentist', done: false, due: null, created: now - 60_000, done_at: null }, { id: 't2', text: 'Buy milk', done: true, due: null, created: now - 7_200_000, done_at: now - 3_600_000 }] },
  });
  await expect(async () => { await w.emit('launcher-open', 'todo'); await expect(page.locator('.trow').first()).toBeVisible({ timeout: 300 }); }).toPass();
  const tick = (text: string) => page.locator('.trow', { hasText: text }).locator('.tick').evaluate(el => getComputedStyle(el).color);
  expect(alpha(await tick('Call the dentist'))).toBe(0);
  expect(alpha(await tick('Buy milk'))).toBe(1);
});
