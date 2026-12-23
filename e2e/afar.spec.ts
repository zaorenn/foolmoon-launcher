// Moon from another room: what the phone asked is answered to it, and its yes or no presses the notch's own card.
import { expect, test } from '@playwright/test';
import { open } from './tauri';

const ASKS = { agent: 'moon', id: 'moon-3', toolCall: { toolCallId: 't1', title: 'Move “old notes” to the recycle bin', kind: 'delete', rawInput: {}, detail: 'Remove-Item D:\\notes\\old -Recurse' }, options: [{ optionId: 'allow', name: 'Allow', kind: 'allow_once' }, { optionId: 'reject', name: 'Deny', kind: 'reject_once' }] };

test('the answer to a sentence from the phone goes back in plain words', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { agent_prompt: 'end_turn' } });
  await w.emit('agent-ask', { agent: 'moon', text: 'What is playing?', afar: true });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'away_agent').map(c => c.args)).toEqual([{ text: 'What is playing?', answer: '', failed: false }]);
});

test('a sentence that could not be done says so on the phone too', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { agent_prompt: { __err: 'No model is set up' } } });
  await w.emit('agent-ask', { agent: 'moon', text: 'Tidy my desktop', afar: true });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'away_agent').map(c => c.args)).toEqual([{ text: 'Tidy my desktop', answer: 'No model is set up', failed: true }]);
});

for (const yes of [true, false]) test(`a question is answered from the phone: ${yes ? 'yes' : 'no'}`, async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460] });
  const args = async (cmd: string) => (await w.calls()).filter(c => c.cmd === cmd).map(c => c.args);
  await w.emit('acp-permission', ASKS);
  await expect.poll(() => args('afar_ask')).toEqual([{ id: 'moon-3', title: ASKS.toolCall.title, detail: ASKS.toolCall.detail, wait: false }]);
  // the answer to another question presses nothing
  await w.emit('afar-allow', { id: 'moon-2', yes: true });
  await page.waitForTimeout(150);
  expect(await args('agent_permission')).toEqual([]);
  await w.emit('afar-allow', { id: 'moon-3', yes });
  await expect.poll(() => args('agent_permission')).toEqual([{ agent: 'moon', id: 'moon-3', option: yes ? 'allow' : 'reject' }]);
  await expect.poll(() => args('afar_over')).toEqual([{ id: 'moon-3' }]);
});
