// What friends do side by side in MoonCall: a pool that stays, presents tried in Settings, how one
// is, small pushes, and a group anybody with its code can enter.
import { test, expect, open } from './tauri';
import { clear } from './clear';
import { DO, ELIF, GOING, LOOK_PACK, ME, PAGE, ROOM, SNAP, t0, WIDGET } from './callers';

type O = Awaited<ReturnType<typeof open>>;
const did = async (o: O, what: string) => (await o.calls()).filter(c => c.cmd === 'call_do').map(c => (c.args as { what: Record<string, unknown> }).what).filter(x => x.do === what);
const friends = [{ ...SNAP.friends[0], status: { mood: '🎧', line: 'Yarın sınav var', doing: { kind: 'music', a: 'Gülümse', b: 'Sezen Aksu' } }, pool: { n: 7, new: 2 } }, SNAP.friends[1]];
const ALL = { ...GOING, friends, groups: [{ ...GOING.groups[0], owner: ME, going: 0, pool: { n: 7, new: 1 }, code: null }] };
const start = (page: import('@playwright/test').Page, more: Record<string, unknown> = {}) => open(page, 'call', { answers: { call_state: ALL, call_do: DO, market_peek: LOOK_PACK, ...more }, size: [1180, 760] });

test('the pool keeps what was put there: found, taken, opened, and taken out by whoever put it', async ({ page }) => {
  const o = await start(page);
  await page.getByRole('button', { name: /Elif/ }).first().click();
  await expect(page.locator('.hb em')).toHaveText('2');
  await page.getByRole('button', { name: 'Pool', exact: true }).first().click();
  await expect(page.locator('.pc')).toHaveCount(7);
  expect(await clear(page)).toEqual([]);
  await page.locator('.pc', { hasText: 'Tatil planı' }).getByRole('button', { name: 'Get' }).click();
  await expect.poll(() => did(o, 'pool-take')).toEqual([{ do: 'pool-take', conv: ELIF, id: 'p1' }]);
  // a program is held on to first, as in a conversation
  await page.locator('.pc', { hasText: 'oyun-kurulum' }).getByRole('button', { name: 'Hold to accept' }).click();
  expect(await did(o, 'pool-take')).toHaveLength(1);
  // one on its way says how far it is, and hears of more
  const way = page.locator('.pc', { hasText: 'konser' });
  await expect(way).toContainText('42%');
  await o.emit('call', { t: 'moved', id: 'p6', at: 150_000_000, size: 200_000_000 });
  await expect(way).toContainText('75%');
  await way.getByRole('button', { name: '75%' }).click();
  await expect.poll(() => did(o, 'pool-stop')).toHaveLength(1);
  await page.locator('.pc', { hasText: 'liste.txt' }).getByRole('button', { name: 'Show in folder' }).click();
  await page.locator('.pc', { hasText: 'Film listesi' }).getByRole('button', { name: 'Open', exact: true }).click();
  expect((await o.calls()).find(c => c.cmd === 'open_link')?.args).toEqual({ target: 'https://letterboxd.com/films/' });
  // only what one may take out can be taken out
  await expect(page.getByRole('button', { name: /Take out of the pool/ })).toHaveCount(1);
  await page.locator('.pc', { hasText: 'Oda kuralları' }).hover();
  await page.getByRole('button', { name: 'Oda kuralları: Take out of the pool' }).click();
  await expect.poll(() => did(o, 'pool-remove')).toEqual([{ do: 'pool-remove', conv: ELIF, id: 'p3' }]);
  // by kind and by word
  await page.getByRole('button', { name: /^Files/ }).click();
  await expect(page.locator('.pc')).toHaveCount(4);
  await page.getByRole('textbox', { name: 'Search the pool' }).fill('kons');
  await expect(page.locator('.pc')).toHaveCount(1);
  await page.getByRole('button', { name: 'Pool', exact: true }).first().click();
  await expect.poll(() => did(o, 'pool-seen')).toHaveLength(1);
});

test('notes, links and dropped files go into the pool that is open', async ({ page }) => {
  const o = await start(page, { call_do: { ...DO, map: { ...DO.map, pool: [] } }, call_pick: ['C:\\a\\film.mkv'] });
  await page.locator('.who:has-text("Film gecesi")').click();
  await page.getByRole('button', { name: /^Pool/ }).first().click();
  await expect(page.getByText('The pool is empty')).toBeVisible();
  expect(await clear(page)).toEqual([]);
  await page.getByRole('button', { name: 'Note or link' }).click();
  const box = page.getByRole('textbox', { name: 'Write a note or paste a link' });
  await box.fill('https://www.moon.example/x');
  await box.press('Enter');
  await expect.poll(() => did(o, 'pool-add')).toEqual([{ do: 'pool-add', conv: ROOM, kind: 'link', name: 'moon.example', about: '', what: 'https://www.moon.example/x' }]);
  await page.getByRole('button', { name: 'Add a file' }).click();
  await o.emit('call-drop', { over: true });
  await expect(page.locator('.dropv')).toContainText('Drop to put into the pool');
  await o.emit('call-drop', { over: false, paths: ['C:\\a\\b.pdf'] });
  await expect.poll(async () => (await did(o, 'pool-add')).map(x => x.what)).toEqual(['https://www.moon.example/x', 'C:\\a\\film.mkv', 'C:\\a\\b.pdf']);
  expect(await did(o, 'offer')).toHaveLength(0);
});

test('a look given by a friend is seen in the conversation and tried in Settings', async ({ page }) => {
  const until = Date.now() + 20 * 60_000;
  const o = await start(page, { call_do: { ...DO, map: { ...DO.map, page: [...PAGE, { id: '5', from: ELIF, at: t0 + 300_000, gift: { kind: 'look', name: 'Bakır Gece', code: 'foolmoon://pack/x' } }, { id: '6', from: ELIF, at: t0 + 360_000, gift: { kind: 'focus', name: '25 minutes', code: String(until) } }] } } });
  await page.getByRole('button', { name: /Elif/ }).first().click();
  const look = page.locator('.gift.g-look');
  await expect(look.locator('.dstage')).toBeVisible();
  await look.getByRole('button', { name: 'Try it' }).click();
  expect(await page.evaluate(() => localStorage.getItem('fm.try'))).toBe(JSON.stringify({ kind: 'look', code: 'foolmoon://pack/x' }));
  expect((await o.calls()).find(c => c.cmd === 'settings_open')?.args).toEqual({ page: 'market' });
  // sitting down with them starts a timer that ends when theirs does
  const focus = page.locator('.gift.g-focus');
  await expect(focus).toContainText('20');
  await focus.getByRole('button', { name: 'Join' }).click();
  await expect.poll(async () => (await o.calls()).filter(c => c.cmd === 'timer_start').map(c => (c.args as { label: string }).label)).toEqual(['Focus']);
  await expect.poll(() => did(o, 'react')).toEqual([{ do: 'react', conv: ELIF, id: '6', emoji: '🌙' }]);
  expect(await clear(page)).toEqual([]);
});

test('the plus gives a look, a widget and an hour together', async ({ page }) => {
  await page.addInitScript(w => localStorage.setItem('fm.widgets.own', w), JSON.stringify([WIDGET]));
  const o = await start(page, { pack_share_encode: 'foolmoon://pack/mine' });
  await page.getByRole('button', { name: /Elif/ }).first().click();
  const plus = page.getByRole('button', { name: 'Add', exact: true }).last();
  await plus.click();
  expect(await clear(page)).toEqual([]);
  await page.getByRole('menuitem', { name: /Send my look/ }).click();
  await expect.poll(async () => (await did(o, 'give')).map(x => x.kind)).toEqual(['look']);
  await plus.click();
  await page.getByRole('menuitem', { name: /Send a widget/ }).click();
  await page.getByRole('menuitem', { name: 'Ay saati' }).click();
  await expect.poll(async () => (await did(o, 'give'))[1]).toMatchObject({ conv: ELIF, kind: 'widget', name: 'Ay saati' });
  await plus.click();
  await page.getByRole('menuitem', { name: /Focus together/ }).click();
  await page.getByRole('menuitem', { name: /^50/ }).click();
  await expect.poll(async () => (await did(o, 'give'))[2]).toMatchObject({ kind: 'focus', name: '50 minutes' });
  await expect.poll(async () => (await o.calls()).some(c => c.cmd === 'timer_start')).toBe(true);
});

test('how one is: friends show it, and one’s own is set with what may be seen', async ({ page }) => {
  const o = await start(page);
  await expect(page.locator('.who', { hasText: 'Elif' })).toContainText('🎧');
  await page.locator('.who', { hasText: 'Elif' }).click();
  await expect(page.locator('.whos')).toContainText('Yarın sınav var');
  await page.locator('.whos').getByRole('button', { name: 'Listen together' }).click();
  expect(await did(o, 'hear')).toEqual([{ do: 'hear', who: ELIF, on: true }]);
  await page.getByRole('button', { name: 'Your status' }).click();
  expect(await clear(page)).toEqual([]);
  await page.getByRole('radio', { name: '📚' }).click();
  await page.getByRole('textbox', { name: 'How are you right now?' }).fill('Kütüphane');
  await page.getByRole('radio', { name: '1 hour' }).click();
  await page.getByRole('checkbox', { name: /Show the song/ }).click();
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => did(o, 'share')).toEqual([{ do: 'share', music: true, focus: false, play: false }]);
  const [st] = await did(o, 'status');
  expect(st).toMatchObject({ mood: '📚', line: 'Kütüphane' });
  expect(Math.abs((st.until as number) - Date.now() - 3600_000)).toBeLessThan(60_000);
});

test('small pushes go out and come in; a group has a code', async ({ page }) => {
  const o = await start(page);
  await page.getByRole('button', { name: /Elif/ }).first().click();
  await page.getByRole('button', { name: 'Nudge: Elif' }).click();
  await page.getByRole('button', { name: 'Send a heart' }).click();
  await expect.poll(() => did(o, 'nudge')).toEqual([{ do: 'nudge', to: ELIF, kind: 'heart' }]);
  await o.emit('call', { t: 'nudge', from: ELIF, name: 'Elif', hue: 350, kind: 'poke' });
  await expect(page.locator('.nudged')).toContainText('Elif nudged you');
  await expect(page.locator('.nudged')).toHaveCount(0, { timeout: 5000 });
  await page.locator('.who:has-text("Film gecesi")').click();
  await page.locator('.ttl2').click();
  await page.getByRole('button', { name: 'Make a code' }).click();
  await expect.poll(() => did(o, 'room-code')).toEqual([{ do: 'room-code', id: ROOM, new: false }]);
  await o.answer('call_state', { ...ALL, groups: [{ ...ALL.groups[0], code: { code: 'MOON-GRUP-AAAA-BBBB', until: Date.now() + 6 * 864e5 } }] });
  await o.emit('call', { t: 'state' });
  await expect(page.locator('.rcode .code')).toHaveText('MOON-GRUP-AAAA-BBBB');
  expect(await clear(page)).toEqual([]);
});

test('Discover sends a look to a friend, and opens one that was given', async ({ page }) => {
  await page.addInitScript(() => { if (!sessionStorage.getItem('once')) { sessionStorage.setItem('once', '1'); localStorage.setItem('fm.try', JSON.stringify({ kind: 'look', code: 'foolmoon://pack/x' })); } });
  const o = await open(page, 'settings', { answers: { call_state: ALL, call_do: DO, market_peek: LOOK_PACK, pack_share_encode: 'foolmoon://pack/mine' }, size: [1100, 760] });
  await o.emit('settings-page', 'market');
  await expect(page.getByText('Bakır Gece').first()).toBeVisible();
  expect(await page.evaluate(() => localStorage.getItem('fm.try'))).toBeNull();
  await page.getByRole('button', { name: 'Make a card' }).click();
  await page.getByRole('button', { name: 'Send to a friend' }).click();
  await page.getByRole('menuitem', { name: 'Elif', exact: true }).click();
  await expect.poll(async () => (await did(o, 'give'))[0]).toMatchObject({ conv: ELIF, kind: 'look' });
});
