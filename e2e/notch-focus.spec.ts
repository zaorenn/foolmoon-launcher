import { expect, test } from '@playwright/test';
import { open } from './tauri';

const focus = () => ({ id: 1, label: 'Focus', ends: Date.now() + 25 * 60_000, secs: 1500 });
const message = (id: number, from: string, text: string) => ({ id, app: 'WhatsApp', from, text, time: Date.now() });

test('a focus session holds messages back and gives them when it ends', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { timers_list: [focus()] } });
  const chip = page.locator('.stage .tmr').first();
  await expect(chip).toContainText(/2[45]:\d\d/);
  await w.emit('message', message(1, 'Ada', 'Lunch?'));
  await w.emit('message', message(2, 'Can', 'Call me when you can'));
  // nothing opens; the timer says two wait
  await page.waitForTimeout(300);
  await expect(page.locator('.mtext')).toHaveCount(0);
  await expect(chip.locator('em.held')).toHaveText('+2');
  // the session ends: the last one, saying how many came
  await w.emit('timers', []);
  await expect(page.locator('.mtext')).toHaveText('Call me when you can');
  await expect(page.locator('.mhead .who small')).toHaveText('2 messages came during focus');
});

test('without a focus session a message shows at once', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { timers_list: [{ id: 2, label: 'Tea', ends: Date.now() + 60_000, secs: 60 }] } });
  await expect(page.locator('.stage .tmr').first()).toBeVisible();
  await w.emit('message', message(3, 'Ada', 'Lunch?'));
  await expect(page.locator('.mtext')).toHaveText('Lunch?');
  await expect(page.locator('.mhead .who small')).toHaveText('WhatsApp');
});
