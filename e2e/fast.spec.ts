// LM Studio's models run by FoolMoon's own engine, fast writing with its warning, and a one-time code in the notch.
import { test, expect, open, toPage } from './tauri';

const shot = (n: string) => ({ path: test.info().outputPath(n + '.png') });
const model = (id: string, name: string, fast: string, fast_gb: number | null, installed = true) => ({
  model: { id, name, role: 'agent', size_gb: 6.6, need_gb: 8, sees: true, en: 'Everyday', tr: 'Her gün' }, fit: 'gpu', installed, source: installed ? 'foolmoon' : '', fast, fast_gb,
});
const ADVICE = {
  pc: { gpu: 'NVIDIA GeForce RTX 4070', vram_mb: 12282, ram_mb: 32768, cores: 16 }, agent: 'qwen3.5:9b', vision: '', dir: 'D:\\models', free: 2e11, pulling: [], loaded: null, engine: true,
  models: [model('qwen3.5:9b', 'Qwen3.5 9B', 'get', 5.9)],
  lm: [{ id: 'maker/Some-9B-GGUF', size: 5.6e9, sees: true, why: '', fast: true }, { id: 'maker/Other-GGUF', size: 4e9, sees: false, why: 'The engine does not know this kind of model yet (other).', fast: false }],
};
const at = (page: import('@playwright/test').Page, advice: object) => open(page, 'settings', { size: [1100, 900], answers: { models_advice: advice, engine_get: null, engine_fast: null } });
const args = async (w: Awaited<ReturnType<typeof open>>, cmd: string) => (await w.calls()).filter(c => c.cmd === cmd).map(c => c.args);

test('a model of LM Studio is used where it lies, and one that cannot be opened says why', async ({ page }) => {
  const w = await at(page, ADVICE);
  await toPage(page, 'MoonAgent');
  const own = page.locator('.lmown');
  await own.scrollIntoViewIfNeeded();
  await page.screenshot(shot('lm'));
  await expect(own.locator('.mrow2').nth(1)).toContainText('does not know this kind');
  await expect(own.locator('.mrow2').nth(1).getByRole('button')).toHaveCount(0);
  await own.getByRole('button', { name: 'Use', exact: true }).click();
  await expect.poll(async () => (await args(w, 'settings_set')).at(-1)).toMatchObject({ value: { moon_model: 'maker/Some-9B-GGUF', moon_provider: 'foolmoon' } });
  await expect(own.locator('.inuse')).toHaveCount(1);
  // its file can write fast already: nothing to download
  await page.getByRole('switch', { name: 'Fast writing' }).click();
  await expect(page.locator('.fastask')).not.toContainText('downloaded');
});

test('without the engine it is downloaded first, and that chooses no model', async ({ page }) => {
  const w = await at(page, { ...ADVICE, engine: false });
  await toPage(page, 'MoonAgent');
  const own = page.locator('.lmown');
  await expect(own.getByRole('button', { name: 'Use', exact: true })).toBeDisabled();
  await own.getByRole('button', { name: 'Get the engine' }).click();
  await expect.poll(() => args(w, 'engine_get')).toHaveLength(1);
  await w.emit('model-pull', { id: 'engine', status: 'engine', pct: 0.5, done: 15e6, total: 30e6 });
  await expect(own.locator('.pbar')).toBeVisible();
  await w.answer('models_advice', ADVICE);
  await w.emit('model-pull', { id: 'engine', status: 'success', pct: 1, done: 1, total: 1 });
  await expect(own.getByRole('button', { name: 'Use', exact: true })).toBeEnabled();
  expect(await args(w, 'settings_set')).toEqual([]);
});

test('fast writing warns before it is turned on', async ({ page }) => {
  const w = await at(page, ADVICE);
  await toPage(page, 'MoonAgent');
  await page.getByRole('switch', { name: 'Fast writing' }).click();
  const ask = page.getByRole('alertdialog');
  await expect(ask).toContainText('5.9 GB');
  await ask.scrollIntoViewIfNeeded();
  await page.screenshot(shot('fast'));
  await ask.getByRole('button', { name: 'Cancel' }).click();
  expect(await args(w, 'engine_fast')).toEqual([]);
  await page.getByRole('switch', { name: 'Fast writing' }).click();
  await ask.getByRole('button', { name: /Download and turn on/ }).click();
  await expect.poll(() => args(w, 'engine_fast')).toEqual([{ id: 'qwen3.5:9b', on: true }]);
});

test('a code that came by e-mail is large in the notch and copied with one press', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460] });
  await w.emit('message', { id: 9, app: 'Outlook', from: 'Example', text: 'Your login code is 482 913', time: Date.now(), code: '482913' });
  await expect(page.locator('.mcode')).toHaveText('482913');
  await page.waitForTimeout(400);
  await page.screenshot(shot('code'));
  await page.evaluate(() => { (window as never as { took: string }).took = ''; Object.defineProperty(navigator, 'clipboard', { value: { writeText: (t: string) => { (window as never as { took: string }).took = t; return Promise.resolve(); } } }); });
  await page.locator('.ichip.go').click();
  await expect(page.locator('.ichip.go')).toContainText(/Copied/i);
});

test('the small listener is offered where Whisper waits for the name', async ({ page }) => {
  const st = { on: true, listening: true, engine: 'whisper', small: false, names: ['Hey Moon'], problem: '' };
  const w = await open(page, 'settings', { size: [1100, 900], answers: { wake_status: st, component_install: null } });
  await toPage(page, 'Dictation');
  const get = page.getByRole('button', { name: 'Download (32 MB)' });
  await get.scrollIntoViewIfNeeded();
  await page.screenshot(shot('ear'));
  await w.answer('wake_status', { ...st, small: true });
  await get.click();
  await expect.poll(() => args(w, 'component_install')).toMatchObject([{ id: 'ear' }]);
  await expect(get).toHaveCount(0);
  await expect(page.getByText('The small listener waits for the name')).toBeVisible();
});
