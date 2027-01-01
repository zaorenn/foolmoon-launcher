// MoonCall's window: the first time, a conversation, files, codes, groups; and a whole call between
// two windows, with a made-up microphone, camera and screen, over a stand-in for the engine's way.
import { chromium, type Page } from '@playwright/test';
import { createSocket, type RemoteInfo } from 'node:dgram';
import { networkInterfaces } from 'node:os';
import { expect, open, test, toPage, SETTINGS } from './tauri';
import { clear } from './clear';
import { CAN, DO, ELIF, friend, GOING, ME, ROOM, SNAP, t0 } from './callers';
import { QUIET } from './edge';

const did = async (o: { calls: () => Promise<{ cmd: string; args: unknown }[]> }, what: string) => (await o.calls()).filter(c => c.cmd === 'call_do' && (c.args as { what: { do: string } }).what.do === what).map(c => (c.args as { what: Record<string, unknown> }).what);

test('off, it says what turning it on means and connects to nobody', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: { on: false, runs: false, folder: '' } }, size: [1040, 700] });
  await expect(page.getByRole('heading', { name: 'Talk to your friends directly' })).toBeVisible();
  await expect(page.locator('.know')).toContainText('Helpers see your internet addresses, never what you write or say');
  expect((await o.calls()).some(c => c.cmd === 'call_switch')).toBe(false);
  expect(await clear(page)).toEqual([]);
  await page.getByLabel('The name your friends see').fill('Serra');
  await o.answer('call_state', SNAP);
  await page.getByRole('button', { name: 'Turn MoonCall on' }).click();
  await expect(page.getByRole('tab', { name: 'Online' })).toHaveAttribute('aria-selected', 'true');
  expect(await clear(page)).toEqual([]);
  expect((await did(o, 'me'))[0].name).toBe('Serra');
});

test('a conversation: writing, answering, reacting, and links that open in the browser', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: SNAP, call_do: DO }, size: [1040, 700] });
  await page.getByRole('button', { name: /Elif/ }).first().click();
  await expect(page.locator('.bub')).toHaveCount(3);
  await expect(page.locator('.rcpt')).toHaveText('read');
  await page.getByRole('button', { name: 'https://github.com/zaorenn', exact: true }).click();
  expect((await o.calls()).find(c => c.cmd === 'open_link')?.args).toEqual({ target: 'https://github.com/zaorenn' });
  await page.locator('#m-3').hover();
  await page.locator('#m-3').getByRole('button', { name: 'Reply' }).click();
  await expect(page.locator('.reb')).toContainText('Akşam konuşalım mı?');
  const box = page.getByRole('textbox', { name: 'Write to Elif…' });
  await expect(box).toBeFocused();
  await box.fill('Olur!');
  await box.press('Enter');
  expect((await did(o, 'say'))[0]).toMatchObject({ conv: ELIF, text: 'Olur!', re: '3' });
  await expect(box).toHaveValue('');
  // it comes back as an event, once
  await o.emit('call', { t: 'msg', conv: ELIF, msg: { id: '9', at: t0 + 300_000, text: 'Olur!', to: [ELIF] }, muted: false });
  await o.emit('call', { t: 'msg', conv: ELIF, msg: { id: '9', at: t0 + 300_000, text: 'Olur!', to: [ELIF] }, muted: false });
  await expect(page.locator('.bub', { hasText: 'Olur!' })).toHaveCount(1);
  await o.emit('call', { t: 'typing', conv: ELIF, from: ELIF });
  await expect(page.locator('.note')).toContainText('Elif is writing');
  expect(await clear(page)).toEqual([]);
  // the page keeps what was being written for each friend
  await box.fill('yarım');
  await page.locator('.who', { hasText: 'Can' }).click();
  await expect(page.getByRole('textbox', { name: 'Write to Can…' })).toHaveValue('');
  await page.getByRole('button', { name: /Elif/ }).first().click();
  await expect(box).toHaveValue('yarım');
});

test('a file is taken only by holding the button down; letting go early takes nothing', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: SNAP, call_do: DO }, size: [1040, 700] });
  await page.getByRole('button', { name: /Elif/ }).first().click();
  const file = page.locator('.file');
  await expect(file).toContainText('This file is a program');
  const hold = file.getByRole('button', { name: 'Hold to accept' });
  await hold.click();
  await hold.hover();
  await page.mouse.down();
  await page.waitForTimeout(350);
  await page.mouse.up();
  await page.waitForTimeout(900);
  expect(await did(o, 'take')).toHaveLength(0);
  // by hand
  await page.mouse.down();
  await expect.poll(async () => (await did(o, 'take')).length).toBe(1);
  await page.mouse.up();
  // and by key
  await hold.focus();
  await page.keyboard.down('Space');
  await expect.poll(async () => (await did(o, 'take')).length).toBe(2);
  await page.keyboard.up('Space');
  // on its way it has a bar, and done a place
  await o.emit('call', { t: 'moved', id: '2', peer: ELIF, at: 6_200_000, size: 12_400_000 });
  await expect(file.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '50');
});

test('files: several at once, let go on somebody in the list, pasted; a harmless one is taken with a press', async ({ page }) => {
  const list = [{ id: '1', from: ELIF, at: t0, file: { name: 'tatil.pdf', size: 2_400_000, way: 'offered', danger: false } }, { id: '2', from: ELIF, at: t0 + 1000, file: { name: 'deniz.png', size: 900_000, way: 'done', danger: false, path: 'C:\\d\\deniz.png' } }];
  const o = await open(page, 'call', { answers: { call_state: { ...SNAP, moving: [{ id: '7', peer: ELIF, at: 40, size: 100, out: false, conv: ELIF, name: 'film.mkv', pool: false }] }, call_do: { ...DO, map: { ...DO.map, page: list } }, call_pick: ['C:\\a.txt', 'C:\\b.txt'], call_paste: ['C:\\c.png'], call_thumb: 'data:image/svg+xml,<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180"><rect width="320" height="180" fill="teal"/></svg>' }, size: [1180, 760] });
  await page.locator('.who').filter({ hasText: 'Elif' }).click();
  await page.locator('.file').first().getByRole('button', { name: 'Accept' }).click();
  await expect.poll(async () => (await did(o, 'take')).length).toBe(1);
  await expect(page.locator('.file .pic img')).toBeVisible();
  // and once more among the pictures of this friend, at the side
  await expect(page.locator('.pics .pic img')).toBeVisible();
  const offers = async () => (await did(o, 'offer')).map(c => c as { conv: string; path: string });
  await page.getByRole('button', { name: 'Add', exact: true }).last().click();
  await page.getByRole('menuitem', { name: /Send a file/ }).click();
  await expect.poll(async () => (await offers()).map(x => x.path)).toEqual(['C:\\a.txt', 'C:\\b.txt']);
  await page.locator('.composer textarea').evaluate(e => { const d = new DataTransfer(); d.items.add(new File(['x'], 'c.png', { type: 'image/png' })); e.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); });
  await expect.poll(async () => (await offers()).length).toBe(3);
  // held over somebody in the list, it goes to them
  const row = (await page.locator('.who').filter({ hasText: 'Can' }).boundingBox())!, at = { x: row.x + 30, y: row.y + 12 };
  await o.emit('call-drop', { over: true, n: 1, ...at });
  await expect(page.locator('.dropv')).toContainText('Can');
  await expect(page.locator('.who.aimed')).toContainText('Can');
  await page.screenshot({ path: test.info().outputPath('files.png') });
  await o.emit('call-drop', { over: false, paths: ['C:\\d.zip'], ...at });
  await expect.poll(async () => (await offers()).at(-1)).toMatchObject({ conv: CAN, path: 'C:\\d.zip' });
  // what is on its way stands at the foot of the list
  await expect(page.locator('.moves')).toContainText('film.mkv');
  await page.locator('.moves').getByRole('button', { name: /film.mkv/ }).last().click();
  await expect.poll(async () => (await did(o, 'cancel')).length).toBe(1);
});

test('its settings open in the window, and the parts keep the size they were given', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: SNAP, call_do: DO }, size: [1180, 760] });
  await page.getByRole('button', { name: 'MoonCall settings' }).click();
  const box = page.getByRole('dialog', { name: 'MoonCall settings' });
  await box.getByRole('tab', { name: 'Sound and picture' }).click();
  await expect(box.getByRole('combobox', { name: 'Microphone' })).toBeVisible();
  // the threshold follows the room, or is a line one drags on the loudness bar
  await expect(box.getByRole('slider', { name: 'Threshold' })).toHaveCount(0);
  await box.getByRole('switch', { name: 'Find the threshold by itself' }).click();
  await page.screenshot({ path: test.info().outputPath('setup.png') });
  await box.getByRole('slider', { name: 'Threshold' }).fill('-30');
  expect(await page.evaluate(() => localStorage.getItem('call.gateat'))).toBe('-30');
  await box.getByRole('switch', { name: 'Less noise' }).click();
  expect(await page.evaluate(() => localStorage.getItem('call.noise'))).toBe('0');
  await page.screenshot({ path: test.info().outputPath('setup.png') });
  await box.getByRole('tab', { name: 'Files' }).click();
  await box.getByRole('switch').click();
  await expect.poll(async () => (await did(o, 'welcome')).at(-1)).toMatchObject({ on: true });
  await box.getByRole('tab', { name: 'Connection' }).click();
  await expect(box.getByRole('radio')).toHaveCount(3);
  await page.screenshot({ path: test.info().outputPath('ways.png') });
  await box.getByRole('tab', { name: 'Chat and layout' }).click();
  await box.getByRole('radio', { name: '130%' }).click();
  await page.keyboard.press('Escape');
  const wide = () => page.locator('.side').evaluate(e => Math.round(e.getBoundingClientRect().width));
  const edge = page.getByRole('separator', { name: 'Width of the list' }), at = (await edge.boundingBox())!;
  await page.mouse.move(at.x, 300);
  await page.mouse.down();
  await page.mouse.move(at.x + 80, 300, { steps: 4 });
  await page.mouse.up();
  expect(await wide()).toBe(348);
  await page.reload();
  await expect.poll(wide).toBe(348);
  await edge.dblclick();
  expect(await wide()).toBe(268);
});

test('an effect drifts over a card, stands still without motion, and is chosen by its name', async ({ page }) => {
  const app = await open(page, 'call', { answers: { call_state: { ...SNAP, me: { ...SNAP.me, look: { cover: 'peaks', edge: 'crown', effect: 'snow' } }, friends: [friend(ELIF, 'Elif', 350, { look: { cover: 'dusk', edge: 'petals', effect: 'hearts' } })] } }, size: [1180, 800] });
  await page.locator('.side').getByText('Elif').click();
  await expect(page.locator('.whos .fx.hearts i').first()).toBeAttached();
  expect(await page.locator('.whos .fx').evaluate(f => f.getAnimations({ subtree: true }).every(a => (a.effect!.getComputedTiming().endTime as number) < 12_000))).toBe(true);
  await page.evaluate(() => { document.documentElement.dataset.anim = 'off'; });
  await expect(page.locator('.whos .fx')).toBeHidden();
  await page.evaluate(() => { delete document.documentElement.dataset.anim; });
  await page.getByRole('button', { name: 'MoonCall settings' }).click();
  await page.getByRole('radio', { name: 'Fireflies' }).click();
  await expect.poll(async () => (await app.calls()).filter(c => c.cmd === 'call_do').map(c => (c.args as { what: { do: string; look?: { effect: string } } }).what).filter(w => w.do === 'look').at(-1)?.look?.effect).toBe('fireflies');
});

/** Two pictures of one pixel. */
const GIF = 'R0lGODlhAQABAPAAAP8AAAAA/yH/C05FVFNDQVBFMi4wAwEAAAAh+QQACgAAACwAAAAAAQABAAACAkQBACH5BAAKAAAALAAAAAABAAEAAAICTAEAOw==';
test('a profile: a picture of one\'s own, cut to a circle, colours and a few words', async ({ page }) => {
  const look = { hue2: 42, cover: 'waves', edge: 'dash', about: 'Night owl', pic: 'abc', back: '' };
  const app = await open(page, 'call', { answers: { call_state: { ...SNAP, me: { ...SNAP.me, look: { hue2: null, cover: '', edge: '', about: '', pic: '', back: '' } }, friends: [friend(ELIF, 'Elif', 350, { look })] }, call_do: { ...DO, map: { ...DO.map, picture: GIF } }, call_gif: GIF }, size: [1180, 800] });
  const did = async (what: string) => (await app.calls()).filter(c => c.cmd === 'call_do').map(c => (c.args as { what: Record<string, unknown> }).what).filter(w => w.do === what);
  // a friend's picture is asked for once, and stands wherever they do
  const row = page.locator('.side').getByRole('button', { name: 'Elif' }).locator('.face');
  await expect(row.locator('.alive')).toHaveAttribute('src', 'data:image/gif;base64,' + GIF);
  // it moves only under the pointer, and on their card
  await expect(row.locator('.alive')).toBeHidden();
  await expect(row.locator('img').first()).toBeVisible();
  await row.hover();
  await expect(row.locator('.alive')).toBeVisible();
  await page.locator('.side').getByText('Elif').click();
  await expect(page.locator('.whos .banner')).toHaveClass(/waves/);
  await expect(page.locator('.whos')).toContainText('Night owl');
  expect(await did('picture')).toEqual([{ do: 'picture', id: 'abc' }]);
  await expect(page.locator('.whos .bigav .alive')).toBeVisible();
  // another window in front: everything stands still
  await page.evaluate(() => { document.hasFocus = () => false; dispatchEvent(new Event('blur')); });
  await expect(page.locator('.whos .bigav .alive')).toBeHidden();
  await page.evaluate(() => { document.hasFocus = () => true; dispatchEvent(new Event('focus')); });
  await page.getByRole('button', { name: 'MoonCall settings' }).click();
  await page.getByRole('radio', { name: 'Dawn' }).click();
  await expect.poll(() => did('look')).toEqual([{ do: 'look', look: { hue2: null, cover: 'dawn', edge: '', effect: '', ink: '', tags: [], moon: null, about: '' } }]);
  await page.getByRole('radio', { name: 'Orbit' }).click();
  await page.getByLabel('About me').fill('Hello');
  await page.getByLabel('About me').blur();
  await expect.poll(async () => (await did('look')).at(-1)).toMatchObject({ look: { about: 'Hello' } });
  // a picture of any shape comes out as a small square JPEG
  const wide = Buffer.from(await page.evaluate(() => { const c = document.createElement('canvas'); c.width = 900; c.height = 300; const g = c.getContext('2d')!; g.fillStyle = '#c33'; g.fillRect(0, 0, 900, 300); return c.toDataURL('image/png').split(',')[1]; }), 'base64');
  await page.locator('.pf input[type=file]').setInputFiles({ name: 'me.png', mimeType: 'image/png', buffer: wide });
  await page.getByRole('slider', { name: 'Zoom' }).fill('2');
  await page.locator('.crop canvas').press('ArrowLeft');
  await page.screenshot({ path: test.info().outputPath('crop.png') });
  await page.getByRole('button', { name: 'Use this' }).click();
  await expect.poll(async () => String((await did('look')).at(-1)?.pic).slice(0, 4)).toBe('/9j/');
  expect(String((await did('look')).at(-1)?.pic).length).toBeLessThan(400_000);
  // one that moves is cut by the app, and stays a GIF; as a cover it is chosen at once
  await page.getByRole('button', { name: 'Cover picture' }).click();
  await page.locator('.pf input[type=file]').setInputFiles({ name: 'me.gif', mimeType: 'image/gif', buffer: Buffer.from(GIF, 'base64') });
  await expect(page.locator('.crop')).toContainText('keep moving');
  await page.getByRole('button', { name: 'Use this' }).click();
  await expect.poll(async () => (await did('look')).at(-1)).toMatchObject({ look: { cover: 'own' }, back: GIF });
  expect((await app.calls()).find(c => c.cmd === 'call_gif')?.args).toMatchObject({ data: GIF, back: true, x: 0.5, y: 0.5, zoom: 1 });
  // something that is no picture is said to be none
  await page.locator('.pf input[type=file]').setInputFiles({ name: 'x.png', mimeType: 'image/png', buffer: Buffer.from('nothing') });
  await expect(page.getByRole('alert')).toContainText('did not open');
});

test('pictures that move fill the cover and the circle to their edges, on the card in the settings and on a friend\'s', async ({ page }) => {
  const look = { hue2: 350, cover: 'own', edge: 'orbit', about: 'Hi', pic: 'abc', back: 'def' };
  await open(page, 'call', { answers: { call_state: { ...SNAP, me: { ...SNAP.me, look }, friends: [friend(ELIF, 'Elif', 350, { look })] }, call_do: { ...DO, map: { ...DO.map, picture: GIF } } }, size: [1180, 800] });
  const full = async (at: string) => {
    for (const [pic, box] of [['.banner>.alive', '.banner'], ['.bigav .alive', '.bigav .face']]) {
      await expect(page.locator(`${at} ${pic}`)).toBeVisible();
      expect(await page.evaluate(([p, b]) => {
        const i = document.querySelector<HTMLElement>(p)!, r = i.getBoundingClientRect(), o = document.querySelector(b)!.getBoundingClientRect();
        return [getComputedStyle(i).padding, ...(['left', 'top', 'right', 'bottom'] as const).map(k => Math.abs(r[k] - o[k]) < 0.6)];
      }, [`${at} ${pic}`, `${at} ${box}`])).toEqual(['0px', true, true, true, true]);
    }
  };
  await page.locator('.side').getByText('Elif').click();
  await full('.whos');
  await page.getByRole('button', { name: 'MoonCall settings' }).click();
  await full('.pfcard');
  await page.screenshot({ path: test.info().outputPath('card.png') });
});

test('codes, details and a group that asks', async ({ page }) => {
  const o = await open(page, 'call', { lang: 'tr', answers: { call_state: SNAP, call_do: DO }, size: [1040, 700] });
  await page.locator('.side').getByRole('button', { name: 'Yeni', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Arkadaş davet et' }).click();
  await expect(page.locator('output.code')).toHaveText('MOON-AAAA-BBBB-CCCC');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await page.locator('.side').getByRole('button', { name: 'Yeni', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Davet kodum var' }).click();
  await page.getByRole('textbox', { name: 'Arkadaşının kodu' }).fill('MOON-XYZ');
  await page.getByRole('dialog').getByRole('button', { name: 'Ekle' }).click();
  expect((await did(o, 'join'))[0].code).toBe('MOON-XYZ');
  await expect(page.getByRole('dialog')).toContainText('Eklendi');
  await page.getByRole('dialog').getByRole('button', { name: 'Kapat' }).last().click();
  // nobody is in a group before they said yes
  await page.locator('.side').getByRole('button', { name: 'Film gecesi' }).click();
  await expect(page.locator('main')).toContainText('Katılırsan gruptakilerin bilgisayarları da seninkine bağlanır');
  await page.getByRole('button', { name: 'Katıl', exact: true }).click();
  expect((await did(o, 'room-answer'))[0]).toMatchObject({ id: ROOM, yes: true });
  await page.locator('.who', { hasText: 'Elif' }).click();
  await page.locator('.ttl2').click();
  await expect(page.locator('.num')).toHaveText('12345 67890 12345 67890 12345 67890');
  await page.getByRole('button', { name: 'Arkadaşlıktan çıkar' }).click();
  expect(await did(o, 'remove')).toHaveLength(0);
  await page.getByRole('button', { name: 'Evet' }).click();
  expect(await did(o, 'remove')).toHaveLength(1);
});

/** This PC's own address, as the engine picks it. */
const lan = () => Object.values(networkInterfaces()).flat().find(i => i?.family === 'IPv4' && !i.internal)?.address;

test('two windows in a call hear and see each other, and find each other again', async () => {
  test.setTimeout(process.env.CI ? 240_000 : 100_000);
  const ip = lan();
  test.skip(!ip, 'no network here');
  const browser = await chromium.launch({ channel: 'msedge', args: [QUIET, '--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', '--auto-select-desktop-capture-source=Entire screen'] });
  const context = await browser.newContext({ baseURL: test.info().project.use.baseURL });
  // how many pictures of the shared screen went out so far
  await context.addInitScript(() => {
    const all: RTCPeerConnection[] = [], Own = RTCPeerConnection;
    window.RTCPeerConnection = class extends Own { constructor(c?: RTCConfiguration) { super(c); all.push(this); } };
    (window as unknown as { __sent: () => Promise<number> }).__sent = async () => {
      let n = 0;
      for (const pc of all) { const mid = pc.getTransceivers()[2]?.mid; (await pc.getStats()).forEach(x => { if (x.type === 'outbound-rtp' && x.mid === mid) n += x.framesSent ?? 0; }); }
      return n;
    };
  });
  const socks: ReturnType<typeof createSocket>[] = [];
  const who = [{ me: ME, other: ELIF }, { me: ELIF, other: ME }].map(w => ({ ...w, page: null as unknown as Page, sock: null as ReturnType<typeof createSocket> | null, at: null as RemoteInfo | null }));
  const call = { id: 'call1', conv: '', peers: [] as string[], asked: [], since: Date.now() };
  const o = await Promise.all(who.map(async (w, i) => {
    w.page = await context.newPage();
    // the engine's part: a way for the packets, and the pages' words carried over
    await w.page.exposeFunction('__node', async (cmd: string, args: { peer?: string; what?: { do: string; data: unknown } }) => {
      const them = who[1 - i];
      if (cmd === 'call_media') {
        w.sock?.close();
        w.at = null;
        const s = w.sock = createSocket('udp4');
        await new Promise<void>(r => s.bind(0, ip, r));
        s.on('message', (m, from) => { w.at = from; if (them.sock && them.at) them.sock.send(m, them.at.port, them.at.address); });
        socks.push(s);
        return [ip, s.address().port];
      }
      if (args.what?.do === 'rtc') setTimeout(() => them.page.evaluate(d => (window as unknown as { __fm: { emit: (e: string, p: unknown) => void } }).__fm.emit('call', d), { t: 'rtc', call: 'call1', from: w.me, data: args.what!.data }).catch(() => {}), 5);
      return args.what?.do === 'page' ? [] : null;
    });
    const snap = { ...SNAP, groups: [], me: { id: w.me, name: i ? 'Elif' : 'Serra', hue: i ? 350 : 224 }, friends: [friend(w.other, i ? 'Serra' : 'Elif', i ? 224 : 350)], call: { ...call, conv: w.other, peers: [w.other] } };
    return open(w.page, 'call', { answers: { call_state: snap, call_do: { __node: true }, call_media: { __node: true } }, size: [1040, 700] });
  }));
  const [a, b] = who.map(w => w.page);
  for (const p of [a, b]) await expect(p.locator('.tile').first().locator('.face')).toHaveClass(/on/, { timeout: 40_000 });
  // the made-up microphone beeps: the other side hears it
  await expect.poll(() => b.locator('.tile[data-talks]:not(.own)').count(), { timeout: 10_000, intervals: [60] }).toBeGreaterThan(0);
  // and one's own voice lights up here, in the list as well
  await expect.poll(() => b.locator('.meb[data-talks]').count(), { timeout: 10_000, intervals: [60] }).toBeGreaterThan(0);
  await expect.poll(() => b.locator('.who[data-talks]').count(), { timeout: 10_000, intervals: [60] }).toBeGreaterThan(0);
  // the companions meet for those who let theirs come: nobody sees one before both did
  await expect(a.locator('.gather')).toHaveCount(0);
  const meet = async (p: Page) => { const m = p.locator('.stage').getByRole('button', { name: 'Sound and picture' }); await m.click(); await p.getByLabel('Companions meet').check(); await m.click(); };
  await meet(a); await expect(a.locator('.gpet')).toHaveCount(1); await expect(b.locator('.gather')).toHaveCount(0);
  await o[1].answer('pack_get', { id: 'ember', name: 'Ember', pet: { name: 'Ember', faces: 'right', moods: {}, recipe: { body: 'pear', ears: 'horns', eyes: 'cat', tail: 'dragon', wings: 'bat', fur: '#d8493f' } } });
  await o[1].answer('settings_get', { ...SETTINGS, pet_pack: 'ember' });
  await meet(b); await expect(a.locator('.gpet')).toHaveCount(2); await expect(b.locator('.gpet')).toHaveCount(2); await expect(a.locator('.gpet .kin')).toHaveCount(1);
  await expect.poll(() => b.locator('.gpet[data-talks]').count(), { timeout: 10_000, intervals: [60] }).toBeGreaterThan(0);
  if (process.env.SHOTS) for (let i = 0; i < 4; i++) { await a.waitForTimeout(1500); await a.screenshot({ path: `test-results/look/gather${i}.png` }); }
  // muted, the other window says so
  await a.locator('.stage').getByRole('button', { name: 'Turn the microphone off' }).click();
  await expect(b.locator('.tile').first()).toContainText('microphone is off');
  // a sound of the board is heard there all the same, and nothing of the microphone before, with or after it
  const talk = () => b.locator('.tile[data-talks]:not(.own)').count();
  const silent = async (ms: number) => { const t = Date.now(); let n = 0; while (Date.now() - t < ms) { n += await talk(); await b.waitForTimeout(50); } return n; };
  await b.waitForTimeout(600);
  expect(await silent(2500)).toBe(0);
  // captions: without Whisper they say what is missing, with it what comes in is cut into phrases and written down under its name
  const cap = b.locator('.stage').getByRole('button', { name: /^Turn captions/ });
  await cap.click();
  await expect(b.locator('.caps')).toContainText('Captions need Whisper');
  await cap.click();
  await o[1].answer('call_caption_can', true);
  await o[1].answer('call_caption', 'Merhaba, geliyor musun?');
  await cap.click();
  await expect(b.locator('.caps')).toHaveText('Listening…');
  await b.waitForTimeout(500);
  await a.locator('.stage').getByRole('button', { name: 'Sound board' }).click();
  await a.getByRole('button', { name: 'Horn' }).click();
  await expect.poll(talk, { timeout: 5000, intervals: [50] }).toBe(1);
  await expect(a.getByRole('button', { name: 'Horn' })).toHaveAttribute('aria-pressed', 'false', { timeout: 5000 });
  await expect(b.locator('.caps p')).toHaveText('SerraMerhaba, geliyor musun?');
  await b.screenshot({ path: test.info().outputPath('captions.png') });
  expect(((await o[1].calls()).find(c => c.cmd === 'call_caption')!.args as { sound: string }).sound.length).toBeGreaterThan(16_000);
  await cap.click();
  await expect(b.locator('.caps')).toHaveCount(0);
  // with Luna it is kept, person by person; the other side is told for as long as that goes on
  await expect(a.locator('.wrt')).toHaveCount(0);
  await b.getByRole('button', { name: 'What was said' }).click();
  await expect(b.locator('.spoken .sp')).toHaveText(/^Serra.*Merhaba, geliyor musun\?$/);
  await b.getByRole('button', { name: 'Start writing' }).click();
  await expect(a.locator('.wrt')).toHaveText('Writing it down · Elif');
  await expect(b.locator('.wrt')).toHaveText('Writing it down · You');
  await b.waitForTimeout(500);
  await a.getByRole('button', { name: 'Horn' }).click();
  const put = async () => (await o[1].calls()).filter(c => c.cmd === 'meet_said').map(c => c.args as { at: number; title: string; who: string; text: string; from: number; to: number });
  await expect.poll(async () => (await put()).filter(x => x.who === 'Serra').length, { timeout: 8000 }).toBe(1);
  const kept = (await put()).find(x => x.who === 'Serra')!;
  expect([kept.title, kept.text, kept.to - kept.from > 250, kept.at <= kept.from]).toEqual(['Serra', 'Merhaba, geliyor musun?', true, true]);
  await b.screenshot({ path: test.info().outputPath('spoken.png') });
  await b.getByRole('button', { name: 'Stop writing' }).click();
  await expect(a.locator('.wrt')).toHaveCount(0);
  await b.getByRole('button', { name: 'What was said' }).click();
  await b.waitForTimeout(600);
  expect(await silent(2500)).toBe(0);
  await a.getByRole('button', { name: 'Ding' }).click();
  await a.keyboard.press('Escape');
  await expect(a.locator('.board')).toHaveCount(0);
  // the companion in the place of the camera goes out as a picture does, and the camera takes its place again
  await a.locator('.stage').getByRole('button', { name: 'Show your character instead of the camera' }).click();
  const pal = b.locator('.tile').first().locator('video');
  await expect.poll(() => pal.evaluate((v: HTMLVideoElement) => v.videoWidth).catch(() => 0), { timeout: process.env.CI ? 90_000 : 15_000 }).toBeGreaterThan(0);
  const shot = () => pal.evaluate((v: HTMLVideoElement) => { const c = document.createElement('canvas'); c.width = 64; c.height = 48; const x = c.getContext('2d')!; x.drawImage(v, 0, 0, 64, 48); return [...x.getImageData(0, 0, 64, 48).data]; });
  const first = await shot();
  // something stands there, and it moves
  expect(Math.max(...first) - Math.min(...first.filter((_, i) => i % 4 < 3))).toBeGreaterThan(80);
  await expect.poll(async () => { const now = await shot(); return now.reduce((n, v, i) => n + Math.abs(v - first[i]), 0); }).toBeGreaterThan(300);
  await b.screenshot({ path: test.info().outputPath('figure.png') });
  await expect(a.locator('.stage').getByRole('button', { name: 'Put the character away' })).toHaveAttribute('aria-pressed', 'true');
  // a camera switched on shows on the other side, moving
  await a.locator('.stage').getByRole('button', { name: 'Turn the camera on' }).click();
  const v = b.locator('.tile').first().locator('video');
  await expect(v).toBeVisible();
  const frames = () => v.evaluate((x: HTMLVideoElement) => x.getVideoPlaybackQuality().totalVideoFrames);
  await expect.poll(frames, { timeout: 10_000 }).toBeGreaterThan(10);
  // so does a shared screen
  await b.locator('.stage').getByRole('button', { name: 'Share your screen' }).click();
  await expect(a.locator('.scr')).toContainText('Elif is sharing their screen');
  await expect.poll(() => a.locator('.scr video').evaluate((x: HTMLVideoElement) => x.videoWidth), { timeout: 10_000 }).toBeGreaterThan(100);
  await a.screenshot({ path: test.info().outputPath('call.png') });
  // the one who shares draws on that screen, wherever the call's window is
  await b.locator('.stage').getByRole('button', { name: 'Draw on the screen you share' }).click();
  expect((await o[1].calls()).find(c => c.cmd === 'snap_draw')?.args).toMatchObject({ on: { label: expect.stringMatching(/^screen:/), w: expect.any(Number) } });
  // pointed at from here, it lands on the desktop over there: a press, then a line, in shares of the picture
  const marks = async () => (await o[1].calls()).filter(c => c.cmd === 'call_mark').map(c => c.args as { on: { label: string }; name: string; mark: { p: number[][]; ping: boolean; end: boolean } });
  // it is only looked at until the pen is taken
  await expect(a.locator('.scr')).not.toContainText('Click or draw');
  await a.locator('.scr').click();
  expect(await marks()).toHaveLength(0);
  await a.locator('.stage').getByRole('button', { name: 'Take the pen' }).click();
  await expect(a.locator('.scr')).toContainText('Click or draw to point');
  const box = (await a.locator('.scr').boundingBox())!, mid = [box.x + box.width / 2, box.y + box.height / 2];
  await a.mouse.click(mid[0], mid[1]);
  await expect.poll(marks).toHaveLength(1);
  const [one] = await marks();
  expect(one).toMatchObject({ on: { label: expect.stringMatching(/^screen:/) }, name: 'Serra', mark: { ping: true, end: true } });
  expect(Math.abs(one.mark.p[0][0] - 0.5) + Math.abs(one.mark.p[0][1] - 0.5)).toBeLessThan(0.02);
  await a.mouse.move(mid[0] - 60, mid[1]);
  await a.mouse.down();
  await a.mouse.move(mid[0] + 60, mid[1] + 30, { steps: 12 });
  await a.screenshot({ path: test.info().outputPath('marks.png') });
  await a.mouse.up();
  await expect.poll(async () => (await marks()).at(-1)?.mark.end).toBe(true);
  expect((await marks()).slice(1).flatMap(m => m.mark.p).length).toBeGreaterThan(8);
  // whoever shares can end the drawing with one press: the pen is gone over there, and comes back when it is allowed again
  const may = b.locator('.stage').getByRole('button', { name: 'Let friends draw' });
  await expect(may).toHaveAttribute('aria-pressed', 'true');
  await may.click();
  await expect(a.locator('.stage').getByRole('button', { name: 'the pen' })).toHaveCount(0);
  await expect(a.locator('.scr')).not.toContainText('Click or draw');
  await may.click();
  await a.locator('.stage').getByRole('button', { name: 'Take the pen' }).click();
  // the shared screen has a loudness of its own for whoever watches; the voice keeps its own
  const loud = () => a.locator('.tile:not(.own) audio').evaluateAll(l => l.map(x => (x as HTMLAudioElement).volume));
  await a.getByRole('slider', { name: 'Sound of the shared screen' }).fill('0.3');
  await expect.poll(loud).toEqual([1, 0.3]);
  await a.getByRole('button', { name: 'Mute the shared screen' }).click();
  await expect.poll(loud).toEqual([1, 0]);
  await a.getByRole('button', { name: 'Unmute the shared screen' }).click();
  await expect.poll(loud).toEqual([1, 0.3]);
  await expect(b.getByRole('slider', { name: 'Sound of the shared screen' })).toHaveCount(0);
  // the shared screen can be left while the call goes on: nothing more of it comes, and it is gone back to with one press
  await a.locator('.scr').hover();
  await a.locator('.scr').getByRole('button', { name: 'Leave the shared screen' }).click();
  await expect(a.locator('.scr')).toHaveCount(0);
  await expect.poll(loud).toEqual([1, 0]);
  const sent = async () => b.evaluate(() => (window as unknown as { __sent: () => Promise<number> }).__sent());
  let was0 = -1;
  await expect.poll(async () => { const n = await sent(), d = n - was0; was0 = n; return d; }, { timeout: 10_000, intervals: [1000] }).toBe(0);
  await a.screenshot({ path: test.info().outputPath('left.png') });
  await a.getByRole('button', { name: 'Back to the screen' }).click();
  await expect(a.locator('.scr')).toContainText('Elif is sharing their screen');
  await expect.poll(loud).toEqual([1, 0.3]);
  await expect.poll(async () => { const n = await sent(), d = n - was0; was0 = n; return d; }, { timeout: 10_000, intervals: [1000] }).toBeGreaterThan(0);
  await a.locator('.stage .ctl').getByRole('button', { name: 'Leave the shared screen' }).click();
  await expect(a.getByRole('button', { name: 'Back to the screen' })).toBeVisible();
  await a.getByRole('button', { name: 'Back to the screen' }).click();
  await a.locator('.stage').getByRole('button', { name: 'Take the pen' }).click();
  // the pen is put down with Escape, and taken again
  await a.keyboard.press('Escape');
  await expect(a.locator('.scr')).not.toContainText('Click or draw');
  await a.locator('.stage').getByRole('button', { name: 'Take the pen' }).click();
  // how long the way there is stands at the bottom left, with who and how under it
  await expect(a.locator('.stage .ping')).toContainText(/\d+ ms/);
  await a.locator('.stage .ping').hover();
  await expect(a.locator('.stage .pingc')).toBeVisible();
  await expect(a.locator('.stage .pingc')).toContainText('Elif');
  // and how the shared screen comes in: never the whole of it at a few pictures a second
  await expect(a.locator('.stage .pingc')).toContainText(/\d+p \d+ FPS/, { timeout: 8000 });
  test.info().annotations.push({ type: 'screen', description: await a.locator('.stage .pingc .wt small').innerText() });
  await a.screenshot({ path: test.info().outputPath('ping.png') });
  // large, the conversation stands beside it; it can be put away, and the edge between them is dragged
  await expect(a.locator('.convo textarea')).toBeVisible();
  const chat = () => a.locator('.under').evaluate(e => Math.round(e.getBoundingClientRect().width));
  const was = await chat(), g = (await a.getByRole('separator', { name: 'Width of the chat' }).boundingBox())!;
  await a.mouse.move(g.x, g.y + 200);
  await a.mouse.down();
  await a.mouse.move(g.x + 60, g.y + 200, { steps: 4 });
  await a.mouse.up();
  expect(await chat()).toBeLessThan(was - 40);
  await a.screenshot({ path: test.info().outputPath('large.png') });
  await a.locator('.stage').getByRole('button', { name: 'Hide the chat' }).click();
  await expect(a.locator('.convo textarea')).toBeHidden();
  await a.locator('.stage').getByRole('button', { name: 'Show the chat' }).click();
  // the whole screen, and back with Escape (the pen first)
  await a.locator('.scr').getByRole('button', { name: 'Full screen' }).click();
  await expect(a.locator('.side')).toBeHidden();
  // the shared screen has all of it; the conversation comes back with its button
  await expect(a.locator('.convo textarea')).toBeHidden();
  const whole = () => a.locator('.scr').evaluate(e => { const r = e.getBoundingClientRect(); return [r.x, Math.round(innerWidth - r.right), Math.round(innerHeight - r.bottom)]; });
  expect(await whole()).toEqual([0, 0, 0]);
  await a.keyboard.press('Escape');
  await a.mouse.move(500, 350);
  await a.screenshot({ path: test.info().outputPath('full.png') });
  // what lies on the picture goes away while the hand rests, and is back when it moves
  await expect(a.locator('.stage')).toHaveClass(/calm/, { timeout: 6000 });
  await expect(a.locator('.ctl')).toHaveCSS('opacity', '0');
  await a.screenshot({ path: test.info().outputPath('calm.png') });
  await a.mouse.move(560, 380);
  await expect(a.locator('.ctl')).toHaveCSS('opacity', '1');
  await a.locator('.stage').getByRole('button', { name: 'Show the chat' }).click();
  await expect(a.locator('.convo textarea')).toBeVisible();
  await a.keyboard.press('Escape');
  await expect(a.locator('.side')).toBeVisible();
  await expect(a.locator('.convo textarea')).toBeVisible();
  // somebody is brought to the front; the screen waits among the tiles, and everybody can be shown alike
  await a.getByRole('button', { name: 'Bring to the front: Elif' }).click();
  await expect(a.locator('.scr.one')).toContainText('Elif');
  await expect(a.locator('.tile.tscr')).toHaveCount(1);
  await a.screenshot({ path: test.info().outputPath('front.png') });
  await a.locator('.sthead').getByRole('button', { name: 'Show everybody alike' }).click();
  await expect(a.locator('.scr')).toHaveCount(0);
  await a.screenshot({ path: test.info().outputPath('alike.png') });
  // a double click on a screen's tile gives it the whole screen at once
  await a.getByRole('button', { name: 'Bring the screen to the front: Elif' }).dblclick();
  await expect(a.locator('.side')).toBeHidden();
  expect(await whole()).toEqual([0, 0, 0]);
  await a.keyboard.press('Escape');
  await expect(a.locator('.side')).toBeVisible();
  await expect(a.locator('.scr')).toContainText('Elif is sharing their screen');
  await a.locator('.stage').getByRole('button', { name: 'Take the pen' }).click();
  await a.locator('.stage').getByRole('button', { name: 'Move the chat below' }).click();
  await expect(a.locator('main.large')).toHaveCount(0);
  // not wanted any more: the picture is only looked at
  await b.locator('.stage').getByRole('button', { name: 'Sound and picture' }).click();
  await b.getByLabel('Friends may point on my screen').uncheck();
  await expect(a.locator('.scr')).not.toContainText('Click or draw');
  await b.keyboard.press('Escape');
  // one of them starts over (the window was opened anew): the call goes on by itself
  await a.reload();
  await expect(b.locator('.tile').first()).not.toContainText('Connecting', { timeout: 20_000 });
  await expect(a.locator('.tile').first().locator('.face')).toHaveClass(/on/, { timeout: 20_000 });
  await expect.poll(() => a.locator('.scr video').evaluate((x: HTMLVideoElement) => x.videoWidth), { timeout: 15_000 }).toBeGreaterThan(100);
  await browser.close();
  socks.forEach(s => { try { s.close(); } catch { /* closed already */ } });
});

test('a call rings in the notch and is answered there; a message is too', async ({ page }) => {
  const o = await open(page, 'notch', { lang: 'tr', answers: { call_state: { on: true, runs: true, folder: '' } }, size: [760, 480] });
  await o.emit('call', { t: 'call', call: null, ringing: { id: 'r1', conv: ELIF, from: ELIF, name: 'Elif', hue: 350, room: null, muted: false } });
  const card = page.locator('.pill.callin');
  await expect(card).toContainText('seni arıyor');
  await page.waitForTimeout(500);
  // everything of the card is inside it
  const [box, btn] = [await card.boundingBox(), await card.getByRole('button', { name: 'Yanıtla' }).boundingBox()];
  expect(btn!.x + btn!.width).toBeLessThanOrEqual(box!.x + box!.width - 8);
  await page.screenshot({ path: test.info().outputPath('ring.png') });
  await card.getByRole('button', { name: 'Yanıtla' }).click();
  expect((await did(o, 'answer'))[0]).toMatchObject({ yes: true });
  await expect.poll(async () => (await o.calls()).find(c => c.cmd === 'call_open')?.args).toEqual({ conv: ELIF });
  // the call goes on: its time stays at the clock's place and leads back
  await o.emit('call', { t: 'call', call: { id: 'r1', conv: ELIF, peers: [ELIF], asked: [], since: Date.now() - 65_000 }, ringing: null });
  await expect(page.locator('.callc')).toHaveText(/1:0\d/);
  await expect(page.locator('.pill.callin')).toHaveCount(0);
  await o.emit('call', { t: 'call', call: null, ringing: null });
  await expect(page.locator('.callc')).toHaveCount(0);
  await o.emit('message', { id: 1, app: 'MoonCall', from: 'Elif', text: 'Geldin mi?', time: Date.now(), conv: ELIF, reply: true });
  await page.getByPlaceholder(/Elif/).fill('Geldim');
  await page.getByPlaceholder(/Elif/).press('Enter');
  await expect.poll(async () => (await o.calls()).find(c => c.cmd === 'inbox_reply')?.args).toEqual({ id: 1, text: 'Geldim' });
});

test('a call that goes on has an island of its own beside the notch, with its switches', async ({ page }) => {
  const o = await open(page, 'notch', { answers: { call_state: SNAP, call_do: DO }, size: [1160, 480] });
  const acts = async () => (await o.calls()).filter(c => c.cmd === 'plugin:event|emit').map(c => c.args as { event: string; payload: unknown });
  await o.emit('call', { t: 'call', call: { id: 'r1', conv: ELIF, peers: [ELIF, CAN], asked: [], since: Date.now() - 65_000 }, ringing: null });
  // until MoonCall's window has said how the call stands, only the time
  await expect(page.locator('.callc')).toBeVisible();
  await expect.poll(async () => (await acts()).some(a => a.event === 'call-desk-ask')).toBe(true);
  const desk = { mic: true, deaf: false, me: 'me', name: 'Elif', who: [{ id: ELIF, name: 'Elif', hue: 350 }, { id: CAN, name: 'Can', hue: 90 }] };
  await o.emit('call-desk', desk);
  const isle = page.locator('.isle');
  await expect(isle).toContainText(/1:0\d/);
  await expect(page.locator('.callc')).toHaveCount(0);
  await o.emit('call-talks', [CAN]);
  await expect(isle.locator('.says')).toHaveCount(1);
  await page.waitForTimeout(400);
  // beside the notch, not on it, and where it says it takes clicks
  const [a, b] = [(await isle.boundingBox())!, (await page.locator('.pill').boundingBox())!];
  expect(a.x + a.width).toBeLessThan(b.x);
  const said = (await o.calls()).filter(c => c.cmd === 'notch_beside').at(-1)!.args as { x: number; w: number };
  expect(Math.abs(said.x - a.x)).toBeLessThan(2);
  expect(Math.abs(said.w - a.width)).toBeLessThan(2);
  await page.screenshot({ path: test.info().outputPath('isle.png') });
  await isle.getByRole('button', { name: 'Turn the microphone off' }).click();
  await isle.getByRole('button', { name: 'Silence what you hear' }).click();
  expect((await acts()).filter(x => x.event === 'call-act').map(x => x.payload)).toEqual(['mic', 'deaf']);
  await o.emit('call-desk', { ...desk, mic: false });
  await expect(isle.getByRole('button', { name: 'Turn the microphone on' })).toBeVisible();
  // the same in the friends' part
  await o.emit('notch-hover', true);
  await page.locator('.pager').getByRole('tab', { name: 'Friends' }).or(page.locator('.pager').getByRole('button', { name: 'Friends' })).first().click();
  await expect(page.locator('.callrow')).toContainText('Elif');
  await page.waitForTimeout(600);
  await page.screenshot({ path: test.info().outputPath('row.png') });
  await page.locator('.callrow').getByRole('button', { name: 'Leave the call' }).click();
  expect(await did(o, 'leave')).toHaveLength(1);
  await o.emit('call', { t: 'call', call: null, ringing: null });
  await expect(isle).toHaveCount(0);
});

test('Settings has all of it: on and off, the name, and how PCs find each other', async ({ page }) => {
  const o = await open(page, 'settings', { answers: { call_state: { ...SNAP, on: false, runs: false, me: undefined, ways: undefined } }, size: [960, 720] });
  await toPage(page, 'MoonCall');
  await expect(page.locator('main')).toContainText('there is no connection at all');
  await o.answer('call_state', SNAP);
  await page.getByRole('switch', { name: 'MoonCall is on' }).or(page.getByRole('checkbox', { name: 'MoonCall is on' })).or(page.getByRole('button', { name: 'MoonCall is on' })).first().click();
  await expect.poll(async () => (await o.calls()).find(c => c.cmd === 'call_switch')?.args).toEqual({ on: true });
  await expect(page.getByRole('radio', { name: /Free helpers/ })).toHaveAttribute('aria-checked', 'true');
  await page.getByRole('radio', { name: /No helper/ }).click();
  await expect.poll(async () => (await o.calls()).find(c => c.cmd === 'call_ways')?.args).toEqual({ helpers: 'off', own: '', hide: false });
  // what friends may see of this PC is switched here too
  await page.getByRole('switch', { name: 'Show the song I am listening to' }).click();
  await expect.poll(async () => await did(o, 'share')).toEqual([{ do: 'share', music: true, focus: false, play: false }]);
  await page.screenshot({ path: test.info().outputPath('settings.png') });
});

test('a group call that goes on is there to join', async ({ page }) => {
  const o = await open(page, 'call', { lang: 'tr', answers: { call_state: GOING, call_do: DO }, size: [1040, 700] });
  await page.locator('.side').getByRole('button', { name: 'Film gecesi' }).click();
  await expect(page.locator('.side')).toContainText('arama sürüyor · 2 kişi');
  await expect(page.getByRole('button', { name: 'Ara', exact: true })).toHaveCount(0);
  await page.locator('main').getByRole('button', { name: 'Aramaya katıl' }).click();
  expect((await did(o, 'start'))[0]).toMatchObject({ conv: ROOM });
  await page.screenshot({ path: test.info().outputPath('going.png') });
});

test('the ways in are on the page for whoever has nobody yet, and a friend is called from the list', async ({ page }) => {
  let o = await open(page, 'call', { answers: { call_state: { ...SNAP, friends: [], groups: [] }, call_do: DO }, size: [1180, 760] });
  await expect(page.getByRole('tab', { name: 'Add a friend' })).toHaveAttribute('aria-selected', 'true');
  // looking at the page makes no code; asking for one does
  expect(await did(o, 'invite')).toHaveLength(0);
  await page.getByRole('button', { name: 'Make a code' }).click();
  await expect(page.locator('.big-in output')).toHaveText('MOON-AAAA-BBBB-CCCC');
  await page.getByRole('textbox', { name: 'Your friend’s code' }).fill('MOON-XYZ');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  expect((await did(o, 'join'))[0].code).toBe('MOON-XYZ');
  o = await open(page, 'call', { answers: { call_state: SNAP, call_do: DO }, size: [1180, 760] });
  await expect(page.locator('.fr')).toHaveCount(1);
  await page.getByRole('tab', { name: 'All' }).click();
  await expect(page.locator('.fr')).toHaveCount(2);
  await expect(page.getByRole('button', { name: 'Call: Can' })).toBeDisabled();
  await page.getByRole('button', { name: 'Call: Elif' }).click();
  expect((await did(o, 'start'))[0]).toMatchObject({ conv: ELIF });
  await expect(page.locator('.ttl2')).toContainText('Elif');
});

test('a call is drawn when something happens in it, not over and over; the microphone and the sound go off for all of it', async ({ page }) => {
  await page.addInitScript(() => { const w = window as unknown as { __n: number }; w.__n = 0; new MutationObserver(l => { w.__n += l.length; }).observe(document, { subtree: true, childList: true, attributes: true, characterData: true }); });
  await open(page, 'call', { answers: { call_state: { ...SNAP, call: { id: 'c', conv: ELIF, peers: [ELIF], asked: [], since: Date.now() } }, call_do: DO, call_media: ['127.0.0.1', 9] }, size: [1180, 760] });
  await expect(page.locator('.sthead')).toContainText('Elif');
  await expect(page.locator('.stage')).toBeVisible();
  const n = () => page.evaluate(() => (window as unknown as { __n: number }).__n);
  await page.waitForTimeout(600);
  const was = await n();
  await page.waitForTimeout(1500);
  expect(await n() - was).toBeLessThan(40);
  await page.locator('.meb').getByRole('button', { name: 'Silence what you hear' }).click();
  await expect(page.locator('.meb .sb.off')).toHaveCount(2);
  expect(await page.locator('audio').evaluateAll(l => l.map(a => (a as HTMLAudioElement).volume))).toEqual([0, 0]);
  await page.locator('.meb').getByRole('button', { name: 'Hear again' }).click();
  expect(await page.locator('audio').evaluateAll(l => l.map(a => (a as HTMLAudioElement).volume))).toEqual([1, 1]);
});

test('push to talk: the key is chosen in the settings, held it opens the microphone, and the call\'s end lets go of it', async ({ page }) => {
  // (a microphone, which this browser has none of)
  await page.addInitScript(() => { navigator.mediaDevices.getUserMedia = async () => { const c = new AudioContext(); return c.createMediaStreamDestination().stream; }; });
  const call = { id: 'c', conv: ELIF, peers: [ELIF], asked: [], since: Date.now() };
  const o = await open(page, 'call', { answers: { call_state: { ...SNAP, call }, call_do: DO, call_media: ['127.0.0.1', 9] }, size: [1180, 760] });
  const asked = async () => (await o.calls()).filter(c => c.cmd === 'call_hold').map(c => (c.args as { key: number }).key);
  await expect(page.locator('.stage')).toBeVisible();
  await expect(page.locator('.stage .ptt')).toHaveCount(0);
  await o.emit('call-setup', 'sound');
  await page.getByRole('switch', { name: 'Push to talk' }).click();
  await expect(page.getByRole('button', { name: 'Press a key' })).toBeVisible();
  await page.keyboard.press('v');
  await expect(page.getByRole('switch', { name: 'Push to talk' })).toBeChecked();
  await expect(page.getByRole('button', { name: 'V', exact: true })).toBeVisible();
  await expect(page.getByRole('switch', { name: 'Send nothing while you do not speak' })).toHaveCount(0);
  expect(await clear(page)).toEqual([]);
  await page.keyboard.press('Escape');
  await expect(page.locator('.stage .ptt')).toContainText('Hold to talk');
  await o.emit('call-held', true);
  await expect(page.locator('.stage .ptt.on')).toHaveCount(1);
  await o.emit('call-held', false);
  await expect(page.locator('.stage .ptt.on')).toHaveCount(0);
  expect(await clear(page)).toEqual([]);
  expect((await asked()).at(-1)).toBe(86);
  await o.answer('call_state', { ...SNAP, call: null });
  await o.emit('call', { t: 'call', call: null, ringing: null });
  await expect.poll(async () => (await asked()).at(-1)).toBe(0);
});

test('a song on two PCs: listening along from the card, and what the other side sees', async ({ page }) => {
  const music = { doing: { kind: 'music', a: 'Uzun İnce Bir Yoldayım', b: 'Aşık Veysel' } };
  const snap = { ...SNAP, friends: [{ ...SNAP.friends[0], status: music }, SNAP.friends[1]], hearing: { along: null, ears: [] } };
  const o = await open(page, 'call', { answers: { call_state: snap, call_do: DO }, size: [1240, 760] });
  await page.getByRole('button', { name: /Elif/ }).first().click();
  const card = page.locator('.whos');
  await card.getByRole('button', { name: 'Listen together' }).click();
  expect(await did(o, 'hear')).toEqual([{ do: 'hear', who: ELIF, on: true }]);
  const who = { id: ELIF, name: 'Elif', hue: 350 };
  await o.emit('call', { t: 'hearing', now: { along: { who, state: 'finding', a: 'Uzun İnce Bir Yoldayım', b: 'Aşık Veysel' }, ears: [] } });
  await expect(card.getByRole('status')).toHaveText('Looking for the song…');
  await o.emit('call', { t: 'hearing', now: { along: { who, state: 'playing', a: 'Uzun İnce Bir Yoldayım', b: 'Aşık Veysel' }, ears: [] } });
  await expect(card).toContainText('Listening with Elif');
  await expect(page.locator('.hearb')).toContainText('Uzun İnce Bir Yoldayım · Aşık Veysel');
  expect(await clear(page)).toEqual([]);
  await page.screenshot({ path: test.info().outputPath('along.png') });
  await page.locator('.hearb').getByRole('button', { name: 'Stop listening' }).click();
  expect((await did(o, 'hear')).at(-1)).toEqual({ do: 'hear', who: ELIF, on: false });
  // the other way round: she listens here, and can be sent away
  await o.emit('call', { t: 'hearing', now: { along: null, ears: [who, { id: CAN, name: 'Can', hue: 95 }] } });
  await expect(page.locator('.hearb')).toContainText('2 people listen with you');
  await page.locator('.hearb').getByRole('button', { name: 'End listening together' }).click();
  expect((await did(o, 'hear-not')).map(x => x.who)).toEqual([ELIF, CAN]);
  await o.emit('call', { t: 'hear-over', from: ELIF });
  await expect(page.getByText('Listening together is over')).toBeVisible();
  // the song as a card in the conversation, played from there
  await page.getByRole('button', { name: 'Add', exact: true }).last().click();
  await page.getByRole('menuitem', { name: /Send what I hear/ }).click();
  expect((await did(o, 'give-song'))[0]).toMatchObject({ conv: ELIF });
  await o.answer('youtube_search', [{ id: 'dQw4w9WgXcQ', title: 'x', channel: '', duration: '', views: '', thumb: '' }]);
  await o.emit('call', { t: 'msg', conv: ELIF, msg: { id: '9', from: ELIF, at: t0 + 300_000, text: 'Uzun İnce Bir Yoldayım · Aşık Veysel', gift: { kind: 'song', name: 'Uzun İnce Bir Yoldayım · Aşık Veysel', code: 'q:A%C5%9F%C4%B1k%20Veysel' } }, muted: false });
  // the newest is whole in view, however tall it is
  await expect.poll(() => page.locator('.msgs').evaluate(el => Math.round(el.scrollHeight - el.clientHeight - el.scrollTop))).toBeLessThan(2);
  await page.locator('.g-song').getByRole('button', { name: 'Play' }).click();
  await expect(page.locator('.g-song')).toHaveClass(/ on/);
  expect((await o.calls()).find(c => c.cmd === 'youtube_search')?.args).toEqual({ query: 'Aşık Veysel', limit: 1 });
  expect((await o.calls()).find(c => c.cmd === 'youtube_play_now')?.args).toMatchObject({ id: 'dQw4w9WgXcQ', music: true });
  expect(await clear(page)).toEqual([]);
  await page.screenshot({ path: test.info().outputPath('song.png') });
});

test('in the notch: who hears the same song, and a button to listen along', async ({ page }) => {
  const music = { doing: { kind: 'music', a: 'Uzun İnce Bir Yoldayım', b: 'Aşık Veysel' } };
  const snap = { ...SNAP, friends: [{ ...SNAP.friends[0], status: music }, SNAP.friends[1]], hearing: { along: null, ears: [] } };
  const track = { app: 'Spotify.exe', title: 'Uzun İnce Bir Yoldayım', artist: 'Aşık Veysel', album: '', playing: true, pos: 40_000, dur: 214_000, at: Date.now() };
  const o = await open(page, 'notch', { answers: { call_state: snap, call_do: DO, media_now: { track, cover: null } } });
  const who = { id: ELIF, name: 'Elif', hue: 350 };
  await o.emit('call', { t: 'nudge', from: ELIF, name: 'Elif', hue: 350, kind: 'hear' });
  await expect(page.locator('.nudgec')).toContainText('is listening with you');
  await expect(page.locator('.nudgec .nb')).toHaveCount(0);
  await page.waitForTimeout(500);
  await page.screenshot({ path: test.info().outputPath('nudge.png'), clip: { x: 380, y: 0, width: 520, height: 120 } });
  await o.emit('call', { t: 'hearing', now: { along: null, ears: [who] } });
  await expect(page.locator('.nudgec')).toHaveCount(0, { timeout: 9000 });
  await expect(async () => { await o.emit('notch-hover', true); await expect(page.locator('.hrow')).toBeVisible({ timeout: 600 }); }).toPass();
  await expect(page.locator('.hrow')).toHaveText('Elif is listening with you');
  await page.waitForTimeout(700);
  await page.screenshot({ path: test.info().outputPath('row.png'), clip: { x: 380, y: 0, width: 520, height: 260 } });
});

test('a voice is recorded, sent and heard; a poll is asked and voted on; what is pinned is a press away', async ({ page }) => {
  await page.addInitScript(() => {
    navigator.mediaDevices.getUserMedia = async () => { const c = new AudioContext(), o = c.createOscillator(), d = c.createMediaStreamDestination(); o.connect(d); o.start(); return d.stream; };
  });
  const o = await open(page, 'call', { answers: { call_state: SNAP, call_do: DO }, size: [1040, 700] });
  await page.getByRole('button', { name: /Elif/ }).first().click();
  const box = page.getByRole('textbox', { name: 'Write to Elif…' });
  // while something is written there is a send button, no microphone
  await box.fill('x');
  await expect(page.getByRole('button', { name: 'Voice message' })).toHaveCount(0);
  await box.fill('');
  // thrown away, nothing goes out
  await page.getByRole('button', { name: 'Voice message' }).click();
  await expect(page.locator('.vrec')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(box).toBeFocused();
  expect(await did(o, 'give')).toEqual([]);
  await page.getByRole('button', { name: 'Voice message' }).click();
  await expect(page.locator('.vrec time')).toHaveText('0:01', { timeout: 6000 });
  expect(await clear(page)).toEqual([]);
  await page.locator('.vrec').getByRole('button', { name: 'Send' }).click();
  await expect.poll(async () => (await did(o, 'give')).length).toBe(1);
  const voice = (await did(o, 'give'))[0] as { kind: string; name: string; code: string };
  expect(voice.kind).toBe('voice');
  expect(voice.name).toMatch(/^Voice message · 0:0[12]$/);
  expect(voice.code).toMatch(/^[12]\.[0-9a-z]{40}\.[A-Za-z0-9+/=]{800,20000}$/);
  // the same sound, come from a friend, plays through
  await o.emit('call', { t: 'msg', conv: ELIF, msg: { id: '20', from: ELIF, at: t0 + 400_000, text: voice.name, gift: voice }, muted: false });
  await page.getByRole('button', { name: /^Play: Voice/ }).click();
  await expect(page.locator('.g-voice.on')).toBeVisible();
  await expect(page.locator('.vbars i.past').first()).toBeAttached();
  await expect(page.locator('.g-voice.on')).toHaveCount(0, { timeout: 6000 });
  await o.emit('call', { t: 'msg', conv: ELIF, msg: { id: '21', from: ELIF, at: t0 + 410_000, text: 'v', gift: { kind: 'voice', name: 'v', code: '3.00.AAAA' } }, muted: false });
  await page.getByRole('button', { name: 'Play: v', exact: true }).click();
  await expect(page.locator('#m-21')).toContainText('Cannot play');

  // a poll
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await page.getByRole('menuitem', { name: /^Poll/ }).click();
  await page.getByLabel('What do you ask?').fill('Ne yiyelim?');
  await page.getByLabel('Answer 1').fill('Pizza');
  await expect(page.getByRole('button', { name: 'Send the poll' })).toBeDisabled();
  await page.getByLabel('Answer 2').fill('Kebap');
  await page.getByLabel('Answer 3').fill('Şiş');
  await expect(page.getByLabel('Answer 4')).toBeVisible();
  expect(await clear(page)).toEqual([]);
  await page.getByRole('button', { name: 'Send the poll' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  const poll = (await did(o, 'give'))[1] as { kind: string; name: string; code: string };
  expect(poll).toMatchObject({ kind: 'poll', name: 'Ne yiyelim?', code: 'Pizza%0AKebap%0A%C5%9Ei%C5%9F' });
  const msg = { id: '22', at: t0 + 420_000, text: poll.name, gift: poll, to: [ELIF], react: { [ELIF]: '②' } };
  await o.emit('call', { t: 'msg', conv: ELIF, msg, muted: false });
  await expect(page.locator('.g-poll .pall')).toHaveText('1 vote');
  await expect(page.locator('#m-22 .did')).toHaveCount(0);
  await page.locator('.pans', { hasText: 'Kebap' }).click();
  expect((await did(o, 'react')).at(-1)).toMatchObject({ id: '22', emoji: '②' });
  await o.emit('call', { t: 'edit', conv: ELIF, msg: { ...msg, react: { [ELIF]: '②', [ME]: '②' } } });
  await expect(page.locator('.pans.on')).toHaveText(/Kebap2/);
  expect(await clear(page)).toEqual([]);

  // pinned
  await page.locator('#m-3').hover();
  await page.locator('#m-3').getByRole('button', { name: 'More', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Pin', exact: true }).click();
  expect((await did(o, 'pin'))[0]).toMatchObject({ conv: ELIF, id: '3', on: true });
  const three = { id: '3', from: ELIF, at: t0 + 180_000, text: 'Akşam konuşalım mı?', pin: true };
  await o.answer('call_do', { ...DO, map: { ...DO.map, pins: [{ ...msg, pin: true }, three] } });
  await o.emit('call', { t: 'edit', conv: ELIF, msg: three });
  await expect(page.locator('.pins')).toContainText('Ne yiyelim?');
  await page.getByRole('button', { name: 'Pinned: 2' }).click();
  expect(await clear(page)).toEqual([]);
  await page.locator('.pins').getByRole('button', { name: /Akşam/ }).first().click();
  await expect(page.locator('#m-3')).toBeInViewport();
});

test('what happens in a call is heard: it opens, somebody comes and goes, the microphone, its end; and it can be silent', async ({ page }) => {
  // (a microphone, which this browser has none of)
  await page.addInitScript(() => { navigator.mediaDevices.getUserMedia = async () => { const c = new AudioContext(); return c.createMediaStreamDestination().stream; }; });
  const call = (more = {}) => ({ id: 'c', conv: ROOM, peers: [] as string[], asked: [ELIF], since: 0, ...more });
  const o = await open(page, 'call', { answers: { call_state: SNAP, call_do: DO, call_media: ['127.0.0.1', 9] }, size: [1180, 760] });
  // (no files here, so each one is handed to Windows by its name)
  const heard = async () => (await o.calls()).filter(c => c.cmd === 'play_cue').map(c => (c.args as { cue: string }).cue);
  const now = async (c: ReturnType<typeof call> | null, more = {}) => { await o.answer('call_state', { ...SNAP, ...more, call: c }); await o.emit('call', { t: 'call', call: c, ringing: null }); };
  await expect(page.locator('.side')).toBeVisible();
  await page.waitForTimeout(200);
  expect(await heard()).toEqual([]);
  await now(call());
  await page.waitForTimeout(400);
  expect(await heard()).toEqual([]);
  await now(call({ peers: [ELIF], since: t0 }));
  await expect.poll(heard).toEqual(['up']);
  await now(call({ peers: [ELIF, CAN], since: t0 }));
  await expect.poll(heard).toEqual(['up', 'join']);
  await now(call({ peers: [ELIF], since: t0 }));
  await expect.poll(heard).toEqual(['up', 'join', 'part']);
  await page.locator('.meb').getByRole('button', { name: 'Turn the microphone off' }).click();
  await expect.poll(async () => (await heard()).at(-1)).toBe('micoff');
  await page.locator('.meb').getByRole('button', { name: 'Silence what you hear' }).click();
  await expect.poll(async () => (await heard()).at(-1)).toBe('deaf');
  await page.locator('.meb').getByRole('button', { name: 'Hear again' }).click();
  await expect.poll(async () => (await heard()).at(-1)).toBe('hear');
  // the last one goes and it is over: one sound
  const n = (await heard()).length;
  await now(call({ since: t0 })); await now(null);
  await expect.poll(async () => (await heard()).slice(n)).toEqual(['over']);
  await page.waitForTimeout(400);
  expect((await heard()).slice(n)).toEqual(['over']);
  // nobody answered
  await now(call({ id: 'd' })); await now(null);
  await expect.poll(async () => (await heard()).at(-1)).toBe('missed');
  // switched off in the settings
  await o.emit('call-setup', 'sound');
  const sw = page.getByRole('switch', { name: 'Short sounds' });
  await expect(sw).toBeChecked();
  // (what was asked for after the last call has come)
  await page.waitForTimeout(250);
  await o.answer('call_state', { ...SNAP, cues: false });
  await sw.click();
  expect((await did(o, 'cues')).at(-1)).toEqual({ do: 'cues', on: false });
  await expect(sw).not.toBeChecked();
  expect(await clear(page)).toEqual([]);
  const m = (await heard()).length;
  await now(call({ id: 'e', peers: [ELIF], since: t0 }), { cues: false }); await now(null, { cues: false });
  await page.waitForTimeout(500);
  expect((await heard()).length).toBe(m);
});

test('the window is arranged while one looks at it, and stays so', async ({ page }) => {
  await open(page, 'call', { answers: { call_state: SNAP, call_do: DO }, size: [1180, 760] });
  await page.locator('.who', { hasText: 'Elif' }).click();
  await page.getByRole('button', { name: 'Customize' }).click();
  const box = page.getByRole('dialog', { name: 'Customize the layout' });
  await box.getByRole('radio', { name: 'Lines' }).click();
  await expect(page.locator('.cw')).toHaveClass(/lines/);
  await box.getByRole('radio', { name: 'Right' }).click();
  await box.getByRole('switch', { name: 'Person' }).click();
  await expect(page.locator('.whos .card')).toHaveCount(0);
  await box.getByRole('button', { name: 'Shortcuts: Move up' }).click();
  expect(await clear(page)).toEqual([]);
  await page.keyboard.press('Escape');
  await expect(box).toHaveCount(0);
  await page.reload();
  await page.locator('.who', { hasText: 'Elif' }).click();
  const x = (s: string) => page.locator(s).evaluate(e => e.getBoundingClientRect().x);
  expect(await x('.side')).toBeGreaterThan(await x('main'));
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem('call.arrange')!))).toMatchObject({ talk: 'line', list: 'right', cards: ['who', 'music', 'tools', 'photos'], off: ['who'] });
  // the edges still go the way they are dragged
  const edge = page.getByRole('separator', { name: 'Width of the list' }), at = (await edge.boundingBox())!;
  await page.mouse.move(at.x + 5, 300); await page.mouse.down(); await page.mouse.move(at.x - 35, 300, { steps: 4 }); await page.mouse.up();
  expect(await page.locator('.side').evaluate(e => Math.round(e.getBoundingClientRect().width))).toBe(308);
});

test('the memory answers a question with who said what and when, and opens the whole conversation there', async ({ page }) => {
  const at = new Date(2026, 11, 29, 15, 2).getTime(), hit = (turn: number, who: string, text: string) => ({ id: '1', turn, at: at + turn * 60_000, title: 'Film gecesi', call: true, who, text });
  const all = { id: '1', at, secs: 1500, title: 'Film gecesi', names: ['Elif', 'Can'], sum: '', no_words: false, call: true, turns: [{ who: 0, from: 0, to: 900, text: 'Salı uyar mı?' }, { who: 1, from: 60_000, to: 61_000, text: 'Cumaya bitiririm.' }] };
  const o = await open(page, 'call', { answers: { call_state: SNAP, call_do: DO, meet_list: [{ id: '1', at, secs: 1500, title: 'Film gecesi', people: 2, first: 'Salı uyar mı?', call: true }], meet_find: { near: true, hits: [hit(0, 'Elif', 'Salı uyar mı?'), hit(1, 'Can', 'Cumaya bitiririm.')] }, meet_get: all, meet_ask: 'Can said on Tuesday at 15:03 that it is done by Friday.' }, size: [1180, 760] });
  await page.getByRole('button', { name: 'Memory' }).first().click();
  await expect(page.locator('.memc')).toContainText('Film gecesi');
  await expect(page.locator('.memc')).toContainText('25 min · 2 people');
  await page.locator('.memq input').fill('what did we say on Tuesday at 4');
  await page.keyboard.press('Enter');
  await expect(page.locator('.memos')).toContainText('Nothing was said at that hour');
  await expect(page.locator('.memos h2')).toHaveText('Tuesday, December 29Film gecesi');
  await expect(page.locator('.memos .sp')).toHaveText([/^Elif.*3:02 PM.*Salı uyar mı\?$/, /^Can.*3:03 PM.*Cumaya bitiririm\.$/]);
  await page.getByRole('button', { name: 'Tell me briefly' }).click();
  await expect(page.locator('.memtell')).toHaveText('Can said on Tuesday at 15:03 that it is done by Friday.');
  await page.screenshot({ path: test.info().outputPath('memory.png') });
  await page.locator('.memos .sp').nth(1).click();
  await expect(page.locator('.memos .sp.on')).toContainText('Cumaya bitiririm.');
  expect((await o.calls()).filter(c => c.cmd === 'meet_ask').map(c => c.args)).toEqual([{ q: 'what did we say on Tuesday at 4' }]);
  expect(await clear(page)).toEqual([]);
});

test('without Luna a question to the memory leads there, and what was kept stays to be read', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: SNAP, call_do: DO, settings_open: null, luna_state: { has: false, maker: false, forever: false, left: 0, tried: false, account: true }, meet_list: [{ id: '1', at: 1767190000000, secs: 60, title: 'Elif', people: 2, first: 'Merhaba', call: true }] }, size: [1180, 760] });
  await page.getByRole('button', { name: 'Memory' }).first().click();
  await expect(page.locator('.memc')).toHaveCount(1);
  await page.locator('.memq input').fill('Elif');
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await o.calls()).filter(c => c.cmd === 'settings_open').map(c => c.args)).toEqual([{ page: 'luna' }]);
});

test('in pieces the window is no window: each part is told to Windows as glass of its own, and it is one whole again when that is chosen', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: SNAP, call_do: DO, call_panes: true, call_media: ['127.0.0.1', 9] }, size: [1180, 760] });
  const root = page.locator('html'), last = async () => ((await o.calls()).filter(c => c.cmd === 'call_panes').map(c => c.args) as { panes: number[][]; ask: boolean }[]).filter(a => !a.ask).at(-1)?.panes;
  await expect(root).toHaveAttribute('data-pieces', 'glass');
  await page.locator('.who', { hasText: 'Elif' }).click();
  // the list, the conversation, the person, and the window's buttons on the corner of the last one
  await expect.poll(async () => (await last())?.length).toBe(4);
  const [list, talk, who, top] = (await last())!;
  expect(list[0]).toBe(14);
  expect(talk[0] - list[0] - list[2]).toBe(14);
  expect(who[0] + who[2]).toBe(1180 - 14);
  expect(top[0] + top[2]).toBeLessThan(who[0] + who[2]);
  // nothing that can be pressed lies under those buttons
  const under = () => page.evaluate(() => { const t = document.querySelector('.tbar')!.getBoundingClientRect(); return [...document.querySelectorAll('.cw button:not(.tpick)')].filter(b => { const r = b.getBoundingClientRect(); return r.width && r.right > t.left && r.left < t.right && r.bottom > t.top && r.top < t.bottom; }).map(b => b.getAttribute('aria-label') || b.textContent); });
  expect(await under()).toEqual([]);
  const call = { id: 'c', conv: ELIF, peers: [ELIF], asked: [], since: Date.now() };
  await o.answer('call_state', { ...SNAP, call });
  await o.emit('call', { t: 'call', call, ringing: null });
  // the faces are no glass: the list, the conversation, the buttons of the call and of the window
  await expect(page.locator('.stage .ctl')).toBeVisible();
  await expect.poll(async () => (await last())?.length).toBe(4);
  expect(await under()).toEqual([]);
  // the call over the whole window, without the conversation: still a way to everything
  await page.locator('.stage').getByRole('button', { name: 'Hide the chat' }).click();
  await expect.poll(async () => (await last())?.length).toBe(3);
  expect(await under()).toEqual([]);
  await page.locator('.stage').getByRole('button', { name: 'Show the chat' }).click();
  // small: one bar
  await page.locator('.stage').getByRole('button', { name: 'Small window, always on top' }).click();
  await page.setViewportSize({ width: 460, height: 116 });
  await expect.poll(last).toEqual([[12, 12, 436, 92, 24]]);
  for (const b of [/^Turn the microphone/, 'Leave the call', 'Back to the full window']) await expect(page.locator('.stage').getByRole('button', { name: b })).toBeInViewport({ ratio: 1 });
  await page.locator('.stage').getByRole('button', { name: 'Back to the full window' }).click();
  await page.setViewportSize({ width: 1180, height: 760 });
  await o.answer('call_state', SNAP);
  await o.emit('call', { t: 'call', call: null, ringing: null });
  await page.getByRole('button', { name: 'Customize' }).click();
  const box = page.getByRole('dialog', { name: 'Customize the layout' });
  await expect(box.getByRole('radio', { name: 'Pieces' })).toBeChecked();
  await box.getByRole('radio', { name: 'Whole' }).click();
  await expect(root).not.toHaveAttribute('data-pieces');
  await expect.poll(last).toEqual([]);
  expect(await clear(page)).toEqual([]);
  await page.reload();
  await expect(page.locator('.side')).toBeVisible();
  await expect(root).not.toHaveAttribute('data-pieces');
});

test('a call goes on, heard and in sight, while another conversation is open; and in a small window of its own', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: { ...SNAP, call: { id: 'c', conv: ELIF, peers: [ELIF], asked: [], since: Date.now() } }, call_do: DO, call_media: ['127.0.0.1', 9] }, size: [1180, 760] });
  // the call and the chat are both there
  await expect(page.locator('.stage')).toBeVisible();
  await expect(page.locator('.composer textarea')).toBeVisible();
  await page.evaluate(() => document.querySelectorAll('audio').forEach(a => { (a as unknown as { same: boolean }).same = true; }));
  await page.locator('.who', { hasText: 'Can' }).click();
  await expect(page.locator('.stage.mini')).toBeVisible();
  await page.waitForTimeout(400); // it has come to rest
  // the very same sound: nothing of it was put away and begun anew
  expect(await page.locator('audio').evaluateAll(l => l.map(a => (a as unknown as { same?: boolean }).same))).toEqual([true, true]);
  const box = () => page.locator('.stage').evaluate(e => { const r = e.getBoundingClientRect(); return { x: Math.round(r.x), y: Math.floor(r.y), w: Math.round(r.width) }; });
  const was = await box();
  await page.mouse.move(was.x + 60, was.y + 18); await page.mouse.down(); await page.mouse.move(was.x - 40, was.y + 118, { steps: 5 }); await page.mouse.up();
  const now = await box();
  expect([now.w, now.x]).toEqual([was.w, was.x - 100]);
  expect(Math.abs(now.y - was.y - 100)).toBeLessThan(2);
  await page.locator('.stgrow').press('ArrowLeft');
  expect((await box()).w).toBe(was.w + 24);
  await page.locator('.stage').getByRole('button', { name: 'Show the call' }).click();
  await expect(page.locator('.ttl2')).toContainText('Elif');
  await expect(page.locator('.stage.mini')).toHaveCount(0);
  await page.locator('.stage').getByRole('button', { name: 'Small window, always on top' }).click();
  await expect(page.locator('.side')).toBeHidden();
  await expect(page.locator('.tbar')).toBeHidden();
  await page.setViewportSize({ width: 420, height: 280 });
  expect(await clear(page)).toEqual([]);
  await expect(page.locator('.cbtn.leave')).toBeInViewport({ ratio: 1 });
  await page.locator('.stage').getByRole('button', { name: 'Back to the full window' }).click();
  await page.setViewportSize({ width: 1180, height: 760 });
  await expect(page.locator('.side')).toBeVisible();
  expect((await o.calls()).filter(c => c.cmd === 'call_small').map(c => c.args)).toEqual([{ on: true, bar: false }, { on: false, bar: false }]);
  // over, it is gone, and the window is whole again
  await page.locator('.stage').getByRole('button', { name: 'Small window, always on top' }).click();
  await o.answer('call_state', SNAP);
  await o.emit('call', { t: 'call', call: null, ringing: null });
  await expect(page.locator('.stage')).toHaveCount(0);
  await expect(page.locator('.side')).toBeVisible();
});

test('one’s own shared screen is shown slowly, and stands still while another window is in front: a game beside it keeps its speed', async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as unknown as { __front: boolean; __gave: MediaStreamTrack; __slow: (number | undefined)[] };
    w.__front = true; w.__slow = [];
    document.hasFocus = () => w.__front;
    const clone = MediaStreamTrack.prototype.clone;
    MediaStreamTrack.prototype.clone = function () { const t = clone.call(this), set = t.applyConstraints.bind(t); t.applyConstraints = c => { w.__slow.push((c?.frameRate as ConstrainDoubleRange)?.max); return set(c); }; return t; };
    navigator.mediaDevices.getDisplayMedia = async () => {
      const c = document.createElement('canvas'), x = c.getContext('2d')!; c.width = 640; c.height = 360;
      setInterval(() => { x.fillStyle = `hsl(${performance.now() / 10 % 360} 60% 50%)`; x.fillRect(0, 0, 640, 360); }, 16);
      const s = c.captureStream(60); w.__gave = s.getVideoTracks()[0]; return s;
    };
  });
  await open(page, 'call', { answers: { call_state: { ...SNAP, call: { id: 'c', conv: ELIF, peers: [ELIF], asked: [], since: Date.now() } }, call_do: DO, call_media: ['127.0.0.1', 9] }, size: [1180, 760] });
  await page.locator('.stage').getByRole('button', { name: 'Share your screen' }).click();
  const v = page.locator('.scr video');
  await expect.poll(() => v.evaluate(e => (e as HTMLVideoElement).videoWidth)).toBe(640);
  const still = () => v.evaluate(e => (e as HTMLVideoElement).paused);
  await expect.poll(still).toBe(false);
  expect(await page.evaluate(() => (window as unknown as { __slow: number[] }).__slow)).toEqual([10]);
  const front = (yes: boolean) => page.evaluate(yes => { (window as unknown as { __front: boolean }).__front = yes; window.dispatchEvent(new Event(yes ? 'focus' : 'blur')); }, yes);
  await front(false);
  await expect.poll(still).toBe(true);
  // what the others get goes on
  expect(await page.evaluate(() => (window as unknown as { __gave: MediaStreamTrack }).__gave.readyState)).toBe('live');
  await front(true);
  await expect.poll(still).toBe(false);
});
