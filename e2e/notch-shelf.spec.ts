// Evrensel Raf: the notch's shelf is the family's: files, and the links and text other apps put there.
import { test, expect, open } from './tauri';

const FILE = { kind: 'file', path: 'C:\\Users\\ada\\plan.pdf', name: 'plan.pdf', dir: false, size: 10, exists: true, added: 3, from: 'moonfiles', thumb: null };
const LINK = { kind: 'link', path: 'https://rust-lang.org/learn', name: 'rust-lang.org/learn', dir: false, size: 27, exists: true, added: 2, from: 'moonbrowser', thumb: null };
const TEXT = { kind: 'text', path: 'cargo build --release', name: 'cargo build --release', dir: false, size: 21, exists: true, added: 1, from: 'moonbrowser', thumb: null };

async function shelf(page: import('@playwright/test').Page, answers: Record<string, unknown>) {
  const w = await open(page, 'notch', { size: [680, 460], answers });
  await expect(async () => {
    await w.emit('notch-keys');
    await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
  }).toPass();
  await page.getByRole('button', { name: 'Shelf', exact: true }).click();
  return w;
}

test('files, links and text from the other apps are on the one shelf', async ({ page }) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  const w = await shelf(page, { shelf_list: [FILE, LINK, TEXT], shelf_remove: [FILE, TEXT], open_target: null });
  const tiles = page.locator('.shelf .tile');
  await expect(tiles).toHaveCount(3);
  await expect(tiles.nth(1)).toContainText('rust-lang.org/learn');
  // a link opens with its button
  await tiles.nth(1).hover();
  await tiles.nth(1).getByTitle('Open the link').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'open_target').map(c => c.args)).toEqual([{ target: 'https://rust-lang.org/learn' }]);
  // text is copied with a click
  await tiles.nth(2).click();
  await expect(tiles.nth(2)).toContainText('Copied');
  await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe('cargo build --release');
  // and goes as the files do, by its key
  await tiles.nth(1).hover();
  await tiles.nth(1).getByTitle('Remove from shelf').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'shelf_remove').map(c => c.args)).toEqual([{ paths: ['https://rust-lang.org/learn'] }]);
  await expect(tiles).toHaveCount(2);
  // Copy all is for the files only
  await page.locator('.shelf .shead').getByTitle('Copy all').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'shelf_copy').map(c => c.args)).toEqual([{ paths: ['C:\\Users\\ada\\plan.pdf'] }]);
});

test('what another app puts on the shelf shows up without asking', async ({ page }) => {
  const w = await shelf(page, { shelf_list: [FILE] });
  await expect(page.locator('.shelf .tile')).toHaveCount(1);
  await w.answer('shelf_list', [LINK, FILE]);
  await w.emit('shelf-changed');
  await expect(page.locator('.shelf .tile')).toHaveCount(2);
  await expect(page.locator('.shelf .tile').first()).toContainText('rust-lang.org/learn');
});

test('what is on the shelf can be made into something else', async ({ page }) => {
  const pic = (n: string, i: number) => ({ ...FILE, path: `C:\\Users\\ada\\${n}`, name: n, added: 10 - i });
  const list = [pic('moon.png', 0), pic('tide.png', 1)];
  const w = await shelf(page, { shelf_list: list, remake_ways: ['jpg', 'pdf', 'small'], remake: ['C:\\Users\\ada\\moon and 1 more.pdf'] });
  const bar = page.locator('.rmk');
  await expect(bar).toContainText('Convert all');
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/shelf-ways.png` });
  await bar.getByRole('button', { name: 'PDF' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'remake').map(c => c.args)).toEqual([{ paths: list.map(l => l.path), way: 'pdf' }]);
  await expect(bar).toContainText('Ready, on the shelf');
  // one of them on its own, and back to all
  await page.locator('.tile').first().hover();
  await page.locator('.tile').first().getByTitle('Convert this one').click();
  await expect(bar).toContainText('moon.png', { timeout: 6000 });
  await bar.getByTitle('Never mind, all of them').click();
  await expect(bar).toContainText('Convert all');
});

test('nothing is offered for what cannot be made into anything', async ({ page }) => {
  await shelf(page, { shelf_list: [{ ...FILE, name: 'notes.docx', path: 'C:\\notes.docx' }], remake_ways: [] });
  await expect(page.locator('.shelf .tile')).toHaveCount(1);
  await page.waitForTimeout(200);
  await expect(page.locator('.rmk')).toHaveCount(0);
});
