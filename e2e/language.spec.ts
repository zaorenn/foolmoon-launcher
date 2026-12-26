import { test, expect, open, SETTINGS } from './tauri';

// The language of the pages lies in the page, the program's own in its settings: the launcher keeps the two the same.
for (const [seen, saved, sets] of [['tr', 'en', ['tr']], ['en', 'tr', ['en']], ['en', 'en', []]] as const) {
  test(`the program speaks as the pages do: ${seen}, was ${saved}`, async ({ page }) => {
    const w = await open(page, 'launcher', { lang: seen, answers: { settings_get: { ...SETTINGS, lang: saved } } });
    await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'settings_get').length).toBeGreaterThan(0);
    await page.waitForTimeout(400);
    const set = (await w.calls()).filter(c => c.cmd === 'settings_set').map(c => (c.args as { value: typeof SETTINGS }).value);
    expect(set.map(v => v.lang)).toEqual([...sets]);
    // nothing else of the settings moves
    for (const v of set) expect({ ...v, lang: saved }).toEqual({ ...SETTINGS, lang: saved });
  });
}
