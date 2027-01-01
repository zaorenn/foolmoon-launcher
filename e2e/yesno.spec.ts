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

const JOB = { ...ASKS, phrase: 'close Chrome' };

test('a dangerous job is not allowed by a yes: the card stays and says what to say', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { perm_open: true } });
  await w.emit('notch-hover', true);
  await w.emit('acp-permission', JOB);
  await expect(page.locator('.perm .pears')).toHaveText('Say “close Chrome” or “no”');
  await w.emit('perm-said', { id: 'moon-7', yes: null, needs: 'close Chrome' });
  await expect(page.locator('.perm .pears.needs')).toHaveText('Say “close Chrome” or “no”');
  const answers = async () => (await w.calls()).filter(c => c.cmd === 'agent_permission').map(c => c.args);
  expect(await answers()).toEqual([]);
  // the job itself, said: allowed. (Which words count is yesno.rs's to say)
  await w.emit('perm-said', { id: 'moon-7', yes: true });
  await expect.poll(answers).toEqual([{ agent: 'moon', id: 'moon-7', option: 'allow' }]);
});

test('one click allows a dangerous job', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460] });
  await w.emit('notch-hover', true);
  await w.emit('acp-permission', JOB);
  await page.locator('.perm .ok').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'agent_permission').map(c => c.args.option)).toEqual(['allow']);
});

test('what cannot be taken back is pressed and held, with the mouse or with Enter', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460] });
  const options = async () => (await w.calls()).filter(c => c.cmd === 'agent_permission').map(c => c.args.option);
  await w.emit('notch-hover', true);
  await w.emit('acp-permission', { ...JOB, hold: true });
  const ok = page.locator('.perm .hold');
  await ok.click();
  await expect(ok).toHaveText('Slide or hold');
  await ok.press('Enter');
  await page.waitForTimeout(1200);
  expect(await options()).toEqual([]);
  await ok.hover();
  await page.mouse.down();
  await page.waitForTimeout(500);
  expect(await options()).toEqual([]);
  await expect.poll(options).toEqual(['allow']);
  await page.mouse.up();
  await w.emit('acp-permission', { ...JOB, id: 'moon-8', hold: true });
  await ok.focus();
  await page.keyboard.down('Enter');
  await expect.poll(options).toEqual(['allow', 'allow']);
  await page.keyboard.up('Enter');
  // slid: half the way is no answer, the whole way is
  await w.emit('acp-permission', { ...JOB, id: 'moon-10', hold: true });
  await expect(ok).toHaveText('Allow');
  const b = (await ok.boundingBox())!, y = b.y + b.height / 2;
  for (const [to, n] of [[b.x + b.width / 2, 2], [b.x + b.width + 4, 3]]) {
    await page.mouse.move(b.x + 14, y);
    await page.mouse.down();
    await page.mouse.move(to, y, { steps: 6 });
    await page.waitForTimeout(n === 2 ? 1200 : 0);
    if (n === 2) await page.screenshot({ path: test.info().outputPath('slide.png') });
    expect((await options()).length).toBe(n);
    await page.mouse.up();
  }
  // no is always one press
  await w.emit('acp-permission', { ...JOB, id: 'moon-9', hold: true });
  await page.locator('.perm .no').click();
  await expect.poll(options).toEqual(['allow', 'allow', 'allow', 'reject']);
});
