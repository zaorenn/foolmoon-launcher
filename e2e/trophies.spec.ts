// Settings ▸ Achievements, and the tags, name styles and frames chosen in MoonCall's profile.
import { expect, test } from '@playwright/test';
import { ELIF, friend, PAGE, SNAP } from './callers';
import { open } from './tauri';
import { TROPHIES } from './trophies';

const looks = (l: { cmd: string; args: unknown }[]) => l.filter(c => c.cmd === 'call_do').map(c => (c.args as { what: { do: string; look?: Record<string, unknown> } }).what).filter(w => w.do === 'look').map(w => w.look!);

test('what is earned, what is next and what stays hidden', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1100, 1000], answers: { trophies_get: TROPHIES, trophies_set: { ...TROPHIES, new: [] } } });
  await page.locator('nav').getByText('Achievements', { exact: true }).click();
  await expect(page.locator('.tr-top')).toContainText('First quarter');
  await expect(page.locator('.tr-top')).toContainText('75 more points to Gibbous');
  await expect(page.locator('.tr-row').filter({ hasText: 'Memory box' })).toContainText('New');
  await expect(page.locator('.tr-row').filter({ hasText: 'Hidden achievement' })).toHaveCount(1);
  await expect(page.locator('main, .set').first()).not.toContainText('Night owl');
  // the new ones were looked at
  await expect.poll(async () => (await app.calls()).filter(c => c.cmd === 'trophies_set').map(c => c.args)).toEqual([{ what: 'seen' }]);
  if (process.env.OUT) await page.screenshot({ path: process.env.OUT + '/trophies.png' });
  await page.locator('.tr-row').filter({ hasText: 'Curious' }).getByRole('button').click();
  await expect(page.locator('.tour-chip').first()).toBeVisible();
});

test('a month as a card: only numbers, the other months too, and it is copied as a picture without a code', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1100, 1000], answers: { trophies_get: { ...TROPHIES, new: [] }, postcard_make: 'x.png' } });
  await page.locator('nav').getByText('Achievements', { exact: true }).click();
  await page.getByRole('button', { name: 'The month’s card' }).click();
  const box = page.getByRole('dialog', { name: 'The month’s card' });
  await expect(box.locator('.tr-month')).toContainText('January 2027');
  await expect(box.locator('.tr-month')).toContainText('1 day together');
  await box.getByLabel('Which month').selectOption('2026-12');
  await expect(box.locator('h4')).toHaveText('December 2026');
  await expect(box.locator('li')).toHaveCount(6);
  await expect(box.locator('ul')).toContainText('412apps opened');
  await expect(box).not.toContainText('owl');
  if (process.env.OUT) await page.screenshot({ path: process.env.OUT + '/month.png' });
  await box.getByRole('button', { name: 'Copy the picture' }).click();
  await expect.poll(async () => (await app.calls()).filter(c => c.cmd === 'postcard_make').map(c => c.args)).toMatchObject([{ code: '', name: 'FoolMoon 2026-12', keep: false }]);
  await expect(box).toHaveCount(0);
});

test('starting over asks first', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1100, 1000], answers: { trophies_get: { ...TROPHIES, new: [] }, trophies_set: { ...TROPHIES, new: [] } } });
  await page.locator('nav').getByText('Achievements', { exact: true }).click();
  await page.getByRole('button', { name: 'Start all over' }).click();
  expect((await app.calls()).some(c => c.cmd === 'trophies_set')).toBe(false);
  await page.getByRole('button', { name: 'Sure? This can’t be undone' }).click();
  await expect.poll(async () => (await app.calls()).filter(c => c.cmd === 'trophies_set').map(c => c.args)).toEqual([{ what: 'clear' }]);
});

test('tags are worn, three at most, and what the moon opens is closed until then', async ({ page }) => {
  const look = { hue2: 280, cover: 'tide', edge: 'phases', effect: '', about: '', ink: 'frost', tags: ['clip.2', 'f-coder'], moon: 2 };
  const app = await open(page, 'call', { size: [1100, 1000], answers: { call_state: { ...SNAP, me: { ...SNAP.me, look } }, call_do: null, trophies_get: TROPHIES } });
  await page.getByRole('button', { name: 'MoonCall settings' }).click();
  const pf = page.locator('.pf');
  await expect(pf.locator('.pfcard .tag')).toHaveText(['First quarter', 'Memory box', 'Coder']);
  await expect(pf.locator('.pfname b')).toHaveClass('ink frost');
  await pf.getByRole('button', { name: 'Speed of light' }).click();
  await expect.poll(async () => looks(await app.calls()).at(-1)?.tags).toEqual(['clip.2', 'f-coder', 'launch.3']);
  expect(looks(await app.calls()).at(-1)).toMatchObject({ ink: 'frost', cover: 'tide', edge: 'phases', moon: 2 });
  await pf.getByRole('button', { name: 'Take off the tag Coder' }).click();
  await expect.poll(async () => looks(await app.calls()).at(-1)?.tags).toEqual(['clip.2']);
  const n = looks(await app.calls()).length;
  await pf.getByRole('radio', { name: 'Comet · Opens at Gibbous' }).click({ force: true });
  expect(looks(await app.calls()).length).toBe(n);
  if (process.env.OUT) for (const [i, l] of ['Name style', 'Tags', 'Frame'].entries()) { await pf.getByText(l, { exact: true }).first().scrollIntoViewIfNeeded(); await page.screenshot({ path: `${process.env.OUT}/tags${i}.png` }); }
});

test('a friend’s tag stands beside the name, one from a newer version does not', async ({ page }) => {
  const look = { hue2: 20, cover: 'nebula', edge: 'constellation', ink: 'aurora', tags: ['maker', 'launch.3', 'zebra.2'], moon: 7 };
  await open(page, 'call', { size: [1180, 800], answers: { call_state: { ...SNAP, friends: [friend(ELIF, 'Elif', 350, { look })] }, call_do: PAGE, trophies_get: TROPHIES } });
  await page.locator('.fr').first().click();
  await expect(page.locator('.mh .tag').first()).toHaveText('Maker');
  await expect(page.locator('.whos .tag')).toHaveText(['Eclipse', 'Maker', 'Speed of light']);
  if (process.env.OUT) await page.screenshot({ path: process.env.OUT + '/friendtags.png' });
});
