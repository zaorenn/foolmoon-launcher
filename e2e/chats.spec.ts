// The conversations window: whoever answered, in one place; who answers next; files and skills.
import { expect, open, test } from './tauri';

const now = Date.now();
const AGENTS = [{ id: 'moon', name: 'MoonAgent', installed: true }, { id: 'chatgpt', name: 'ChatGPT', installed: true }, { id: 'hermes', name: 'Hermes', installed: true }, { id: 'codex', name: 'Codex', installed: false }];
const CHATS = [
  { id: 'c1', title: 'Weather in Izmir', updated: now - 60_000, asked: 1, last: 'Sunny', current: true, by: 'moon' },
  { id: 'c2', title: 'A poem about the moon', updated: now - 7_200_000, asked: 2, last: 'Silver', current: false, by: 'chatgpt' },
  { id: 'c3', title: 'Tidy the project folder', updated: now - 9_000_000, asked: 3, last: 'Done', current: false, by: 'hermes' },
];
const SAID = [{ role: 'user', text: 'weather in Izmir' }, { role: 'assistant', text: 'Sunny, 24°', model: 'deepseek/deepseek-v4:free' }, { role: 'user', text: 'and a poem\nFiles: moon.png' }, { role: 'assistant', text: 'Silver on the sill', by: 'chatgpt' }];
const PROVS = [{ kind: 'foolmoon', name: 'FoolMoon', base: 'a', models: ['qwen3-8b.gguf', 'gemma-3-12b'], running: true, installed: true }, { kind: 'custom:openrouter', name: 'OpenRouter', base: 'b', models: ['deepseek/deepseek-v4:free', ...Array.from({ length: 40 }, (_, i) => `acme/model-${i}`)], running: true, installed: true }];
const start = (page: import('@playwright/test').Page, more: object = {}, size: [number, number] = [1120, 740]) =>
  open(page, 'chat', { size, answers: { agents_list: AGENTS, chats_list: CHATS, moon_history: SAID, moon_detect: PROVS, chatgpt_state: { on: true, email: 'a@b.c', model: 'gpt-5.5' }, chatgpt_models: [{ slug: 'gpt-5.5', name: 'GPT-5.5' }, { slug: 'gpt-5.5-mini', name: 'GPT-5.5 mini' }], ...more } });
type W = { calls(): Promise<{ cmd: string; args: unknown }[]> };
const asks = (w: W) => w.calls().then(c => c.filter(x => x.cmd === 'plugin:event|emit' && (x.args as { event: string }).event === 'agent-ask').map(x => (x.args as { payload: unknown }).payload));
const calls = (w: W, cmd: string) => w.calls().then(c => c.filter(x => x.cmd === cmd).map(x => x.args));

test('every conversation is there, whoever answered, and one opened goes on with the same one', async ({ page }) => {
  const w = await start(page);
  await expect(page.locator('.side .item')).toHaveCount(3);
  await expect(page.locator('.msg.ai .by')).toHaveText(['MoonAgent · deepseek-v4', 'ChatGPT']);
  await expect(page.locator('.msg.user .ubf')).toHaveText('moon.png');
  const kinds = page.locator('.kinds');
  await kinds.getByRole('button', { name: 'Hermes' }).click();
  await expect(page.locator('.side .item')).toHaveCount(1);
  await kinds.getByRole('button', { name: 'All' }).click();
  await page.locator('.side .item', { hasText: 'A poem' }).click();
  await expect(page.locator('.whob')).toContainText('ChatGPT');
  expect(await calls(w, 'agent_choose')).toEqual([{ id: 'chatgpt' }]);
  await page.locator('.composer textarea').fill('another one');
  await page.keyboard.press('Enter');
  await expect.poll(() => asks(w)).toEqual([{ agent: 'chatgpt', text: 'another one' }]);
  // its answer runs here too
  await w.emit('acp-update', { agent: 'chatgpt', update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'Low and round' } } });
  await expect(page.locator('.msg.ai.live')).toContainText('Low and round');
});

test('who answers is chosen under the box: a model of a service, ChatGPT or another assistant', async ({ page }) => {
  const w = await start(page);
  await page.locator('.whob').click();
  const menu = page.getByRole('menu');
  await expect(menu.getByRole('group', { name: 'OpenRouter' }).getByRole('menuitemradio')).toHaveCount(5);
  await expect(menu).toContainText('36 more models');
  await expect(menu).not.toContainText('Codex');
  await menu.getByLabel('Find a model').fill('model-37');
  await menu.getByRole('menuitemradio', { name: 'model-37' }).click();
  await expect(menu).toHaveCount(0);
  await expect.poll(async () => (await calls(w, 'settings_set')).at(-1)).toMatchObject({ value: { moon_provider: 'custom:openrouter', moon_model: 'acme/model-37' } });
  await expect(page.locator('.whob')).toContainText('model-37');
  await page.locator('.whob').click();
  await menu.getByRole('menuitemradio', { name: 'GPT-5.5 mini' }).click();
  expect((await calls(w, 'chatgpt_model')).at(-1)).toEqual({ model: 'gpt-5.5-mini' });
  await expect(page.locator('.whob')).toContainText('GPT-5.5 mini');
  await expect(page.locator('.note')).toHaveText('Using ChatGPT plan · Manage usage');
  await page.getByRole('button', { name: 'Manage usage' }).click();
  expect((await calls(w, 'open_link')).at(-1)).toEqual({ target: 'https://chatgpt.com/settings/usage' });
  await page.locator('.whob').click();
  await page.keyboard.press('Escape');
  await expect(menu).toHaveCount(0);
  await expect(page.locator('.cw')).toBeVisible();
});

test('files go along: MoonAgent is told where they are, ChatGPT is given them', async ({ page }) => {
  const w = await start(page, { chat_pick: ['C:\\Users\\me\\plan.txt', 'C:\\Users\\me\\moon.png'] });
  await page.getByRole('button', { name: 'Add files' }).click();
  await expect(page.locator('.given span')).toHaveCount(2);
  await page.getByRole('button', { name: 'Take out: moon.png' }).click();
  await page.getByRole('button', { name: 'Send' }).click();
  await expect.poll(() => asks(w)).toEqual([{ agent: 'moon', text: 'Look at these files.\nFiles: C:\\Users\\me\\plan.txt' }]);
  await expect(page.locator('.given')).toHaveCount(0);
  await w.emit('acp-status', { agent: 'moon', state: 'idle' });
  await expect(page.getByRole('button', { name: 'Send' })).toBeVisible();
  await page.locator('.whob').click();
  await page.getByRole('menuitemradio', { name: 'GPT-5.5', exact: true }).click();
  await page.getByRole('button', { name: 'Add files' }).click();
  await page.locator('.composer textarea').fill('what is this');
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await asks(w)).at(-1)).toEqual({ agent: 'chatgpt', text: 'what is this\nFiles: plan.txt · moon.png', files: ['C:\\Users\\me\\plan.txt', 'C:\\Users\\me\\moon.png'] });
});

test('the search looks into what was said, and "/" offers the skills', async ({ page }) => {
  await start(page, { chats_find: [{ id: 'c3', text: '…moved the invoices to 2026…' }], skills_list: [{ name: 'invoice', description: 'Writes an invoice', path: '' }, { name: 'trip', description: 'Plans a trip', path: '' }] });
  await page.locator('.side .find input').fill('invoices');
  await expect(page.locator('.side .item')).toHaveCount(1);
  await expect(page.locator('.side .item')).toContainText('moved the invoices to 2026');
  await page.locator('.side .find input').fill('');
  const box = page.locator('.composer textarea');
  await box.fill('/');
  await expect(page.getByRole('listbox', { name: 'Skills' }).getByRole('option')).toHaveCount(2);
  await box.fill('/tr');
  await page.keyboard.press('Enter');
  await expect(box).toHaveValue('Use the skill “trip”: ');
});
