// The smaller windows: each opens and does its first thing.
import { test, expect, open, SETTINGS } from './tauri';
import { clear } from './clear';

for (const at of ['settings', 'chat', 'onboarding']) test(`the desktop does not show through: ${at}`, async ({ page }) => {
  await open(page, at, { size: [1000, 680], answers: { settings_get: { ...SETTINGS, onboarded: at !== 'onboarding' } } });
  await expect(page.locator('button').first()).toBeVisible();
  expect(await clear(page)).toEqual([]);
});

test('the notch sits idle at the top', async ({ page }) => {
  await open(page, 'notch', { size: [680, 320] });
  await expect(page.locator('.stage .pill')).toBeVisible();
  await expect(page.locator('.stage')).not.toHaveClass(/\baway\b/);
});

test('the notch counts a long timer down in hours and shows an alarm by the time it rings', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 320], answers: { timers_list: [{ id: 1, label: 'Bread', ends: Date.now() + 5_400_000, secs: 5_400 }] } });
  const pill = page.locator('.stage .tmr').first();
  await expect(pill).toHaveText(/^1:(30:00|29:[0-5]\d)$/);
  // the next 7:00, always within a day (tomorrow's is more than a day off before 7 in the morning)
  const at = new Date();
  at.setHours(7, 0, 0, 0);
  if (at.getTime() <= Date.now()) at.setDate(at.getDate() + 1);
  await w.emit('timers', [{ id: 2, label: 'Alarm', ends: at.getTime(), secs: Math.round((at.getTime() - Date.now()) / 1000), alarm: true }]);
  await expect(pill).toHaveText('7:00 AM');
  // further off than a day: the day it rings on, and a week or more off its date
  const later = new Date();
  later.setDate(later.getDate() + 3);
  later.setHours(9, 0, 0, 0);
  await w.emit('timers', [{ id: 3, label: 'Dentist', ends: later.getTime(), secs: Math.round((later.getTime() - Date.now()) / 1000), alarm: true }]);
  await expect(pill).toHaveText(later.toLocaleDateString('en-US', { weekday: 'short' }) + ' 9:00 AM');
  const far = new Date();
  far.setDate(far.getDate() + 10);
  far.setHours(9, 0, 0, 0);
  await w.emit('timers', [{ id: 4, label: 'Trip', ends: far.getTime(), secs: Math.round((far.getTime() - Date.now()) / 1000), alarm: true }]);
  await expect(pill).toHaveText(far.toLocaleDateString('en-US', { day: 'numeric', month: 'short' }) + ' 9:00 AM');
});

test('a timer that rings while another one shows in the notch keeps its full eight seconds', async ({ page }) => {
  await page.clock.install();
  const w = await open(page, 'notch', { size: [680, 320] });
  const pill = page.locator('.stage .tmr.rang').first();
  await w.emit('timer-done', { id: 1, label: 'Tea', ends: 0, secs: 60 });
  await expect(pill).toHaveText('Tea');
  await page.clock.runFor(5000);
  await w.emit('timer-done', { id: 2, label: 'Pasta', ends: 0, secs: 600 });
  await expect(pill).toHaveText('Pasta');
  await page.clock.runFor(4000);
  await expect(pill).toHaveText('Pasta');
  await page.clock.runFor(4500);
  await expect(pill).toHaveCount(0);
});

test('dictation in the notch: the words come as they are said, the typed text stays a moment, and an error offers its fix', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 320] });
  const d = page.locator('.pin > .dict');
  await w.emit('dict-state', { state: 'listening', agent: false, engine: 'whisper', text: '' });
  await expect(d).toHaveClass(/listening/);
  await w.emit('dict-text', { text: 'see you at' });
  await expect(d.locator('.dtext')).toContainText('see you at');
  await w.emit('dict-state', { state: 'done', agent: false, engine: 'whisper', text: 'See you at six.' });
  await expect(d).toContainText('Typed');
  await expect(d.locator('.dtext')).toContainText('See you at six.');
  await expect(d).toHaveCount(0, { timeout: 5000 });
  await w.emit('dict-state', { state: 'error', agent: false, engine: 'whisper', text: 'No microphone was found.', action: 'settings:dictation' });
  await expect(d.locator('.dtext')).toContainText('No microphone was found.');
  await d.getByRole('button', { name: 'Fix it' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'settings_open').map(c => c.args)).toEqual([{ page: 'dictation' }]);
  await expect(d).toHaveCount(0);
});

test('a new version in the notch: Update shows the download and says what went wrong; Later keeps it away', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 420] });
  await w.emit('update-available', { version: '2.0.0' });
  const card = page.locator('.msg.upd');
  await expect(card).toContainText('FoolMoon 2.0.0 is out');
  await card.getByRole('button', { name: 'Update' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'update_install').length).toBe(1);
  await w.emit('update-status', { progress: 0.4, error: '' });
  await expect(card).toContainText('Downloading… 40%');
  await w.emit('update-status', { progress: null, error: 'The download stopped halfway.' });
  await expect(card.getByRole('alert')).toHaveText('The download stopped halfway.');
  await expect(card.getByRole('button', { name: 'Update' })).toBeVisible();
  await card.locator('.ubtn', { hasText: 'Later' }).click();
  await expect(card).toHaveCount(0);
  // told again about the same version, it stays away
  await w.emit('update-available', { version: '2.0.0' });
  await page.waitForTimeout(300);
  await expect(card).toHaveCount(0);
});

test('the chat window takes a question and hands it to MoonAgent', async ({ page }) => {
  const w = await open(page, 'chat', { size: [900, 640] });
  const box = page.locator('.composer textarea');
  await expect(box).toHaveAttribute('placeholder', 'Write to Moon…');
  await box.fill('what time is it in Tokyo');
  await box.press('Enter');
  await expect(page.locator('.msg.user')).toContainText('what time is it in Tokyo');
  await expect(box).toHaveValue('');
  const asked = (await w.calls()).find(c => c.cmd === 'plugin:event|emit' && (c.args as { event: string }).event === 'agent-ask');
  expect((asked?.args as { payload: unknown }).payload).toEqual({ agent: 'moon', text: 'what time is it in Tokyo' });
});

test('in the chat window the Enter that picks a word in a Japanese or Chinese input method does not send', async ({ page }) => {
  const w = await open(page, 'chat', { size: [900, 640] });
  const box = page.locator('.composer textarea');
  await box.fill('東京は何時');
  await box.dispatchEvent('keydown', { key: 'Enter', code: 'Enter', isComposing: true, bubbles: true });
  await page.waitForTimeout(200);
  const asks = async () => (await w.calls()).filter(c => c.cmd === 'plugin:event|emit' && (c.args as { event: string }).event === 'agent-ask').length;
  expect(await asks()).toBe(0);
  await expect(box).toHaveValue('東京は何時');
  await box.press('Enter');
  await expect.poll(asks).toBe(1);
});

test('links in an answer open the whole address, brackets and all', async ({ page }) => {
  const said = [
    { role: 'user', text: 'what is Mercury' },
    { role: 'assistant', text: 'See [Mercury](https://en.wikipedia.org/wiki/Mercury_(planet)) or https://en.wikipedia.org/wiki/Mercury_(element). Also (https://example.com/a).' },
  ];
  await open(page, 'chat', { size: [900, 640], answers: { moon_history: said } });
  const links = page.locator('.msg a');
  await expect(links).toHaveCount(3);
  await expect(links.nth(0)).toHaveAttribute('href', 'https://en.wikipedia.org/wiki/Mercury_(planet)');
  await expect(links.nth(1)).toHaveAttribute('href', 'https://en.wikipedia.org/wiki/Mercury_(element)');
  await expect(links.nth(2)).toHaveAttribute('href', 'https://example.com/a');
});

test('the pet shows up', async ({ page }) => {
  await open(page, 'pet', { size: [260, 260] });
  await expect(page.locator('.stage .petwrap')).toBeVisible();
  await expect(page.locator('.petwrap .moon')).toBeVisible();
});

test('the pet holds still while nobody is at the PC, and breathes again when someone is back', async ({ page }) => {
  const w = await open(page, 'pet', { size: [260, 260] });
  await expect(page.locator('.petwrap .moon')).toBeVisible();
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Performance.enable');
  const styles = async () => (await cdp.send('Performance.getMetrics')).metrics.find(m => m.name === 'RecalcStyleCount')?.value ?? 0;
  const over = async (ms: number) => { const a = await styles(); await page.waitForTimeout(ms); return (await styles()) - a; };
  expect(await over(1500)).toBeGreaterThan(8);
  await w.emit('pet-still', true);
  await page.waitForTimeout(200);
  expect(await over(1500)).toBeLessThanOrEqual(1);
  await w.emit('pet-still', false);
  await expect.poll(() => over(800)).toBeGreaterThan(4);
});

test('the pet menu closes on a click elsewhere, and is not left open behind a hidden pet', async ({ page }) => {
  const w = await open(page, 'pet', { size: [260, 260] });
  const menu = page.locator('.menu');
  await page.locator('.petwrap').click({ button: 'right' });
  await expect(menu).toBeVisible();
  await w.emit('pet-click-away', null);
  await expect(menu).toHaveCount(0);
  await page.locator('.petwrap').click({ button: 'right' });
  await page.mouse.click(5, 5);
  await expect(menu).toHaveCount(0);
  await page.locator('.petwrap').click({ button: 'right' });
  await menu.locator('button').last().click();
  await expect(menu).toHaveCount(0);
  expect((await w.calls()).some(c => c.cmd === 'pet_show')).toBe(true);
});

test('first run starts with a Begin button that leads to the looks', async ({ page }) => {
  const w = await open(page, 'onboarding', { size: [1000, 680], answers: { settings_get: { ...SETTINGS, onboarded: false } } });
  const begin = page.locator('.obf .btn.main');
  await expect(begin).toHaveText('Begin');
  await begin.click();
  await expect(page.getByRole('heading', { name: 'Which one is you?' })).toBeVisible();
  // nothing is finished just by looking around
  expect((await w.calls()).some(c => c.cmd === 'onboarding_done')).toBe(false);
});

/** Goes on `n` steps of the first run. */
const onward = async (page: import('@playwright/test').Page, n: number) => { for (let i = 0; i < n; i++) { const was = await page.locator('.topn').innerText(); await page.locator('.obf .btn.main').click(); await expect(page.locator('.topn')).not.toHaveText(was); } };

test('the first run speaks Turkish, and a level of privacy is set as it is picked', async ({ page }) => {
  const w = await open(page, 'onboarding', { size: [1000, 680], lang: 'tr', answers: { settings_get: { ...SETTINGS, onboarded: false } } });
  await onward(page, 2);
  await expect(page.getByRole('heading', { name: 'Bu tuş artık senin.' })).toBeVisible();
  await page.locator('.bigkey').click();
  await expect(page.locator('.minil em').first()).toHaveText('Uygulama');
  await onward(page, 5);
  await page.getByRole('radio', { name: /Hilal/ }).click();
  await expect(page.locator('.pvsays')).toContainText('dosya gönderemez');
  expect((await w.calls()).find(c => c.cmd === 'veil_set')?.args).toEqual({ level: 'crescent' });
});

test('a model scan that fails on the first run stops spinning and offers the ways to get one', async ({ page }) => {
  await open(page, 'onboarding', { size: [1000, 680], answers: { settings_get: { ...SETTINGS, onboarded: false }, moon_detect: { __err: 'the scan broke' } } });
  await onward(page, 5);
  await expect(page.locator('.getters')).toBeVisible();
  await expect(page.locator('.spin')).toHaveCount(0);
});

test('on the first run, Start next to a model server starts only that one', async ({ page }) => {
  const lms = { kind: 'lmstudio', name: 'LM Studio', base: 'http://127.0.0.1:1234/v1', models: [], running: false, installed: true };
  const oll = { kind: 'ollama', name: 'Ollama', base: 'http://127.0.0.1:11434/v1', models: [], running: false, installed: true };
  const w = await open(page, 'onboarding', { size: [1000, 680], answers: { settings_get: { ...SETTINGS, onboarded: false }, moon_detect: [lms, oll] } });
  await onward(page, 5);
  const row = page.locator('.prov', { hasText: 'LM Studio' });
  await expect(row).toBeVisible();
  const scans = () => w.calls().then(c => c.filter(x => x.cmd === 'moon_detect').map(x => x.args as { start?: boolean; kind?: string }));
  expect((await scans()).every(a => !a.start), 'showing the servers starts nothing').toBe(true);
  await row.locator('button.btn.ghost.sm').click();
  await expect.poll(async () => (await scans()).at(-1)).toMatchObject({ start: true, kind: 'lmstudio' });
});

test('the first run leads to adding a service with your own key, picks it on return and keeps it', async ({ page }) => {
  const first = { ...SETTINGS, onboarded: false, moon_provider: '', moon_model: '' };
  const w = await open(page, 'onboarding', { size: [1000, 680], answers: { settings_get: first } });
  await onward(page, 5);
  await page.getByRole('button', { name: 'Use your own API key' }).click();
  expect((await w.calls()).find(c => c.cmd === 'settings_open')?.args).toEqual({ page: 'moon' });
  // Settings added Anthropic and made it MoonAgent's
  const anthropic = { kind: 'custom:ab', name: 'Anthropic', base: 'https://api.anthropic.com/v1', models: ['claude-sonnet-4-5-20250929'], running: true, installed: true };
  await w.answer('moon_detect', [anthropic]);
  await w.answer('settings_get', { ...first, moon_provider: 'custom:ab', moon_model: 'claude-sonnet-4-5-20250929' });
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(page.locator('.prov', { hasText: 'Anthropic' }).locator('.model.on')).toHaveText('claude-sonnet-4-5-20250929');
  // something else is changed in Settings later, while the first run stays open
  await w.answer('settings_get', { ...first, moon_provider: 'custom:ab', moon_model: 'claude-sonnet-4-5-20250929', wake_in_games: true });
  await onward(page, 5);
  await page.locator('.obf .btn.main', { hasText: 'Open FoolMoon' }).click();
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'onboarding_done')).toBe(true);
  const saved = (await w.calls()).filter(c => c.cmd === 'settings_set').pop()?.args as { value: typeof first };
  expect(saved.value).toMatchObject({ moon_provider: 'custom:ab', moon_model: 'claude-sonnet-4-5-20250929', wake_in_games: true });
});

test('the first run finishes once, however quickly Open FoolMoon is pressed twice', async ({ page }) => {
  const w = await open(page, 'onboarding', { size: [1000, 680], answers: { settings_get: { ...SETTINGS, onboarded: false } } });
  await onward(page, 10);
  const open_ = page.locator('.obf .btn.main', { hasText: 'Open FoolMoon' });
  await open_.dblclick();
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'onboarding_done').length).toBe(1);
  await page.waitForTimeout(300);
  expect((await w.calls()).filter(c => c.cmd === 'onboarding_done')).toHaveLength(1);
});

test('the notch shows an earlier answer without its Markdown marks', async ({ page }) => {
  const history = [{ role: 'user', text: 'Weather on Saturday?' }, { role: 'assistant', text: 'Saturday in **Istanbul** is sunny.\n\n- Morning: 9 °C\n- Afternoon: 14 °C' }];
  const w = await open(page, 'notch', { size: [680, 420], answers: { moon_history: history, agents_list: [{ id: 'moon', name: 'MoonAgent', installed: true }] } });
  // the notch listens once it has started; until then the event goes nowhere
  await expect(async () => {
    await w.emit('notch-keys');
    await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
  }).toPass();
  await page.getByRole('button', { name: 'Moon', exact: true }).click();
  const last = page.locator('.bub.last.assistant');
  await expect(last).toHaveText('Saturday in Istanbul is sunny. • Morning: 9 °C • Afternoon: 14 °C');
});

test('the player shows all the lyrics larger, follows the song there, and goes back with Esc', async ({ page }) => {
  const words = ['First light', 'Over the hill', 'We keep on going', 'Into the night', 'Hold the line', 'Until the morning'];
  const track = { app: 'Spotify.exe', title: 'Night Drive', artist: 'The Band', album: '', playing: false, pos: 31_000, dur: 200_000, at: Date.now() };
  const lyrics = { synced: words.map((text, i) => ({ t: i * 10_000, text })), plain: words.join('\n'), instrumental: false, found: true };
  const w = await open(page, 'notch', { size: [680, 520], answers: { media_now: { track, cover: null }, media_lyrics: { key: 'the band\u001fnight drive', lyrics } } });
  await expect(async () => {
    await w.emit('notch-keys');
    await expect(page.locator('.pin > .music')).toBeVisible({ timeout: 500 });
  }).toPass();
  // three lines: the one being sung and the two around it
  await expect(page.locator('.mlyr .ml')).toHaveCount(3);
  await expect(page.locator('.mlyr .ml.now')).toHaveText('Into the night');
  await page.getByRole('button', { name: 'Show all lyrics' }).click();
  await expect(page.locator('.pill')).toHaveClass(/\blbig\b/);
  await expect(page.locator('.mlyr.all .ml')).toHaveText(words);
  await expect(page.locator('.mlyr.all .ml.now')).toHaveText('Into the night');
  await expect(page.locator('.mlyr.all .ml.past')).toHaveCount(3);
  // a line is clicked: the song goes there
  await page.locator('.mlyr.all .ml', { hasText: 'Hold the line' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'media_control').map(c => c.args)).toContainEqual(expect.objectContaining({ action: 'seek', ms: 40_000 }));
  // the choice is kept for the next time the player opens
  expect(await page.evaluate(() => localStorage.getItem('fm.lyrbig'))).toBe('1');
  await page.keyboard.press('Escape');
  await expect(page.locator('.mlyr.all')).toHaveCount(0);
  await expect(page.locator('.mlyr .ml')).toHaveCount(3);
  await expect(page.getByRole('button', { name: 'Show all lyrics' })).toHaveAttribute('aria-pressed', 'false');
});

test('a failure nothing in the window caught leaves a line in the log', async ({ page, errors }) => {
  const w = await open(page, 'launcher', { size: [750, 474] });
  await page.evaluate(() => { void Promise.reject(new Error('lost on the way')); });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'ui_log').map(c => (c.args as { line: string }).line)).toContain('Error: lost on the way');
  // the failure made here on purpose is not one of the page errors every test looks for
  errors.splice(0, errors.length, ...errors.filter(e => !e.includes('lost on the way')));
});

test('the other windows name every control for a screen reader too', async ({ page }) => {
  for (const [win, size] of [['chat', [900, 640]], ['launcher', [750, 474]], ['onboarding', [900, 640]], ['notch', [900, 400]]] as const) {
    await open(page, win, { size: [...size] });
    await page.waitForTimeout(300);
    const nameless = await page.locator('button, [role="switch"], input, select, textarea').evaluateAll(els => els
      .filter(e => (e as HTMLElement).offsetParent !== null)
      .filter(e => {
        const text = (id: string | null | undefined) => (id ? document.getElementById(id)?.textContent?.trim() : '');
        const group = e.closest('[role="group"][aria-labelledby]')?.getAttribute('aria-labelledby');
        return !(e.getAttribute('aria-label') || e.getAttribute('title') || e.getAttribute('placeholder') || text(e.getAttribute('aria-labelledby'))
          || e.closest('label') || text(group) || e.textContent?.trim());
      })
      .map(e => e.outerHTML.slice(0, 140)));
    expect(nameless, win).toEqual([]);
  }
});

test('every launcher view names its controls for a screen reader', async ({ page }) => {
  const now = Date.now();
  const w = await open(page, 'launcher', { size: [750, 474], answers: {
    clip_list: [{ id: '1', kind: 'text', text: 'Meeting moved', files: [], w: 0, h: 0, app: 'Outlook', time: now, pinned: false, copies: 1 }],
    notes_list: [{ id: 'n1', text: 'Groceries\nmilk', pinned: false, created: now, updated: now }],
    todos_list: [{ id: 't1', text: 'Call the dentist', done: false, created: now }],
  } });
  for (const v of ['clip', 'emoji', 'files', 'notes', 'todo']) {
    await expect(async () => {
      await w.emit('launcher-open', v);
      await expect(page.locator('.lch .sbar input')).not.toHaveAttribute('placeholder', /Search for apps/, { timeout: 300 });
    }).toPass();
    await page.waitForTimeout(200);
    const nameless = await page.locator('button, [role="switch"], input, select, textarea').evaluateAll(els => els
      .filter(e => (e as HTMLElement).offsetParent !== null)
      .filter(e => !(e.getAttribute('aria-label') || e.getAttribute('title') || e.getAttribute('placeholder') || e.closest('label') || e.textContent?.trim()))
      .map(e => e.outerHTML.slice(0, 140)));
    expect(nameless, v).toEqual([]);
    await page.keyboard.press('Escape');
  }
});

test('a turn of the wheel from MoonAgent to the smaller shelf keeps the notch under the pointer', async ({ page }) => {
  const long = 'A long answer line that wraps across the card. '.repeat(12);
  const history = Array.from({ length: 8 }, (_, i) => ({ role: i % 2 ? 'assistant' : 'user', text: i % 2 ? long : 'question ' + i }));
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, inbox: false })));
  const w = await open(page, 'notch', { size: [680, 520], answers: { moon_history: history, agents_list: [{ id: 'moon', name: 'MoonAgent', installed: true }] } });
  const hit = async () => {
    const hits = (await w.calls()).filter(c => c.cmd === 'notch_hit');
    return hits[hits.length - 1]?.args as { x: number; y: number; w: number; h: number };
  };
  await expect(async () => {
    await w.emit('notch-hover', true);
    await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
  }).toPass();
  await page.getByRole('button', { name: 'Moon', exact: true }).click();
  await expect(page.locator('.pill')).toHaveClass(/\bagent\b/);
  await page.waitForTimeout(500);
  const moon = await hit();
  // the pager at the bottom, where the shelf's icon is: a turn there moves on to the shorter
  // shelf, and the pointer below it still counts as on the notch
  await page.mouse.move(moon.x + moon.w / 2, moon.y + moon.h - 15);
  await page.mouse.wheel(0, 120);
  await expect(page.locator('.pill')).toHaveClass(/\bshelf\b/);
  await page.waitForTimeout(400);
  const held = await hit();
  expect(held.h).toBeGreaterThanOrEqual(moon.h);
  // once the pointer has left, only the shelf takes clicks again
  await w.emit('notch-hover', false);
  await expect.poll(async () => (await hit()).h).toBeLessThan(moon.h);
});

test('the agent picked for Tab also gets what is spoken, and stopping reaches it', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.agent', 'hermes'));
  const agents = [{ id: 'moon', name: 'MoonAgent', installed: true }, { id: 'hermes', name: 'Hermes', installed: true }];
  const w = await open(page, 'notch', { size: [680, 520], answers: { agents_list: agents, agent_prompt: { __wait: 'turn-end' } } });
  // the notch tells the app which agent the wake word and the held key go to
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'agent_choose').map(c => c.args)).toContainEqual({ id: 'hermes' });
  // the app hands a spoken request to that agent; the notch runs it there, without warming MoonAgent's model
  await w.emit('dict-state', { state: 'listening', agent: true, engine: 'whisper', text: '' });
  await w.emit('agent-ask', { agent: 'hermes', text: 'what is on my calendar', voice: true, wake: true });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'agent_prompt').map(c => c.args)).toContainEqual({ agent: 'hermes', text: 'what is on my calendar' });
  expect((await w.calls()).some(c => c.cmd === 'moon_warm')).toBe(false);
  // MoonAgent picked in the launcher meanwhile: "stop" said over the answer still reaches Hermes
  await w.emit('fm-pref', { k: 'agent', v: 'moon' });
  await w.emit('barge-in', { stop: true });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'agent_cancel').map(c => c.args)).toContainEqual({ agent: 'hermes' });
});

test('speaking over the answer turns it into listening in the same picture, and what was said is asked at once', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { agents_list: [{ id: 'moon', name: 'MoonAgent', installed: true }], agent_prompt: { __wait: 'turn-end' }, tts_speak: 1 } });
  await w.emit('agent-ask', { agent: 'moon', text: 'what shall I do today', voice: true });
  await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'It is a lovely day for a long walk. After that we could choose a film together. ' } } });
  await w.emit('tts-start', { id: 1, text: 'It is a lovely day for a long walk.', words: [{ start_ms: 0, from: 0, to: 2 }] });
  await expect(page.locator('.pill')).toContainText('lovely day');
  // every picture from here on: the whole answer never shows in between
  await page.evaluate(() => { const seen = (window as never as { seen: string[] }); seen.seen = []; const f = () => { seen.seen.push(document.querySelector('.pill')!.className + '|' + document.querySelector('.pill')!.textContent); requestAnimationFrame(f); }; f(); });
  await w.emit('barge-in', { stop: false });
  await expect(page.locator('.pill .dict.listening')).toBeVisible();
  expect(await page.evaluate(() => (window as never as { seen: string[] }).seen.filter(s => s.includes('choose a film')))).toEqual([]);
  await w.emit('dict-state', { state: 'listening', agent: true, engine: 'whisper', text: '' });
  await w.emit('dict-text', { text: 'volume 30', final: false });
  await expect(page.locator('.pill')).toContainText('volume 30');
  await w.emit('agent-ask', { agent: 'moon', text: 'volume 30', voice: true });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'agent_prompt').length).toBe(2);
  await expect(page.locator('.pill .dict')).toHaveCount(0);
});

test('Moon Live: the eye lets MoonAgent see the screen, a green mark says so, and one click or a goodbye stops it', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { agents_list: [{ id: 'moon', name: 'MoonAgent', installed: true }], agent_prompt: { __wait: 'turn-end' }, live_get: false } });
  await w.emit('agent-ask', { agent: 'moon', text: 'hello' });
  await page.locator('.sayb').click();
  const eye = page.getByRole('button', { name: 'Let it see my screen (Moon Live)' });
  await expect(eye).toBeVisible();
  await expect(page.locator('.liveb')).toHaveCount(0);
  const sets = async () => (await w.calls()).filter(c => c.cmd === 'live_set').map(c => c.args);
  await eye.click();
  await expect.poll(sets).toEqual([{ on: true }]);
  const mark = page.locator('.agent header .liveb');
  await expect(mark).toHaveText('Sees the screen');
  // while it sees, the green mark is the switch, in the eye's place
  await expect(eye).toHaveCount(0);
  await expect(page.locator('.agent header').getByRole('button', { name: 'Stop seeing the screen' })).toHaveCount(1);
  // the green mark is a button: one click stops it
  await mark.click();
  await expect.poll(sets).toEqual([{ on: true }, { on: false }]);
  await expect(mark).toHaveCount(0);
  await expect(eye).toBeVisible();
  // turned on or off elsewhere (the launcher, by voice, or stopped after 20 minutes unused), the notch follows
  await w.emit('live-state', true);
  await expect(mark).toBeVisible();
  await w.emit('live-state', false);
  await expect(mark).toHaveCount(0);
  // a spoken goodbye ends the conversation and the seeing
  await w.emit('live-state', true);
  await w.emit('turn-end', 'end_turn');
  await w.emit('agent-ask', { agent: 'moon', text: 'goodbye', voice: true });
  await expect.poll(sets).toEqual([{ on: true }, { on: false }, { on: false }]);
  await expect(mark).toHaveCount(0);
});

test('Moon Live: resting, the notch keeps a green dot that stops the seeing, also when it would step aside for a full-screen app', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 320], answers: { live_get: true } });
  const dot = page.locator('.bar .livedot');
  await expect(dot).toBeVisible();
  await expect(page.locator('.stage .pill')).toHaveClass(/\bseeing\b/);
  // a game fills the screen: the notch would step aside, but not while it sees
  await w.emit('notch-fs', true);
  await page.waitForTimeout(300);
  await expect(page.locator('.stage')).not.toHaveClass(/\baway\b/);
  await dot.click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'live_set').map(c => c.args)).toEqual([{ on: false }]);
  await expect(dot).toHaveCount(0);
  await expect(page.locator('.stage .pill')).not.toHaveClass(/\bseeing\b/);
  // a click on the dot does not open the question box under it
  await expect(page.locator('.agent')).toHaveCount(0);
  // once it stopped seeing, it steps aside as usual
  await expect(page.locator('.stage')).toHaveClass(/\baway\b/);
});

test('the notch header keeps every button whole with the conversation and Moon Live both on, in both languages', async ({ page }) => {
  for (const lang of ['en', 'tr'] as const) {
    const w = await open(page, 'notch', { size: [680, 320], lang, answers: { agents_list: [{ id: 'moon', name: 'MoonAgent', installed: true }], agent_prompt: { __wait: 'turn-end' }, live_get: true } });
    await w.emit('agent-ask', { agent: 'moon', text: 'x' });
    await w.emit('talk-start', null);
    await page.locator('.sayb').click();
    const header = page.locator('.agent header');
    await expect(header.locator('.liveb')).toBeVisible();
    await expect(header.locator('.talkb')).toBeVisible();
    const fit = await header.evaluate(h => ({ overflow: h.scrollWidth - h.clientWidth, squeezed: [...h.querySelectorAll<HTMLElement>('.ib')].filter(b => b.offsetWidth < 28).length }));
    expect(fit, lang).toEqual({ overflow: 0, squeezed: 0 });
    // the status is not cut either, seeing or not
    for (const on of [true, false]) {
      await w.emit('live-state', on);
      await expect(header.locator('.liveb')).toHaveCount(on ? 1 : 0);
      const cut = await header.locator('.stx').evaluate(s => s.scrollWidth > s.clientWidth);
      expect(cut, `${lang}, seeing ${on}`).toBe(false);
    }
  }
});

test('conversations: a search with no hits says so, and one is opened, renamed and deleted from the keyboard', async ({ page }) => {
  const now = Date.now();
  const chats = [
    { id: 'c1', title: 'Weather in Izmir', updated: now - 60_000, asked: 1, last: 'Sunny, 24°', current: true },
    { id: 'c2', title: 'Music for work', updated: now - 86_400_000, asked: 2, last: 'Playing lo-fi', current: false },
  ];
  const w = await open(page, 'chat', { size: [900, 640], answers: { chats_list: chats } });
  const calls = (cmd: string) => w.calls().then(c => c.filter(x => x.cmd === cmd).map(x => x.args));
  await expect(page.locator('.side .item')).toHaveCount(2);
  await page.locator('.find input').fill('zzz');
  await expect(page.locator('.side .none')).toHaveText('Nothing matches');
  await page.locator('.find input').fill('');
  const other = page.locator('.side .item').nth(1);
  await other.click();
  await expect.poll(() => calls('chat_open')).toEqual([{ id: 'c2' }]);
  // F2 renames; Enter keeps the new name, once, and gives the keyboard back to the list
  await other.focus();
  await page.keyboard.press('F2');
  await page.locator('.ren').fill('Focus music');
  await page.keyboard.press('Enter');
  await expect(page.locator('.ren')).toHaveCount(0);
  await expect(other).toBeFocused();
  await expect.poll(() => calls('chat_rename')).toEqual([{ id: 'c2', title: 'Focus music' }]);
  // Esc leaves the name as it was
  await page.keyboard.press('F2');
  await page.locator('.ren').fill('Something else');
  await page.keyboard.press('Escape');
  await expect(page.locator('.ren')).toHaveCount(0);
  await expect(other).toBeFocused();
  expect(await calls('chat_rename')).toHaveLength(1);
  // kept at the top
  await other.hover();
  await other.getByRole('button', { name: 'Keep at the top' }).click();
  await expect.poll(() => calls('chat_pin')).toEqual([{ id: 'c2', on: true }]);
  await other.focus();
  // Delete asks; Esc takes the question back, Delete and Enter deletes
  await page.keyboard.press('Delete');
  await expect(other.locator('.sure')).toContainText('Delete it?');
  await expect(other.locator('.sure .yes')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.locator('.sure')).toHaveCount(0);
  await expect(other).toBeFocused();
  await page.keyboard.press('Delete');
  await page.keyboard.press('Enter');
  await expect.poll(() => calls('chat_delete')).toEqual([{ id: 'c2' }]);
});

test('conversations: the last answer is asked for again, the last question changed, and the conversation saved', async ({ page }) => {
  const chats = [{ id: 'c1', title: 'Weather in Izmir', updated: Date.now(), asked: 1, last: 'Sunny, 24°', current: true }];
  const said = [{ role: 'user', text: 'weather in Izmir' }, { role: 'assistant', text: 'Sunny, 24°' }];
  const w = await open(page, 'chat', { size: [900, 640], answers: { chats_list: chats, moon_history: said, chat_take_back: 'weather in Izmir', chat_export: 'C:\\Users\\me\\Weather in Izmir.md' } });
  await page.getByRole('button', { name: 'Save as Markdown' }).click();
  await expect(page.locator('header .pill')).toHaveText('Saved');
  expect((await w.calls()).filter(c => c.cmd === 'chat_export').map(c => c.args)).toEqual([{ id: 'c1' }]);
  await page.getByRole('button', { name: 'Edit' }).click();
  const box = page.locator('.composer textarea');
  await expect(box).toHaveValue('weather in Izmir');
  await expect(box).toBeFocused();
  await box.fill('weather in Izmir tomorrow');
  await box.press('Enter');
  const asks = () => w.calls().then(c => c.filter(x => x.cmd === 'plugin:event|emit' && (x.args as { event: string }).event === 'agent-ask').map(x => (x.args as { payload: unknown }).payload));
  await expect.poll(asks).toEqual([{ agent: 'moon', text: 'weather in Izmir tomorrow' }]);
});

test('conversations: Answer again takes the last question back and asks it as it was', async ({ page }) => {
  const said = [{ role: 'user', text: 'weather in Izmir' }, { role: 'assistant', text: 'Sunny, 24°' }];
  const w = await open(page, 'chat', { size: [900, 640], answers: { moon_history: said, chat_take_back: 'weather in Izmir' } });
  await page.getByRole('button', { name: 'Answer again' }).click();
  const asks = () => w.calls().then(c => c.filter(x => x.cmd === 'plugin:event|emit' && (x.args as { event: string }).event === 'agent-ask').map(x => (x.args as { payload: unknown }).payload));
  await expect.poll(asks).toEqual([{ agent: 'moon', text: 'weather in Izmir' }]);
  expect((await w.calls()).filter(c => c.cmd === 'chat_take_back')).toHaveLength(1);
});

test('the conversations window starts MoonAgent’s model and the read-ahead when its box is clicked into', async ({ page }) => {
  const w = await open(page, 'chat', { size: [900, 640] });
  await page.locator('.composer textarea').focus();
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'moon_warm')).toBe(true);
});

test('Moon Live: a question typed in the notch goes to MoonAgent, which sees, even with another agent picked', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.agent', 'hermes'));
  const agents = [{ id: 'moon', name: 'MoonAgent', installed: true }, { id: 'hermes', name: 'Hermes', installed: true }];
  const w = await open(page, 'notch', { size: [680, 520], answers: { agents_list: agents, agent_prompt: { __wait: 'turn-end' }, live_get: true } });
  await expect(page.locator('.bar .livedot')).toBeVisible();
  await page.locator('.stage .pill').click({ position: { x: 20, y: 10 } });
  const box = page.locator('form.ask input, form.ask textarea').first();
  await box.fill('what is this error');
  await box.press('Enter');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'agent_prompt').map(c => c.args)).toContainEqual({ agent: 'moon', text: 'what is this error' });
});

test('a question card answered with the mouse gives the keyboard back to the app it took it from', async ({ page }) => {
  // the notch is not the window in front when MoonAgent asks, and has the keyboard once the card took it
  await page.addInitScript(() => { document.hasFocus = () => false; });
  const w = await open(page, 'notch', { size: [680, 420] });
  const focused = (on: boolean) => page.evaluate(v => { document.hasFocus = () => v; }, on);
  await page.waitForTimeout(600);
  await w.emit('agent-ask', { agent: 'moon', text: 'click Save in Notepad' });
  const ask = (id: number) => w.emit('acp-permission', { agent: 'moon', id, toolCall: { toolCallId: 't' + id, title: 'Use the mouse and keyboard?', kind: 'execute' }, options: [{ optionId: 'allow', name: 'Allow', kind: 'allow_once' }, { optionId: 'deny', name: 'Deny', kind: 'reject_once' }] });
  await ask(1);
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'notch_focus').length).toBe(1);
  await focused(true);
  await page.locator('.perm button.ok').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'notch_leave').length).toBe(1);
  // a card that ends by itself gives it back too
  await focused(false);
  await ask(2);
  await expect(page.locator('.perm')).toBeVisible();
  await focused(true);
  await w.emit('acp-permission-done', { id: 2 });
  await expect(page.locator('.perm')).toHaveCount(0);
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'notch_leave').length).toBe(2);
  // but not when the user went to another app meanwhile: it stays there
  await focused(false);
  await ask(3);
  await expect(page.locator('.perm')).toBeVisible();
  await page.locator('.perm button.ok').click();
  await expect(page.locator('.perm')).toHaveCount(0);
  expect((await w.calls()).filter(c => c.cmd === 'notch_leave')).toHaveLength(2);
});

test('a question card that came while the notch already had the keyboard leaves it there', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 420] });
  await page.waitForTimeout(600);
  await w.emit('agent-ask', { agent: 'moon', text: 'delete the old report' });
  await w.emit('acp-permission', { agent: 'moon', id: 3, toolCall: { toolCallId: 't3', title: 'Delete report.pdf', kind: 'delete' }, options: [{ optionId: 'allow', name: 'Allow', kind: 'allow_once' }] });
  await page.locator('.perm button.ok').click();
  await expect(page.locator('.perm')).toHaveCount(0);
  expect((await w.calls()).filter(c => c.cmd === 'notch_leave')).toHaveLength(0);
});

test('a message card closed after its reply box took the keyboard gives it back; a sent reply leaves it with the chat app', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 420] });
  await page.waitForTimeout(600);
  const leaves = async () => (await w.calls()).filter(c => c.cmd === 'notch_leave').length;
  await w.emit('message', { id: 1, app: 'WhatsApp', from: 'Deniz', text: 'Selam!\nAkşam yemeğe geliyor musun?', time: Date.now(), reply: true });
  const card = page.locator('.msg');
  await expect(card.locator('.mtext')).toHaveText('Selam!\nAkşam yemeğe geliyor musun?');
  // the lines of a message show as lines
  const lines = await card.locator('.mtext').evaluate(el => Math.round((el as HTMLElement).offsetHeight / parseFloat(getComputedStyle(el).lineHeight)));
  expect(lines).toBe(2);
  await card.locator('input').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'notch_focus').length).toBe(1);
  // a screen reader names the button by what it does, not by its key
  await card.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(card).toHaveCount(0);
  await expect.poll(leaves).toBe(1);
  // replied: WhatsApp has the keyboard now, and it stays there
  await w.emit('message', { id: 2, app: 'WhatsApp', from: 'Deniz', text: 'Tamam mı?', time: Date.now(), reply: true });
  await card.locator('input').click();
  await card.locator('input').fill('Geliyorum');
  await card.locator('input').press('Enter');
  await expect(card).toHaveCount(0, { timeout: 5000 });
  expect(await leaves()).toBe(1);
});

test.describe('the weather panel', () => {
  // a PC on UTC gives no city to guess the place from
  test.use({ timezoneId: 'UTC' });
  // the notch is not the window in front until it takes the keyboard
  const focused = (page: import('@playwright/test').Page, on: boolean) => page.evaluate(v => { document.hasFocus = () => v; }, on);
  const opened = async (page: import('@playwright/test').Page) => {
    await page.addInitScript(() => { document.hasFocus = () => false; });
    const w = await open(page, 'notch', { size: [680, 420], answers: { weather_now: { __err: 'offline' } } });
    await expect(async () => {
      await w.emit('notch-hover', true);
      await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
    }).toPass();
    await page.getByRole('button', { name: 'Weather', exact: true }).click();
    return async (cmd: string) => (await w.calls()).filter(c => c.cmd === cmd).length;
  };

  test('a place that cannot be found says so instead of going on showing the city before it', async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('fm.weather.place', 'Ankara'));
    const ankara = { place: 'Ankara, Türkiye', temp: 12, feels: 10, humidity: 60, wind: 8, code: 0, text: 'Clear', day: true, days: [] };
    const w = await open(page, 'notch', { size: [680, 420], answers: { weather_now: ankara } });
    await expect(async () => {
      await w.emit('notch-hover', true);
      await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
    }).toPass();
    await page.getByRole('button', { name: 'Weather', exact: true }).click();
    await expect(page.locator('.wplace')).toHaveText('Ankara');
    await w.answer('weather_now', { __err: 'No place called Ankkara was found.' });
    await page.locator('.wplace').click();
    await page.locator('.wedit input').fill('Ankkara');
    await page.locator('.wedit input').press('Enter');
    await expect(page.locator('.wnone')).toContainText('No place called Ankkara was found.');
    await expect(page.locator('.wnow')).toHaveCount(0);
  });

  test('with no place set takes the keyboard only when its box is clicked, and gives it back once one is saved', async ({ page }) => {
    const count = await opened(page);
    const box = page.locator('.wedit input');
    await expect(box).toBeVisible();
    await page.waitForTimeout(300);
    expect(await count('notch_focus')).toBe(0);
    await box.click();
    await expect.poll(() => count('notch_focus')).toBe(1);
    await focused(page, true);
    await box.fill('Ankara');
    await box.press('Enter');
    await expect.poll(() => count('notch_leave')).toBe(1);
  });

  test('asked to change the place, takes the keyboard at once and gives it back on Esc', async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('fm.weather.place', 'Ankara'));
    const count = await opened(page);
    await page.locator('.wnone button[title]').last().click();
    const box = page.locator('.wedit input');
    await expect(box).toBeFocused();
    await expect.poll(() => count('notch_focus')).toBe(1);
    await focused(page, true);
    await box.press('Escape');
    await expect(box).toHaveCount(0);
    await expect.poll(() => count('notch_leave')).toBe(1);
  });

  test('with the notch holding the keyboard, typing on it goes into the place box', async ({ page }) => {
    const w = await open(page, 'notch', { size: [680, 420], answers: { weather_now: { __err: 'offline' } } });
    await expect(async () => {
      await w.emit('notch-keys');
      await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
    }).toPass();
    await page.getByRole('button', { name: 'Weather', exact: true }).click();
    await expect(page.locator('.wedit input')).toBeVisible();
    await page.keyboard.type('Izmir');
    await expect(page.locator('.wedit input')).toHaveValue('Izmir');
    await page.keyboard.press('Enter');
    await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'weather_now' && (c.args as { place: string }).place === 'Izmir')).toBe(true);
    // changing it again keeps the keyboard on the notch: nothing is taken, nothing given back
    await page.locator('.wnone button[title]').last().click();
    await expect(page.locator('.wedit input')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(page.locator('.wedit input')).toHaveCount(0);
    await page.waitForTimeout(200);
    const calls = await w.calls();
    expect(calls.filter(c => c.cmd === 'notch_focus' || c.cmd === 'notch_leave')).toHaveLength(0);
    await expect(page.locator('.pager .kb')).toHaveCount(2);
  });
});

test('in the chat window a screen reader hears the answer once it is whole, not word by word', async ({ page }) => {
  const said = [{ role: 'user', text: 'weather in Izmir' }, { role: 'assistant', text: 'It is **sunny** and 24°.' }];
  const w = await open(page, 'chat', { size: [900, 640], answers: { moon_history: said } });
  const box = page.locator('.composer textarea');
  await box.fill('weather in Izmir');
  await box.press('Enter');
  const heard = page.locator('p.vh[role=status]');
  for (const text of ['It is ', '**sunny** and 24°.']) await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'agent_message_chunk', content: { text } } });
  // while it streams nothing is read out
  await expect(page.locator('.msg').last()).toContainText('sunny');
  await expect(heard).toHaveText('');
  await w.emit('acp-status', { agent: 'moon', state: 'idle' });
  await expect(heard).toHaveText('It is sunny and 24°.');
  // the next question starts quiet again
  await box.fill('and tomorrow?');
  await box.press('Enter');
  await expect(heard).toHaveText('');
});

test('conversations: only the last question and answer can be changed or asked again, and not while an answer comes in', async ({ page }) => {
  // the page's clipboard, not the PC's
  await page.addInitScript(() => { const w = window as unknown as { __copied: string[] }; w.__copied = []; Object.defineProperty(navigator, 'clipboard', { value: { writeText: (t: string) => { w.__copied.push(t); return Promise.resolve(); } } }); });
  const said = [
    { role: 'user', text: 'weather in Izmir' }, { role: 'assistant', text: 'Sunny, 24°' },
    { role: 'user', text: 'and in Ankara?' }, { role: 'assistant', text: 'Cloudy, 15°' },
  ];
  const w = await open(page, 'chat', { size: [900, 640], answers: { moon_history: said } });
  const edit = page.getByRole('button', { name: 'Edit' });
  const again = page.getByRole('button', { name: 'Answer again' });
  await expect(edit).toHaveCount(1);
  await expect(page.locator('.msg.user').nth(1).getByRole('button', { name: 'Edit' })).toHaveCount(1);
  await expect(again).toHaveCount(1);
  await expect(page.locator('.msg.ai').nth(1).getByRole('button', { name: 'Answer again' })).toHaveCount(1);
  // the first answer is copied, not the last
  await page.locator('.msg.ai').nth(0).getByRole('button', { name: 'Copy' }).click();
  await expect(page.locator('.msg.ai').nth(0).getByRole('button', { name: 'Copied' })).toHaveCount(1);
  expect(await page.evaluate(() => (window as unknown as { __copied: string[] }).__copied)).toEqual(['Sunny, 24°']);
  const box = page.locator('.composer textarea');
  await box.fill('and in Van?');
  await box.press('Enter');
  await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'agent_message_chunk', content: { text: 'Snow' } } });
  await expect(page.locator('.msg.ai.live')).toContainText('Snow');
  await expect(edit).toHaveCount(0);
  await expect(again).toHaveCount(0);
  await expect(page.locator('.msg.ai').nth(1)).toContainText('Cloudy, 15°');
});

test('the whole conversation on the Moon panel: earlier answers with their cards, and a new answer below them', async ({ page }) => {
  const history = [
    { role: 'user', text: 'what is new in rust' },
    { role: 'assistant', text: 'Rust **1.92** is out.', blocks: [{ type: 'follow', key: 'follow', items: ['Tell me more'] }] },
    { role: 'user', text: 'and in go?' },
    { role: 'assistant', text: 'Go 1.26 is out.' },
  ];
  const w = await open(page, 'notch', { size: [680, 520], answers: { moon_history: history, agents_list: [{ id: 'moon', name: 'MoonAgent', installed: true }], agent_prompt: { __wait: 'turn-end' } } });
  await expect(async () => {
    await w.emit('notch-keys');
    await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
  }).toPass();
  await page.getByRole('button', { name: 'Moon', exact: true }).click();
  await page.getByRole('button', { name: 'Show the whole conversation' }).click();
  await expect(page.locator('.bub')).toHaveCount(4);
  await expect(page.locator('.bub.assistant').first().locator('strong')).toHaveText('1.92');
  // a card of an earlier answer asks MoonAgent
  await page.locator('.rc-follow button', { hasText: 'Tell me more' }).click();
  const prompts = async () => (await w.calls()).filter(c => c.cmd === 'agent_prompt').map(c => c.args as { agent: string; text: string });
  await expect.poll(prompts).toContainEqual({ agent: 'moon', text: 'Tell me more' });
  await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'agent_message_chunk', content: { text: 'Rust 1.92 brings ' } } });
  await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'agent_message_chunk', content: { text: 'faster builds.' } } });
  await expect(page.locator('.chat')).toContainText('Rust 1.92 brings faster builds.');
  // the earlier conversation stays as it was above the new answer
  await expect(page.locator('.bub.assistant').first()).toHaveText('Rust 1.92 is out.');
  await expect(page.locator('.bub.user').nth(1)).toHaveText('and in go?');
});
