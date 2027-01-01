// Who listens through the microphone or looks through the camera, said on the notch.
import { test, expect, open } from './tauri';

test('a program at the camera or the microphone is named on the notch', async ({ page }) => {
  const app = await open(page, 'notch', { answers: { uses_now: [] } });
  await expect(page.locator('.pill')).toBeVisible();
  await expect(page.locator('.usesb')).toHaveCount(0);
  await app.emit('uses', [{ name: 'Zoom', mic: true, cam: true }, { name: 'Recorder', mic: true, cam: false }]);
  await expect(page.getByRole('button', { name: 'Zoom is using your camera and microphone' })).toBeVisible();
  if (process.env.SHOTS) { await page.waitForTimeout(700); await page.screenshot({ path: 'test-results/look/uses.png', clip: { x: 0, y: 0, width: page.viewportSize()!.width, height: 90 } }); }
  await page.locator('.pill').hover(); await app.emit('notch-hover', true);
  await expect(page.locator('.usesb').first()).toContainText('Zoom');
  if (process.env.SHOTS) { await page.waitForTimeout(700); await page.screenshot({ path: 'test-results/look/uses2.png', clip: { x: 0, y: 0, width: page.viewportSize()!.width, height: 90 } }); }
  await page.getByRole('button', { name: 'Recorder is listening through your microphone' }).click();
  await expect.poll(async () => (await app.calls()).some(c => JSON.stringify(c.args ?? {}).includes('ms-settings:privacy-microphone'))).toBe(true);
  await app.emit('uses', []);
  await expect(page.locator('.usesb')).toHaveCount(0);
});
