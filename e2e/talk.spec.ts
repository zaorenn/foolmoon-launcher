// What MoonCall does with messages beyond writing them, a group's channels and helpers, being unseen, reporting, and captions.
import { expect, open, test } from './tauri';
import { clear } from './clear';
import { CAN, DO, ELIF, ME, ROOM, SNAP, t0 } from './callers';

type O = Awaited<ReturnType<typeof open>>;
const did = async (o: O, what: string) => (await o.calls()).filter(c => c.cmd === 'call_do' && (c.args as { what: { do: string } }).what.do === what).map(c => (c.args as { what: Record<string, unknown> }).what);
const LINK = { url: 'https://github.com/zaorenn', title: 'zaorenn', about: 'FoolMoon ve ailesi' };
const MINE = { id: '1', at: t0, text: 'Selam! https://github.com/zaorenn adresine bak.', to: [ELIF], got: [ELIF], seen: [ELIF], edited: t0 + 1000, link: LINK };
const HERS = { id: '3', from: ELIF, at: t0 + 180_000, text: 'Akşam konuşalım mı?', fwd: true, until: t0 + 86_400_000 };
const base = { ...SNAP, links: true, post: true, postOn: true, later: [] as unknown[] };
const does = (more: Record<string, unknown> = {}) => ({ ...DO, map: { ...DO.map, page: [MINE, HERS], find: [{ conv: ELIF, msg: HERS }], since: [MINE, HERS], ...more } });
const start = async (page: Parameters<typeof open>[0], snap: unknown = base, more: Record<string, unknown> = {}, who = 'Elif') => {
  const o = await open(page, 'call', { answers: { call_state: snap, call_do: does(more), call_link: null }, size: [1200, 760] });
  await page.locator('.side .who', { hasText: who }).first().click();
  await expect(page.locator('.composer, .hush')).toBeVisible();
  return o;
};
const menu = async (page: Parameters<typeof open>[0], id: string, item: string) => { await page.locator('#m-' + id).hover(); await page.locator('#m-' + id).getByRole('button', { name: 'More', exact: true }).click(); await page.getByRole('menuitem', { name: item, exact: true }).click(); };

test('a message is written anew, sent on, and shows what its address leads to', async ({ page }) => {
  const o = await start(page);
  await expect(page.locator('#m-1 .mrk')).toContainText('edited');
  await expect(page.locator('#m-1 .lcard')).toContainText('FoolMoon ve ailesi');
  await expect(page.locator('#m-3 .fwd')).toHaveText('Forwarded');
  const box = page.locator('.composer textarea');
  await box.fill('yarım kalan');
  await page.locator('#m-1').hover();
  await page.locator('#m-1').getByRole('button', { name: 'Edit', exact: true }).click();
  await expect(box).toHaveValue(MINE.text);
  expect(await clear(page)).toEqual([]);
  await box.fill('Selam! Yeni adres.');
  await box.press('Enter');
  expect((await did(o, 'edit'))[0]).toEqual({ do: 'edit', conv: ELIF, id: '1', text: 'Selam! Yeni adres.' });
  await expect(box).toHaveValue('yarım kalan');
  // Esc leaves it as it was; ↑ in an empty box takes the newest of one's own
  await box.fill('');
  await box.press('ArrowUp');
  await expect(box).toHaveValue(MINE.text);
  await box.press('Escape');
  await expect(box).toHaveValue('');
  expect(await did(o, 'edit')).toHaveLength(1);

  await menu(page, '3', 'Forward');
  const sheet = page.getByRole('dialog', { name: 'Forward to' });
  await sheet.getByRole('checkbox', { name: 'Can' }).click();
  expect(await clear(page)).toEqual([]);
  await sheet.getByRole('button', { name: 'Forward to 1 chat' }).click();
  expect((await did(o, 'forward'))[0]).toEqual({ do: 'forward', conv: ELIF, id: '3', to: [CAN] });
  await expect(sheet).toHaveCount(0);
});

test('an address gets a preview from this PC, which can be left out, and goes with the message', async ({ page }) => {
  const o = await start(page);
  await o.answer('call_link', LINK);
  const box = page.locator('.composer textarea');
  await box.fill('bak: https://github.com/zaorenn');
  await expect(page.locator('.lcard.draft')).toContainText('zaorenn');
  await box.press('Enter');
  expect((await did(o, 'say'))[0]).toMatchObject({ text: 'bak: https://github.com/zaorenn', link: LINK });
  await box.fill('https://github.com/zaorenn');
  await page.getByRole('button', { name: 'Remove the preview' }).click();
  await expect(page.locator('.lcard.draft')).toHaveCount(0);
  await box.press('Enter');
  expect((await did(o, 'say'))[1]).toMatchObject({ link: null });
});

test('messages are looked for, here with Ctrl+F and everywhere in the list', async ({ page }) => {
  const o = await start(page);
  await page.keyboard.press('Control+f');
  const seek = page.getByRole('search');
  await seek.getByRole('textbox').fill('konuşalım');
  await expect(seek.locator('mark')).toHaveText('konuşalım');
  expect((await did(o, 'find'))[0]).toEqual({ do: 'find', conv: ELIF, words: 'konuşalım' });
  expect(await clear(page)).toEqual([]);
  await seek.locator('.skr').click();
  await expect(page.locator('#m-3')).toBeInViewport();
  await page.keyboard.press('Control+f');
  await page.getByRole('search').getByRole('textbox').press('Escape');
  await expect(page.getByRole('search')).toHaveCount(0);
  await page.locator('.side .who', { hasText: 'Can' }).click();
  await page.keyboard.press('Control+k');
  await page.keyboard.type('konuşalım');
  await expect(page.getByRole('heading', { name: 'Messages' })).toBeVisible();
  await page.locator('.side .skr').click();
  expect((await did(o, 'since'))[0]).toEqual({ do: 'since', conv: ELIF, id: '3' });
  await expect(page.locator('#m-3')).toBeInViewport();
});

test('a message waits for its time, comes back to be written on, and new ones disappear by themselves', async ({ page }) => {
  const o = await start(page);
  await page.locator('.composer textarea').fill('Günaydın');
  await page.locator('.composer .plus').click();
  await page.getByRole('menuitem', { name: /Send later/ }).click();
  const sheet = page.getByRole('dialog', { name: 'Send later' });
  await expect(sheet.getByLabel('Message')).toHaveValue('Günaydın');
  await sheet.getByRole('button', { name: 'Tomorrow at 9' }).click();
  expect(await clear(page)).toEqual([]);
  await sheet.getByRole('button', { name: 'Schedule' }).click();
  const l = (await did(o, 'later'))[0] as { at: number; text: string };
  expect(l.text).toBe('Günaydın');
  expect(new Date(l.at).getHours()).toBe(9);
  await expect(page.locator('.composer textarea')).toHaveValue('');
  await o.answer('call_state', { ...base, friends: [{ ...SNAP.friends[0], fade: 86400 }, SNAP.friends[1]], later: [{ id: 'l1', conv: ELIF, at: l.at, text: 'Günaydın' }] });
  await o.emit('call', { t: 'state' });
  await page.getByRole('button', { name: /1 message is scheduled/ }).click();
  await page.getByRole('button', { name: 'Take back to edit' }).click();
  expect((await did(o, 'later-drop'))[0].id).toBe('l1');
  await expect(page.locator('.composer textarea')).toHaveValue('Günaydın');
  await page.locator('main header .ttl2').click();
  const time = page.getByLabel(/Disappearing messages/);
  await expect(time).toHaveValue('86400');
  await time.selectOption('604800');
  expect((await did(o, 'fade'))[0]).toEqual({ do: 'fade', conv: ELIF, secs: 604800 });
});

const CH = `${ROOM}-c0000000a`;
const room = (more: Record<string, unknown> = {}) => ({ ...base, groups: [{ ...SNAP.groups[0], owner: ME, joined: true, mods: [], channels: [{ id: CH, name: 'filmler', quiet: false, last: null, unread: 2 }], members: SNAP.groups[0].members.map(m => ({ ...m, joined: true })), ...more }] });
test('a group has channels: listed under it, opened, made, made quiet and taken away; and it has helpers', async ({ page }) => {
  const o = await start(page, room(), {}, 'Film gecesi');
  await page.locator('.chan', { hasText: 'filmler' }).click();
  await expect(page.locator('main header')).toContainText('filmler');
  expect((await did(o, 'page')).at(-1)!.conv).toBe(CH);
  await page.locator('.composer textarea').fill('Dune');
  await page.locator('.composer textarea').press('Enter');
  expect((await did(o, 'say'))[0].conv).toBe(CH);
  expect(await clear(page)).toEqual([]);
  await page.locator('main header .ttl2').click();
  await page.getByLabel('Add a channel').fill('müzik');
  await page.getByRole('checkbox', { name: /Announcements/ }).check();
  await page.locator('form', { has: page.getByLabel('Add a channel') }).getByRole('button', { name: 'Add', exact: true }).click();
  expect((await did(o, 'room-act'))[0]).toEqual({ do: 'room-act', id: ROOM, act: { act: 'channel', id: '', name: 'müzik', quiet: true } });
  await page.getByRole('button', { name: 'Announcements' }).click();
  expect((await did(o, 'room-act'))[1].act).toEqual({ act: 'channel', id: 'c0000000a', name: 'filmler', quiet: true });
  await page.getByRole('button', { name: 'Delete channel: filmler' }).click();
  await page.locator('.really').getByRole('button', { name: 'Yes' }).click();
  expect((await did(o, 'room-act'))[2].act).toEqual({ act: 'channel-drop', id: 'c0000000a' });
  await page.getByRole('button', { name: 'Make helper: Elif' }).click();
  expect((await did(o, 'room-act'))[3].act).toEqual({ act: 'mod', who: ELIF, on: true });
  await page.screenshot({ path: test.info().outputPath('room.png') });
  expect(await clear(page)).toEqual([]);
});

test('in a channel for announcements only those who look after the group write', async ({ page }) => {
  await start(page, room({ owner: ELIF, channels: [{ id: CH, name: 'duyuru', quiet: true, last: null, unread: 1 }] }), {}, 'Film gecesi');
  await page.locator('.chan', { hasText: 'duyuru' }).click();
  await expect(page.locator('.hush')).toContainText('Only the maker and helpers can write');
  await expect(page.locator('.composer')).toHaveCount(0);
  await page.locator('main header .ttl2').click();
  await expect(page.getByLabel('Add a channel')).toHaveCount(0);
  await expect(page.getByLabel(/Disappearing messages/)).toBeDisabled();
});

test('unseen, and the switches for previews and for friends who are away', async ({ page }) => {
  const o = await start(page);
  await page.locator('.mewho').click();
  await page.getByRole('checkbox', { name: /Go invisible/ }).click();
  expect(await clear(page)).toEqual([]);
  await page.getByRole('dialog').getByRole('button', { name: /Save|OK|Done/ }).click();
  expect((await did(o, 'unseen'))[0].on).toBe(true);
  await o.answer('call_state', { ...base, me: { ...SNAP.me, unseen: true }, post: false });
  await o.emit('call', { t: 'state' });
  await expect(page.locator('.meb')).toContainText('You are invisible');
  await page.getByRole('button', { name: 'MoonCall settings' }).first().click();
  await page.getByRole('tab', { name: 'Chat and layout' }).click();
  await page.getByRole('switch', { name: 'Link previews' }).click();
  expect((await did(o, 'links'))[0].on).toBe(false);
  await expect(page.getByText('Sign in to your FoolMoon account for this.')).toBeVisible();
  await page.getByRole('switch', { name: 'Reach friends who are away' }).click();
  expect((await did(o, 'post'))[0].on).toBe(false);
});

test('somebody is reported: no message goes along unless it is ticked, and they are blocked too', async ({ page }) => {
  const o = await start(page);
  await o.answer('store_report', 'ok');
  await menu(page, '3', 'Report');
  const sheet = page.getByRole('dialog', { name: 'Report' }), send = sheet.getByRole('button', { name: 'Send' });
  await expect(send).toBeDisabled();
  await sheet.getByRole('radio', { name: 'A threat' }).click();
  expect(await clear(page)).toEqual([]);
  await send.click();
  await expect(sheet).toContainText('has reached us');
  expect((await o.calls()).find(c => c.cmd === 'store_report')!.args).toEqual({ kind: 'person', about: ELIF, why: 'threat', words: '', proof: [] });
  expect((await did(o, 'block'))[0]).toEqual({ do: 'block', id: ELIF, on: true });
  await sheet.getByRole('button', { name: 'Close' }).last().click();
  await menu(page, '3', 'Report');
  await sheet.getByRole('radio', { name: 'Unwanted messages' }).click();
  await sheet.getByRole('checkbox', { name: /Send their last messages/ }).check();
  await o.answer('store_report', 'account');
  await send.click();
  await expect(sheet).toContainText('Blocking needs no account');
  expect(((await o.calls()).filter(c => c.cmd === 'store_report').at(-1)!.args as { proof: unknown[] }).proof).toEqual([{ at: HERS.at, text: HERS.text }]);
});
