import { test, expect, open, toPage } from './tauri';

const st = (o: object) => ({ known: false, on: false, steps: 4, said: 0, ...o });

// "Only my voice" (src-tauri/src/myvoice.rs): the sentences follow each other by themselves.
test('four sentences teach it the voice, and then it can be switched off or deleted', async ({ page }) => {
  const w = await open(page, 'settings', { size: [1000, 900], answers: { myvoice_hear: st({ said: 1 }), myvoice_on: st({ known: true }), myvoice_forget: st({}) } });
  await toPage(page, 'Dictation');
  const card = page.locator('.field', { hasText: 'Only my voice' });
  // the first answer is that one sentence was heard: the second is asked for at once; the rest is answered below
  await page.evaluate(() => {
    const at = (window as never as { __TAURI_INTERNALS__: { invoke: (c: string, a?: { step?: number }) => Promise<unknown> } }).__TAURI_INTERNALS__, was = at.invoke;
    at.invoke = async (c, a) => {
      if (c !== 'myvoice_hear') return was(c, a);
      await was(c, a);
      await new Promise(r => setTimeout(r, 400));
      if (a?.step === 1 && !(window as never as { bad?: boolean }).bad) { (window as never as { bad: boolean }).bad = true; throw 'Too short'; }
      const said = (a?.step ?? 0) + 1;
      return { known: said === 4, on: said === 4, steps: 4, said: said === 4 ? 0 : said };
    };
  });
  await card.getByRole('button', { name: 'Teach it my voice' }).click();
  await expect(card.locator('.mvsay')).toContainText('1 of 4');
  await expect(card.getByRole('alert')).toHaveText('Too short');
  await card.getByRole('button', { name: 'Try again' }).click();
  await expect(card).toContainText('I know your voice now');
  await expect(card.locator('.sw')).toHaveCount(1);
  await card.locator('.sw').click();
  expect((await w.calls()).filter(c => c.cmd === 'myvoice_on').map(c => c.args)).toEqual([{ on: false }]);
  await card.getByRole('button', { name: 'Delete my voice' }).click();
  expect((await w.calls()).some(c => c.cmd === 'myvoice_forget')).toBe(false);
  await card.getByRole('button', { name: 'Press again to delete' }).click();
  await expect(card.getByRole('button', { name: 'Teach it my voice' })).toBeVisible();
});
