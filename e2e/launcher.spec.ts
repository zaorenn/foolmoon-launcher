import { test, expect, open, SETTINGS } from './tauri';
import { CAN, DO, ELIF, ROOM, SNAP } from './callers';

const SIZE: [number, number] = [750, 474];

test('running timers lead the list: a long one in hours, an alarm by when it rings', async ({ page }) => {
  // the next 7:00, always within a day (tomorrow's is more than a day off before 7 in the morning)
  const at = new Date();
  at.setHours(7, 0, 0, 0);
  if (at.getTime() <= Date.now()) at.setDate(at.getDate() + 1);
  const timers = [
    { id: 1, label: 'Bread', ends: Date.now() + 5_400_000, secs: 5_400 },
    { id: 2, label: 'Wake up', ends: at.getTime(), secs: Math.round((at.getTime() - Date.now()) / 1000), alarm: true },
  ];
  await open(page, 'launcher', { size: SIZE, answers: { timers_list: timers } });
  await expect(page.locator('.row', { hasText: 'Bread' })).toContainText(/1:(30:00|29:[0-5]\d) left/);
  await expect(page.locator('.row', { hasText: 'Wake up' })).toContainText('Rings at 7:00 AM');
});

test('an alarm days away says the day it rings on', async ({ page }) => {
  const at = new Date();
  at.setDate(at.getDate() + 3);
  at.setHours(9, 0, 0, 0);
  const timers = [{ id: 3, label: 'Dentist', ends: at.getTime(), secs: Math.round((at.getTime() - Date.now()) / 1000), alarm: true }];
  await open(page, 'launcher', { size: SIZE, answers: { timers_list: timers } });
  await expect(page.locator('.row', { hasText: 'Dentist' })).toContainText('Rings ' + at.toLocaleDateString('en-US', { weekday: 'short' }) + ' 9:00 AM');
});

test('copying a quick link copies the address opening it would go to', async ({ page }) => {
  const links_list = [{ id: 'g', name: 'Google', keyword: 'g', url: 'https://www.google.com/search?q={query}&oq={query}', uses: 0 }];
  const filled = 'https://www.google.com/search?q=cay+simit&oq=cay+simit';
  const w = await open(page, 'launcher', { size: SIZE, answers: { links_list, link_url: filled } });
  const q = page.locator('.sbar input');
  await q.fill('g cay simit');
  await expect(page.locator('.row.s')).toContainText('Google');
  await q.press('Control+Shift+C');
  await expect.poll(async () => (await w.calls()).find(c => c.cmd === 'clip_set')?.args).toEqual({ text: filled });
  expect((await w.calls()).find(c => c.cmd === 'link_url')?.args).toEqual({ id: 'g', query: 'cay simit' });
});

test('on a Turkish Windows an app is found by its English or file name too', async ({ page }) => {
  const apps_list = [
    { name: 'Hesap Makinesi', id: 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App', uses: 0 },
    { name: 'Not Defteri', id: 'Microsoft.WindowsNotepad_8wekyb3d8bbwe!App', uses: 0 },
    { name: 'Görev Yöneticisi', id: '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\taskmgr.exe', uses: 0 },
  ];
  await open(page, 'launcher', { size: SIZE, answers: { apps_list } });
  const q = page.locator('.sbar input');
  for (const [typed, app] of [['calc', 'Hesap Makinesi'], ['notepad', 'Not Defteri'], ['taskmgr', 'Görev Yöneticisi'], ['hesap', 'Hesap Makinesi']]) {
    await q.fill(typed);
    await expect(page.locator('.row').first()).toContainText(app);
  }
  // a letter run inside the English name is not enough
  await q.fill('ulator');
  await expect(page.locator('.row', { hasText: 'Hesap Makinesi' })).toHaveCount(0);
});

test('on an English Windows its own apps are found by their Turkish names too', async ({ page }) => {
  const apps_list = [{ name: 'Calculator', id: 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App', uses: 0 }, { name: 'Task Manager', id: '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\taskmgr.exe', uses: 0 }];
  await open(page, 'launcher', { size: SIZE, answers: { apps_list } });
  const q = page.locator('.sbar input');
  await q.fill('hesap');
  await expect(page.locator('.row').first()).toContainText('Calculator');
  await q.fill('görev yön');
  await expect(page.locator('.row').first()).toContainText('Task Manager');
});

test('the search is ready to type in and a sum answers at once', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  const q = page.locator('.sbar input');
  await expect(q).toBeFocused();
  await q.fill('2+2');
  await expect(page.locator('.calc')).toContainText('4');
});

test('the keys an input method uses while it puts a word together do not move or run the list', async ({ page }) => {
  const apps_list = [{ name: 'Spotify', id: 'spotify', uses: 0 }, { name: 'Steam', id: 'steam', uses: 0 }];
  const w = await open(page, 'launcher', { size: SIZE, answers: { apps_list } });
  const q = page.locator('.sbar input');
  await q.fill('s');
  const first = page.locator('.row.s');
  await expect(first).toContainText('Spotify');
  await q.dispatchEvent('keydown', { key: 'ArrowDown', code: 'ArrowDown', isComposing: true, bubbles: true });
  await q.dispatchEvent('keydown', { key: 'Enter', code: 'Enter', isComposing: true, bubbles: true });
  await page.waitForTimeout(200);
  await expect(first).toContainText('Spotify');
  expect((await w.calls()).filter(c => c.cmd === 'app_launch')).toHaveLength(0);
  await q.press('Enter');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'app_launch').length).toBe(1);
});

test('an app is found by words out of order, by initials, and with a letter left out', async ({ page }) => {
  const apps_list = [{ name: 'Visual Studio Code', id: 'code', uses: 0 }, { name: 'Spotify', id: 'spotify', uses: 0 }, { name: 'Google Chrome', id: 'chrome', uses: 0 }, { name: 'Calculator', id: 'calc', uses: 0 }];
  await open(page, 'launcher', { size: SIZE, answers: { apps_list } });
  const q = page.locator('.sbar input'), first = page.locator('.row').first();
  await q.fill('vs code');
  await expect(first.locator('> b')).toHaveText('Visual Studio Code');
  await expect(first.locator('> b mark')).toHaveText(['V', 'S', 'Code']);
  await q.fill('studio code');
  await expect(first.locator('> b')).toHaveText('Visual Studio Code');
  await q.fill('spotfy');
  await expect(first.locator('> b')).toHaveText('Spotify');
  await expect(first.locator('> b mark')).toHaveText(['Spot', 'fy']);
  await q.fill('chrme');
  await expect(first.locator('> b')).toHaveText('Google Chrome');
  // three letters are too few to guess at
  await q.fill('crm');
  await expect(page.locator('.row > b', { hasText: 'Google Chrome' })).toHaveCount(0);
});

test('a slip of the fingers still finds the app, and only when nothing is spelt that way', async ({ page }) => {
  const apps_list = [{ name: 'Core Temp', id: 'core', uses: 0 }, { name: 'Visual Studio Code', id: 'code', uses: 0 }, { name: 'Discord', id: 'discord', uses: 0 }, { name: 'PowerPoint', id: 'ppt', uses: 0 }];
  await open(page, 'launcher', { size: SIZE, answers: { apps_list } });
  const q = page.locator('.sbar input'), first = page.locator('.row').first();
  for (const typed of ['dsicord', 'diiscord', 'dicsord', 'discrod']) {
    await q.fill(typed);
    await expect(first.locator('> b')).toHaveText('Discord');
  }
  // the capital inside a word starts a word too
  await q.fill('pp');
  await expect(first.locator('> b')).toHaveText('PowerPoint');
  // "code" is a letter away from Core, which stays out while Code is there
  await q.fill('code');
  await expect(first.locator('> b')).toHaveText('Visual Studio Code');
  await expect(page.locator('.row > b', { hasText: 'Core Temp' })).toHaveCount(0);
});

test('the launcher learns from every way of opening something, and from nothing else', async ({ page }) => {
  const apps_list = [{ name: 'Spotify', id: 'spotify', uses: 0 }, { name: 'Steam', id: 'steam', uses: 0 }];
  const links_list = [{ id: 'google', name: 'Google', keyword: 'g', url: 'https://www.google.com/search?q={query}', uses: 0 }];
  const w = await open(page, 'launcher', { size: SIZE, answers: { apps_list, links_list, timers_list: [{ id: 7, label: 'Tea', ends: Date.now() + 300_000, secs: 300 }] } });
  const q = page.locator('.sbar input');
  const learned = () => w.calls().then(c => c.filter(x => x.cmd === 'habits_record').map(x => { const a = x.args as { query: string; key: string }; return a.query + '>' + a.key; }));
  const row = page.locator('.row', { hasText: 'Spotify' });
  // Enter, a click, Alt+1, the button at the bottom, Ctrl+K, and as administrator
  await q.fill('spo');
  await expect(row).toBeVisible();
  await q.press('Enter');
  await expect.poll(learned).toEqual(['spo>aspotify']);
  await row.click();
  await expect.poll(async () => (await learned()).length).toBe(2);
  await q.press('Alt+1');
  await expect.poll(async () => (await learned()).length).toBe(3);
  await page.locator('.foot .pa').first().click();
  await expect.poll(async () => (await learned()).length).toBe(4);
  await q.press('Control+k');
  await page.locator('.mrow', { hasText: 'Open App' }).click();
  await expect.poll(async () => (await learned()).length).toBe(5);
  await q.press('Control+Shift+Enter');
  await expect.poll(async () => (await learned()).length).toBe(6);
  expect(new Set(await learned())).toEqual(new Set(['spo>aspotify']));
  expect((await w.calls()).filter(c => c.cmd === 'app_launch')).toHaveLength(6);
  // marking a favourite, a web search for the words typed and a timer teach nothing
  await q.press('Control+Shift+F');
  await q.fill('something nobody has installed');
  await page.locator('.row', { hasText: 'Google Search' }).first().click();
  await q.fill('tea');
  await page.locator('.row', { hasText: 'Tea' }).first().click();
  await page.waitForTimeout(150);
  expect(await learned()).toHaveLength(6);
});

test('what was learned puts an app first, also for a Turkish word typed with its marks', async ({ page }) => {
  const apps_list = [{ name: 'Çevre Ayarı', id: 'cevre', uses: 0 }, { name: 'Çekirdek', id: 'cekirdek', uses: 0 }, { name: 'Notlar', id: 'notlar', uses: 0 }];
  await open(page, 'launcher', { size: SIZE, answers: { apps_list, habits_snapshot: { boosts: { acekirdek: 1.2 }, queries: { cay: [['anotlar', 3.1]] } } } });
  const q = page.locator('.sbar input'), first = page.locator('.row').first();
  await q.fill('çe');
  await expect(first).toContainText('Çekirdek');
  // the word this person types for it, though its name says nothing like it
  await q.fill('çay');
  await expect(first).toContainText('Notlar');
});

test('a launcher just opened starts below its timers, and cancelling one asks once more', async ({ page }) => {
  const apps_list = [{ name: 'Spotify', id: 'spotify', uses: 4 }];
  const w = await open(page, 'launcher', { size: SIZE, answers: { apps_list, timers_list: [{ id: 7, label: 'Tea', ends: Date.now() + 300_000, secs: 300 }] } });
  await expect(page.locator('.row').first()).toContainText('Tea');
  await expect(page.locator('.row.s')).toContainText('Spotify');
  const cancelled = () => w.calls().then(c => c.filter(x => x.cmd === 'timer_cancel').length);
  // the first arrow shows the list, the next one moves in it
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowUp');
  await expect(page.locator('.row.s')).toContainText('Tea');
  await page.keyboard.press('Enter');
  await expect(page.locator('.toast')).toHaveText('Press again to cancel');
  expect(await cancelled()).toBe(0);
  await page.keyboard.press('Enter');
  await expect.poll(cancelled).toBe(1);
});

test('the preview beside the list opens only for files', async ({ page }) => {
  const hits = [{ path: 'C:\\Users\\me\\focus plan.md', name: 'focus plan.md', dir: false, mtime: 1764590400, size: 2048 }];
  const w = await open(page, 'launcher', { size: SIZE, answers: { files_search: hits, file_preview: { kind: 'text', text: '# Plan' }, files_status: { ready: true, count: 5, everything: true } } });
  const asked = () => w.calls().then(c => c.filter(x => x.cmd === 'file_preview').map(x => (x.args as { path: string }).path));
  const q = page.locator('.sbar input');
  // the first row is a focus session, whose key starts with an f as a file's does
  await q.fill('focus');
  await expect(page.locator('.row.s')).toContainText('25');
  await expect(page.locator('.row', { hasText: 'focus plan.md' })).toBeVisible();
  await page.waitForTimeout(120);
  expect(await asked()).toEqual([]);
  while (!(await page.locator('.row.s').textContent())!.includes('focus plan.md')) await page.keyboard.press('ArrowDown');
  await expect(page.locator('.fm-pv-pane pre')).toHaveText('# Plan');
  expect(await asked()).toEqual([hits[0].path]);
});

test('a timer typed in words offers to start it', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  await page.locator('.sbar input').fill('timer 10m tea');
  await expect(page.locator('.row').first()).toContainText('Start 10 min Timer: tea');
});

test('the short way of writing a length of time is a timer too, a lone "25m" is not', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE, lang: 'tr' });
  const q = page.locator('.sbar input');
  await q.fill('2h30m');
  await expect(page.locator('.row').first()).toContainText('Zamanlayıcı başlat: 2 sa 30 dk');
  await q.fill('4m30s çay');
  await expect(page.locator('.row').first()).toContainText('Zamanlayıcı başlat: 4 dk 30 sn · çay');
  await q.fill('25m');
  await expect(page.locator('.row', { hasText: 'Zamanlayıcı başlat' })).toHaveCount(0);
  // a clock-style length: minutes and seconds, or hours, minutes and seconds
  await q.fill('zamanlayıcı 1:30:00 film');
  await expect(page.locator('.row').first()).toContainText('Zamanlayıcı başlat: 1 sa 30 dk · film');
  await q.fill('zamanlayıcı 1:30');
  await expect(page.locator('.row').first()).toContainText('Zamanlayıcı başlat: 1 dk 30 sn');
});

test('a conversion names both units, and a long answer shows whole', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  const q = page.locator('.sbar input');
  await q.fill('5 km to mi');
  await expect(page.locator('.calc span')).toHaveText(['Kilometres', 'Miles']);
  await q.fill('uuid');
  const right = page.locator('.calc > div').last().locator('strong');
  await expect(right).toHaveText(/^[0-9a-f-]{36}$/);
  expect(await right.evaluate(e => e.scrollWidth <= e.clientWidth)).toBe(true);
});

test('? opens the cheat sheet, Escape comes back, F1 opens it again', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  const q = page.locator('.sbar input');
  await q.fill('?');
  const help = page.locator('.lch.help');
  await expect(help).toBeVisible();
  await expect(help.locator('.sec')).toHaveText(['Launcher', 'Things to type', 'By voice', 'MoonAgent', 'Notch and more']);
  await expect(help.locator('.sbar input')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(help).toHaveCount(0);
  await expect(q).toHaveValue('');
  await page.keyboard.press('F1');
  await expect(help).toBeVisible();
});

test('with the keyboard hook off the cheat sheet says how to turn it back on, not to press Win', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE, answers: { settings_get: { ...SETTINGS, hook_off: true } } });
  await page.keyboard.press('F1');
  const help = page.locator('.lch.help');
  await expect(help.locator('.hrow').first()).toContainText('The Windows key and talk keys are switched off');
  await expect(help.locator('.hrow').first().locator('.kb')).toHaveText(['Ctrl', 'Alt', 'Shift', 'F12']);
  // the held keys are gone from the voice section; the wake word (and Moon Live by it), which
  // need no hook, stay
  await expect(help.locator('section', { hasText: 'By voice' }).locator('.hrow')).toHaveCount(2);
  await expect(help.locator('.hrow', { hasText: 'F12' })).toHaveCount(1);
});

test('the cheat sheet narrows as you type, and an example goes into the search', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  await page.keyboard.press('F1');
  const help = page.locator('.lch.help');
  await help.locator('.sbar input').fill('calculator');
  await expect(help.locator('.hrow')).toHaveCount(1);
  await help.locator('.htype').click();
  await expect(help).toHaveCount(0);
  await expect(page.locator('.sbar input')).toHaveValue('150+20%');
  await expect(page.locator('.calc')).toContainText('180');
});

test('the cheat sheet in Turkish shows the Turkish words and the right key names', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE, lang: 'tr' });
  await page.keyboard.press('F1');
  const help = page.locator('.lch.help');
  await expect(help.locator('.chip')).toHaveText('Kısayollar ve ipuçları');
  await expect(help.locator('.sec').nth(1)).toHaveText('Yazabileceklerin');
  await expect(help.locator('.htype', { hasText: 'düzelt' })).toHaveCount(1);
  await expect(help).toContainText('Sağ Alt basılı');
});

test('an empty cheat sheet search says so', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  await page.keyboard.press('F1');
  await page.locator('.lch.help .sbar input').fill('zzzz');
  await expect(page.locator('.hnone')).toBeVisible();
});

test('every command can be found by its name, also the ones with no shortcut of their own', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  const q = page.locator('.sbar input');
  for (const name of ['Create Quicklink', 'Search Snippets', 'Create Snippet', 'Lock Screen']) {
    await q.fill(name.toLowerCase());
    await expect(page.locator('.row').first()).toContainText(name);
  }
});

test('the emoji list leaves out what this PC cannot draw', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  await page.locator('.sbar input').fill('emoji pickle');
  // the new pickle (U+1FADD) has no picture in Windows' font yet; the cucumber, tagged pickle, has
  await expect(page.locator('.row').first()).toContainText('🥒');
  await expect(page.locator('.row', { hasText: '\u{1FADD}' })).toHaveCount(0);
  await page.locator('.sbar input').fill('emoji heart');
  await expect(page.locator('.row').first()).toContainText('❤');
});

test('an emoji search that finds nothing says so in the middle, naming the word', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE });
  await expect(async () => { await w.emit('launcher-open', 'emoji'); await expect(page.locator('.chip')).toHaveText('Emoji', { timeout: 300 }); }).toPass();
  await page.locator('.sbar input').fill('zzzz');
  const empty = page.locator('.empty');
  await expect(empty).toHaveText('No emoji for “zzzz”. Try another word, in English or Turkish.');
  // across the whole list, not squeezed into the first cell of the grid
  const [box, list] = [await empty.boundingBox(), await page.locator('.list').boundingBox()];
  expect(box!.width).toBeGreaterThan(list!.width * 0.9);
});

test('Alt+Space finds files as they are typed: the best five, all of them in Files, and one opened with a click', async ({ page }) => {
  const hits = ['budget 2026.xlsx', 'budget notes.docx', 'budget old.xlsx', 'budget 2025.xlsx', 'budget 2024.xlsx', 'budget draft.pdf'].map((name, i) => ({ path: 'C:\\Users\\me\\Documents\\' + name, name, dir: false, mtime: 1764590400 - i, size: 20480 }));
  const w = await open(page, 'launcher', { size: SIZE, answers: { files_search: hits, files_status: { ready: true, count: 52310, everything: true } } });
  const q = page.locator('.sbar input');
  const asked = () => w.calls().then(c => c.filter(x => x.cmd === 'files_search').map(x => (x.args as { query: string }).query));
  // two letters are too few to look for files
  await q.fill('bu');
  await expect(page.locator('.row', { hasText: 'budget 2026.xlsx' })).toHaveCount(0);
  await q.fill('budget');
  const first = page.locator('.row', { hasText: 'budget 2026.xlsx' });
  await expect(first).toContainText('~\\Documents');
  await expect(page.locator('.row', { hasText: 'budget draft.pdf' })).toHaveCount(0);
  expect(await asked()).toEqual(['budget']);
  // the rest are a row away, in the Files view with the same words
  await page.locator('.row', { hasText: 'All files for “budget”' }).click();
  await expect(page.locator('.chip')).toHaveText('Search Files');
  await expect(q).toHaveValue('budget');
  await expect(page.locator('.row')).toHaveCount(6);
  // back in the list, a click opens the file
  await page.getByRole('button', { name: 'Back' }).click();
  await expect(page.locator('.chip')).toHaveCount(0);
  await q.fill('budget');
  await page.locator('.row', { hasText: 'budget notes.docx' }).click();
  await expect.poll(() => w.calls().then(c => c.find(x => x.cmd === 'open_target')?.args)).toEqual({ target: 'C:\\Users\\me\\Documents\\budget notes.docx' });
});

test('files that say the words inside come under those named so, with the passage that says them', async ({ page }) => {
  const named = { path: 'C:\\Users\\me\\Documents\\budget 2026.xlsx', name: 'budget 2026.xlsx', dir: false, mtime: 1764590400, size: 30720 };
  const said = { path: 'C:\\Users\\me\\Documents\\notes-final-2.docx', name: 'notes-final-2.docx', mtime: 1764590400, size: 20480, before: 'The February ', match: 'budget', after: ' report: rent, power and the Internet bills…' };
  const w = await open(page, 'launcher', { size: SIZE, answers: { files_status: { ready: true, count: 3, everything: true }, files_search: [named], files_inside: [said, { ...named, before: '', match: 'Budget', after: '' }] } });
  await expect(async () => { await w.emit('launcher-open', 'files'); await expect(page.locator('.chip')).toHaveText('Search Files', { timeout: 300 }); }).toPass();
  await page.locator('.sbar input').fill('budget');
  await expect(page.locator('.sec')).toHaveText(['By name', 'Says it inside']);
  // a file named so is not offered twice
  await expect(page.locator('.row')).toHaveCount(2);
  await expect(page.locator('.row').nth(1)).toContainText('notes-final-2.docx');
  await expect(page.locator('.row').nth(1).locator('i')).toContainText('budget report: rent, power');
  await page.locator('.row').nth(1).hover();
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('.detail .said mark')).toHaveText('budget');
  await expect(page.locator('.detail .said')).toContainText('The February budget report');
  await page.waitForTimeout(700);
  await page.screenshot({ path: 'test-results/files-inside.png' });
  await page.keyboard.press('Enter');
  await expect.poll(() => w.calls().then(c => c.find(x => x.cmd === 'open_target')?.args)).toEqual({ target: said.path });
  // a search of fewer than three letters is not asked inside
  await page.locator('.sbar input').fill('bu');
  await page.waitForTimeout(300);
  expect((await w.calls()).filter(c => c.cmd === 'files_inside').map(c => (c.args as { query: string }).query)).not.toContain('bu');
});

test('a picture is found from the first list by the words seen in it', async ({ page }) => {
  const seen = { path: 'C:\\Users\\me\\Pictures\\IMG_2041.jpg', name: 'IMG_2041.jpg', mtime: 1764590400, size: 20480, before: 'Harbour ', match: 'Coffee', after: ' Total 11.60' };
  const w = await open(page, 'launcher', { size: SIZE, answers: { files_inside: [seen] } });
  await page.locator('.sbar input').fill('coffee');
  const row = page.locator('.row', { hasText: 'IMG_2041.jpg' });
  await expect(row).toContainText('Harbour Coffee Total 11.60');
  await expect(page.locator('.sec', { hasText: 'Says it inside' })).toHaveCount(1);
  await row.click();
  await expect.poll(() => w.calls().then(c => c.find(x => x.cmd === 'open_target')?.args)).toEqual({ target: seen.path });
});

test('a file that could not go to the Recycle Bin stays in the list and says why', async ({ page }) => {
  const hit = { path: 'C:\\Users\\me\\Documents\\report.pdf', name: 'report.pdf', dir: false, mtime: 1764590400, size: 1572864 };
  const w = await open(page, 'launcher', { size: SIZE, answers: { files_status: { ready: true, count: 3, everything: false }, files_search: [hit], file_trash: { __err: 'trash failed (32)' } } });
  await expect(async () => { await w.emit('launcher-open', 'files'); await expect(page.locator('.chip')).toHaveText('Search Files', { timeout: 300 }); }).toPass();
  await page.locator('.sbar input').fill('report');
  await expect(page.locator('.row').first()).toContainText('report.pdf');
  await expect(page.locator('.detail')).toContainText('1.5 MB');
  await page.keyboard.press('Control+x');
  await page.keyboard.press('Control+x');
  await expect(page.locator('.foot .toast')).toHaveText('Couldn’t move report.pdf: it may be open or protected');
  await expect(page.locator('.row').first()).toContainText('report.pdf');
  expect((await w.calls()).filter(c => c.cmd === 'file_trash')).toHaveLength(1);
});

test('without Everything the Files view offers it, and once it is there says the whole PC is searched', async ({ page }) => {
  const hit = { path: 'D:\\Projeler\\tez\\tez taslak.docx', name: 'tez taslak.docx', dir: false, mtime: 1764590400, size: 20480 };
  const w = await open(page, 'launcher', { size: SIZE, answers: { files_status: { ready: true, count: 52310, everything: false }, files_search: [hit], everything_install: { __wait: 'installed' } } });
  await expect(async () => { await w.emit('launcher-open', 'files'); await expect(page.locator('.chip')).toHaveText('Search Files', { timeout: 300 }); }).toPass();
  await expect(page.locator('.foot')).toContainText('52,310 files indexed');
  const get = page.locator('.foot button.act');
  await expect(get).toHaveText('Search the whole PC');
  await expect(get).toHaveAttribute('title', /voidtools/);
  await get.click();
  await expect(page.locator('.foot')).toContainText('Installing Everything');
  await expect(get).toHaveCount(0);
  expect((await w.calls()).filter(c => c.cmd === 'everything_install')).toHaveLength(1);
  // installed: the status now comes from Everything
  await w.answer('files_status', { ready: true, count: 0, everything: true });
  await w.emit('installed', null);
  await expect(page.locator('.foot .toast')).toHaveText('Everything is ready: searches now cover the whole PC');
  await expect(page.locator('.foot')).toContainText('Whole PC · Everything', { timeout: 6000 });
  await page.locator('.sbar input').fill('tez');
  await expect(page.locator('.row').first()).toContainText('tez taslak.docx');
  await expect(page.locator('.detail')).toContainText('D:\\Projeler\\tez');
});

test('clipboard history: a search with no hits says so, and a copy the clipboard refused says why', async ({ page }) => {
  const clipOf = { id: '1', kind: 'text', text: 'Meeting moved to Friday', files: [], w: 0, h: 0, app: 'Outlook', time: Date.now(), pinned: false, copies: 1 };
  const w = await open(page, 'launcher', { size: SIZE, answers: { clip_list: [clipOf], clip_copy: { __err: 'clipboard busy' } } });
  await expect(async () => { await w.emit('launcher-open', 'clip'); await expect(page.locator('.chip')).toHaveText('Clipboard History', { timeout: 300 }); }).toPass();
  await expect(page.locator('.foot')).toContainText('1 item');
  await page.locator('.sbar input').fill('invoice');
  await expect(page.locator('.empty')).toHaveText('Nothing copied matches “invoice”.');
  await page.locator('.sbar input').fill('');
  await page.keyboard.press('Control+Enter');
  await expect(page.locator('.foot .toast')).toHaveText('Another app has the clipboard open. Try again in a moment.');
  await expect(page.locator('.chip')).toHaveText('Clipboard History');
});

test('clipboard history: a long copied text previews its start, counts all of it and is found by its end', async ({ page }) => {
  const text = 'log line\n'.repeat(12_000) + 'needle at the end';
  const big = { id: '1', kind: 'text', text, files: [], w: 0, h: 0, app: 'Notepad', time: Date.now(), pinned: false, copies: 1 };
  const w = await open(page, 'launcher', { size: SIZE, answers: { clip_list: [big] } });
  await expect(async () => { await w.emit('launcher-open', 'clip'); await expect(page.locator('.chip')).toHaveText('Clipboard History', { timeout: 300 }); }).toPass();
  const pre = page.locator('.pv pre');
  await expect(pre).toContainText('log line');
  expect((await pre.textContent())!.length).toBeLessThanOrEqual(20_002);
  await expect(pre).not.toContainText('needle');
  await expect(page.locator('.meta')).toContainText(String(text.length));
  await expect(page.locator('.meta')).toContainText('Words24004');
  await page.locator('.sbar input').fill('needle');
  await expect(page.locator('.foot')).toContainText('1 item');
});

test('clipboard history: thousands of entries open drawn a page at a time and are walked and scrolled through', async ({ page }) => {
  const now = Date.now();
  const many = Array.from({ length: 3000 }, (_, i) => ({ id: String(i), kind: 'text', text: 'copy number ' + i, files: [], w: 0, h: 0, app: 'Notepad', time: now - i * 1000, pinned: false, copies: 1 }));
  const w = await open(page, 'launcher', { size: SIZE, answers: { clip_list: many } });
  await expect(async () => { await w.emit('launcher-open', 'clip'); await expect(page.locator('.chip')).toHaveText('Clipboard History', { timeout: 300 }); }).toPass();
  await expect(page.locator('.foot')).toContainText('3000 items');
  const rows = page.locator('.list .row');
  expect(await rows.count()).toBeLessThan(400);
  // walked down past the first page, the picked entry is drawn and in view
  for (let i = 0; i < 200; i++) await page.keyboard.press('ArrowDown');
  await expect(page.locator('.list .row.s')).toContainText('copy number 200');
  await expect(page.locator('.list .row.s')).toBeInViewport();
  // scrolled to the end of what is drawn, more comes
  const before = await rows.count();
  await page.locator('.list').evaluate(l => { l.scrollTop = l.scrollHeight; l.dispatchEvent(new Event('scroll')); });
  await expect.poll(() => rows.count()).toBeGreaterThan(before);
  // and a search still looks through all of them
  await page.locator('.sbar input').fill('copy number 2999');
  await expect(page.locator('.list .row')).toHaveCount(1);
});

test('a snippet is made with its placeholders previewed, and copied from the list filled in', async ({ page }) => {
  const snip = { id: 's1', name: 'Greeting', keyword: ';hi', text: 'Hi, today is {date}', uses: 0 };
  const w = await open(page, 'launcher', { size: SIZE, answers: { snippets_list: [snip], snippet_preview: 'Hi, today is 10.12.2026', snippet_save: snip, clip_set: true } });
  await expect(async () => { await w.emit('launcher-open', 'snippet-new'); await expect(page.locator('.form .ft')).toHaveText('Create Snippet', { timeout: 300 }); }).toPass();
  await page.keyboard.press('Control+Enter');
  await expect(page.locator('.ferr')).toHaveText('Name and content are required.');
  const form = page.locator('.form');
  await form.locator('input').nth(0).fill('Greeting');
  await form.locator('textarea').fill('Hi, today is {date}');
  await expect(form.locator('.fpv pre')).toHaveText('Hi, today is 10.12.2026');
  await form.locator('input').nth(1).fill('; hi');
  await expect(form.locator('input').nth(1)).toHaveValue(';hi');
  await page.keyboard.press('Control+Enter');
  await expect(form).toHaveCount(0);
  const saved = (await w.calls()).filter(c => c.cmd === 'snippet_save').map(c => (c.args as { snippet: typeof snip }).snippet);
  expect(saved).toEqual([expect.objectContaining({ id: '', name: 'Greeting', keyword: ';hi', text: 'Hi, today is {date}' })]);
  // copied from the list it is what pasting would type, not the bare {date}
  await page.locator('.sbar input').fill('Greeting');
  await expect(page.locator('.row.s')).toContainText('Greeting');
  await page.keyboard.press('Control+Enter');
  await expect.poll(() => w.calls().then(c => c.filter(x => x.cmd === 'clip_set').map(x => (x.args as { text: string }).text))).toEqual(['Hi, today is 10.12.2026']);
});

test('Delete in the snippet form asks once more before the snippet goes', async ({ page }) => {
  const snip = { id: 's1', name: 'Address', keyword: ';addr', text: 'Kordon Boyu 12, Izmir', uses: 0 };
  const w = await open(page, 'launcher', { size: SIZE, answers: { snippets_list: [snip] } });
  await page.locator('.sbar input').fill('Address');
  await expect(page.locator('.row.s')).toContainText('Address');
  await page.keyboard.press('Control+e');
  const form = page.locator('.form');
  await expect(form.locator('.ft')).toHaveText('Edit Snippet');
  const dels = () => w.calls().then(c => c.filter(x => x.cmd === 'snippet_delete').map(x => x.args));
  await form.getByRole('button', { name: 'Delete' }).click();
  await expect(form.getByRole('button', { name: 'Delete it?' })).toBeVisible();
  expect(await dels()).toEqual([]);
  await form.getByRole('button', { name: 'Delete it?' }).click();
  await expect.poll(dels).toEqual([{ id: 's1' }]);
  await expect(form).toHaveCount(0);
});

test('a quicklink on a keyword another one has is not saved, and the form says why', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { link_save: { __err: 'keyword-taken' } } });
  await page.locator('.sbar input').fill('create quicklink');
  await page.keyboard.press('Enter');
  const form = page.locator('.form');
  await form.locator('input').nth(0).fill('Maps');
  await form.locator('input').nth(1).fill('https://maps.google.com/?q={query}');
  await form.locator('input').nth(2).fill('g');
  await page.keyboard.press('Control+Enter');
  await expect(form).toContainText('Another quicklink already uses this keyword.');
  expect((await w.calls()).filter(c => c.cmd === 'link_save')).toHaveLength(1);
});

test('a currency conversion names both currencies and where the rate comes from', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.rates', JSON.stringify({ base: 'EUR', at: Date.now(), rates: { EUR: 1, USD: 1.08, TRY: 37.8 }, src: 'ECB', more: [] })));
  await open(page, 'launcher', { size: SIZE, lang: 'tr' });
  await page.locator('.sbar input').fill('100 usd try');
  const calc = page.locator('.calc');
  await expect(calc).toContainText('3.500 TRY');
  await expect(calc).toContainText('ABD doları');
  await expect(calc).toContainText('Türk lirası · ECB kuru');
});

test('with no connection, rates kept from days ago say which day they are from instead of loading forever', async ({ page }) => {
  const at = new Date(2026, 11, 5, 12).getTime();
  await page.addInitScript(at => localStorage.setItem('fm.rates', JSON.stringify({ base: 'EUR', at, rates: { EUR: 1, USD: 1.08, TRY: 37.8 }, src: 'ECB', more: [] })), at);
  await page.route(/frankfurter|er-api/, r => r.abort());
  await open(page, 'launcher', { size: SIZE, lang: 'tr' });
  await page.locator('.sbar input').fill('100 usd try');
  const calc = page.locator('.calc');
  await expect(calc).toContainText('3.500 TRY');
  await expect(calc).toContainText('Türk lirası · 5 Ara tarihli kur');
});

test('the AI-on-selection shortcut lists every job; a reply to the selected message is written and copied, not put over it', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { sel_grab: 'Are we still on for 5 tomorrow?', text_task: 'Yes, see you at 5!' } });
  await expect(page.locator('.sbar input')).toBeFocused();
  await w.emit('launcher-open', 'text');
  await expect(page.locator('.sbar input')).toHaveValue('ai');
  const rows = page.locator('.row');
  await expect(rows.filter({ hasText: 'Write a Reply to the Selected Message' })).toHaveCount(1);
  await expect(rows.filter({ hasText: 'Fix Selected Text' })).toHaveCount(1);
  await rows.filter({ hasText: 'Write a Reply to the Selected Message' }).click();
  await page.keyboard.press('Enter');
  await expect(page.getByText('Yes, see you at 5!')).toBeVisible();
  await expect(page.getByRole('button', { name: /Copy to Clipboard/ })).toBeVisible();
  const job = (await w.calls()).find(c => c.cmd === 'text_task');
  expect(job?.args).toMatchObject({ task: 'reply', text: 'Are we still on for 5 tomorrow?' });
  // Enter copies the reply; nothing is pasted over the selected message
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await w.calls()).find(c => c.cmd === 'clip_set')?.args).toEqual({ text: 'Yes, see you at 5!' });
  expect((await w.calls()).some(c => c.cmd === 'sel_put')).toBe(false);
});

test('the launcher lists AI on Selected Text and Search the Screen among its commands', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE });
  const q = page.locator('.sbar input');
  await q.fill('ai on selected');
  await expect(page.locator('.row').first()).toContainText('AI on Selected Text');
  await q.fill('search the screen');
  await expect(page.locator('.row').first()).toContainText('Search the Screen (Lens)');
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'lens_open')).toBe(true);
});

test('Moon Live is a launcher command: the launcher steps aside and MoonAgent starts seeing and listening', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE });
  await page.locator('.sbar input').fill('moon live');
  await expect(page.locator('.row').first()).toContainText('Moon Live: Talk While It Sees My Screen');
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'live_start')).toBe(true);
});

test('asking MoonAgent from the launcher starts its model and the read-ahead while the question is typed', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { agents_list: [{ id: 'moon', name: 'MoonAgent', installed: true }] } });
  await expect(page.locator('.sbar input')).toBeFocused();
  expect((await w.calls()).some(c => c.cmd === 'moon_warm')).toBe(false);
  await page.keyboard.press('Tab');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'moon_warm').length).toBe(1);
});

test('MoonAgent is not among the results, whatever is typed: the bar says Tab, and Tab asks', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { agents_list: [{ id: 'moon', name: 'MoonAgent', installed: true }], links_list: [{ id: 'google', name: 'Google', keyword: 'g', url: 'https://www.google.com/search?q={query}', uses: 0 }] } });
  const q = page.locator('.sbar input');
  for (const words of ['weather', 'why is the sky blue?', 'write a short mail to Deniz']) {
    await q.fill(words);
    await expect(page.locator('.row').first()).toBeVisible();
    await expect(page.locator('.row', { hasText: 'Ask MoonAgent' })).toHaveCount(0);
    await expect(page.locator('.sbar .qa')).toContainText('Ask MoonAgent');
  }
  const asked = async () => (await w.calls()).filter(c => JSON.stringify(c).includes('agent-ask')).length;
  expect(await asked()).toBe(0);
  await page.keyboard.press('Tab');
  await expect.poll(asked).toBeGreaterThan(0);
});

test('Down pressed before the files are found leaves the first one picked once they come', async ({ page }) => {
  const hits = ['tez taslak.docx', 'tez son.pdf'].map((name, i) => ({ path: `D:\\Projeler\\${name}`, name, dir: false, mtime: 1764590400 - i, size: 20480 }));
  const w = await open(page, 'launcher', { size: SIZE, answers: { files_status: { ready: true, count: 52310, everything: true }, files_search: { __wait: 'found' } } });
  await expect(async () => { await w.emit('launcher-open', 'files'); await expect(page.locator('.chip')).toHaveText('Search Files', { timeout: 300 }); }).toPass();
  await page.locator('.sbar input').fill('tez');
  // asked, not answered yet
  await expect.poll(() => w.calls().then(c => c.some(x => x.cmd === 'files_search' && (x.args as { query: string }).query === 'tez'))).toBe(true);
  await page.keyboard.press('ArrowDown');
  await w.emit('found', hits);
  await expect(page.locator('.row')).toHaveCount(2);
  await expect(page.locator('.row.s')).toHaveAttribute('data-n', '0');
  await expect(page.locator('.row.s')).toContainText('tez taslak.docx');
});

test('To-do: a task is added with Enter, ticked with Enter, and deleted with Ctrl+X pressed twice', async ({ page }) => {
  const now = Date.now();
  const todos = [
    { id: 't1', text: 'Call the dentist', done: false, due: null, created: now - 60_000, done_at: null },
    { id: 't2', text: 'Buy milk', done: true, due: null, created: now - 7_200_000, done_at: now - 3_600_000 },
  ];
  const w = await open(page, 'launcher', { size: SIZE, answers: { todos_list: todos } });
  await expect(async () => { await w.emit('launcher-open', 'todo'); await expect(page.locator('[role=tab][aria-selected=true]')).toContainText('To-do', { timeout: 300 }); }).toPass();
  await expect(page.locator('.foot')).toContainText('1 open · 1 done');
  await expect(page.locator('.tlist .sec')).toHaveText('Completed');
  const q = page.locator('.sbar input');
  await q.fill('Water the plants');
  await page.keyboard.press('Enter');
  await expect(q).toHaveValue('');
  const saved = () => w.calls().then(c => c.filter(x => x.cmd === 'todo_save').map(x => (x.args as { todo: { id: string; text: string; done: boolean } }).todo));
  await expect.poll(saved).toEqual([expect.objectContaining({ id: '', text: 'Water the plants', done: false })]);
  // the first open task is picked; Enter ticks it
  await expect(page.locator('.trow.s')).toContainText('Call the dentist');
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await saved())[1]).toEqual(expect.objectContaining({ id: 't1', done: true }));
  await page.keyboard.press('Control+x');
  await expect(page.locator('.foot .toast')).toHaveText('Press again to delete');
  expect((await w.calls()).filter(c => c.cmd === 'todo_delete')).toHaveLength(0);
  await page.keyboard.press('Control+x');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'todo_delete').map(c => (c.args as { id: string }).id)).toEqual(['t1']);
});

test('Notes: a search narrows the list, an edit saves itself, and a search with no note makes one', async ({ page }) => {
  const now = Date.now();
  const notes = [
    { id: 'n1', text: 'Shopping\nmilk, eggs', pinned: false, created: now - 60_000, updated: now - 60_000 },
    { id: 'n2', text: 'Ideas for the trip', pinned: false, created: now - 120_000, updated: now - 120_000 },
  ];
  const w = await open(page, 'launcher', { size: SIZE, answers: { notes_list: notes, note_save: { id: 'n3', text: 'dentist at 5', pinned: false, created: now, updated: now } } });
  await expect(async () => { await w.emit('launcher-open', 'notes'); await expect(page.locator('[role=tab][aria-selected=true]')).toContainText('Notes', { timeout: 300 }); }).toPass();
  await expect(page.locator('.nrow')).toHaveCount(2);
  await expect(page.locator('.neditor textarea')).toHaveValue('Shopping\nmilk, eggs');
  const q = page.locator('.sbar input');
  await q.fill('TRIP');
  await expect(page.locator('.nrow')).toHaveCount(1);
  await expect(page.locator('.nrow')).toContainText('Ideas for the trip');
  // typing in the note saves it a moment after the typing stops
  await page.locator('.neditor textarea').fill('Ideas for the trip: Kaş');
  await expect.poll(() => w.calls().then(c => c.filter(x => x.cmd === 'note_save').map(x => (x.args as { note: { id: string; text: string } }).note))).toEqual([expect.objectContaining({ id: 'n2', text: 'Ideas for the trip: Kaş' })]);
  await q.fill('dentist at 5');
  await expect(page.locator('.nlist .empty')).toContainText('New Note: “dentist at 5”');
  await q.press('Enter');
  await expect.poll(() => w.calls().then(c => c.filter(x => x.cmd === 'note_save').length)).toBe(2);
  const made = (await w.calls()).filter(x => x.cmd === 'note_save')[1].args as { note: { id: string; text: string } };
  expect(made.note).toEqual(expect.objectContaining({ id: '', text: 'dentist at 5' }));
});

test('Notes: Down on an empty list does not leave a note added later unpicked', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { notes_list: [] } });
  await expect(async () => { await w.emit('launcher-open', 'notes'); await expect(page.locator('.nlist .empty')).toBeVisible({ timeout: 300 }); }).toPass();
  await page.keyboard.press('ArrowDown');
  const now = Date.now();
  await w.answer('notes_list', [{ id: 'n1', text: 'Added by Moon', pinned: false, created: now, updated: now }]);
  await w.emit('notes-changed', null);
  await expect(page.locator('.nrow.s')).toContainText('Added by Moon');
  await expect(page.locator('.neditor textarea')).toHaveValue('Added by Moon');
});

test('the Files view does not offer Everything again while it loads its index', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { files_status: { ready: true, count: 52310, everything: false, installed: true } } });
  await expect(async () => { await w.emit('launcher-open', 'files'); await expect(page.locator('.chip')).toHaveText('Search Files', { timeout: 300 }); }).toPass();
  await expect(page.locator('.foot')).toContainText('Everything is loading its index…');
  await expect(page.locator('.foot button.act')).toHaveCount(0);
  await w.answer('files_status', { ready: true, count: 0, everything: true, installed: true });
  await expect(page.locator('.foot')).toContainText('Whole PC · Everything');
});

test('the cheat sheet tells how to search the screen and start Moon Live, and lists their keys once given', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE, answers: { settings_get: { ...SETTINGS, wake_word: true, hotkeys: { ...SETTINGS.hotkeys, lens: 'Ctrl+Shift+S' } } } });
  await page.keyboard.press('F1');
  const help = page.locator('.lch.help');
  await expect(help.locator('section', { hasText: 'Things to type' }).locator('.hrow', { hasText: 'Search the screen' }).locator('.htype')).toHaveText('lens');
  await expect(help.locator('section', { hasText: 'By voice' })).toContainText('Hey Moon, look at my screen');
  const more = help.locator('section', { hasText: 'Notch and more' });
  await expect(more.locator('.hrow', { hasText: 'Search the screen' }).locator('.kb')).toHaveText(['Ctrl', 'Shift', 'S']);
  // no key given to Moon Live: not listed there
  await expect(more.locator('.hrow', { hasText: 'Moon Live' })).toHaveCount(0);
  await help.locator('.sbar input').fill('moon live');
  await expect(help.locator('.hrow').first()).toContainText('Moon Live');
  // the example picked goes into the search and finds the command itself
  await help.locator('.hrow').first().locator('.htype').click();
  await expect(help).toHaveCount(0);
  await expect(page.locator('.row').first()).toContainText('Moon Live: Talk While It Sees My Screen');
  await page.locator('.sbar input').fill('lens');
  await expect(page.locator('.row').first()).toContainText('Search the Screen (Lens)');
});

test('a screen reader hears how many were found and the row the arrow keys are on', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE, answers: { apps_list: [{ name: 'Notepad', id: 'notepad', uses: 3 }, { name: 'Notion', id: 'notion', uses: 1 }] } });
  const box = page.getByRole('combobox');
  await box.fill('no');
  const list = page.getByRole('listbox');
  await expect(list).toBeVisible();
  const picked = list.getByRole('option', { selected: true });
  await expect(picked).toHaveCount(1);
  // the box points at the picked row, which is what Narrator reads as the arrows move
  const first = await picked.getAttribute('id');
  await expect(box).toHaveAttribute('aria-activedescendant', first!);
  await box.press('ArrowDown');
  await expect(box).not.toHaveAttribute('aria-activedescendant', first!);
  const now = await box.getAttribute('aria-activedescendant');
  await expect(page.locator(`#${now}`)).toHaveAttribute('aria-selected', 'true');
  const n = await list.getByRole('option').count();
  await expect(page.getByRole('status').filter({ hasText: /result/ })).toHaveText(n === 1 ? '1 result' : `${n} results`);
  // nothing typed, nothing to count
  await box.fill('');
  await expect(page.getByRole('status').filter({ hasText: /result/ })).toHaveCount(0);
});

test('the calculator takes functions and shares, and a letter typed to find an app stays a search', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE, lang: 'tr', answers: { apps_list: [{ name: 'Microsoft Edge', id: 'edge', uses: 9 }] } });
  const box = page.locator('.sbar input');
  await box.fill('karekök(16)+1');
  await expect(page.locator('.calc')).toContainText('5');
  await box.fill("150'nin %20'si");
  await expect(page.locator('.calc')).toContainText('30');
  // "e" is the start of Edge, not Euler's number
  await box.fill('e');
  await expect(page.locator('.calc')).toHaveCount(0);
  await expect(page.locator('.row', { hasText: 'Edge' })).toHaveCount(1);
});

test('a file name too long for the list is shown whole beside it', async ({ page }) => {
  const name = 'Quarterly report for the board with every appendix and the auditors notes final v7 (copy).pdf';
  const hit = { path: `C:\\Users\\me\\Documents\\${name}`, name, dir: false, mtime: 1764590400, size: 1572864 };
  const w = await open(page, 'launcher', { size: SIZE, answers: { files_status: { ready: true, count: 3, everything: false }, files_search: [hit] } });
  await expect(async () => { await w.emit('launcher-open', 'files'); await expect(page.locator('.chip')).toHaveText('Search Files', { timeout: 300 }); }).toPass();
  await page.locator('.sbar input').fill('quarterly');
  const row = page.locator('.row b').first();
  await expect(row).toHaveText(name);
  // cut short in the list, with the whole name under the pointer and beside the list
  expect(await row.evaluate(el => el.scrollWidth > el.clientWidth)).toBe(true);
  await expect(row).toHaveAttribute('title', name);
  await expect(page.locator('.pvname')).toHaveText(name);
  expect(await page.locator('.pvname').evaluate(el => el.scrollHeight <= el.clientHeight + 1)).toBe(true);
});

const famApp = (id: string, name: string, o: object = {}) => ({ id, name, repo: 'zaorenn/' + id, license: 'MIT', exe: '', installed: false, version: '', running: false, memory: 0, newer: false, why: '', error: '', retired: false, latest: null, ...o });
const release = (version: string, o: object = {}) => ({ version, notes: '## New\n- **Faster** search\n- A [dark](https://x) look', page: 'https://github.com/zaorenn/moonfiles/releases/tag/v' + version, size: 57084760, beta: false, ...o });
const FAMILY = { checking: false, checked: Date.now() - 120_000, key: false, task: false, apps: [
  famApp('moonfiles', 'MoonFiles', { installed: true, version: '1.2.0', running: true, memory: 44040192, newer: true, latest: release('1.3.0') }),
  famApp('moonbrowser', 'MoonBrowser', { latest: release('0.3.0', { beta: true }) }),
  famApp('moontask', 'MoonTask', { why: 'hidden' }),
] };

test('the Apps page updates, installs and says what each app uses', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { family_page: FAMILY, family_health: [{ id: 'moonfiles', cpu: 0.4, crashes: 2, last: Date.now() / 1000 - 7200 }] } });
  const q = page.locator('.sbar input');
  // found by what it is and by what it replaced
  await q.fill('moonhub');
  await page.locator('.row', { hasText: 'FoolMoon Apps' }).click();
  await expect(page.locator('.chip')).toHaveText('Apps');
  const rows = page.locator('.row');
  await expect(rows).toHaveCount(5);
  await expect(page.locator('.sec')).toHaveText(['On This PC', 'Comes with FoolMoon', 'Available']);
  await expect(page.locator('.detail')).toContainText('42 MB');
  await expect(page.locator('.detail')).toContainText('crashed 2 times this week, last 2 hours ago · 0.4% of the processor');
  await page.screenshot({ path: test.info().outputPath('health.png') });
  await expect(page.locator('.fnew p')).toHaveText('· Faster search\n· A dark look');
  await expect(page.locator('.foot')).toContainText('1 update');
  await expect(page.locator('.foot .pa').first()).toContainText('Update to 1.3.0');
  await page.keyboard.press('Enter');
  await expect.poll(() => w.calls().then(c => c.find(x => x.cmd === 'family_install')?.args)).toEqual({ id: 'moonfiles' });
  // while it comes, its stone is a moon that fills, and Enter stops it
  await w.emit('jobs', [{ id: 'app:moonfiles', title: 'MoonFiles 1.3.0', done: 28542380, total: 57084760, note: '', secs: 3, cancelling: false }]);
  await expect(page.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '50');
  await expect(page.locator('.role')).toHaveText('27 MB / 54 MB');
  await expect(page.locator('.foot .pa').first()).toContainText('Stop the Download');
  await w.emit('jobs', []);
  // one that is not here yet
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('.detail')).toContainText('pre-release');
  await expect(page.locator('.foot .pa').first()).toContainText('Install');
});

test('a private repository asks for a key, and an app that will not close is not ended at once', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { family_page: FAMILY, family_key: { __err: 'GitHub didn’t accept this key.' }, family_close: { __err: 'open' } } });
  await expect(async () => { await w.emit('launcher-open', 'apps'); await expect(page.locator('.chip')).toHaveText('Apps', { timeout: 300 }); }).toPass();
  await page.keyboard.press('Control+w');
  await expect(page.getByRole('alert')).toContainText('didn’t close');
  await page.keyboard.press('Control+k');
  await page.locator('.menu').getByText('Close Without Saving').click();
  await expect.poll(() => w.calls().then(c => c.filter(x => x.cmd === 'family_close').map(x => x.args))).toEqual([{ id: 'moonfiles', hard: false }, { id: 'moonfiles', hard: true }]);
  await page.locator('.row', { hasText: 'MoonTask' }).click();
  const key = page.getByLabel('GitHub key');
  await expect(key).toHaveAttribute('type', 'password');
  await key.fill('not_a_key');
  await key.press('Enter');
  await expect(page.getByRole('alert')).toHaveText('GitHub didn’t accept this key.');
  expect((await w.calls()).filter(c => c.cmd === 'family_install')).toHaveLength(0);
});

test('a folder shows what is in it, and a 3D model is drawn and turned', async ({ page }) => {
  const at = (name: string, dir: boolean) => ({ path: 'D:\\Projeler\\' + name, name, dir, mtime: 1764590400, size: dir ? 0 : 696578 });
  const w = await open(page, 'launcher', { size: SIZE, answers: {
    file_model: { __rgba: [150, 155, 165, 255] }, files_status: { ready: true, count: 3, everything: true }, files_search: [at('parts', true), at('knot.obj', false)],
    file_preview: { __by: 'path', map: {
      'D:\\Projeler\\parts': { kind: 'list', items: [{ name: 'gear.stl', dir: false, size: 2048 }, { name: 'old', dir: true, size: 0 }], total: 14 },
      'D:\\Projeler\\knot.obj': { kind: 'model', faces: 22784, span: [6.4, 6.9, 6.4] },
    } },
  } });
  await expect(async () => { await w.emit('launcher-open', 'files'); await expect(page.locator('.chip')).toHaveText('Search Files', { timeout: 300 }); }).toPass();
  await expect(page.locator('.pvlist')).toContainText('gear.stl');
  await expect(page.locator('.pvlist')).toContainText('12');
  await page.keyboard.press('ArrowDown');
  const c = page.locator('canvas.pvmodel');
  await expect(c).toBeVisible();
  await expect(page.locator('.detail')).toContainText('22,784');
  const seen = () => w.calls().then(x => x.filter(y => y.cmd === 'file_model').map(y => (y.args as { yaw: number }).yaw));
  await expect.poll(async () => (await seen()).length).toBeGreaterThan(0);
  const b = (await c.boundingBox())!;
  await page.mouse.move(b.x + 60, b.y + 60);
  await page.mouse.down();
  await page.mouse.move(b.x + 140, b.y + 60, { steps: 4 });
  await page.mouse.up();
  await expect.poll(async () => new Set(await seen()).size).toBeGreaterThan(1);
});

test('the selection sits under a fast pointer at once, and glides only for the keyboard', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  // what lists the most: the commands, by a letter nearly all of them have
  await page.locator('.sbar input').fill('s');
  const rows = page.locator('.row');
  await expect(rows.nth(4)).toBeVisible();
  await page.waitForTimeout(400); // the results finish folding open
  const running = () => page.evaluate(() => document.querySelector('.liquidsel')!.getAnimations().filter(a => a.playState === 'running').length);
  // a quick sweep down the list: every row it crosses is chosen, and the stone is never left gliding behind it
  const a = (await rows.nth(0).boundingBox())!, b = (await rows.nth(4).boundingBox())!;
  await page.mouse.move(a.x + 40, a.y + a.height / 2);
  await page.mouse.move(b.x + 40, b.y + b.height / 2, { steps: 4 });
  expect(await running()).toBe(0);
  await expect(rows.nth(4)).toHaveClass(/\bs\b/);
  const stone = (await page.locator('.liquidsel').boundingBox())!;
  expect(Math.abs(stone.y - b.y)).toBeLessThan(2);
  // the keyboard still glides
  await page.waitForTimeout(200);
  await page.keyboard.press('ArrowDown');
  expect(await running()).toBe(1);
});

test("with nothing typed the launcher is one plain bar; the first letter opens the results under it", async ({ page }) => {
  const w = await open(page, "launcher", { size: SIZE });
  const lch = page.locator(".lch");
  await expect(lch).toHaveClass(/\bbare\b/);
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === "launcher_fit").map(c => (c.args as { open: boolean }).open).at(-1)).toBe(false);
  await page.locator(".sbar input").fill("not");
  await expect(lch).not.toHaveClass(/\bbare\b/);
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === "launcher_fit").map(c => (c.args as { open: boolean }).open).at(-1)).toBe(true);
  await page.locator(".sbar input").fill("");
  await expect(lch).toHaveClass(/\bbare\b/);
});

test('clipboard history: code is its own kind, told by its type and kept apart by the filter', async ({ page }) => {
  const now = Date.now();
  const code = { id: '1', kind: 'code', text: 'cargo build --release', files: [], w: 0, h: 0, app: 'Code', time: now, pinned: false, copies: 1 };
  const words = { id: '2', kind: 'text', text: 'Meeting moved to Friday', files: [], w: 0, h: 0, app: 'Outlook', time: now - 1000, pinned: false, copies: 1 };
  const w = await open(page, 'launcher', { size: SIZE, answers: { clip_list: [code, words] } });
  await expect(async () => { await w.emit('launcher-open', 'clip'); await expect(page.locator('.chip')).toHaveText('Clipboard History', { timeout: 300 }); }).toPass();
  await expect(page.locator('.meta')).toContainText('TypeCode');
  await expect(page.locator('.foot')).toContainText('2 items');
  await page.locator('select.dd').selectOption('code');
  await expect(page.locator('.foot')).toContainText('1 item');
  await expect(page.locator('.list .row')).toHaveCount(1);
});

test('a friend in MoonCall is written to from the search', async ({ page }) => {
  const snap = { ...SNAP, friends: [{ ...SNAP.friends[0], status: { doing: { kind: 'music', a: 'Uzun İnce Bir Yoldayım', b: 'Aşık Veysel' } } }, SNAP.friends[1]], groups: [{ ...SNAP.groups[0], joined: true }] };
  const o = await open(page, 'launcher', { size: SIZE, answers: { call_state: snap, call_do: DO } });
  const did = async (what: string) => (await o.calls()).filter(c => c.cmd === 'call_do').map(c => (c.args as { what: Record<string, unknown> }).what).filter(w => w.do === what);
  const box = page.getByRole('combobox').or(page.locator('input')).first();
  await box.fill('@');
  await expect(page.locator('.row')).toHaveCount(3);
  await expect(page.locator('.row').first()).toContainText('Uzun İnce Bir Yoldayım');
  await page.waitForTimeout(250);
  await page.screenshot({ path: test.info().outputPath('pals.png') });
  await box.fill('@el');
  await expect(page.locator('.row')).toHaveCount(1);
  await box.press('Enter');
  await expect(box).toHaveValue('@Elif ');
  await expect(page.locator('.row')).toContainText('Type your message, then Enter');
  await box.pressSequentially('geliyorum, 10 dakikaya');
  await expect(page.locator('.row')).toContainText('Send to Elif');
  await page.screenshot({ path: test.info().outputPath('say.png') });
  await box.press('Enter');
  await expect.poll(() => did('say')).toEqual([{ do: 'say', conv: ELIF, text: 'geliyorum, 10 dakikaya', re: null }]);
  await expect(page.locator('.toast')).toHaveText('Sent to Elif');
  // one who is away is written to as well, and it is said that it waits; a group takes it too
  await box.fill('can: yarın mı?');
  await expect(page.locator('.row').first()).toContainText('Goes out when Can is online');
  await box.press('Enter');
  await expect.poll(async () => (await did('say')).at(-1)).toMatchObject({ conv: CAN, text: 'yarın mı?' });
  await box.fill('@film gecesi 9 olsun');
  await box.press('Enter');
  await expect.poll(async () => (await did('say')).at(-1)).toMatchObject({ conv: ROOM, text: '9 olsun' });
  // by name alone, among everything else, with what can be done
  await box.fill('elif');
  await expect(page.locator('.row').first()).toContainText('Elif');
  await box.press('Control+k');
  await page.getByText('Listen Together').click();
  await expect.poll(() => did('hear')).toEqual([{ do: 'hear', who: ELIF, on: true }]);
});

test('MoonPlay and MoonCall stand among the apps: opened from there, and kept in the Start menu or not', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { family_page: FAMILY, own_apps: ['mooncall'], own_app_link: null, play_open: null } });
  await expect(async () => { await w.emit('launcher-open', 'apps'); await expect(page.locator('.chip')).toHaveText('Apps', { timeout: 300 }); }).toPass();
  await page.locator('.row', { hasText: 'MoonPlay' }).click();
  await expect(page.locator('.detail')).toContainText('nothing more to download');
  await expect(page.locator('.detail')).toContainText('No shortcut');
  await page.screenshot({ path: test.info().outputPath('own.png') });
  await w.answer('own_apps', ['mooncall', 'moonplay']);
  await page.keyboard.press('Control+k');
  await page.locator('.menu').getByText('Keep in the Start Menu').click();
  await expect(page.locator('.detail')).toContainText('Has a shortcut');
  await page.locator('.sbar input').fill('games');
  await expect(page.locator('.row')).toHaveCount(1);
  await page.keyboard.press('Enter');
  await expect.poll(() => w.calls().then(c => c.filter(x => x.cmd === 'play_open' || x.cmd === 'own_app_link').map(x => [x.cmd, x.args]))).toEqual([['own_app_link', { id: 'moonplay', on: true }], ['play_open', {}]]);
});

test('what is typed into the search goes to YouTube only when it is asked for', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { youtube_search: [] } });
  const q = page.locator('.sbar input'), sent = async () => (await w.calls()).filter(c => c.cmd === 'youtube_search').map(c => (c.args as { query: string }).query);
  for (const own of ['Elif: maaşım yattı', 'hunter2-Sifre!', 'boşanma avukatı']) {
    await q.fill(own);
    await page.waitForTimeout(600);
  }
  expect(await sent()).toEqual([]);
  await q.fill('yt uzun ince bir yoldayım');
  await expect.poll(sent).toEqual(['uzun ince bir yoldayım']);
});

test('a page of FoolMoon\'s own settings is found from the search and opened', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE });
  const q = page.locator('.sbar input');
  await q.fill('rozet');
  await expect(page.locator('[role=option][aria-selected=true]')).toContainText('Achievements');
  await q.press('Enter');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'settings_open').map(c => c.args)).toEqual([{ page: 'trophies' }]);
  // and one of Windows' own, as its Start menu finds it
  await q.fill('bluetooth');
  await expect(page.locator('[role=option][aria-selected=true]')).toContainText('Bluetooth & devices');
  await q.press('Enter');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'open_target').map(c => c.args)).toEqual([{ target: 'ms-settings:bluetooth' }]);
});

test('a QR code of what was typed stands beside its row, and Enter copies its picture', async ({ page }) => {
  const app = await open(page, 'launcher', { size: SIZE, answers: { qr_rows: ['00000', '01010', '00100', '01110', '00000'], qr_copy: true } });
  await page.locator('input').first().fill('qr google.com');
  await expect(page.getByRole('option', { name: 'QR code: https://google.com' })).toBeVisible();
  await expect(page.locator('.fm-qr')).toBeVisible();
  if (process.env.OUT) await page.screenshot({ path: process.env.OUT + '/qr.png' });
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await app.calls()).filter(c => c.cmd === 'qr_copy').map(c => c.args)).toEqual([{ text: 'https://google.com' }]);
});

test('what is left to luck and a price with its tax stand in the card, and stay while the list draws again', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  const q = page.locator('input').first(), card = page.getByRole('option').first();
  await q.fill('1000 %10 kdv');
  await expect(card).toContainText(/1[.,]100/);
  await q.fill('1 ile 900000 arasında rastgele sayı');
  await expect(card).toContainText('900000');
  await page.waitForTimeout(300);
  const was = await card.textContent();
  await page.waitForTimeout(1500);
  expect(await card.textContent()).toBe(was);
  if (process.env.OUT) await page.screenshot({ path: process.env.OUT + '/luck.png' });
});

test('words typed in capitals on a Turkish keyboard, and the names people use for a thing', async ({ page }) => {
  await open(page, 'launcher', { size: SIZE });
  const input = page.locator('input').first();
  await input.fill('EMOJİ KALP');
  await expect(page.locator('.row .emo').first()).toBeVisible();
  await input.fill('TİMER 5 DAKİKA Çay');
  await expect(page.getByRole('option').first()).toContainText('Çay');
  await input.fill('color picker');
  await expect(page.getByRole('option').first()).toContainText('Pick a Color from the Screen');
});

test('clipboard history: two copied texts are held against each other', async ({ page }) => {
  const of = (id: string, text: string, time: number) => ({ id, kind: 'text', text, files: [], w: 0, h: 0, app: 'Word', time, pinned: false, copies: 1 });
  const w = await open(page, 'launcher', { size: SIZE, answers: { clip_list: [of('1', 'The meeting is at 3, in the hall', Date.now()), of('2', 'The meeting is at 4, in the small hall', Date.now() - 1000)] } });
  await expect(async () => { await w.emit('launcher-open', 'clip'); await expect(page.locator('.chip')).toHaveText('Clipboard History', { timeout: 300 }); }).toPass();
  await page.keyboard.press('Control+d');
  await expect(page.getByText('Pick the other text')).toBeVisible();
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('.cmp del')).toHaveText(['3']);
  await expect(page.locator('.cmp ins')).toHaveText(['4', 'small ']);
  await page.screenshot({ path: test.info().outputPath('compare.png') });
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('Control+d');
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('.cmp')).toHaveCount(0);
});

test('what Windows’ Run box takes is taken here: a folder by its name, Tab to go on, a program as administrator', async ({ page }) => {
  const entry = (name: string, dir: boolean) => ({ name, path: 'C:\\Data\\' + name, dir });
  const w = await open(page, 'launcher', { size: SIZE, answers: { win_run: null, win_read: { kind: 'folder', target: 'C:\\Data', args: '', sure: true, inside: [entry('Moon', true), entry('a.txt', false)] } } });
  const box = page.getByRole('combobox');
  await box.fill('%appdata%');
  await expect(page.locator('.row').first()).toContainText('C:\\Data');
  await expect(page.locator('.row').nth(1)).toContainText('Moon');
  await page.screenshot({ path: test.info().outputPath('run.png') });
  await box.press('Tab');
  await expect(box).toHaveValue('C:\\Data\\');
  await expect(page.locator('.row').nth(1)).toContainText('Moon');
  await box.press('ArrowDown');
  await box.press('Tab');
  await expect(box).toHaveValue('C:\\Data\\Moon\\');

  await w.answer('win_read', { kind: 'program', target: 'C:\\Windows\\regedit.exe', args: '', sure: true, inside: [] });
  await box.fill('regedit');
  await expect(page.locator('.row').first()).toContainText('C:\\Windows\\regedit.exe');
  await box.press('Control+Shift+Enter');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'win_run').map(c => c.args)).toMatchObject([{ text: 'regedit', admin: true }]);
});
