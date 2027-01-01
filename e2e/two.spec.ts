import { expect, test } from '@playwright/test';
import { open } from './tauri';

const track = { app: 'Spotify.exe', title: 'Clair de Lune', artist: 'Debussy', album: '', playing: true, pos: 60_000, dur: 300_000, at: Date.now() };
const answers = () => ({ media_now: { track, cover: null }, timers_list: [{ id: 2, label: 'Tea', ends: Date.now() + 300_000, secs: 300 }] });

test('a song and a timer at once: the notch splits, and both are in the song\'s notch when that is turned off', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: answers() });
  const drop = page.locator('.side-pager.split');
  await expect(drop.locator('.tmr')).toContainText(/[45]:\d\d/);
  await expect(page.locator('.pill .tmr')).toHaveCount(0);
  await page.waitForTimeout(900);
  const a = (await page.locator('.pill').boundingBox())!, b = (await drop.boundingBox())!;
  expect(b.x).toBeGreaterThanOrEqual(a.x + a.width + 3);
  expect(b.x + b.width).toBeLessThanOrEqual(680);
  // where it stands takes clicks
  const hit = (await w.calls()).filter(c => c.cmd === 'notch_beside').at(-1)!.args as Record<string, number>;
  expect(hit.w).toBeGreaterThan(40);
  await page.screenshot({ path: test.info().outputPath('split.png') });
  await w.emit('timers', []);
  await expect(drop).toHaveCount(0);
});

test('turned off, or with one thing only, nothing breaks off', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, split: false })));
  await open(page, 'notch', { size: [680, 460], answers: answers() });
  await expect(page.locator('.pill .tmr')).toBeVisible();
  await expect(page.locator('.side-pager.split')).toHaveCount(0);
});

test('a finished job of a few steps is kept as a recipe with one press', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { teach_keep: 'Kept.' } });
  await w.emit('notch-hover', true);
  await w.emit('acp-permission', { id: 'x1', toolCall: { title: 'Look' }, options: [{ optionId: 'reject', name: 'No', kind: 'reject_once' }] });
  await page.locator('.perm .no').click();
  await w.emit('moon-recipe', 3);
  const keep = page.getByRole('button', { name: 'Keep as a recipe · 3 steps' });
  await expect(keep).toBeVisible();
  await page.screenshot({ path: test.info().outputPath('recipe.png') });
  await keep.click();
  await expect(page.getByText('Kept.')).toBeVisible();
  await expect(keep).toHaveCount(0);
  expect((await w.calls()).filter(c => c.cmd === 'teach_keep')).toHaveLength(1);
});

test('what MoonAgent changed is listed, and its last step alone is taken back', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { moon_undo: 'Done, undone: the note.' } });
  await w.emit('notch-hover', true);
  await w.emit('acp-permission', { id: 'x1', toolCall: { title: 'Look' }, options: [{ optionId: 'reject', name: 'No', kind: 'reject_once' }] });
  await page.locator('.perm .no').click();
  await w.emit('moon-undo', { task: 1, what: ['moved a.txt', 'made a folder', 'wrote a note'] });
  const undo = page.locator('.undo');
  await undo.locator('.ulab').click();
  await expect(undo.locator('li')).toHaveText(['moved a.txt', 'made a folder', 'wrote a note']);
  await undo.getByRole('button', { name: 'Last step' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'moon_undo').map(c => c.args.step)).toEqual([true]);
  await w.emit('moon-undo', { task: 1, what: ['moved a.txt'] });
  await expect(undo.getByRole('button')).toHaveText(['Undo']);
  await undo.getByRole('button').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'moon_undo').map(c => c.args.step ?? null)).toEqual([true, null]);
});

test('what is done while the request is still being said is ticked off under the words', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460] });
  await w.emit('dict-state', { state: 'listening', agent: true, engine: 'whisper', text: '', action: '' });
  await w.emit('dict-text', { text: "Chrome'u aç, sesi 30 yap ve müziği", final: false });
  await w.emit('dict-did', ["Chrome'u aç", 'sesi 30 yap']);
  await expect(page.locator('.ddid li')).toHaveText(["Chrome'u aç", 'sesi 30 yap']);
  await page.waitForTimeout(500);
  await page.screenshot({ path: test.info().outputPath('did.png') });
  await w.emit('dict-state', { state: 'listening', agent: true, engine: 'whisper', text: '', action: '' });
  await expect(page.locator('.ddid')).toHaveCount(0);
});

test('lens buttons: a drop of glass goes to the chosen button', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, lens: true })));
  await open(page, 'settings', { size: [1100, 760] });
  const seg = page.locator('.seg:visible').first();
  await expect(seg).toBeVisible();
  await expect(page.locator('#fm-lens')).toHaveCount(1);
  const gap = () => seg.evaluate(s => {
    const on = s.querySelector('button.on')!.getBoundingClientRect(), me = s.getBoundingClientRect(), g = getComputedStyle(s, '::after');
    return Math.round(Math.abs(parseFloat(g.left) - (on.left - me.left - s.clientLeft - 2)));
  });
  await expect.poll(gap).toBeLessThanOrEqual(1);
  await seg.locator('button:not(.on)').first().click();
  await expect.poll(gap).toBeLessThanOrEqual(1);
  // the words in the middle of the lens stay where they are: with the map missing, all of it was moved up
  await page.mouse.move(0, 0);
  const shot = async () => (await seg.locator('button.on').screenshot({ animations: 'disabled' })).toString('base64');
  await page.waitForTimeout(700);
  await seg.screenshot({ path: test.info().outputPath('lens.png') });
  const ink = (b64: string) => page.evaluate(async s => {
    const i = new Image(); i.src = 'data:image/png;base64,' + s; await i.decode();
    const c = document.createElement('canvas'); c.width = i.width; c.height = i.height;
    const g = c.getContext('2d')!; g.drawImage(i, 0, 0);
    const d = g.getImageData(0, 0, i.width, i.height).data; let sum = 0, at = 0;
    for (let y = 4; y < i.height - 4; y++) for (let x = Math.round(i.width * .2); x < i.width * .8; x++) { const v = d[(y * i.width + x) * 4 + 1]; if (v > 150) { sum += v; at += v * y; } }
    return at / sum / i.height;
  }, b64);
  const under = await ink(await shot());
  expect(under).toBeGreaterThan(.4);
  expect(under).toBeLessThan(.6);
});
