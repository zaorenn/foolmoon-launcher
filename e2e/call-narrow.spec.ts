// MoonCall in pieces at every width: nothing that can be pressed lies under the window's own buttons or beyond its edge.
import { expect, open, test } from './tauri';
import { DO, ELIF, SNAP } from './callers';

const call = { id: 'c', conv: ELIF, peers: [ELIF], asked: [], since: Date.now() };
for (const list of ['left', 'right']) for (const where of ['side', 'below'])
  test(`in a narrow window of pieces every button can be reached: the list at the ${list}, the conversation ${where}`, async ({ page }) => {
    await page.addInitScript(a => localStorage.setItem('call.arrange', JSON.stringify(a)), { look: 'pieces', list, call: where });
    const o = await open(page, 'call', { lang: 'tr', answers: { call_state: SNAP, call_do: DO, call_panes: true, call_media: ['127.0.0.1', 9] }, size: [1180, 760] });
    const bad = () => page.evaluate(() => {
      const t = document.querySelector('.tbar')!.getBoundingClientRect();
      return [...document.querySelectorAll('.cw :is(main header,.sthead,.ctl,.side,.whos) button:not(.tpick)')].filter(b => {
        const r = b.getBoundingClientRect();
        return r.width && !b.closest('.tbar') && ((r.right > t.left && r.left < t.right && r.bottom > t.top && r.top < t.bottom) || r.left < 0 || r.right > innerWidth);
      }).map(b => b.getAttribute('aria-label') || b.textContent);
    });
    const every = async () => { for (const [width, height] of [[1180, 760], [1080, 700], [1000, 700], [860, 600], [720, 480]]) { await page.setViewportSize({ width, height }); await expect.poll(bad, { message: `${width} wide` }).toEqual([]); } };
    await every();
    await page.locator('.who', { hasText: 'Elif' }).click();
    await every();
    // made narrow, the people are put away; called back they cannot be read through
    await expect(page.locator('.whos')).toHaveCount(0);
    await page.locator('main>header .hb').last().click();
    expect(await page.locator('.whos').evaluate(e => getComputedStyle(e).backgroundColor)).toMatch(/^rgb\(/);
    expect(await bad()).toEqual([]);
    await page.setViewportSize({ width: 1180, height: 760 });
    await expect(page.locator('.whos')).toHaveCount(1);
    await o.answer('call_state', { ...SNAP, call });
    await o.emit('call', { t: 'call', call, ringing: null });
    await expect(page.locator('.stage .ctl')).toBeVisible();
    await every();
  });
