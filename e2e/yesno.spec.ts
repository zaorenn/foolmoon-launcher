import { test, expect } from '@playwright/test';
import { open } from './tauri';

const ASKS = { agent: 'moon', id: 'moon-7', toolCall: { toolCallId: 'a', title: 'Close Chrome', kind: 'execute', rawInput: {} }, options: [{ optionId: 'allow', name: 'Allow', kind: 'allow_once' }, { optionId: 'reject', name: 'Deny', kind: 'reject_once' }] };

for (const [yes, option] of [[true, 'allow'], [false, 'reject']] as const) test(`"${yes ? 'yes' : 'no'}" said aloud answers the card and asks no model`, async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460] });
  const args = async (cmd: string) => (await w.calls()).filter(c => c.cmd === cmd).map(c => c.args);
  await w.emit('acp-permission', ASKS);
  await expect.poll(() => args('perm_open')).toEqual([{ id: 'moon-7', title: 'Close Chrome', wait: false, aloud: false, muted: false }]);
  // asked for by typing: nothing about the voice
  await expect(page.locator('.perm .pears')).toHaveCount(0);
  // while it listens the question stays readable
  await w.emit('dict-state', { state: 'listening', agent: true, engine: 'whisper', text: '' });
  await expect(page.locator('.perm b')).toHaveText('Close Chrome');
  await expect(page.locator('.perm .pears')).toBeVisible();
  // neither yes nor no, or an answer to another card: nothing is pressed
  await w.emit('perm-said', { id: 'moon-7', yes: null, text: 'hm' });
  await w.emit('perm-said', { id: 'moon-1', yes });
  await page.waitForTimeout(150);
  expect(await args('agent_permission')).toEqual([]);
  await w.emit('perm-said', { id: 'moon-7', yes });
  await expect.poll(() => args('agent_permission')).toEqual([{ agent: 'moon', id: 'moon-7', option }]);
  await expect.poll(() => args('perm_over')).toEqual([{ id: 'moon-7' }]);
  expect(await args('agent_prompt')).toEqual([]);
});

test('while it listens without the name, the card says so', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { perm_open: true } });
  await w.emit('notch-hover', true);
  await w.emit('acp-permission', ASKS);
  await expect(page.locator('.perm .pears')).toHaveText('Say “yes” or “no”');
});

test('a question asked for by voice says how to answer it, and does not open the microphone', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { agent_prompt: { __wait: 'said' } } });
  await w.emit('agent-ask', { agent: 'moon', text: 'close Chrome', voice: true });
  await w.emit('acp-permission', ASKS);
  await expect(page.locator('.perm .pears')).toContainText('Shift+Right Alt');
  await expect(page.locator('.perm .pears')).toContainText('Hey Moon, yes');
  const cmds = (await w.calls()).map(c => c.cmd);
  expect(cmds).toContain('perm_open');
  expect(cmds).not.toContain('talk_listen');
});
