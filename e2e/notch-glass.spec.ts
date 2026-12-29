// A notch of liquid glass: one glass at rest, on its way and open, with no colour but what is behind it.
import { test, expect, open } from './tauri';

// a cover of one strong red, so that the notch finds a colour in it
const COVER = 'data:image/svg+xml,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64" fill="#d02020"/></svg>');
const track = { app: 'Spotify.exe', title: 'Clair de Lune', artist: 'Debussy', album: '', playing: true, pos: 60_000, dur: 300_000, at: Date.now() };

for (const notch of ['glass', 'perch']) for (const place of ['island', 'top', 'bottom']) {
  test(`the glass goes along with the notch and takes no colour from the song (${notch}, ${place})`, async ({ page }) => {
    await page.addInitScript(([n, p]) => localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'glass', notch: n, place: p, hideApps: false })), [notch, place] as const);
    const w = await open(page, 'notch', { size: [820, 560], answers: { media_now: { track, cover: COVER }, notch_glass: true } });
    const pill = page.locator('.pill');
    await expect(pill).toBeVisible();
    await w.emit('liquid', true);
    await expect(pill).toHaveAttribute('data-live', '');
    await expect(pill).toHaveClass(/tinted/);
    await page.waitForTimeout(400);
    await page.evaluate(() => {
      const seen: { live: boolean; bare: boolean; w: number; h: number; moving: boolean }[] = [];
      (window as unknown as { seen: typeof seen }).seen = seen;
      const look = () => {
        const p = document.querySelector<HTMLElement>('.pill')!, c = getComputedStyle(p), r = p.getBoundingClientRect();
        const bare = c.backgroundImage === 'none' && c.backgroundColor === 'rgba(0, 0, 0, 0)' && !c.boxShadow.includes('inset') && getComputedStyle(p, '::before').display === 'none';
        seen.push({ live: 'live' in p.dataset, bare, w: r.width, h: r.height, moving: 'growing' in p.dataset });
        requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    });
    const before = (await w.calls()).length;
    await expect(async () => { await w.emit('notch-keys'); await expect(page.locator('.pager')).toBeVisible({ timeout: 500 }); }).toPass();
    await page.waitForTimeout(900);
    const seen = await page.evaluate(() => (window as unknown as { seen: { live: boolean; bare: boolean; w: number; h: number; moving: boolean }[] }).seen);
    expect(seen.filter(s => s.moving).length).toBeGreaterThan(5);
    expect(seen.filter(s => !s.live || !s.bare)).toEqual([]);
    const at = (await w.calls()).slice(before).filter(c => c.cmd === 'notch_glass_at').map(c => (c.args as { rects: number[][] }).rects[0]);
    // it was somewhere between the two sizes on the way, and lies under the whole notch at the end
    const end = await pill.evaluate(e => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; });
    const widths = new Set(at.map(r => Math.round(r[2])));
    expect(widths.size).toBeGreaterThan(4);
    const last = at.at(-1)!, over = place === 'top' ? last[4] : 0;
    expect(Math.max(Math.abs(last[0] - end[0]), Math.abs(last[1] + over - end[1]), Math.abs(last[2] - end[2]), Math.abs(last[3] - over - end[3]))).toBeLessThan(1);
    // grey: no colour of the theme's in it
    const tint = ((await w.calls()).filter(c => c.cmd === 'notch_glass').at(-1)!.args as { glass: { tint: string } }).glass.tint;
    const [r, g, b] = [1, 3, 5].map(i => parseInt(tint.slice(i, i + 2), 16));
    expect(Math.max(r, g, b) - Math.min(r, g, b)).toBeLessThanOrEqual(1);
  });
}
