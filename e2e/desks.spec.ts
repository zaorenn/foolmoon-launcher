// Desks: the open windows and their places under a name, in Settings, in the launcher; the PC kept awake.
import { test, expect, open, toPage } from './tauri';

const seat = (name: string, at: number[], stands = 'free', screen = 0) => ({ name, icon: null, screen, at, stands });
const AREAS = [[0, 0, 1920, 1040]];
const WORK = { id: 'w1', name: 'Work', screens: 1, areas: AREAS, start: false, others: true, seats: [seat('Music', [300, 300, 300, 400]), seat('Editor', [0, 0, 500, 1000]), seat('Browser', [500, 0, 500, 1000])] };
const NOW = { id: '', name: '', screens: 1, areas: AREAS, start: false, others: true, seats: [seat('Files', [0, 0, 1000, 1000], 'full'), seat('Mail', [100, 100, 500, 600])] };

test('the windows as they are become a desk, and a desk is set up again', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1120, 820], answers: { desks_list: [WORK], desk_now: NOW, desk_save: 'The Game desk is saved: 2 windows.', desk_open: 'Work is set up: 3 windows in place.' } });
  await toPage(page, 'Windows');
  const now = page.locator('.dk-card.now');
  await expect(now).toContainText('2 windows');
  await expect(now.getByRole('button', { name: 'Save' })).toBeDisabled();
  await now.getByRole('textbox').fill('Game');
  await now.getByRole('button', { name: 'Save' }).click();
  await expect.poll(async () => (await app.calls()).find(c => c.cmd === 'desk_save')?.args).toMatchObject({ name: 'Game' });
  await page.locator('.dk-card', { hasText: 'Work' }).getByRole('button', { name: 'Set up' }).click();
  await expect.poll(async () => (await app.calls()).find(c => c.cmd === 'desk_open')?.args).toMatchObject({ id: 'w1' });
});

test('a desk brings its sound, light, focus and look along', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1120, 820], answers: { desks_list: [WORK], desk_now: NOW } });
  await toPage(page, 'Windows');
  await page.locator('.dk-card', { hasText: 'Work' }).getByRole('button', { name: 'Edit' }).click();
  // (its name is a box to type in now)
  const card = page.locator('.dk-card.open');
  const last = async () => (await app.calls()).filter(c => c.cmd === 'desk_change').at(-1)?.args as { mood: Record<string, unknown> } | undefined;
  await card.getByRole('button', { name: 'Dark', exact: true }).click();
  await card.getByRole('button', { name: '50 min' }).click();
  await card.getByRole('switch', { name: 'Volume' }).click();
  await card.getByRole('button', { name: 'Add the present one' }).click();
  await expect.poll(last).toMatchObject({ mood: { dark: true, focus: 50, volume: 40, look: { look: { material: expect.any(String) } } } });
  await card.locator('.dk-more').scrollIntoViewIfNeeded();
  await page.screenshot({ path: test.info().outputPath('feel.png') });
});

test('a desk is laid out by hand: to a side, by its corner, with the keys, and off the screen', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1120, 820], answers: { desks_list: [WORK], desk_now: NOW } });
  await toPage(page, 'Windows');
  const laid = async () => (await app.calls()).filter(c => c.cmd === 'desk_lay').at(-1)?.args as { seats: { from: number; at: number[]; stands: string }[] } | undefined;
  const card = page.locator('.dk-card', { hasText: 'Work' });
  await card.getByRole('button', { name: 'Edit' }).click();
  // (its name is a field while it is open)
  const open_ = page.locator('.dk-card.open');
  const scr = (await open_.locator('.dk-scr').boundingBox())!;
  const music = open_.getByRole('button', { name: /^Music/ });
  const drag = async (to: [number, number]) => {
    const b = (await music.boundingBox())!;
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await page.mouse.down();
    await page.mouse.move(scr.x + scr.width / 2, scr.y + scr.height / 2, { steps: 4 });
    await page.mouse.move(...to, { steps: 6 });
  };
  // the picture beside the pointer shows where it will go before it is let go
  await drag([scr.x + scr.width - 4, scr.y + scr.height / 2]);
  await expect(open_.locator('.dk-zone')).toBeVisible();
  await page.mouse.up();
  await expect.poll(async () => (await laid())?.seats[0]).toMatchObject({ from: 0, at: [500, 0, 500, 1000], stands: 'free' });
  // the answer of the stand-in stays the old desk: the picture is the old one again
  await expect.poll(async () => Math.round((await music.boundingBox())!.x - scr.x)).toBeLessThan(scr.width * 0.35);
  await music.focus();
  await page.keyboard.press('ArrowRight');
  await expect.poll(async () => (await laid())?.seats.find(s => s.from === 0)?.at).toEqual([320, 300, 300, 400]);
  await drag([scr.x + scr.width / 2, scr.y + scr.height + 90]);
  await expect(open_.locator('.dk-w.held.out')).toBeVisible();
  await page.mouse.up();
  await expect.poll(async () => (await laid())?.seats.map(s => s.from)).toEqual([1, 2]);
});

test('the launcher sets a desk up, saves one, and keeps the PC awake for as long as is typed', async ({ page }) => {
  const app = await open(page, 'launcher', { size: [750, 474], answers: { desks_list: [WORK] } });
  const q = page.getByRole('combobox').or(page.locator('.sbar input')).first();
  await q.fill('desk work');
  await expect(page.locator('.row', { hasText: 'Desk: Work' })).toContainText('3 windows');
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await app.calls()).find(c => c.cmd === 'desk_open')?.args).toMatchObject({ id: 'w1' });
  await q.fill('awake 2h');
  await expect(page.locator('.row', { hasText: 'Stay awake for 2' })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await app.calls()).find(c => c.cmd === 'awake_set')?.args).toMatchObject({ minutes: 120 });
  await q.fill('save these windows');
  await page.keyboard.press('Enter');
  await page.getByLabel('Name').fill('Study');
  await page.keyboard.press('Control+Enter');
  await expect.poll(async () => (await app.calls()).find(c => c.cmd === 'desk_save')?.args).toMatchObject({ name: 'Study' });
});
