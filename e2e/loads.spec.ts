// Downloads and friends' files in the notch, in one list (src/notch/loads.tsx).
import { expect, open, test } from './tauri';

const row = (o: Record<string, unknown>) => ({ kind: 'get', name: 'x', total: 100, done: 0, speed: 0, state: 'active', path: null, ...o });
const LIST = [
  row({ id: 'g3', name: 'ubuntu-26.04.iso', total: 5e9, done: 5e9, state: 'complete', path: 'C:\\D\\ubuntu-26.04.iso' }),
  row({ id: 'g1', name: 'MoonBrowser_1.4.2_x64-setup.exe', total: 120e6, done: 54e6, speed: 11e6 }),
  row({ id: 'g2', name: 'arsiv.zip', total: 9e6, done: 3e6, state: 'paused' }),
  row({ kind: 'call', id: 'c1', conv: 'elif', name: 'tatil videosu.mp4', total: 640e6, done: 210e6, who: 'Elif', out: false, danger: false }),
  row({ kind: 'call', id: 'c2', conv: 'can', name: 'notlar.pdf', total: 2.4e6, state: 'offered', who: 'Can', out: false, danger: false }),
  row({ kind: 'call', id: 'c3', conv: 'can', name: 'oyun.exe', total: 80e6, state: 'offered', who: 'Can', out: false, danger: true }),
];

test('downloads and files from friends stand in one list, with the same buttons', async ({ page }) => {
  const o = await open(page, 'notch', { answers: { loads_list: { get: 'on', list: LIST } }, size: [1160, 520] });
  await o.emit('notch-hover', true);
  await page.locator('.pager').getByRole('button', { name: 'Downloads' }).click();
  const list = page.locator('.loadl');
  await expect(list.getByRole('listitem')).toHaveCount(6);
  const at = (name: string) => list.getByRole('listitem').filter({ hasText: name });
  await expect(list.getByRole('listitem').first()).toContainText('MoonBrowser');
  await expect(at('MoonBrowser')).toContainText('54 MB of 120 MB');
  await expect(at('tatil')).toContainText('Elif');
  await page.waitForTimeout(500);
  await page.screenshot({ path: test.info().outputPath('loads.png') });
  // what is here is dragged out; what is not yet, is not
  for (const n of ['ubuntu', 'arsiv']) { await at(n).scrollIntoViewIfNeeded(); const b = (await at(n).boundingBox())!; await page.mouse.move(b.x + 60, b.y + 12); await page.mouse.down(); await page.mouse.move(b.x + 90, b.y + 30, { steps: 4 }); await page.mouse.up(); }
  expect((await o.calls()).filter(c => c.cmd === 'shelf_drag').map(c => c.args)).toEqual([{ paths: ['C:\\D\\ubuntu-26.04.iso'] }]);
  const did = async () => (await o.calls()).filter(c => c.cmd === 'loads_do').map(c => c.args);
  await at('MoonBrowser').getByRole('button', { name: 'Pause' }).click();
  await at('tatil').getByRole('button', { name: 'Pause' }).click();
  await at('arsiv').getByRole('button', { name: 'Resume' }).click();
  expect(await did()).toEqual([{ kind: 'get', id: 'g1', what: 'pause' }, { kind: 'call', id: 'c1', what: 'pause' }, { kind: 'get', id: 'g2', what: 'resume' }]);
  // a harmless file is taken with a press, one that can run only by holding on
  await at('notlar').getByRole('button', { name: 'Accept' }).click();
  await expect.poll(async () => (await o.calls()).filter(c => c.cmd === 'call_do').map(c => (c.args as { what: unknown }).what)).toContainEqual({ do: 'take', conv: 'can', id: 'c2' });
  await expect(at('oyun').getByRole('button', { name: 'Hold to accept' })).toBeVisible();
  // a link put in goes to MoonGet; what is wrong with it is said there
  await o.answer('loads_add', { __err: 'This is not a link that can be downloaded.' });
  await page.getByPlaceholder(/Paste a download/).fill('abc');
  await page.getByPlaceholder(/Paste a download/).press('Enter');
  await expect(page.locator('.loadp [role=alert]')).toContainText('not a link');
  await o.answer('loads_add', null);
  await page.getByPlaceholder(/Paste a download/).fill('https://a.example/x.zip');
  await page.getByPlaceholder(/Paste a download/).press('Enter');
  await expect(page.getByPlaceholder(/Paste a download/)).toHaveValue('');
});

test('without MoonGet it says where to get it, and files from friends are still there', async ({ page }) => {
  const o = await open(page, 'notch', { lang: 'tr', answers: { loads_list: { get: 'none', list: LIST.filter(l => l.kind === 'call') } }, size: [1160, 520] });
  await o.emit('notch-hover', true);
  await page.locator('.pager').getByRole('button', { name: 'İndirmeler' }).click();
  await expect(page.locator('.loadl').getByRole('listitem')).toHaveCount(3);
  await expect(page.locator('.loadp')).toContainText('MoonGet gerekiyor');
});
