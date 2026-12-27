// Accounts connected with one press: OpenRouter for MoonAgent's work (Luna), ChatGPT only to talk (open to everybody).
import { test, expect, open, toPage } from './tauri';

const NO = { has: false, maker: false, forever: false, left: 0, tried: false, account: true };
const off = { on: false, email: '', model: '' };
const joined = { server: { id: 'or1', name: 'OpenRouter', base: 'https://openrouter.ai/api/v1', model: '' }, models: ['google/gemma-5-31b-it:free', 'z-ai/glm-latest:free', 'openai/gpt-x'] };
const size: [number, number] = [1000, 900];

test('a member who presses before the app knows of Luna is connected all the same', async ({ page }) => {
  const w = await open(page, 'settings', { size, answers: { luna_state: { __wait: 'known' }, router_state: null, chatgpt_state: off, router_connect: joined, server_save: { ...joined.server, model: 'z-ai/glm-latest:free' } } });
  await toPage(page, 'MoonAgent');
  await page.getByRole('region', { name: 'OpenRouter' }).getByRole('button', { name: 'Connect OpenRouter' }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('MoonAgent');
  await w.emit('known', { has: true });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'settings_set').at(-1)?.args).toMatchObject({ value: { moon_provider: 'custom:or1' } });
});

test('OpenRouter is connected with one press, and MoonAgent works with it from then on', async ({ page }) => {
  const w = await open(page, 'settings', { size, answers: { router_state: null, chatgpt_state: off, router_connect: joined, server_save: { ...joined.server, model: 'z-ai/glm-latest:free' } } });
  await toPage(page, 'MoonAgent');
  await page.getByRole('region', { name: 'OpenRouter' }).getByRole('button', { name: 'Connect OpenRouter' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'server_save').at(-1)?.args).toMatchObject({ server: { id: 'or1', model: 'z-ai/glm-latest:free' }, key: null });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'settings_set').at(-1)?.args).toMatchObject({ value: { moon_provider: 'custom:or1', moon_model: 'z-ai/glm-latest:free' } });
});

test('what was spent stands beside it, and a key that was ended says so', async ({ page }) => {
  const stand = { id: 'or1', model: 'z-ai/glm-latest', month: 1.25, left: 8.75, problem: '' };
  await open(page, 'settings', { size, answers: { router_state: stand, chatgpt_state: off } });
  await toPage(page, 'MoonAgent');
  const box = page.getByRole('region', { name: 'OpenRouter' });
  await expect(box).toContainText('$1.25 this month · $8.75 left');
  await expect(box.getByRole('button', { name: 'Connect' })).toHaveCount(0);
  await open(page, 'settings', { size, answers: { router_state: { ...stand, month: null, left: null, problem: 'The key is no longer valid.' }, chatgpt_state: off } });
  await toPage(page, 'MoonAgent');
  await expect(box).toContainText('no longer valid');
  await expect(box.getByRole('button', { name: 'Connect again' })).toBeEnabled();
});

test('without Luna OpenRouter leads to the Luna page, and ChatGPT is open all the same', async ({ page }) => {
  const w = await open(page, 'settings', { size, answers: { luna_state: NO, router_state: null, chatgpt_state: off, chatgpt_connect: { on: true, email: 'a@example.com', model: '', first: true }, chatgpt_models: [{ slug: 'm1', name: 'Model One' }, { slug: 'm2', name: 'Model Two' }], chatgpt_leave: true } });
  await toPage(page, 'MoonAgent');
  const gpt = page.getByRole('region', { name: 'ChatGPT' });
  await gpt.getByRole('button', { name: 'Continue with ChatGPT' }).click();
  // told once whose plan is used
  await expect(gpt.getByText('You’re using your ChatGPT plan')).toBeVisible();
  await gpt.getByRole('button', { name: 'Got it' }).click();
  await expect(gpt).toContainText('Using ChatGPT plan · a@example.com');
  await expect(gpt.getByRole('button', { name: 'Manage usage' })).toBeVisible();
  await gpt.getByLabel('ChatGPT model').selectOption('m2');
  expect((await w.calls()).filter(c => c.cmd === 'chatgpt_model').at(-1)?.args).toMatchObject({ model: 'm2' });
  await gpt.getByRole('button', { name: 'Sign out' }).click();
  await gpt.getByRole('button', { name: 'Are you sure?' }).click();
  await expect(gpt.getByRole('button', { name: 'Continue with ChatGPT' })).toBeVisible();
  // the same account again, or another
  await expect(gpt).toContainText('a@example.com');
  await gpt.getByRole('button', { name: 'Another account' }).click();
  expect((await w.calls()).filter(c => c.cmd === 'chatgpt_connect').at(-1)?.args).toMatchObject({ other: true });

  await page.getByRole('region', { name: 'OpenRouter' }).getByRole('button', { name: 'Connect OpenRouter' }).click();
  await expect(page.locator('.lunap')).toBeVisible();
  expect((await w.calls()).some(c => c.cmd === 'router_connect')).toBe(false);
});

test('the Luna page leads to where OpenRouter is connected', async ({ page }) => {
  await open(page, 'settings', { size });
  await toPage(page, 'Luna');
  await page.locator('.luna-parts li', { hasText: 'OpenRouter' }).getByRole('button').click();
  await expect(page.getByRole('region', { name: 'OpenRouter' })).toBeInViewport();
});

test('ChatGPT is there in the notch as soon as it is connected, and says whose plan is used', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.agent', 'chatgpt'));
  const moon = { id: 'moon', name: 'MoonAgent', installed: true }, gpt = (installed: boolean) => ({ id: 'chatgpt', name: 'ChatGPT', installed });
  const w = await open(page, 'notch', { size: [680, 420], answers: { agents_list: [moon, gpt(true)], agent_prompt: 'end_turn' } });
  await w.emit('agents-changed', null);
  await w.emit('agent-ask', { agent: 'chatgpt', text: 'hello' });
  await w.emit('acp-update', { agent: 'chatgpt', update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'Hello!' } } });
  await page.locator('.sayb').click();
  const plan = page.getByRole('button', { name: /Using ChatGPT plan/ });
  await expect(plan).toBeVisible();
  await plan.click();
  expect((await w.calls()).filter(c => /open/.test(c.cmd)).at(-1)?.args).toMatchObject({ target: 'https://chatgpt.com/settings/usage' });
});

test('a page that opens a second time says why, and the next try begins without that', async ({ page }) => {
  const w = await open(page, 'settings', { size, answers: { router_state: null, chatgpt_state: off, chatgpt_connect: { __wait: 'back' } } });
  await toPage(page, 'MoonAgent');
  const box = page.getByRole('region', { name: 'ChatGPT' }), go = box.getByRole('button', { name: 'Continue with ChatGPT' });
  await go.click();
  await expect(box.getByRole('status')).toContainText('Sign in and allow it');
  await w.emit('chatgpt-again');
  await expect(box.getByRole('status')).toContainText('Choose the same account and workspace as before');
  await w.emit('back', null);
  await expect(box.getByRole('status')).toHaveCount(0);
  await go.click();
  await expect(box.getByRole('status')).toContainText('Sign in and allow it');
});
