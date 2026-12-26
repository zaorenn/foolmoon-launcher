// MoonCall's friends in the notch: who is there and what they do, a small push, words, a file let go
// on somebody's moon, and the push that comes from them.
import { test, expect, open } from './tauri';
import { CAN, DO, ELIF, GOING, ROOM, SNAP, thing } from './callers';

const SNAPS = { ...GOING,
  friends: [{ ...SNAP.friends[0], status: { mood: '🎧', line: '', doing: { kind: 'music', a: 'Gülümse', b: 'Sezen Aksu' } }, pool: { n: 4, new: 2 } }, SNAP.friends[1]] };
const shot = async (page: import('@playwright/test').Page, n: string) => { if (process.env.SHOTS) { await page.waitForTimeout(600); await page.screenshot({ path: `${process.env.SHOTS}/${n}.png` }); } };
const did = async (w: { calls: () => Promise<{ cmd: string; args: unknown }[]> }, what: string) => (await w.calls()).filter(c => c.cmd === 'call_do').map(c => (c.args as { what: Record<string, unknown> }).what).filter(x => x.do === what);

async function friends(page: import('@playwright/test').Page) {
  const w = await open(page, 'notch', { size: [680, 460], answers: { call_state: SNAPS, call_do: DO } });
  await expect(async () => {
    await w.emit('notch-keys');
    await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
  }).toPass();
  await page.getByRole('button', { name: 'Friends', exact: true }).click();
  await expect(page.locator('.pals')).toBeVisible();
  return w;
}

test('friends show what they are up to, and get a push or a word from the notch', async ({ page }) => {
  const w = await friends(page);
  await expect(page.locator('.pal')).toHaveCount(3);
  await expect(page.locator('.palcard .pt')).toContainText('Gülümse · Sezen Aksu');
  await shot(page, 'n1-friends');
  await page.getByRole('button', { name: 'Wave' }).click();
  await expect.poll(() => did(w, 'nudge')).toEqual([{ do: 'nudge', to: ELIF, kind: 'wave' }]);
  await expect(page.locator('.palcard')).toContainText('Elif saw it');
  const box = page.getByRole('textbox', { name: 'Write to Elif…' });
  await box.fill('Geliyorum');
  await box.press('Enter');
  await expect.poll(() => did(w, 'say')).toEqual([{ do: 'say', conv: ELIF, text: 'Geliyorum', re: null }]);
  // someone who is away is written to as well; the words wait for them
  await page.getByRole('option', { name: 'Can' }).click();
  await expect(page.locator('.palcard .pt')).toContainText('not here');
  await expect(page.getByRole('button', { name: 'Wave' })).toHaveCount(0);
  await expect(page.getByRole('textbox', { name: 'Write to Can…' })).toBeVisible();
});

test('what a friend wrote is read and answered in the notch, and then counts as read', async ({ page }) => {
  const w = await friends(page);
  const log = page.getByRole('log', { name: 'What Elif wrote' });
  await expect(log.getByRole('button')).toHaveText(['Akşam konuşalım mı?']);
  await shot(page, 'n1b-words');
  await expect.poll(() => did(w, 'read')).toEqual([{ do: 'read', conv: ELIF }]);
  // an answer that fits, with one press; it is Turkish because the message is
  await page.getByRole('group', { name: 'Short answers' }).getByRole('button', { name: 'Evet' }).click();
  await expect.poll(() => did(w, 'say')).toEqual([{ do: 'say', conv: ELIF, text: 'Evet', re: null }]);
  // more words join them while one looks; those of others do not
  await w.emit('call', { t: 'msg', conv: CAN });
  await w.emit('call', { t: 'msg', conv: ELIF });
  await expect.poll(async () => (await did(w, 'page')).length).toBe(2);
  await expect(log.getByRole('button')).toHaveCount(3);
  // somebody who wrote nothing has no such lines
  await page.getByRole('option', { name: 'Can' }).click();
  await expect(page.getByRole('log')).toHaveCount(0);
});

test('a file a friend offers is taken in the notch by holding on, and a program is pointed out', async ({ page }) => {
  const at = Date.UTC(2026, 11, 22, 9, 0), file = { name: 'kurulum.exe', size: 12_400_000, way: 'offered', danger: true };
  const w = await open(page, 'notch', { size: [680, 460], answers: { call_state: SNAPS, call_do: { ...DO, map: { ...DO.map, page: [{ id: '2', from: ELIF, at, file }] } } } });
  await expect(async () => { await w.emit('notch-keys'); await expect(page.locator('.pager')).toBeVisible({ timeout: 500 }); }).toPass();
  await page.getByRole('button', { name: 'Friends', exact: true }).click();
  const card = page.locator('.palwords .palfile');
  await expect(card).toContainText('kurulum.exe');
  await expect(card).toContainText('This file is a program');
  await shot(page, 'n1c-file');
  // a plain click takes nothing
  const hold = card.getByRole('button', { name: 'Hold to accept' });
  await hold.click();
  await page.waitForTimeout(300);
  expect(await did(w, 'take')).toEqual([]);
  await hold.hover();
  await page.mouse.down();
  await expect.poll(() => did(w, 'take'), { timeout: 4000 }).toEqual([{ do: 'take', conv: ELIF, id: '2' }]);
  await page.mouse.up();
  // on its way it says how much is left, and can be stopped
  await w.answer('call_do', { ...DO, map: { ...DO.map, page: [{ id: '2', from: ELIF, at, file: { ...file, way: 'asked' } }] } });
  await w.emit('call', { t: 'edit', conv: ELIF });
  await expect(card).toContainText('starts when the sender is online');
  await w.emit('call', { t: 'moved', id: '2', at: 6_200_000, size: 12_400_000 });
  await card.getByRole('button', { name: 'Cancel' }).click();
  await expect.poll(() => did(w, 'cancel')).toEqual([{ do: 'cancel', conv: ELIF, id: '2' }]);
});

test('a file dragged over the notch goes to the friend whose moon it is let go on', async ({ page }) => {
  const w = await friends(page);
  const paths = ['C:\\Users\\ada\\plan.pdf'];
  await w.emit('tauri://drag-enter', { paths, position: { x: 340, y: 60 } });
  const elif = page.locator('.paldrop [data-pal]', { hasText: 'Elif' });
  await expect(elif).toBeVisible();
  await page.waitForTimeout(500);
  const b = (await elif.boundingBox())!, at = { x: b.x + b.width / 2, y: b.y + b.height / 2 };
  await w.emit('tauri://drag-over', { position: at });
  await expect(elif).toHaveClass(/\bon\b/);
  await shot(page, 'n2-drop');
  await w.emit('tauri://drag-drop', { paths, position: at });
  await expect.poll(() => did(w, 'offer')).toEqual([{ do: 'offer', conv: ELIF, path: paths[0] }]);
  expect((await w.calls()).some(c => c.cmd === 'shelf_add')).toBe(false);
  await expect(page.locator('.palcard')).toContainText('Sent to Elif');
  // for one who is away it waits until they come
  await w.emit('tauri://drag-enter', { paths, position: { x: 340, y: 60 } });
  const can = page.locator('.paldrop [data-pal]', { hasText: 'Can' });
  await expect(can).toHaveClass(/\baway\b/);
  await page.waitForTimeout(500);
  const c = (await can.boundingBox())!, there = { x: c.x + c.width / 2, y: c.y + c.height / 2 };
  await w.emit('tauri://drag-over', { position: there });
  await expect(can).toHaveClass(/\bon\b/);
  await shot(page, 'n2b-away');
  await w.emit('tauri://drag-drop', { paths, position: there });
  await expect.poll(async () => (await did(w, 'offer')).at(-1)).toEqual({ do: 'offer', conv: CAN, path: paths[0] });
  await expect(page.locator('.palcard')).toContainText('Goes when Can is here');
  // anywhere else it is put on the shelf as before
  await w.emit('notch-drop', { type: 'enter', paths, position: { x: 2, y: 2 } });
  await w.emit('notch-drop', { type: 'drop', paths, position: { x: 2, y: 2 } });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'shelf_add').length).toBe(1);
  // so are an address and words
  await w.emit('notch-drop', { type: 'enter', paths: [], position: { x: 2, y: 2 } });
  await w.emit('notch-drop', { type: 'drop', paths: [], words: 'https://a.example', position: { x: 2, y: 2 } });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'shelf_note').map(c => c.args)).toEqual([{ text: 'https://a.example' }]);
});

test('the shelf opens when something is picked up anywhere, and closes when it is let go elsewhere', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { call_state: SNAPS, call_do: DO } });
  await page.waitForTimeout(400);
  await expect(page.locator('.shelf')).toHaveCount(0);
  await w.emit('notch-carry', true);
  await expect(page.locator('.shelf.over')).toBeVisible();
  await expect(page.locator('.paldrop [data-pal]').first()).toBeVisible();
  await shot(page, 'n2c-carry');
  // over it and away again it waits, as the file is still held
  await w.emit('notch-drop', { type: 'enter', paths: ['C:\\a.pdf', 'C:\\b.pdf'], position: { x: 2, y: 2 } });
  await expect(page.locator('.szone b')).toContainText('2');
  await w.emit('notch-drop', { type: 'leave', paths: [], position: { x: 0, y: 0 } });
  await expect(page.locator('.shelf.over')).toBeVisible();
  await w.emit('notch-carry', false);
  await expect(page.locator('.shelf')).toHaveCount(0);
});

test('a push comes down as a card, and is given back with one press', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { call_state: SNAPS, call_do: DO } });
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'call_state')).toBe(true);
  await page.waitForTimeout(400);
  await w.emit('call', { t: 'nudge', from: CAN, name: 'Can', hue: 95, kind: 'coffee', muted: true });
  await page.waitForTimeout(300);
  await expect(page.locator('.nudgec')).toHaveCount(0);
  await w.emit('call', { t: 'nudge', from: ELIF, name: 'Elif', hue: 350, kind: 'coffee', muted: false });
  await expect(page.locator('.nudgec')).toContainText('asks you for a coffee');
  await shot(page, 'n3-nudge');
  await page.getByRole('button', { name: 'Back at you' }).click();
  await expect.poll(() => did(w, 'nudge')).toEqual([{ do: 'nudge', to: ELIF, kind: 'coffee' }]);
  await expect(page.locator('.nudgec')).toHaveCount(0, { timeout: 4000 });
});

test('the card of a file that is offered, and of what came into a pool, has what it takes to get it', async ({ page }) => {
  const at = Date.UTC(2026, 11, 22, 9, 0), file = { name: 'kurulum.exe', size: 12_400_000, way: 'offered', danger: true };
  const map = { ...DO.map, page: [{ id: '2', from: ELIF, at, file }], pool: [thing('p1', 'file', 'plan.pdf', { size: 2_400_000, new: true })] };
  const w = await open(page, 'notch', { size: [680, 460], answers: { call_state: SNAPS, call_do: { ...DO, map } } });
  const card = (id: number, text: string) => w.emit('message', { id, app: 'MoonCall', from: 'Elif', text, time: Date.now(), conv: ELIF, reply: true, buttons: [], kind: '' });
  await card(1, 'Wants to send a file: kurulum.exe');
  const row = page.locator('.msg .palfile');
  await expect(row).toContainText('This file is a program');
  // no short "OK" beside it: that would look like taking the file
  await expect(page.locator('.msg .ichips')).toHaveCount(0);
  await shot(page, 'n8-card');
  await row.getByRole('button', { name: 'Hold to accept' }).hover();
  await page.mouse.down();
  await expect.poll(() => did(w, 'take'), { timeout: 4000 }).toEqual([{ do: 'take', conv: ELIF, id: '2' }]);
  await page.mouse.up();
  await card(2, 'Put into the pool: plan.pdf');
  await row.getByRole('button', { name: 'Get' }).click();
  await expect.poll(() => did(w, 'pool-take')).toEqual([{ do: 'pool-take', conv: ELIF, id: 'p1' }]);
  // words that only look like it stay words
  await card(3, 'Bak: yok.pdf');
  await expect(page.locator('.msg .mtext')).toHaveText('Bak: yok.pdf');
  await expect(row).toHaveCount(0);
});

test('what is new in the pool is seen in the notch, and taken there', async ({ page }) => {
  const pool = [
    thing('p1', 'file', 'Tatil planı.pdf', { size: 2_400_000, has: ['Elif'], new: true }),
    thing('p2', 'link', 'Film listesi', { code: 'https://letterboxd.com/films/', new: true }),
    thing('p3', 'note', 'Oda kuralları', { code: 'Sessiz olalım', new: true }),
    thing('p4', 'file', 'eski.txt', { size: 10 }),
  ];
  const w = await open(page, 'notch', { size: [680, 520], answers: { call_state: SNAPS, call_do: { ...DO, map: { ...DO.map, pool } } } });
  await expect(async () => { await w.emit('notch-keys'); await expect(page.locator('.pager')).toBeVisible({ timeout: 500 }); }).toPass();
  await page.getByRole('button', { name: 'Friends', exact: true }).click();
  const box = page.getByRole('group', { name: 'New in the pool' });
  await expect(box.locator('.palfile')).toHaveCount(2);
  await expect(box).toContainText('Tatil planı.pdf');
  await expect(box).toContainText('Elif · put into the pool');
  await expect(box).not.toContainText('eski.txt');
  await expect(box.getByRole('button', { name: '1 more new in the pool' })).toBeVisible();
  await shot(page, 'n6-pool');
  // it counts as seen after a moment, and still stands there
  await expect.poll(() => did(w, 'pool-seen')).toEqual([{ do: 'pool-seen', conv: ELIF }]);
  await w.answer('call_do', { ...DO, map: { ...DO.map, pool: pool.map(x => ({ ...x, new: false })) } });
  await w.emit('call', { t: 'pool', conv: ELIF });
  await page.waitForTimeout(400);
  await expect(box.locator('.palfile')).toHaveCount(2);
  await box.getByRole('button', { name: 'Get' }).click();
  await expect.poll(() => did(w, 'pool-take')).toEqual([{ do: 'pool-take', conv: ELIF, id: 'p1' }]);
  await w.emit('call', { t: 'moved', id: 'p1', at: 1_200_000, size: 2_400_000 });
  // it moves only once it was asked for
  await expect(box).not.toContainText('left');
  const now = (more: object) => w.answer('call_do', { ...DO, map: { ...DO.map, pool: pool.map(x => ({ ...x, new: false, ...(x.id === 'p1' ? more : {}) })) } }).then(() => w.emit('call', { t: 'pool', conv: ELIF }));
  await now({ wanted: true });
  await expect(box).toContainText('Waiting');
  await w.emit('call', { t: 'moved', id: 'p1', at: 1_200_000, size: 2_400_000 });
  await expect(box).toContainText('1.2 MB left');
  // broken off: nothing is heard of it, and it waits again
  await expect(box).toContainText('Waiting', { timeout: 6000 });
  // no room on the disk
  await w.emit('call', { t: 'pool-bad', conv: ELIF, why: 'disk' });
  await now({ wanted: false });
  await expect(box).toContainText('The disk may be full');
  await expect(box.getByRole('button', { name: 'Get' })).toBeVisible();
  await box.getByRole('button', { name: 'Open', exact: true }).click();
  expect((await w.calls()).find(c => c.cmd === 'open_link')?.args).toEqual({ target: 'https://letterboxd.com/films/' });
});

test('what is chosen on the shelf goes to a friend: files are offered, text is written', async ({ page }) => {
  const item = (kind: string, path: string, name: string, dir = false) => ({ kind, path, name, dir, size: 10, exists: true, added: name.length, from: 'moonfiles', thumb: null });
  const list = [item('file', 'C:\\a\\plan.pdf', 'plan.pdf'), item('text', 'cargo build', 'cargo build'), item('file', 'C:\\a\\Resimler', 'Resimler', true)];
  const w = await open(page, 'notch', { size: [680, 460], answers: { call_state: SNAPS, call_do: DO, shelf_list: list } });
  await expect(async () => { await w.emit('notch-keys'); await expect(page.locator('.pager')).toBeVisible({ timeout: 500 }); }).toPass();
  await page.getByRole('button', { name: 'Shelf', exact: true }).click();
  await page.getByRole('button', { name: 'Send to a friend' }).click();
  const tile = (name: string) => page.locator('.shelf .tile', { hasText: name });
  const elif = page.locator('.palgive button', { hasText: 'Elif' });
  // the newest is chosen; with nothing chosen nobody can be pressed
  await expect(tile('plan.pdf')).toHaveAttribute('aria-pressed', 'true');
  await tile('plan.pdf').click();
  await expect(elif).toBeDisabled();
  await tile('plan.pdf').click();
  await tile('cargo build').click();
  await expect(tile('cargo build')).toHaveAttribute('aria-pressed', 'true');
  // a folder cannot go, and is not a choice
  await expect(tile('Resimler')).not.toHaveAttribute('aria-pressed');
  await page.waitForTimeout(400);
  await shot(page, 'n5-give');
  await elif.click();
  await expect.poll(() => did(w, 'say')).toEqual([{ do: 'say', conv: ELIF, text: 'cargo build', re: null }]);
  expect(await did(w, 'offer')).toEqual([{ do: 'offer', conv: ELIF, path: 'C:\\a\\plan.pdf' }]);
  await expect(page.locator('.palcard')).toContainText('Sent to Elif');
  // choosing opened nothing
  expect((await w.calls()).filter(c => c.cmd === 'open_target')).toEqual([]);
});

test('without MoonCall there is no such tab', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { call_state: { on: false, runs: false, folder: '' } } });
  await expect(async () => { await w.emit('notch-keys'); await expect(page.locator('.pager')).toBeVisible({ timeout: 500 }); }).toPass();
  await expect(page.getByRole('button', { name: 'Friends', exact: true })).toHaveCount(0);
  void ROOM;
});
