import { test, expect, open } from './tauri';

const item = (key: string, title: string, more: object = {}) => ({ key, title, sub: '', kind: 'switch', value: false, default: false, choices: [], range: null, words: '', later: false, ...more });
const files = {
  id: 'moonfiles', name: 'MoonFiles', running: true, ready: true, wishes: {},
  sheet: { app: 'moonfiles', version: '1.0.0', lang: 'en', pages: [
    { id: 'general/language', title: 'Language', part: 'General', open: '--settings', items: [
      item('lang', 'Interface language', { kind: 'choice', value: 0, default: 0, choices: [{ value: 0, label: 'System' }, { value: 1, label: 'Türkçe' }] }),
    ] },
    { id: 'tabs/tabs', title: 'Tabs', part: 'Tabs', open: '--settings', items: [
      // (as an app writes one: what is empty is left out)
      { key: 'beside', title: 'New tabs beside the current one', kind: 'switch', value: false, default: false }, item('name', 'Tab name', { kind: 'text', value: 'Home', default: 'Home' }),
      item('width', 'Tab width', { kind: 'number', value: 200, default: 180, range: { min: 80, max: 400, step: 1 } }),
    ] },
    { id: 'tabs/twin', title: 'Twin pane', part: 'Tabs', open: '--settings', items: [item('twin', 'Open in two panes', { later: true })] },
  ] },
};
const term = {
  id: 'moonterm', name: 'MoonTerm', running: false, ready: true, wishes: { blur: true },
  sheet: { app: 'moonterm', version: '1.0.0', lang: 'en', pages: [{ id: 'look', title: 'Look', part: '', open: '', items: [
    item('blur', 'Blurred background'), item('fade', 'Opacity', { kind: 'slider', value: 0.8, default: 1, range: { min: 0.1, max: 1, step: 0.05 } }),
  ] }] },
};
const none = { id: 'moonget', name: 'MoonGet', running: false, ready: false, wishes: {}, sheet: { app: '', version: '', lang: '', pages: [] } };
const answers = { appsets: [files, term, none], appset_wish: null, appset_open: null };
const start = async (page: Parameters<typeof open>[0]) => {
  const at = await open(page, 'settings', { size: [960, 680], answers });
  return async (cmd: string) => (await at.calls()).filter(c => c.cmd === cmd).map(c => c.args as Record<string, unknown>);
};
const apps = (page: Parameters<typeof open>[0]) => page.locator('nav > button.gr', { hasText: 'Apps' }).click();

test('an app of the family has its settings here, and a change is asked of the app', async ({ page }) => {
  const called = await start(page);
  await apps(page);
  await expect(page.locator('nav > button.in')).toHaveText(['MoonFiles', 'MoonTerm', 'MoonGet']);
  await expect(page.locator('main .field')).toContainText('Interface language');
  await page.locator('main .sel').selectOption({ label: 'Türkçe' });
  await page.getByRole('tab', { name: 'Tabs' }).first().click();
  const row = page.locator('main .field', { hasText: 'New tabs beside' });
  await row.locator('.sw').click();
  await expect(row.locator('.sw')).toHaveClass(/\bon\b/);
  const width = page.locator('main .field', { hasText: 'Tab width' });
  await page.evaluate(() => { const now = Date.now(); Date.now = () => now; });
  await width.locator('input').fill('9999');
  await width.locator('input').press('Enter');
  await expect(width.locator('input')).toHaveValue('400');
  await width.locator('.as-back').click();
  await expect(width.locator('input')).toHaveValue('180');
  expect((await called('appset_wish')).map(c => [c.app, c.key, c.value])).toEqual([
    ['moonfiles', 'lang', 1], ['moonfiles', 'beside', true], ['moonfiles', 'width', 400], ['moonfiles', 'width', null],
  ]);
  await row.locator('.sw').focus();
  // (two changes of one setting right after each other are one step: 'right after' is not left to how busy the PC is)
  await page.keyboard.press('Control+z');
  await expect(width.locator('input')).toHaveValue('200');
});

test('a closed app says when a change is applied, and one with no settings yet can be opened', async ({ page }) => {
  const called = await start(page);
  await apps(page);
  await page.locator('nav > button.in', { hasText: 'MoonTerm' }).click();
  await expect(page.locator('main')).toContainText('MoonTerm is closed');
  const blur = page.locator('main .field', { hasText: 'Blurred background' });
  await expect(blur.locator('.sw')).toHaveClass(/\bon\b/);
  await expect(blur).toContainText('Applied when MoonTerm opens');
  await page.locator('nav > button.in', { hasText: 'MoonGet' }).click();
  await page.locator('main .btn', { hasText: 'Open MoonGet' }).click();
  expect((await called('appset_open')).map(c => c.app)).toEqual(['moonget']);
});

test('an app with a great many settings shows the most used first, and all of them when asked', async ({ page }) => {
  const rest = Array.from({ length: 30 }, (_, n) => item(`rare${n}`, `Rare ${n}`, n === 7 ? { value: true } : {}));
  const many = { ...term, running: true, wishes: {}, sheet: { ...term.sheet, pages: [
    { id: 'look', title: 'Look', part: '', open: '', items: ['theme', 'font_size', 'cursor_style', 'copy_on_select'].map(k => item(k, `Known ${k}`)) },
    { id: 'more', title: 'More', part: '', open: '', items: rest },
  ] } };
  await open(page, 'settings', { size: [960, 680], answers: { ...answers, appsets: [many] } });
  await apps(page);
  const rows = page.locator('main .field');
  await expect(rows).toHaveCount(5);
  // what one has changed is there too, and stays while it is put back
  const mine = page.locator('main .field', { hasText: 'Rare 7' });
  await mine.locator('.as-back').click();
  await expect(mine.locator('.sw')).not.toHaveClass(/\bon\b/);
  await page.locator('.as-find input').fill('rare 12');
  await expect(rows).toHaveCount(1);
  await page.locator('.as-find input').fill('');
  await page.getByRole('button', { name: 'Show all 34 settings' }).click();
  await expect(rows).toHaveCount(4);
  await page.getByRole('tab', { name: 'More' }).click();
  await expect(rows).toHaveCount(30);
  await page.reload();
  await apps(page);
  await expect(page.getByRole('tab', { name: 'More' })).toBeVisible();
  await page.getByRole('button', { name: 'Show only the most used' }).click();
  await expect(rows).toHaveCount(4 + 1);
});

test('the search finds a setting of another app and goes to its page', async ({ page }) => {
  await start(page);
  await page.locator('.find input').fill('two panes');
  await page.locator('.fhit', { hasText: 'Open in two panes' }).click();
  await expect(page.locator('nav > button.on')).toHaveText('MoonFiles');
  await expect(page.locator('main .field.found')).toContainText('Open in two panes');
});
