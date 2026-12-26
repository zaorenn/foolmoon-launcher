// An answer in the notch: one line, lit as it is said. The notch grows to the sides and never down.
import { expect, open, test } from './tauri';

const chunk = (text: string) => ({ agent: 'moon', update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } } });
const words = (text: string, ms = 90) => { let at = 0; return text.split(' ').map((w, i) => { const from = text.indexOf(w, at); at = from + w.length; return { start_ms: i * ms, from, to: at }; }); };

async function ask(page: import('@playwright/test').Page, look: object = {}) {
  await page.addInitScript(l => localStorage.setItem('fm.look', JSON.stringify({ ...JSON.parse(localStorage.getItem('fm.look') ?? '{}'), ...l })), look);
  const w = await open(page, 'notch', { size: [1160, 520], answers: { agent_prompt: { __wait: 'turn-end' }, tts_speak: 7 } });
  await w.emit('agent-ask', { agent: 'moon', text: 'What is on today?' });
  return w;
}
const size = (page: import('@playwright/test').Page) => page.locator('.stage .pill').evaluate(e => ({ w: (e as HTMLElement).offsetWidth, h: (e as HTMLElement).offsetHeight }));

test('an answer widens the notch, word by word, and leaves its height alone', async ({ page }) => {
  const w = await ask(page);
  const pill = page.locator('.stage .pill.say');
  await expect(pill).toBeVisible();
  const heights: number[] = [];
  const see = async () => heights.push((await size(page)).h);
  await see();
  const one = 'You have two meetings today.';
  await w.emit('acp-update', chunk(one + ' '));
  await w.emit('tts-start', { id: 7, text: one, words: words(one) });
  await expect(page.locator('.sayt')).toHaveText(one);
  await expect(page.locator('.sayt .now')).toHaveCount(1);
  for (let i = 0; i < 6; i++) { await see(); await page.waitForTimeout(60); }
  const short = (await size(page)).w;
  const two = 'The first is at ten with the design team about the new taskbar, and the second one is at three in the afternoon with Ada, who wants to hear how the notch is coming along this week.';
  await w.emit('tts-end', 7);
  await w.emit('acp-update', chunk(two + ' '));
  await w.emit('tts-start', { id: 7, text: two, words: words(two, 40) });
  await expect(page.locator('.sayt')).toHaveText(two);
  for (let i = 0; i < 10; i++) { await see(); await page.waitForTimeout(60); }
  const long = await size(page);
  expect(long.w).toBeGreaterThan(short + 150);
  expect(long.w).toBeLessThanOrEqual(780);
  expect(new Set(heights)).toEqual(new Set([32]));
  // the word being said stays inside the notch however long the sentence is
  await expect(page.locator('.sayt .w').last()).toHaveClass(/now/);
  await page.waitForTimeout(500);
  const [box, word] = await Promise.all([page.locator('.sayl').boundingBox(), page.locator('.sayt .now').boundingBox()]);
  expect(word!.x).toBeGreaterThanOrEqual(box!.x);
  expect(word!.x + word!.width).toBeLessThanOrEqual(box!.x + box!.width + 1);
});

test('a click opens the whole answer, a question for the user opens by itself', async ({ page }) => {
  const w = await ask(page);
  await w.emit('acp-update', chunk('Two meetings. '));
  await page.locator('.sayb').click();
  await expect(page.locator('.pill.agent')).toBeVisible();
  await w.emit('agent-ask', { agent: 'moon', text: 'Delete the old report' });
  await expect(page.locator('.pill.say')).toBeVisible();
  await w.emit('acp-permission', { agent: 'moon', id: 1, toolCall: { title: 'Delete report.docx', kind: 'delete' }, options: [{ optionId: 'a', name: 'Allow', kind: 'allow_once' }, { optionId: 'r', name: 'No', kind: 'reject_once' }] });
  await expect(page.locator('.pill.agent .perm')).toBeVisible();
});

test('it stops from the line, and the setting brings the card back', async ({ page }) => {
  const w = await ask(page);
  await page.locator('.sayb').getByRole('button', { name: 'Stop' }).click();
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'agent_cancel')).toBe(true);
});

test('with the setting the answer opens downwards as before', async ({ page }) => {
  await ask(page, { notchSay: 'card' });
  await expect(page.locator('.pill.agent')).toBeVisible();
  await expect(page.locator('.pill.say')).toHaveCount(0);
});
