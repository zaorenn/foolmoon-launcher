import { readFileSync } from 'node:fs';
// The pet's studio in Settings, and what the pet asks on the taskbar.
import { test, expect, open, toPage, SETTINGS } from './tauri';

const HABIT = { key: 'app:MoonNotes|song:A – B', kind: 'song', what: 'A – B', after: 'app:MoonNotes'.slice(4), days: 4, state: 'ask' };

/** As pet_bring answers (src-tauri/src/pet.rs). */
const filed = (name: string, b: Buffer) => { const head = Buffer.from(JSON.stringify([[name.split(/[\\/]/).pop(), b.length]])), n = Buffer.alloc(4); n.writeUInt32LE(head.length); return { __file: Buffer.concat([n, head, b]).toString('base64') }; };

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

test('the 3D character is dressed in the studio and stands on the taskbar', async ({ page }) => {
  test.slow(!!process.env.CI, 'a build machine draws without a graphics card');
  const app = await open(page, 'settings', { size: [1100, 1000], answers: { pack_save_local: { id: 'luno-pet', name: 'Luno (pet)' } } });
  await toPage(page, 'Appearance');
  await page.getByRole('button', { name: 'Pet studio' }).click();
  await page.getByRole('tab', { name: '3D character' }).click();
  const st = page.locator('.figstudio');
  await expect(st.locator('canvas')).toBeVisible();
  await st.getByRole('radio', { name: 'Girl' }).click(); await st.getByLabel('Lining #7fb069').click();
  if (process.env.SHOTS) { await page.waitForTimeout(2800); await st.screenshot({ path: 'test-results/look/figstudio.png' }); }
  // a file that is no figure is refused in words
  await app.answer('pet_bring', filed('x.vrm', Buffer.from('not a figure at all')));
  await st.getByRole('button', { name: 'Add an FBX, VRM or GLB' }).click();
  await expect(st.getByRole('alert')).toContainText('no human skeleton');
  await st.getByRole('button', { name: 'This one is mine' }).click();
  type Kept = { pack: { pet: { recipe: Record<string, unknown>; moods: Record<string, { frames: string[] }> } } };
  const kept = async () => (await app.calls()).find(c => c.cmd === 'pack_save_local')?.args as Kept | undefined;
  await expect.poll(kept).toMatchObject({ pack: { pet: { recipe: { hero: 1, build: 'her', lining: '#7fb069' } } } });
  const pet = (await kept())!.pack.pet;
  expect(Object.keys(pet.moods).length).toBe(7); expect(pet.moods.idle.frames[0]).toMatch(/^data:image\/webp/);
  // what the pack keeps is within what the native side lets through (packs.rs)
  for (const [k, v] of Object.entries(pet.recipe)) expect(k.length <= 12 && String(v).length <= 12, k).toBe(true);
  const taskbar = await page.context().newPage();
  const bar = await open(taskbar, 'pet', { size: [220, 340], answers: { settings_get: { ...SETTINGS, pet_pack: 'luno-pet' }, pack_get: { id: 'luno-pet', name: 'Luno', pet: { name: 'Luno', faces: 'right', ...pet } } } });
  await expect(taskbar.locator('.figure canvas')).toBeVisible();
  const hit = async () => (await bar.calls()).filter(c => c.cmd === 'pet_hit').at(-1)?.args as { y: number; h: number };
  await expect.poll(async () => { const h = await hit(); return h.y + h.h; }).toBeGreaterThan(300);
  if (process.env.SHOTS) { await taskbar.waitForTimeout(3500); await taskbar.screenshot({ path: 'test-results/look/figbar.png' }); }
});

const NO = { has: false, maker: false, forever: false, left: 0, tried: false, account: true };
test('without Luna a companion can be tried, not kept, and what was made waits', async ({ page }) => {
  test.slow(!!process.env.CI, 'a build machine draws without a graphics card');
  await page.setViewportSize({ width: 1100, height: 1000 });
  const RECIPE = { body: 'chibi' }, SVG = 'data:image/svg+xml;base64,' + Buffer.from('<svg xmlns="http://www.w3.org/2000/svg"/>').toString('base64');
  const pack = (recipe?: object) => ({ id: 'p', name: 'P', pet: { name: 'P', faces: 'right', moods: { idle: { frames: [SVG], fps: 1 } }, ...(recipe ? { recipe } : {}) } });
  const taskbar = async (has: boolean, recipe?: object) => { const p = await page.context().newPage(); await open(p, 'pet', { size: [220, 220], answers: { luna_state: { ...NO, has }, settings_get: { ...SETTINGS, pet_pack: 'p' }, pack_get: pack(recipe) } }); await p.waitForTimeout(700); return p; };
  // the Moon Pet stands in for one made here; a pack of pictures is anybody's
  await expect((await taskbar(false, RECIPE)).locator('.packpet')).toHaveCount(0);
  await expect((await taskbar(true, RECIPE)).locator('.packpet')).toHaveCount(1);
  await expect((await taskbar(false)).locator('.packpet')).toHaveCount(1);
  for (const way of ['Put it together', '3D character']) {
    const p = await page.context().newPage(), app = await open(p, 'settings', { size: [1100, 1000], answers: { luna_state: NO, routine_list: { on: true, list: [] } } });
    await toPage(p, 'Appearance');
    await expect(p.getByText('it moves in when Luna is open')).toBeVisible();
    await p.getByRole('button', { name: 'Pet studio' }).click();
    await p.getByRole('tab', { name: way }).click();
    await p.getByRole('button', { name: 'This one is mine' }).click();
    await expect(p.locator('.lunap')).toBeVisible();
    await expect(p.locator('.lunap')).toContainText('A companion of your own');
    expect((await app.calls()).some(c => c.cmd === 'pack_save_local')).toBe(false);
  }
});

test('the setup says that a companion comes with Luna', async ({ page }) => {
  await page.addInitScript(() => sessionStorage.setItem('ob.step', 'pet'));
  const app = await open(page, 'onboarding', { size: [1080, 720], answers: { luna_state: NO } });
  await page.waitForTimeout(3600);
  await expect(page.getByText('it moves in when Luna is open')).toBeVisible();
  await page.getByRole('button', { name: 'This one is mine' }).click();
  await expect(page.getByRole('alert')).toContainText('part of Luna');
  expect((await app.calls()).some(c => c.cmd === 'pack_save_local')).toBe(false);
  if (process.env.SHOTS) await page.screenshot({ path: 'test-results/look/ob-pet-luna.png' });
});

test('a 3D character dropped on the settings opens the studio with it', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1100, 1000], answers: { pet_bring: { __err: 'big' } } });
  await toPage(page, 'Appearance');
  await expect(page.getByRole('button', { name: 'Pet studio' })).toBeVisible();
  await app.emit('tauri://drag-drop', { paths: ['C:\\rin.fbx'], position: { x: 1, y: 1 } });
  await expect(page.locator('.figstudio').getByRole('alert')).toContainText('too large');
  expect((await app.calls()).filter(c => c.cmd === 'pet_bring').map(c => c.args)).toEqual([{ path: 'C:\\rin.fbx' }]);
});

// FIGURE=<a VRM of one's own> npx playwright test pets -g "own VRM"
test('a figure of one’s own VRM moves in', async ({ page }) => {
  const file = process.env.FIGURE; test.skip(!file, 'needs a VRM file');
  const app = await open(page, 'settings', { size: [1100, 1000], answers: { pack_save_local: { id: 'own-pet', name: 'Own (pet)' } } });
  await toPage(page, 'Appearance');
  await page.getByRole('button', { name: 'Pet studio' }).click();
  await page.getByRole('tab', { name: '3D character' }).click();
  const st = page.locator('.figstudio');
  await app.answer('pet_bring', filed(file!, readFileSync(file!)));
  await st.getByRole('button', { name: 'Add an FBX, VRM or GLB' }).click();
  await expect(st.getByRole('button', { name: 'Back to our character' })).toBeVisible({ timeout: 15000 });
  await expect(st.locator('canvas')).toBeVisible(); await expect(st.getByRole('alert')).toHaveCount(0);
  await page.waitForTimeout(3000); await st.screenshot({ path: `test-results/look/${file!.split(/[\\/]/).pop()}.png` });
  await st.getByRole('button', { name: 'This one is mine' }).click();
  const kept = async () => (await app.calls()).find(c => c.cmd === 'pack_save_local')?.args as { pack: { pet: { recipe: { file?: string }; moods: object } } } | undefined;
  await expect.poll(async () => (await kept())?.pack.pet.recipe.file ?? '').not.toBe('');
  expect(Object.keys((await kept())!.pack.pet.moods).length).toBe(7);
});

test('woken, the pet cracks the air around it for a moment', async ({ page }) => {
  const app = await open(page, 'pet', { size: [220, 220] });
  await page.waitForTimeout(500);
  await app.emit('pet-idle', true);
  await expect(page.locator('.m-sleep')).toBeVisible();
  await expect(page.locator('.jolt')).toHaveCount(0);
  await app.emit('pet-idle', false);
  await page.locator('.jolt').waitFor({ state: 'attached', timeout: 2000 });
  if (process.env.SHOTS) await page.screenshot({ path: 'test-results/look/petjolt.png' });
  await expect(page.locator('.jolt')).toHaveCount(0);
});

test('the pet speaks its own words, and answers', async ({ page }) => {
  const app = await open(page, 'pet', { size: [220, 340], answers: { petmind_get: { on: true, about: '', talks: 0 }, petmind_talk: 'Coffee first, Deniz. Then we save the world.' } });
  const moon = page.locator('.petwrap'); await moon.click({ button: 'right' });
  await page.getByRole('button', { name: 'Talk to it' }).click();
  const box = page.getByRole('textbox'); await expect(box).toBeFocused();
  await expect.poll(async () => (await app.calls()).filter(c => c.cmd === 'petmind_write').map(c => c.args)).toEqual([{ on: true }]);
  if (process.env.SHOTS) { await page.waitForTimeout(400); await page.screenshot({ path: 'test-results/look/petwrite.png' }); }
  await box.fill('I am tired'); await box.press('Enter');
  await expect(page.getByText('Coffee first, Deniz')).toBeVisible();
  if (process.env.SHOTS) { await page.waitForTimeout(400); await page.screenshot({ path: 'test-results/look/petanswer.png' }); }
  expect((await app.calls()).find(c => c.cmd === 'petmind_talk')?.args).toMatchObject({ text: 'I am tired', pet: { temper: 'curious' } });
  await expect.poll(async () => (await app.calls()).filter(c => c.cmd === 'petmind_write').map(c => c.args)).toEqual([{ on: true }, { on: false }]);
});

test('its own words are off until they are turned on', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1100, 1000], answers: { petmind_get: { on: false, about: '', talks: 2 } } });
  await toPage(page, 'Appearance');
  const sw = page.getByRole('switch', { name: 'Speaks its own words' }); await expect(sw).toHaveAttribute('aria-checked', 'false');
  await sw.click();
  await expect.poll(async () => (await app.calls()).find(c => c.cmd === 'petmind_set')?.args).toEqual({ on: true, about: '' });
  await page.getByLabel('Who is it, and what should it know about you?').fill('Loves rain'); await sw.focus();
  await expect.poll(async () => (await app.calls()).filter(c => c.cmd === 'petmind_set').at(-1)?.args).toEqual({ on: true, about: 'Loves rain' });
  await page.getByRole('button', { name: 'Forget what we said' }).click();
  await expect.poll(async () => (await app.calls()).some(c => c.cmd === 'petmind_forget')).toBe(true);
  if (process.env.SHOTS) { await page.locator('.petmind').scrollIntoViewIfNeeded(); await page.waitForTimeout(400); await page.screenshot({ path: 'test-results/look/petmind.png' }); }
});
