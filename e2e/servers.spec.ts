// Settings ▸ MoonAgent ▸ servers: a key pasted on its own finds its service, and goes to that service only.
import { test, expect, open, toPage } from './tauri';

test('an NVIDIA key pasted in the box picks the service, is tried, and is one press from being used', async ({ page }) => {
  const key = 'nvapi-' + 'x'.repeat(40);
  const w = await open(page, 'settings', { size: [1100, 900], answers: { servers_list: [], server_probe: { ok: true, models: ['moonshotai/kimi-k3.1-pro', 'qwen/qwen4-35b-a3b', 'z-ai/glm-5.3-flash'], error: '' }, server_save: { id: 's1', name: 'NVIDIA', base: 'https://integrate.api.nvidia.com/v1', model: 'z-ai/glm-5.3-flash' } } });
  await toPage(page, 'MoonAgent');
  const box = page.getByLabel(/^Paste an API key here/);
  await box.fill('some-key-of-nobody-knows');
  await expect(page.getByText(/cannot be told by its looks/)).toBeVisible();
  const asked = async (cmd: string) => (await w.calls()).filter(c => c.cmd === cmd).map(c => c.args);
  expect(await asked('server_probe')).toEqual([]);
  await box.fill(key);
  const form = page.locator('.srvform');
  await expect(form.locator('select').first()).toHaveValue('nvidia');
  await expect(form).toContainText('Connected · 3 models');
  await expect(form.locator('select').last()).toHaveValue('z-ai/glm-5.3-flash');
  expect(await asked('server_probe')).toEqual([{ base: 'https://integrate.api.nvidia.com/v1', key, id: null }]);
  if (process.env.SHOTS) await form.screenshot({ path: 'test-results/look/nvidia.png' });
  await form.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => asked('server_save')).toHaveLength(1);
  await expect(form).toHaveCount(0);
});
