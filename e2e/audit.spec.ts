// Every window in every material, looked over by the machine: words that cannot be read on what is behind them,
// words cut off without a sign, and things that stick out of the window.
import { test, expect, open, SETTINGS, PAGES } from './tauri';
import { PLAY } from './plays';
import { DO, SNAP } from './callers';
import type { Page } from '@playwright/test';

const MATERIALS = ['moonstone', 'glass', 'frost', 'obsidian', 'ceramic', 'titanium', 'paper', 'crystal', 'grain'];

/** What is wrong on the page as it stands, in short lines. */
const look = (page: Page) => page.evaluate(() => {
  type C = [number, number, number, number];
  // any way CSS writes a colour (oklab, color(), rgb…): a pixel painted with it says what it is
  const cv = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!, kept = new Map<string, C>();
  cv.canvas.width = cv.canvas.height = 1;
  const parse = (s: string): C | null => {
    if (!s) return null;
    let c = kept.get(s);
    if (!c) { cv.clearRect(0, 0, 1, 1); cv.fillStyle = '#000'; cv.fillStyle = s; cv.fillRect(0, 0, 1, 1); const d = cv.getImageData(0, 0, 1, 1).data; c = [d[0], d[1], d[2], d[3] / 255]; kept.set(s, c); }
    return c;
  };
  const over = (a: C, b: C): C => { const al = a[3] + b[3] * (1 - a[3]); return al ? [0, 1, 2].map(i => (a[i] * a[3] + b[i] * b[3] * (1 - a[3])) / al).concat(al) as C : [0, 0, 0, 0]; };
  const lum = (c: C) => { const f = (v: number) => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]); };
  const ratio = (a: C, b: C) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
  const root = parse(getComputedStyle(document.documentElement).getPropertyValue('--stone').trim());
  /** What may be behind an element: one colour, or each colour of a gradient; nothing where there is a picture (that is looked at by eye). */
  const behind = (el: Element): C[] => {
    let c: C[] = [[0, 0, 0, 0]];
    for (let e: Element | null = el; e; e = e.parentElement) {
      const s = getComputedStyle(e), b = parse(s.backgroundColor), img = s.backgroundImage;
      if (img !== 'none') {
        // the light in grain is a picture, and never brighter than --glow
        const lit = img.includes('data:image/webp') && parse(getComputedStyle(document.documentElement).getPropertyValue('--glow').trim());
        if (lit) { const b = parse(s.backgroundColor)!; return c.flatMap(x => [over(x, lit), over(x, b)]); }
        if (/url\(/.test(img.replace(/url\("data:image\/(svg|png)[^)]*\)/g, ''))) return [];
        // one more layer of a gradient at a time: the ink has to stand on each of its colours
        for (const layer of img.split(/,\s*(?=(?:repeating-)?(?:linear|radial|conic)-gradient)/)) {
        const stops = [...layer.matchAll(/(?:rgba?|color|oklab|oklch|lab|lch)\([^)]*\)/g)].map(m => parse(m[0])).filter((x): x is C => !!x);
        if (stops.length) c = [...new Map(c.flatMap(x => stops.map(y => over(x, y))).map(x => [x.map(v => Math.round(v * 20)).join(), x])).values()].slice(0, 60);
        }
      }
      if (b) c = c.map(x => over(x, b));
      if (c.every(x => x[3] > 0.99)) return c;
    }
    return root ? c.map(x => over(x, [root[0], root[1], root[2], 1])) : [];
  };
  const out = new Set<string>(), W = innerWidth;
  let seen = 0;
  const name = (e: Element) => e.tagName.toLowerCase() + (typeof e.className === 'string' && e.className ? '.' + e.className.trim().split(/\s+/).join('.') : '');
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    const text = n.textContent!.trim(), el = n.parentElement!;
    // widgets draw their own cards in their own themes; they are looked at in their own tests, and so is the piece of glass (glass.spec.ts:
    // what is behind it is dimmed by the glass, which no colour of the page tells)
    if (!text || el.closest('.gl-card,.vh,.wg,.wp-w,.wp-pick,.wp-set,.wp-mini,.wp-stage') || /^(script|style|option)$/i.test(el.tagName) || !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
    const r = document.createRange(); r.selectNodeContents(n);
    const b = r.getBoundingClientRect(); if (b.width < 2 || b.height < 2) continue;
    const s = getComputedStyle(el); let op = 1;
    for (let e: Element | null = el; e; e = e.parentElement) op *= Number(getComputedStyle(e).opacity);
    const off = el.closest('[disabled],[aria-disabled=true],[inert],[hidden]') || el.closest('[aria-hidden=true]');
    const ground = behind(el), ink = parse(s.color);
    if (!off && op > 0.6 && ground.length && ink && s.webkitTextFillColor !== 'rgba(0, 0, 0, 0)') {
      const k = Math.min(...ground.map(g => ratio(over([ink[0], ink[1], ink[2], ink[3] * op], g), g)));
      seen++;
      if (k < 3) out.add(`${k.toFixed(1)} faint ${name(el)} "${text.slice(0, 30)}"`);
    }
    // cut off: a box that hides what sticks out of it, with no dots to say so
    for (let e: Element | null = el, i = 0; e && i < 3; e = e.parentElement, i++) {
      const cs = getComputedStyle(e); if (cs.overflowX === 'visible') continue;
      const eb = e.getBoundingClientRect();
      if (cs.overflowX === 'hidden' && b.right > eb.right + 1.5 && cs.textOverflow !== 'ellipsis' && getComputedStyle(el).textOverflow !== 'ellipsis' && !el.closest('marquee,[data-marquee]')) out.add(`cut ${name(e)} "${text.slice(0, 30)}"`);
      break;
    }
    const pane = el.closest('main') ?? document.body;
    if (b.right > Math.min(W, pane.getBoundingClientRect().right) + 1 && getComputedStyle(el).textOverflow !== 'ellipsis' && !el.closest('[style*="overflow"]')) {
      let clipped = false; for (let e: Element | null = el; e && e !== pane; e = e.parentElement) if (getComputedStyle(e).overflowX !== 'visible') clipped = true;
      if (!clipped) out.add(`out ${name(el)} "${text.slice(0, 30)}"`);
    }
  }
  return { wrong: [...out], seen };
});

for (const material of MATERIALS) for (const base of ['blood', 'new']) {
  test(`every page can be read: ${material}, ${base}`, async ({ page }) => {
    test.setTimeout(90_000);
    await page.addInitScript(([m, b]) => { localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: m, anim: 'off', accent: b === 'new' ? '#B65C86' : '' })); localStorage.setItem('fm.theme', b); }, [material, base]);
    const wrong: string[] = [];
    await open(page, 'settings', { size: [960, 680], lang: base === 'new' ? 'tr' : 'en', answers: { settings_get: { ...SETTINGS, widgets: true } } });
    await expect(page.locator('nav > button').first()).toBeVisible();
    for (let i = 0; i < PAGES.length; i++) {
      if (i) await page.keyboard.press('Control+Tab');
      await page.waitForTimeout(120);
      const more = page.locator('main .more:not(.open) .moreb');
      if (await more.count()) await more.first().click();
      const at = await page.locator('nav > button.on').textContent();
      const found = await look(page);
      expect(found.seen, `${at}: words looked at`).toBeGreaterThan(5);
      for (const l of found.wrong) wrong.push(`${at}: ${l}`);
    }
    expect([...new Set(wrong)]).toEqual([]);
  });
}

for (const material of MATERIALS) test(`the launcher, the chat and the first run can be read: ${material}`, async ({ page }) => {
  test.setTimeout(90_000);
  await page.addInitScript(m => { localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: m, anim: 'off' })); localStorage.setItem('fm.theme', 'new'); }, material);
  const wrong: string[] = [];
  // a step that still fades in is not judged by how pale it is meanwhile
  const check = async (at: string) => { await page.waitForTimeout(at.startsWith('first run') ? 1800 : 250); await page.waitForFunction(() => document.getAnimations().every(a => a.playState !== 'running' || a.effect?.getTiming().iterations === Infinity), undefined, { timeout: 5000 }).catch(() => {}); 
    // (on a slow machine a word may still be coming up: what stays unreadable is wrong)
    let bad = (await look(page)).wrong;
    for (let i = 0; i < 6 && bad.length; i++) { await page.waitForTimeout(500); bad = (await look(page)).wrong; }
    for (const l of bad) wrong.push(`${at}: ${l}`);
  };
  const now = Date.now();
  const w = await open(page, 'launcher', { size: [750, 474], answers: { todos_list: [{ id: 't1', text: 'Call the dentist', done: false, due: null, created: now, done_at: null }, { id: 't2', text: 'Buy milk', done: true, due: null, created: now, done_at: now }] } });
  await check('launcher');
  for (const q of ['s', '5 km to mi', '#e5383b', 'timer 10m tea']) { await page.locator('.sbar input').fill(q); await check(q); }
  await page.locator('.sbar input').fill('');
  await w.emit('launcher-open', 'todo');
  await check('todo');
  await open(page, 'chat', { size: [900, 640] });
  await check('chat');
  for (const s of ['first', 'talk']) {
    await open(page, 'call', { size: [900, 640], answers: s === 'first' ? { call_state: { on: false, runs: false, folder: '' } } : { call_state: SNAP, call_do: DO } });
    if (s === 'talk') { await page.getByRole('button', { name: /Elif/ }).first().click(); await page.locator('.bub').first().waitFor(); }
    await check('call ' + s);
  }
  await open(page, 'play', { size: [1180, 760], answers: PLAY });
  await page.locator('.covers button').first().waitFor();
  await check('play');
  await page.locator('.covers button').first().click();
  await page.getByRole('complementary').waitFor();
  await check('a game');
  await page.getByRole('button', { name: 'Shop', exact: true }).click();
  await page.locator('.window li .best').first().waitFor();
  await check('the shop window');
  await page.locator('.window li button').first().click();
  await page.locator('.costs li').first().waitFor();
  await check('its prices');
  await open(page, 'onboarding', { size: [1000, 680], answers: { settings_get: { ...SETTINGS, onboarded: false } } });
  await page.waitForTimeout(600);
  for (let i = 0; i < 10; i++) {
    await check(`first run ${i}`);
    if (i < 9) await page.locator('.obf .btn.main').click();
  }
  expect([...new Set(wrong)]).toEqual([]);
});
