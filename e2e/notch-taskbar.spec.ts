// The notch as a taskbar: Start, the pinned and the open apps and the tray stand around it (src-tauri/src/taskbar.rs).
import { test, expect, open } from './tauri';

const t = (key: string, app: string, titles: string[], more = {}) => ({ key, app, titles, icon: null, active: false, pinned: false, ...more });
const TASKS = [t('zen', 'Zen', [], { pinned: true }), t('edge', 'Edge', ['News', 'Mail'], { active: true }), t('note', 'Notepad', ['notes.txt'])];
const TRAY = { volume: 40, muted: false, battery: 80, charging: false, icons: [{ key: '7', id: 'exe:a|1', tip: 'Steam', png: '', hidden: false }, { key: '8', id: 'exe:b|1', tip: 'Discord', png: '', hidden: true }] };
const look = (more = {}) => JSON.stringify({ v: 2, taskbar: true, hoverOpen: false, place: 'taskbar', ...more });

test('the apps, Start and the tray do what they say, and none of it opens the assistant', async ({ page }) => {
  await page.addInitScript(l => localStorage.setItem('fm.look', l), look());
  const w = await open(page, 'notch', { size: [1500, 420], answers: { taskbar_set: TASKS, taskbar_tray: TRAY } });
  const strip = page.locator('.stage'), said = async (...cmd: string[]) => (await w.calls()).filter(c => cmd.includes(c.cmd)).map(c => c.args);
  await expect(strip.locator('.task')).toHaveCount(3);
  await expect(strip.locator('.task.runs')).toHaveCount(2);
  await expect(strip.getByRole('button', { name: 'Edge' })).toHaveAttribute('aria-pressed', 'true');
  // the islands take clicks but are not the notch
  await expect.poll(async () => (await said('notch_isles')).some(a => (a?.rects as unknown[]).length === 4)).toBe(true);
  await expect(page.getByRole('button', { name: 'Battery 80%' })).toBeVisible();
  await strip.getByRole('button', { name: 'Edge' }).click();
  await strip.getByRole('button', { name: 'Zen' }).click({ button: 'middle' });
  await strip.getByRole('button', { name: 'Start', exact: true }).click();
  await expect.poll(() => said('taskbar_click', 'taskbar_more')).toEqual([{ key: 'edge' }, { key: 'zen' }]);
  await expect.poll(async () => (await said('taskbar_start')).length).toBe(1);
  await page.getByRole('button', { name: 'Notifications and calendar' }).click();
  await expect.poll(() => said('taskbar_panel')).toEqual([{ which: 'notices' }]);
  // a program's icon by the clock gets the button that was pressed; one behind the arrow shows when asked for
  await strip.getByRole('button', { name: 'Steam' }).click({ button: 'right' });
  await expect.poll(async () => (await said('taskbar_icon')).map(a => [a?.key, a?.kind])).toEqual([['7', 'right']]);
  await expect(strip.getByRole('button', { name: 'Discord' })).toHaveCount(0);
  await strip.getByRole('button', { name: 'Show hidden icons' }).click();
  await expect(strip.getByRole('button', { name: 'Discord' })).toBeVisible();
  await expect(page.locator('.pill.idle')).toBeVisible();
  // what Windows says later replaces the list
  await w.emit('tasks', TASKS.slice(2));
  await expect(strip.locator('.task')).toHaveCount(1);
});

test('the notch is in the middle of the screen and both its sides are as wide, open or not', async ({ page }) => {
  await page.addInitScript(l => localStorage.setItem('fm.look', l), look({ place: 'island' }));
  const w = await open(page, 'notch', { size: [1500, 700], answers: { taskbar_set: TASKS, taskbar_tray: TRAY } });
  /** [how far the notch is from the middle, how much the sides differ] */
  const off = async () => {
    const [p, ...isles] = await page.locator('.pill, .tisle').evaluateAll(l => [l.find(e => e.matches('.pill'))!, ...l.filter(e => !e.matches('.pill'))].map(e => { const r = e.getBoundingClientRect(); return [r.left, r.right]; }));
    const l = Math.min(...isles.map(i => i[0])), r = Math.max(...isles.map(i => i[1]));
    return [Math.abs((p[0] + p[1]) / 2 - 750) < 1, Math.abs(p[0] - l - (r - p[1])) < 1];
  };
  const good = () => expect.poll(off).toEqual([true, true]);
  await expect(page.locator('.task')).toHaveCount(3);
  await good();
  for (let n = 0; n < 9; n++) {
    await w.emit('tasks', Array.from({ length: n }, (_, i) => t('x' + i, 'App ' + i, ['w'])));
    await expect(page.locator('.task')).toHaveCount(n);
    await good();
  }
  await page.getByRole('button', { name: 'Show hidden icons' }).click();
  await good();
  await page.locator('.pill').click();
  await expect(page.locator('.pill.agent')).toBeVisible();
  await expect(page.locator('.task').first()).toBeVisible();
  await good();
  // what takes clicks is where it is drawn
  await expect.poll(async () => {
    const drawn = await page.locator('.tisle').evaluateAll(l => l.map(e => e.getBoundingClientRect().x));
    return ((await w.calls()).filter(c => c.cmd === 'notch_isles').at(-1)?.args?.rects as number[][]).map((r, i) => (Math.abs(r[0] - drawn[i]) < 2 ? 0 : r[0] - drawn[i]));
  }).toEqual([0, 0, 0, 0]);
});

test('more apps than there is room for are counted, and those that run stay', async ({ page }) => {
  await page.addInitScript(l => localStorage.setItem('fm.look', l), look());
  const many = Array.from({ length: 30 }, (_, i) => t('k' + i, 'App ' + i, i > 26 ? ['w'] : [], { pinned: true }));
  await open(page, 'notch', { size: [1500, 420], answers: { taskbar_set: many, taskbar_tray: TRAY } });
  await expect(page.locator('.task.runs')).toHaveCount(3);
  const shown = await page.locator('.task').count();
  await expect(page.locator('.tmore')).toHaveText('+' + (30 - shown));
  await page.locator('.pill').click();
  await expect(page.locator('.pill.agent')).toBeVisible();
  await page.waitForTimeout(500);
  const r = (await page.locator('.tside.after').boundingBox())!, l = (await page.locator('.tside.before').boundingBox())!;
  expect(r.x + r.width).toBeLessThanOrEqual(1500);
  expect(l.x).toBeGreaterThanOrEqual(0);
});

test('with the setting off there is no strip and nothing is listened for', async ({ page }) => {
  const w = await open(page, 'notch', { size: [760, 420], answers: { taskbar_set: TASKS } });
  await expect(page.locator('.pill.idle')).toBeVisible();
  await expect(page.locator('.tisle')).toHaveCount(0);
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'taskbar_set').map(c => c.args?.on)).toEqual([false]);
});

test('two of the programs’ icons stand by the clock, the others open above everything and take clicks', async ({ page }) => {
  await page.addInitScript(l => localStorage.setItem('fm.look', l), look({ place: 'island' }));
  const icons = Array.from({ length: 9 }, (_, i) => ({ key: 'p' + i, id: 'exe:p' + i, tip: 'Prog ' + i, png: '', hidden: i === 0 }));
  const w = await open(page, 'notch', { size: [1500, 420], answers: { taskbar_set: TASKS, taskbar_tray: { ...TRAY, icons } } });
  await expect(page.locator('.ttray > .prog')).toHaveCount(2);
  const wide = (await page.locator('.tside.after').boundingBox())!.width;
  await page.getByRole('button', { name: 'Show hidden icons' }).click();
  const pop = page.locator('.traypop');
  await expect(pop.locator('.prog')).toHaveCount(7);
  const b = (await pop.boundingBox())!;
  expect(b.x).toBeGreaterThanOrEqual(0);
  expect(b.x + b.width).toBeLessThanOrEqual(1500);
  expect((await page.locator('.tside.after').boundingBox())!.width).toBe(wide);
  // the window lets clicks through everywhere else: the box has to be among what is told to it
  const taken = async () => ((await w.calls()).filter(c => c.cmd === 'notch_isles').at(-1)?.args?.rects as number[][]).some(r => Math.abs(r[0] - b.x) < 3 && Math.abs(r[1] - b.y) < 3);
  await expect.poll(taken).toBe(true);
  await pop.getByRole('button', { name: 'Prog 5' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'taskbar_icon').map(c => c.args?.key)).toEqual(['p5']);
  await expect(pop).toHaveCount(0);
  await expect.poll(taken).toBe(false);
});

test('an app’s windows are listed under it, and one of them is shown or closed', async ({ page }) => {
  await page.addInitScript(l => localStorage.setItem('fm.look', l), look({ place: 'island' }));
  const w = await open(page, 'notch', { size: [1500, 420], answers: { taskbar_set: [t('edge', 'Edge', ['News', 'Mail'], { windows: [11, 12] }), t('zen', 'Zen', [], { pinned: true, windows: [] })], taskbar_tray: TRAY } });
  const edge = page.getByRole('button', { name: 'Edge', exact: true }), list = page.locator('.tpop');
  await page.getByRole('button', { name: 'Zen' }).hover();
  await page.waitForTimeout(400);
  await expect(list).toHaveCount(0);
  await edge.hover();
  await expect(list.locator('.tpop-row')).toHaveCount(2);
  await list.getByRole('button', { name: 'Mail', exact: true }).click();
  await expect(list).toHaveCount(0);
  await page.mouse.move(750, 400);
  await edge.hover();
  await list.getByRole('button', { name: 'Close window: News' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => /taskbar_(focus|close|click)/.test(c.cmd)).map(c => [c.cmd, c.args?.hwnd])).toEqual([['taskbar_focus', 12], ['taskbar_close', 11]]);
});
