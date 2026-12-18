import { test, expect, open } from './tauri';

const SIZE: [number, number] = [750, 474];

// Ekosistem araması: one search finds what the other FoolMoon apps did lately (src-tauri/src/seen.rs).
test('the search finds pages, commands and downloads from across the family and opens one in its app', async ({ page }) => {
  const now = Date.now();
  const hits = [
    { app: 'moonbrowser', kind: 'page', title: 'Rust release notes', sub: 'https://blog.rust-lang.org/', at: now - 60_000, opens: true },
    { app: 'moonterm', kind: 'command', title: 'cargo build --release', sub: 'C:\\src\\rust-app', at: now - 120_000, opens: true },
    { app: 'moonget', kind: 'download', title: 'rust-1.90.msi', sub: 'C:\\Users\\me\\Downloads\\rust-1.90.msi', at: now - 180_000, opens: false },
  ];
  const w = await open(page, 'launcher', { size: SIZE, answers: { seen_find: hits, seen_open: null } });
  await page.locator('.sbar input').fill('rust');
  const pageRow = page.locator('.row', { hasText: 'Rust release notes' });
  await expect(pageRow).toBeVisible();
  await expect(pageRow).toContainText('MoonBrowser');
  await expect(page.locator('.row', { hasText: 'cargo build --release' })).toContainText('MoonTerm');
  // a download that is gone is still found, under its own folder name, but only offered to copy
  await expect(page.locator('.row', { hasText: 'rust-1.90.msi' })).toContainText('~\\Downloads');
  await pageRow.click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'seen_open').map(c => c.args)).toEqual([{ app: 'moonbrowser', at: now - 60_000 }]);
});

test('one letter asks nothing', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { seen_find: [] } });
  await page.locator('.sbar input').fill('r');
  await page.waitForTimeout(400);
  expect((await w.calls()).filter(c => c.cmd === 'seen_find').length).toBe(0);
});
