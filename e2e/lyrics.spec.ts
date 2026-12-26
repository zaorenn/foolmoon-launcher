import { test, expect, open } from './tauri';

// a cover of our own: two colours, so that the tint taken from it can be told
const COVER = 'data:image/svg+xml;utf8,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64" fill="#7a2436"/><circle cx="42" cy="24" r="17" fill="#f0a35e"/></svg>');
const song = (over: object = {}) => ({ app: 'Spotify.exe', title: 'Night Drive', artist: 'The Band', album: '', playing: true, pos: 21_000, dur: 180_000, at: Date.now(), ...over });
const lines = ['The street is quiet now', 'And every light is green', 'I keep the window down', 'The river runs between', 'We never said the word', 'We only turned around', 'And let the engine hum', 'Above the sleeping town'].map((text, i) => ({ t: i * 7000, text }));
const words = { key: 'the band\u001fnight drive', lyrics: { synced: lines, plain: '', instrumental: false, found: true } };
const PLACE = { on: true, still: false, through: false, under: false };
const box = (size: [number, number], over: object = {}) => ({ size, answers: { media_now: { track: song({ playing: false }), cover: COVER }, media_lyrics: words, lyricbox_state: PLACE, ...over } });

test('the line being sung stands in the middle of the lyrics window, and a line pressed goes there', async ({ page }) => {
  const w = await open(page, 'lyrics', box([380, 420]));
  const now = page.locator('.ml.now');
  await expect(now).toHaveText('The river runs between');
  await expect.poll(async () => { const b = (await now.boundingBox())!, a = (await page.locator('.lb-words').boundingBox())!; return Math.abs(b.y + b.height / 2 - a.y - a.height / 2); }).toBeLessThan(6);
  expect((await w.calls()).some(c => c.cmd === 'lyricbox_ready')).toBe(true);
  await page.locator('.ml', { hasText: 'We never said the word' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'media_control').map(c => c.args)).toEqual([{ action: 'seek', ms: 28_000 }]);
});

test('the words grow with the window, and a thin strip keeps only the line being sung', async ({ page }) => {
  await open(page, 'lyrics', box([380, 420]));
  const size = () => page.locator('.ml.now').evaluate(e => parseFloat(getComputedStyle(e).fontSize));
  const small = await size();
  await page.setViewportSize({ width: 760, height: 640 });
  await expect.poll(size).toBeGreaterThan(small * 1.6);
  await page.setViewportSize({ width: 620, height: 72 });
  await expect(page.locator('.lb-top')).toBeHidden();
  await expect(page.locator('.lb-foot')).toBeHidden();
  const seen = async () => { const b = (await page.locator('.ml.now').boundingBox())!; return b.y >= -1 && b.y + b.height <= 73; };
  await expect.poll(seen).toBe(true);
});

test('pinned it is not carried, and its buttons say what they do', async ({ page }) => {
  const w = await open(page, 'lyrics', box([380, 420]));
  const did = async (cmd: string) => (await w.calls()).filter(c => c.cmd === cmd).map(c => c.args);
  const drag = async () => { await page.mouse.move(60, 34); await page.mouse.down(); await page.mouse.move(80, 60, { steps: 4 }); await page.mouse.up(); };
  await drag();
  await expect.poll(async () => (await did('plugin:window|start_dragging')).length).toBe(1);
  await page.locator('.lb').hover();
  await page.getByRole('button', { name: 'Pin here' }).click();
  expect(await did('lyricbox_set')).toEqual([{ still: true }]);
  await w.emit('lyricbox', { ...PLACE, still: true });
  await expect(page.locator('.lb-size')).toHaveCount(0);
  await drag();
  await page.waitForTimeout(150);
  expect((await did('plugin:window|start_dragging')).length).toBe(1);
  await page.locator('.lb').hover();
  await page.getByRole('button', { name: 'Let clicks go through' }).click();
  await page.getByRole('button', { name: 'Put back into the notch' }).click();
  expect(await did('lyricbox_set')).toEqual([{ still: true }, { still: true, through: true }]);
  expect(await did('lyricbox_show')).toEqual([{ on: false, held: false }]);
});

test('without lyrics it says so, and without a song there is nothing', async ({ page }) => {
  const w = await open(page, 'lyrics', box([380, 420], { media_lyrics: { ...words, lyrics: { synced: [], plain: '', instrumental: false, found: false } } }));
  await expect(page.locator('.lb-said')).toHaveText('No lyrics were found for this song');
  await w.emit('media', null);
  await expect(page.locator('.lb')).toHaveCount(0);
});

const player = async (page: import('@playwright/test').Page, state: object) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { media_now: { track: song({ playing: false }), cover: COVER }, media_lyrics: words, lyricbox_state: state } });
  await w.emit('media', song({ playing: false }));
  await w.emit('notch-hover', true);
  await expect(page.locator('.pin > .music')).toBeVisible();
  return w;
};

test('the lyrics are dragged out of the notch; a plain press on a line still goes there', async ({ page }) => {
  const w = await player(page, { ...PLACE, on: false });
  const shown = async () => (await w.calls()).filter(c => c.cmd === 'lyricbox_show').map(c => c.args);
  const line = page.locator('.mlyr .ml.now');
  await expect(line).toHaveText('The river runs between');
  await line.click();
  expect(await shown()).toEqual([]);
  expect((await w.calls()).filter(c => c.cmd === 'media_control').length).toBe(1);
  const b = (await line.boundingBox())!;
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2 + 9, b.y + b.height / 2 + 12, { steps: 5 });
  await page.mouse.up();
  await expect.poll(shown).toEqual([{ on: true, held: true }]);
});

test('while the lyrics are out the notch shows none, and has the way back', async ({ page }) => {
  const w = await player(page, { ...PLACE, still: true, through: true });
  await expect(page.locator('.mlyr')).toHaveCount(0);
  await page.getByRole('button', { name: 'Make the lyrics window clickable again' }).click();
  await page.getByRole('button', { name: 'Put the lyrics back into the notch' }).click();
  const calls = await w.calls();
  expect(calls.filter(c => c.cmd === 'lyricbox_set').map(c => c.args)).toEqual([{ still: false, through: false }]);
  expect(calls.filter(c => c.cmd === 'lyricbox_show').map(c => c.args)).toEqual([{ on: false, held: false }]);
});
