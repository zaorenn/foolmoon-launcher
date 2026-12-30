// The pet's studio in Settings, and what the pet asks on the taskbar.
import { test, expect, open, toPage } from './tauri';

const HABIT = { key: 'app:MoonNotes|song:A – B', kind: 'song', what: 'A – B', after: 'app:MoonNotes'.slice(4), days: 4, state: 'ask' };

test('a pet is put together, named and lives on', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1100, 1000], answers: { pack_save_local: { id: 'mochi-pet', name: 'Mochi (pet)' }, routine_list: { on: true, list: [HABIT] } } });
  await toPage(page, 'Appearance');
  await page.getByRole('button', { name: 'Pet studio' }).click();
  const st = page.locator('.petstudio');
  await st.getByRole('radio', { name: 'chibi' }).click();
  await st.getByRole('tab', { name: 'Clothes' }).click();
  await st.getByRole('radio', { name: 'twin' }).click();
  if (process.env.SHOTS) { await page.waitForTimeout(400); await st.screenshot({ path: 'test-results/look/petstudio.png' }); }
  await st.getByLabel('Name').fill('Mira');
  await st.getByRole('button', { name: 'This one is mine' }).click();
  await expect.poll(async () => (await app.calls()).find(c => c.cmd === 'pack_save_local')?.args).toMatchObject({ pack: { pet: { name: 'Mira', recipe: { body: 'chibi', hair: 'twin' } } } });
  await expect.poll(async () => (await app.calls()).some(c => c.cmd === 'settings_set' && JSON.stringify(c.args).includes('mochi-pet'))).toBe(true);
  // what it learned can be changed
  await page.locator('.pethabits select').selectOption('always');
  await expect.poll(async () => (await app.calls()).find(c => c.cmd === 'routine_set')?.args).toEqual({ key: HABIT.key, state: 'always' });
});

test('a pet drawn by hand gets arms of its own', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1100, 1000], answers: { pack_save_local: { id: 'doodle-pet', name: 'Doodle (pet)' } } });
  await toPage(page, 'Appearance');
  await page.getByRole('button', { name: 'Pet studio' }).click();
  await page.getByRole('tab', { name: 'Draw it yourself' }).click();
  const c = page.locator('.petsketch canvas'); await c.scrollIntoViewIfNeeded();
  const b = (await c.boundingBox())!, at = (x: number, y: number): [number, number] => [b.x + ((x + 6) / 140) * b.width, b.y + ((y + 17) / 140) * b.height];
  // a round body, then an arm; the other side draws itself
  await page.mouse.move(...at(64, 34)); await page.mouse.down();
  for (let i = 1; i <= 24; i++) await page.mouse.move(...at(64 + 33 * Math.sin((i / 24) * Math.PI), 71 - 37 * Math.cos((i / 24) * Math.PI)));
  await page.mouse.up();
  await page.mouse.move(...at(101, 78)); await page.mouse.down(); await page.mouse.move(...at(126, 74), { steps: 8 }); await page.mouse.up();
  await page.getByRole('button', { name: 'Fill', exact: true }).click(); await page.getByLabel('#ffd766').click(); await page.mouse.click(...at(64, 60));
  await expect(page.getByText('This is not a closed shape'), 'the round line closed').toHaveCount(0);
  await expect(page.locator('.pklive svg .k-al')).toHaveCount(1); await expect(page.locator('.pklive svg .k-ar')).toHaveCount(1);
  if (process.env.SHOTS) { await page.waitForTimeout(400); await page.locator('.petsketch').screenshot({ path: 'test-results/look/petsketch.png' }); }
  await page.getByRole('button', { name: 'Bring it to life' }).click();
  await expect.poll(async () => { const p = (await app.calls()).find(x => x.cmd === 'pack_save_local')?.args as { pack: { pet: { layers: object } } }; return p && Object.keys(p.pack.pet.layers).sort(); }).toEqual(['al', 'ar', 'body']);
});

test('the pet asks, and only a yes does it', async ({ page }) => {
  const app = await open(page, 'pet', { size: [220, 220] });
  const offer = { key: HABIT.key, kind: 'song', what: 'A – B', after: 'MoonNotes', sure: false };
  await app.emit('pet-offer', offer);
  await expect(page.getByRole('dialog')).toContainText('With MoonNotes you always play “A – B”');
  if (process.env.SHOTS) { await page.waitForTimeout(400); await page.screenshot({ path: 'test-results/look/petoffer.png' }); }
  expect((await app.calls()).some(c => c.cmd === 'routine_do')).toBe(false);
  await page.getByRole('button', { name: 'Not now' }).click();
  await expect.poll(async () => (await app.calls()).filter(c => c.cmd === 'routine_do').map(c => c.args)).toEqual([{ key: HABIT.key, said: 'no' }]);
  await app.emit('pet-offer', offer);
  await page.getByRole('button', { name: 'Yes', exact: true }).click();
  await expect.poll(async () => (await app.calls()).filter(c => c.cmd === 'routine_do').length).toBe(2);
});
