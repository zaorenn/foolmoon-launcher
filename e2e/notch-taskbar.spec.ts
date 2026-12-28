// The notch as a taskbar: Start and the open apps sit on it (src-tauri/src/taskbar.rs).
import { test, expect, open } from './tauri';

const TASKS = [
  { hwnd: 1, app: 'Edge', title: 'News', icon: null, active: true },
  { hwnd: 2, app: 'Edge', title: 'Mail', icon: null, active: false },
  { hwnd: 3, app: 'Notepad', title: 'notes.txt', icon: null, active: false },
];

test('one icon for each app; a press goes to its windows and does not open the assistant', async ({ page }, info) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, taskbar: true, hoverOpen: false, place: 'taskbar' })));
  const w = await open(page, 'notch', { size: [900, 420], answers: { taskbar_set: TASKS, taskbar_tray: { volume: 40, muted: false, battery: 80, charging: false } } });
  const strip = page.locator('.stage');
  await expect(strip.locator('.task')).toHaveCount(2);
  await expect(strip.getByRole('button', { name: 'Edge' })).toHaveAttribute('aria-pressed', 'true');
  // the islands stand apart from the notch, Start before it and the apps after
  const x = async (s: string) => (await page.locator(s).boundingBox())!;
  const [before, pill, after] = [await x('.tside.before'), await x('.pill'), await x('.tside.after')];
  expect(before.x + before.width).toBeLessThan(pill.x);
  expect(after.x).toBeGreaterThan(pill.x + pill.width);
  // the islands take clicks but are not the notch
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'notch_isles' && (c.args?.rects as unknown[]).length === 3)).toBe(true);
  await expect(page.getByRole('button', { name: 'Battery 80%' })).toBeVisible();
  await page.screenshot({ path: info.outputPath('taskbar.png') });
  await strip.getByRole('button', { name: 'Edge' }).click();
  await strip.getByRole('button', { name: 'Start' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'taskbar_click' || c.cmd === 'taskbar_start').map(c => [c.cmd, c.args?.windows])).toEqual([['taskbar_click', [1, 2]], ['taskbar_start', undefined]]);
  await expect(page.locator('.pill.idle')).toBeVisible();
  await page.getByRole('button', { name: 'Notifications and calendar' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'taskbar_panel').map(c => c.args)).toEqual([{ which: 'notices' }]);
  // what Windows says later replaces the list
  await w.emit('tasks', TASKS.slice(2));
  await expect(strip.locator('.task')).toHaveCount(1);
});

test('with the setting off there is no strip and nothing is listened for', async ({ page }) => {
  const w = await open(page, 'notch', { size: [760, 420], answers: { taskbar_set: TASKS } });
  await expect(page.locator('.pill.idle')).toBeVisible();
  await expect(page.locator('.tisle')).toHaveCount(0);
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'taskbar_set').map(c => c.args?.on)).toEqual([false]);
});
