import { test, expect, open } from './tauri';

const SIZE: [number, number] = [750, 474];

// Hesap sayfası, the graph, the open app's buttons, and a place on the screen that is watched.
test('the calculation page works out what is typed and keeps it', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE });
  const up = () => expect(async () => { await w.emit('launcher-open', 'sheet'); await expect(page.locator('.sheet'), { timeout: 300 }).toBeVisible(); }).toPass();
  await up();
  await page.getByRole('textbox', { name: 'Calculations' }).fill('rent = $1200\nfood: $350\ntotal\n\nwords only\nrent / 2');
  await expect(page.locator('.shout button')).toHaveText(['$1,200', '$350', '$1,550', '$600']);
  // a result stands on the line it belongs to
  const last = await page.locator('.shout button').last().boundingBox(), box = await page.locator('.shpage textarea').boundingBox();
  expect(Math.round((last!.y - box!.y - 12) / 28)).toBe(5);
  await page.getByRole('button', { name: 'Clear' }).click();
  await expect(page.locator('.shout button')).toHaveCount(0);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(page.locator('.shout button')).toHaveCount(4);
  await page.getByRole('textbox', { name: 'Calculations' }).press('Escape');
  await expect(page.locator('.sheet')).toHaveCount(0);
  await up();
  await expect(page.locator('.shout button')).toHaveCount(4);
});

test('a function typed into the bar is drawn beside it', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  await page.locator('.sbar input').fill('y = x^2 - 4');
  const g = page.getByRole('img', { name: 'y = x^2 - 4' });
  await expect(g.locator('path')).toHaveAttribute('d', /^M0\.0 .*L300\.0 /);
  const before = await g.locator('text').allTextContents();
  await g.hover();
  await expect(g.locator('text.at')).toBeVisible();
  await page.mouse.wheel(0, -400);
  await expect.poll(async () => (await g.locator('text:not(.at)').allTextContents()).join()).not.toBe(before.join());
  await page.locator('.sbar input').fill('y = hello');
  await expect(g).toHaveCount(0);
});

test('a button of the app in front is found and pressed', async ({ page }) => {
  const items = [
    { id: 'm:10', name: 'Save', path: 'File', keys: 'Ctrl+S', kind: 'menu' }, { id: 'm:12', name: 'Save As…', path: 'File', keys: '', kind: 'menu' },
    { id: 'u:tab:0:Insert', name: 'Insert', path: '', keys: '', kind: 'tab' },
  ];
  const w = await open(page, 'launcher', { size: SIZE, answers: { controls_list: { app: 'Notepad', items }, controls_press: null } });
  await expect(async () => { await w.emit('launcher-open', 'controls'); await expect(page.locator('.controls'), { timeout: 300 }).toBeVisible(); }).toPass();
  await expect(page.locator('.controls .chip')).toHaveText('Notepad');
  await expect(page.getByRole('option')).toHaveCount(3);
  await page.locator('.controls input').fill('file save');
  await expect(page.getByRole('option')).toHaveCount(2);
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'controls_press').map(c => c.args)).toEqual([{ id: 'm:12' }]);
});

test('a word is waited for on the screen', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { snap_start: null } });
  await page.locator('.sbar input').fill('watch for Build finished');
  await page.getByRole('option', { name: /Tell Me When the Screen Says/ }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'snap_start').map(c => c.args)).toEqual([{ cmd: 'snap:watch:Build finished' }]);
});

test('Downloads is shown in order first, put away with one press and brought back with another', async ({ page }) => {
  const groups = [{ id: 'pictures', name: 'Pictures', files: ['a.png', 'b.jpg', 'c.webp', 'd.gif'], size: 5_400_000 }, { id: 'programs', name: 'Programs', files: ['setup.exe'], size: 900 }];
  const w = await open(page, 'launcher', { size: SIZE, answers: { tidy_look: groups, tidy_do: [4, 0, 7], tidy_back: 'Everything is back where it was.' } });
  await expect(async () => { await w.emit('launcher-open', 'tidy'); await expect(page.locator('.tidy'), { timeout: 300 }).toBeVisible(); }).toPass();
  await expect(page.getByRole('checkbox', { name: /Pictures/ })).toContainText('a.png, b.jpg, c.webp and 1 more');
  await page.getByRole('checkbox', { name: /Programs/ }).click();
  await w.answer('tidy_look', []);
  await page.getByRole('button', { name: 'Put 4 Files Away' }).click();
  await expect(page.locator('.tddid')).toContainText('4 files put away.');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(page.locator('.tddid')).toContainText('back where it was');
  const calls = (await w.calls()).filter(c => c.cmd === 'tidy_do' || c.cmd === 'tidy_back').map(c => c.args);
  expect(calls).toEqual([{ only: ['pictures'] }, { task: 7 }]);
});
