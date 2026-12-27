import { test, expect, open, SETTINGS, PAGES as TABS, toPage } from './tauri';

const SIZE: [number, number] = [960, 680];

test('every page opens', async ({ page }) => {
  await open(page, 'settings', { size: SIZE });
  const nav = page.locator('nav > button');
  // eight lines: the pages belong together in four groups, and only the open page's group shows them
  await expect(nav).toHaveText(['Home', 'Discover', 'Desktop', 'Moon', 'Together', 'This PC', 'Privacy', 'Account', 'Achievements', 'Luna', 'Guide', 'About']);
  for (const name of TABS) {
    await toPage(page, name);
    await expect(nav.filter({ hasText: name })).toHaveClass(/\bon\b/);
    await expect(page.locator('main h1').first()).toBeVisible();
    await expect(page.locator('.fm-crash')).toHaveCount(0);
  }
});

test('a new version’s notes read as headings and a list, wrapped lines joined', async ({ page }) => {
  const notes = '### Voice\n- A spoken goodbye ends conversation mode again;\n  it had stopped matching.\n\n### Pet\n- Its menu closes on a click **anywhere** off it.';
  const latest = { version: '1.6.2', notes, page: '', url: '', name: 'FoolMoon_1.6.2.exe', size: 1, beta: false };
  await open(page, 'settings', { size: SIZE, answers: { update_status: { current: '1.6.1', latest, checking: false, progress: null, error: '', checked: 1_765_000_000_000, held: null } } });
  await toPage(page, 'About');
  const box = page.locator('.updnotes');
  await expect(box.locator('h4')).toHaveText(['Voice', 'Pet']);
  await expect(box.locator('li').first()).toHaveText('A spoken goodbye ends conversation mode again; it had stopped matching.');
  await expect(box.locator('li strong')).toHaveText('anywhere');
  await expect(box).not.toContainText('###');
});

test('every setting is offered as finished: none carries a mark that it may still change', async ({ page }) => {
  await open(page, 'settings', { size: SIZE });
  for (const tab of ['MoonAgent', 'Dictation']) {
    await toPage(page, tab);
    for (const more of await page.locator('main .moreb[aria-expanded="false"]').all()) await more.click();
    await expect(page.locator('main .field').first()).toBeVisible();
    await expect(page.locator('main .exp')).toHaveCount(0);
  }
  await expect(page.locator('main .field b', { hasText: 'Wake by voice' })).toBeVisible();
});

test('a search finds a setting folded under Advanced, unfolds it and lights it', async ({ page }) => {
  await open(page, 'settings', { size: SIZE });
  await page.locator('.find input').fill('encrypt');
  const hit = page.locator('.fhit', { hasText: 'Encrypt private files' });
  await expect(hit).toBeVisible();
  await hit.click();
  await expect(page.locator('nav > button.on')).toHaveText('About');
  await expect(page.locator('.more.open')).toHaveCount(1);
  await expect(page.locator('main .field.found')).toContainText('Encrypt private files');
});

test('Advanced opens and closes, and remembers', async ({ page }) => {
  await open(page, 'settings', { size: SIZE });
  await toPage(page, 'Shortcuts');
  const fold = page.locator('main .more');
  await expect(fold).not.toHaveClass(/\bopen\b/);
  await fold.locator('.moreb').click();
  await expect(fold).toHaveClass(/\bopen\b/);
  await page.reload();
  await toPage(page, 'Shortcuts');
  await expect(page.locator('main .more')).toHaveClass(/\bopen\b/);
});

test('Ctrl+F goes to the search and Escape clears it', async ({ page }) => {
  await open(page, 'settings', { size: SIZE });
  await page.keyboard.press('Control+f');
  const find = page.locator('.find input');
  await expect(find).toBeFocused();
  await find.fill('nothing like this');
  await expect(page.locator('main.finds')).toContainText('No setting matches');
  await find.press('Escape');
  await expect(find).toHaveValue('');
  await expect(page.locator('main.finds')).toHaveCount(0);
});

test('in Turkish the pages and the marks are Turkish', async ({ page }) => {
  await open(page, 'settings', { size: SIZE, lang: 'tr' });
  await expect(page.locator('nav > button').first()).toHaveText('Ana sayfa');
  await toPage(page, 'MoonAgent');
  await expect(page.locator('main .field b', { hasText: 'Fare ve klavyeyi kullanabilsin' })).toBeVisible();
  await page.locator('nav > button', { hasText: 'Hakkında' }).click();
  await expect(page.locator('main .moreb')).toContainText('Gelişmiş');
});

test('every shortcut lines up, set or not', async ({ page }) => {
  await open(page, 'settings', { size: SIZE });
  await toPage(page, 'Shortcuts');
  const rights = await page.locator('main .krow .rec').evaluateAll(els => els.map(e => Math.round(e.getBoundingClientRect().right)));
  expect(rights.length).toBeGreaterThan(10);
  expect(new Set(rights).size).toBe(1);
});

test('a shortcut another command has moves to the one recorded, and Settings says which one lost it', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE });
  await toPage(page, 'Shortcuts');
  await page.locator('main .krow', { hasText: 'Search Emoji' }).locator('.rec').click();
  await page.keyboard.press('Control+Shift+V');
  await expect(page.locator('.toast')).toContainText('Clipboard History has no shortcut any more');
  const sets = (await w.calls()).filter(c => c.cmd === 'settings_set').map(c => (c.args as { value: { hotkeys: Record<string, string> } }).value.hotkeys);
  expect(sets.at(-1)).toMatchObject({ emoji: 'Ctrl+Shift+V', clip: '' });
  // a combo nobody has is just set, with nothing to say
  await page.locator('main .krow', { hasText: 'Clipboard History' }).locator('.rec').click();
  await page.keyboard.press('Control+Alt+H');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'settings_set').length).toBe(2);
  await expect(page.locator('.toast')).not.toContainText('Ctrl+Alt+H');
});

test('the Windows page shows the gap and leads to the layout shortcuts', async ({ page }) => {
  await open(page, 'settings', { size: SIZE });
  await toPage(page, 'Windows');
  await expect(page.locator('main .lead').last()).toContainText('left half');
  await expect(page.locator('.wmprev i')).toHaveCount(3);
  await page.locator('main .field', { hasText: 'Layouts' }).locator('button').click();
  await expect(page.locator('nav > button', { hasText: 'Shortcuts' })).toHaveClass(/\bon\b/);
  await expect(page.locator('main .grp', { hasText: 'Window Management' })).toBeVisible();
});

test('a connection that cannot be changed says why, in red, long enough to read', async ({ page }) => {
  const why = 'mcp.json has a mistake on line 3, column 5. Fix it or move the file elsewhere, then try again.';
  await open(page, 'settings', { size: SIZE, answers: {
    mcp_list: [{ name: 'files', config: { command: 'npx' }, state: 'ready', error: '', tools: ['read_file'] }],
    mcp_remove: { __err: why },
  } });
  await toPage(page, 'Connections');
  // removing asks once more
  await page.locator('.lk-srv', { hasText: 'files' }).locator('button.x').click();
  await page.locator('.lk-srv', { hasText: 'files' }).getByRole('button', { name: 'Remove it?' }).click();
  const toast = page.locator('nav .toast');
  await expect(toast).toHaveText(why);
  await expect(toast).toHaveClass(/\bbad\b/);
  await page.waitForTimeout(2000);
  await expect(toast).toBeVisible();
  await expect(page.locator('.lk-srv', { hasText: 'files' })).toBeVisible();
});

test('every switch and button says what it is to a screen reader', async ({ page }) => {
  await open(page, 'settings', { size: SIZE, answers: { mcp_list: [{ name: 'files', config: { command: 'npx' }, state: 'ready', error: '', tools: [] }] } });
  for (const name of TABS) {
    await toPage(page, name);
    for (const more of await page.locator('main .moreb[aria-expanded="false"]').all()) await more.click();
    const nameless = await page.locator('main button, main [role="switch"], main input, main select, main textarea').evaluateAll(els => els
      .filter(e => (e as HTMLElement).offsetParent !== null)
      .filter(e => {
        const text = (id: string | null | undefined) => (id ? document.getElementById(id)?.textContent?.trim() : '');
        // a group only names what is in it when its title has words in it
        const group = e.closest('[role="group"][aria-labelledby]')?.getAttribute('aria-labelledby');
        const named = e.getAttribute('aria-label') || e.getAttribute('title') || e.getAttribute('placeholder') || text(e.getAttribute('aria-labelledby'))
          || e.closest('label') || text(group) || e.textContent?.trim();
        return !named;
      })
      .map(e => e.outerHTML.slice(0, 120)));
    expect(nameless, name).toEqual([]);
  }
  await toPage(page, 'Home');
  const sw = page.locator('main [role="switch"]').first();
  const label = await sw.evaluate(e => e.getAttribute('aria-label') ?? document.getElementById(e.getAttribute('aria-labelledby') ?? '')?.textContent);
  expect(label?.length).toBeGreaterThan(2);
});

test('a model scan that fails says why and can be tried again', async ({ page }) => {
  await open(page, 'settings', { size: SIZE, answers: { moon_detect: { __err: 'the scan broke' } } });
  await toPage(page, 'MoonAgent');
  await expect(page.locator('nav .toast.bad')).toHaveText('the scan broke');
  await expect(page.getByRole('button', { name: 'Scan again' })).toBeEnabled();
});

test('Start next to a model server starts only that one; opening the page only looks', async ({ page }) => {
  const lms = { kind: 'lmstudio', name: 'LM Studio', base: 'http://127.0.0.1:1234/v1', models: [], running: false, installed: true };
  const oll = { kind: 'ollama', name: 'Ollama', base: 'http://127.0.0.1:11434/v1', models: [], running: false, installed: true };
  const w = await open(page, 'settings', { size: SIZE, answers: { moon_detect: [lms, oll] } });
  await toPage(page, 'MoonAgent');
  const row = page.locator('div.prov', { hasText: 'Ollama' });
  await expect(row).toBeVisible();
  const scans = () => w.calls().then(c => c.filter(x => x.cmd === 'moon_detect').map(x => x.args as { start?: boolean; kind?: string }));
  expect((await scans()).every(a => !a.start), 'opening the page starts nothing').toBe(true);
  await row.getByRole('button', { name: 'Start server' }).click();
  await expect.poll(async () => (await scans()).at(-1)).toMatchObject({ start: true, kind: 'ollama' });
});

test('the search finds a slider by its name', async ({ page }) => {
  await open(page, 'settings', { size: SIZE });
  await page.locator('.find input').fill('launcher width');
  await page.locator('.fhit', { hasText: 'Launcher width' }).click();
  await expect(page.locator('main .field', { hasText: 'Launcher width' }).locator('input[type="range"]')).toBeVisible();
});

test('every setting on every page can be found by its title', async ({ page }) => {
  test.slow(); // a hundred searches, one after another
  await open(page, 'settings', { size: SIZE });
  const titles: string[] = [];
  for (const name of TABS) {
    await toPage(page, name);
    for (const more of await page.locator('main .moreb[aria-expanded="false"]').all()) await more.click();
    titles.push(...(await page.locator('main .field .ft b').allTextContents()).map(t => t.trim()).filter(Boolean));
  }
  const missed: string[] = [];
  for (const t of new Set(titles)) {
    await page.locator('.find input').fill(t);
    if (!(await page.locator('.fhit', { hasText: t }).count())) missed.push(t);
  }
  expect(missed).toEqual([]);
  // one drawn by a card, not by the page itself, opens where it is
  await page.locator('.find input').fill('beta versions');
  await page.locator('.fhit', { hasText: 'Get beta versions too' }).click();
  await expect(page.locator('nav > button', { hasText: 'About' })).toHaveClass(/\bon\b/);
  await expect(page.locator('main .field', { hasText: 'Get beta versions too' })).toBeVisible();
  // a shortcut is found by its name and leads to its page
  await page.locator('.find input').fill('lens');
  await page.locator('.fhit', { hasText: 'Search the screen (Lens)' }).click();
  await expect(page.locator('nav > button', { hasText: 'Shortcuts' })).toHaveClass(/\bon\b/);
  await expect(page.locator('main .krow', { hasText: 'Search the screen (Lens)' })).toBeVisible();
});

test('File Search offers Everything, says why an install failed, and says when it is connected', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { files_status: { ready: true, count: 52310, everything: false }, everything_install: { __err: 'Windows’ app installer (winget) isn’t here. Everything can be downloaded from voidtools.com.' } } });
  await toPage(page, 'File Search');
  const field = page.locator('main .field', { hasText: 'Whole-PC search (Everything)' });
  await expect(page.locator('main .field', { hasText: 'Searched folders' })).toContainText('52,310 files indexed');
  await field.getByRole('button', { name: 'Install Everything' }).click();
  await expect(page.locator('main .err')).toHaveText(/winget/);
  await expect(field.getByRole('button', { name: 'Install Everything' })).toBeVisible();
  await w.answer('files_status', { ready: true, count: 0, everything: true });
  await w.answer('everything_install', null);
  await field.getByRole('button', { name: 'Install Everything' }).click();
  await expect(field).toContainText('Connected: searching the whole PC');
  await expect(page.locator('main .err')).toHaveCount(0);
  await expect(page.locator('main .field', { hasText: 'Searched folders' })).toContainText('Not used while Everything searches');
});

test('a hosted service is added with a link to its key page, its newest good model picked and every model listed', async ({ page }) => {
  const claude = ['claude-3-5-haiku-20241022', 'claude-haiku-4-5-20251001', 'claude-opus-4-1-20250805', 'claude-sonnet-4-20250514', 'claude-sonnet-4-5-20250929'];
  const app = await open(page, 'settings', { size: SIZE, answers: { server_probe: { ok: true, models: claude, error: '' } } });
  await toPage(page, 'MoonAgent');
  await page.getByRole('button', { name: 'Add a server' }).click();
  const form = page.locator('.srvform');
  await form.locator('select').first().selectOption({ label: 'Anthropic' });
  await expect(form.locator('input.mono').first()).toHaveValue('https://api.anthropic.com/v1');
  // the key page opens in the browser
  await form.getByRole('button', { name: 'Get a key' }).click();
  await expect(form.locator('input[type=password]')).toHaveAttribute('placeholder', 'Paste the key from the service');
  await form.locator('input[type=password]').fill('sk-ant-test');
  await form.getByRole('button', { name: 'Test connection' }).click();
  await expect(form).toContainText('Connected · 5 models');
  // the newest Sonnet, not the first name in the list, and every model is there to pick
  const model = form.locator('label', { hasText: 'Model' }).locator('select');
  await expect(model).toHaveValue('claude-sonnet-4-5-20250929');
  await expect(model.locator('option')).toHaveText(claude);
  await model.selectOption('claude-haiku-4-5-20251001');
  await app.answer('server_save', { id: 's1', name: 'Anthropic', base: 'https://api.anthropic.com/v1', model: 'claude-haiku-4-5-20251001' });
  await form.getByRole('button', { name: 'Save' }).click();
  await expect(form).toHaveCount(0);
  const calls = await app.calls();
  expect(calls.find(c => c.cmd === 'open_target')?.args).toEqual({ target: 'https://platform.claude.com/settings/keys' });
  expect(calls.find(c => c.cmd === 'server_save')?.args).toEqual({ server: { id: '', name: 'Anthropic', base: 'https://api.anthropic.com/v1', model: 'claude-haiku-4-5-20251001' }, key: 'sk-ant-test' });
});

test('OpenAI starts on its newest small model; a service with no list asks for the name', async ({ page }) => {
  const gpt = ['chatgpt-4o-latest', 'gpt-4.1-mini', 'gpt-4o-mini', 'gpt-5-mini', 'gpt-5-mini-2025-08-07', 'gpt-5.1-mini', 'o3'];
  const app = await open(page, 'settings', { size: SIZE, answers: { server_probe: { ok: true, models: gpt, error: '' } } });
  await toPage(page, 'MoonAgent');
  await page.getByRole('button', { name: 'Add a server' }).click();
  const form = page.locator('.srvform');
  await form.locator('select').first().selectOption({ label: 'OpenAI' });
  await form.getByRole('button', { name: 'Test connection' }).click();
  await expect(form.locator('label', { hasText: 'Model' }).locator('select')).toHaveValue('gpt-5.1-mini');
  // another OpenAI-compatible service that gives no model list: the name is typed
  await form.locator('select').first().selectOption({ label: 'Another OpenAI-compatible service' });
  await expect(form.getByRole('button', { name: 'Get a key' })).toHaveCount(0);
  await form.locator('input.mono').first().fill('https://llm.example.com/v1');
  await app.answer('server_probe', { ok: true, models: [], error: 'This address gives no model list; type the model’s name.' });
  await form.getByRole('button', { name: 'Test connection' }).click();
  const typed = form.locator('label', { hasText: 'Model' }).locator('input');
  await expect(typed).toHaveAttribute('placeholder', 'Type the model’s name');
  await expect(form).toContainText('This address gives no model list');
});

test('MoonAgent thinks first unless told to answer at once, and the setting is found by search', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE });
  await page.locator('.find input').fill('think');
  const hit = page.locator('.fhit', { hasText: 'Think before answering' });
  await expect(hit).toBeVisible();
  await hit.click();
  await expect(page.locator('nav > button.on')).toHaveText('MoonAgent');
  const sw = page.getByRole('switch', { name: 'Think before answering' });
  await expect(sw).toHaveAttribute('aria-checked', 'true');
  await sw.click();
  await expect(sw).toHaveAttribute('aria-checked', 'false');
  const saved = (await w.calls()).filter(c => c.cmd === 'settings_set').map(c => (c.args as { value: { agent_quick?: boolean } }).value.agent_quick);
  expect(saved.at(-1)).toBe(true);
});

test('all notifications can be allowed: found by search, it turns reading on with it, and shows as off while reading is off', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE });
  await page.locator('.find input').fill('every app');
  await page.locator('.fhit', { hasText: 'Every app' }).first().click();
  await expect(page.locator('nav > button.on')).toHaveText('Notifications');
  const all = page.getByRole('switch', { name: 'Every app' });
  const msgs = page.getByRole('switch', { name: 'Chat messages' });
  await expect(all).toHaveAttribute('aria-checked', 'false');
  await all.click();
  await expect(all).toHaveAttribute('aria-checked', 'true');
  await expect(msgs).toHaveAttribute('aria-checked', 'true');
  const saved = () => w.calls().then(c => c.filter(x => x.cmd === 'settings_set').map(x => (x.args as { value: { msg_all?: boolean; msg_watch?: boolean } }).value));
  expect((await saved()).at(-1)).toMatchObject({ msg_all: true, msg_watch: true });
  await msgs.click();
  await expect(all).toHaveAttribute('aria-checked', 'false');
  expect((await saved()).at(-1)).toMatchObject({ msg_watch: false });
});

test('Everything installed but still loading its index is not offered again, and shows as connected once it answers', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { files_status: { ready: true, count: 52310, everything: false, installed: true } } });
  await toPage(page, 'File Search');
  const field = page.locator('main .field', { hasText: 'Whole-PC search (Everything)' });
  await expect(field).toContainText('Installed; loading its index…');
  await expect(field.getByRole('button', { name: 'Install Everything' })).toHaveCount(0);
  await w.answer('files_status', { ready: true, count: 0, everything: true, installed: true });
  await expect(field).toContainText('Connected: searching the whole PC', { timeout: 4000 });
});

test('a vision model that would not be asked says why, and one on a hosted service needs no second slot', async ({ page }) => {
  const engine = { kind: 'foolmoon', name: 'FoolMoon', base: 'http://127.0.0.1:11480/v1', models: ['qwen3.5:9b', 'qwen3-vl:8b'], running: true, installed: true };
  const lms = { kind: 'lmstudio', name: 'LM Studio', base: 'http://127.0.0.1:1234/v1', models: ['qwen3-vl-8b-instruct'], running: true, installed: true };
  const hosted = { kind: 'custom:openai', name: 'OpenAI', base: 'https://api.openai.com/v1', models: ['gpt-4o-mini'], running: true, installed: true };
  const field = async (vision: string, many: boolean) => {
    await open(page, 'settings', { size: SIZE, answers: { moon_detect: [engine, lms, hosted], settings_get: { ...SETTINGS, moon_provider: 'foolmoon', moon_model: 'qwen3.5:9b', vision_model: vision, many_models: many } } });
    await page.locator('.find input').fill('vision model');
    await page.locator('.fhit', { hasText: 'Vision model' }).first().click();
    const f = page.locator('main .field').filter({ has: page.locator('b', { hasText: /^Vision model$/ }) });
    await expect(f).toBeVisible();
    return f;
  };
  // both in FoolMoon's engine, which runs one model at a time
  let f = await field('qwen3-vl:8b', true);
  await expect(f.locator('small.warn')).toContainText('one model at a time');
  // two models on this PC with one brain only
  f = await field('qwen3-vl-8b-instruct', false);
  await expect(f.locator('small.warn')).toContainText('Several models at once');
  f = await field('qwen3-vl-8b-instruct', true);
  await expect(f.locator('small.warn')).toHaveCount(0);
  // a hosted one, shown and used without the switch
  f = await field('gpt-4o-mini', false);
  await expect(f.locator('select')).toHaveValue('gpt-4o-mini');
  await expect(f.locator('small.warn')).toHaveCount(0);
});

test('an agent that is not installed offers the current command to install it', async ({ page }) => {
  // what is copied is kept here, never on the PC's clipboard
  await page.addInitScript(() => {
    const w = window as unknown as { copied: string[] };
    w.copied = [];
    Object.defineProperty(navigator, 'clipboard', { value: { writeText: async (t: string) => { w.copied.push(t); } } });
  });
  const agents = [{ id: 'claude', name: 'Claude Code', installed: false }, { id: 'codex', name: 'Codex', installed: false }, { id: 'gemini', name: 'Gemini CLI', installed: true }];
  await open(page, 'settings', { size: SIZE, answers: { agents_list: agents } });
  await toPage(page, 'Connections');
  const row = (name: string) => page.locator('.prov', { hasText: name });
  await expect(row('Gemini CLI').locator('button')).toHaveCount(0);
  const copy = (name: string) => row(name).getByRole('button', { name: 'Copy the install command' });
  await copy('Claude Code').click();
  await copy('Codex').click();
  const copied = () => page.evaluate(() => (window as unknown as { copied: string[] }).copied);
  await expect.poll(copied).toEqual(['npm i -g @agentclientprotocol/claude-agent-acp', 'npm i -g @agentclientprotocol/codex-acp']);
});

test('an agent is installed with one press, and what went wrong is said', async ({ page }) => {
  const agents = (on: boolean) => [{ id: 'codex', name: 'Codex', installed: on }, { id: 'hermes', name: 'Hermes Agent', installed: false }];
  const w = await open(page, 'settings', { size: SIZE, answers: { agents_list: agents(false), agent_install: null } });
  await toPage(page, 'Connections');
  const row = (name: string) => page.locator('.prov', { hasText: name });
  // (Hermes comes from a script of its own, which the user runs)
  await expect(row('Hermes Agent').getByRole('button', { name: 'Install', exact: true })).toHaveCount(0);
  await w.answer('agents_list', agents(true));
  await row('Codex').getByRole('button', { name: 'Install', exact: true }).click();
  await expect(row('Codex').locator('button')).toHaveCount(0);
  expect((await w.calls()).filter(c => c.cmd === 'agent_install').map(c => c.args)).toEqual([{ id: 'codex' }]);
});

test('MoonAgent’s permissions: a preset sets every kind that changes something, and one changed by hand makes it Custom', async ({ page }) => {
  const groups = ['files', 'read_files', 'apps', 'web', 'media', 'clipboard', 'system', 'messages', 'commands', 'memory', 'code', 'services'].map(g => [g, []]);
  const w = await open(page, 'settings', { size: SIZE, answers: { agent_tool_groups: groups } });
  await toPage(page, 'MoonAgent');
  const modes = () => w.calls().then(c => c.filter(x => x.cmd === 'settings_set').map(x => (x.args as { value: { tool_modes?: Record<string, string> } }).value.tool_modes).at(-1));
  const preset = page.locator('.field', { hasText: 'MoonAgent’s permissions' }).locator('select');
  await expect(preset).toHaveValue('balanced');
  await preset.selectOption('careful');
  const careful = await modes();
  expect(careful).toEqual(Object.fromEntries(['files', 'apps', 'web', 'clipboard', 'system', 'messages', 'commands', 'memory', 'code', 'services'].map(g => [g, 'ask'])));
  // reading files and media control are not changes: they stay automatic
  await expect(page.getByRole('radiogroup', { name: 'Reading files' }).getByRole('radio', { name: 'Automatic' })).toHaveAttribute('aria-checked', 'true');
  const files = page.getByRole('radiogroup', { name: 'Changing files' });
  await files.getByRole('radio', { name: 'Off' }).click();
  await expect(files.getByRole('radio', { name: 'Off' })).toHaveAttribute('aria-checked', 'true');
  expect((await modes())?.files).toBe('off');
  await expect(preset).toHaveValue('custom');
  await files.getByRole('radio', { name: 'Ask every time' }).click();
  await expect(preset).toHaveValue('careful');
});

test('Memory: Forget them all asks once more, and a single fact is forgotten by its own button', async ({ page }) => {
  const facts = [
    { text: 'I live in Izmir', at: 1, kind: '' },
    { text: 'My sister is called Elif', at: 2, kind: '' },
    { text: 'The report is D:\\Work\\report.docx', at: 3, kind: 'lesson' },
  ];
  const w = await open(page, 'settings', { size: SIZE, answers: { memory_list: facts } });
  await toPage(page, 'MoonAgent');
  await expect(page.locator('.fact')).toHaveCount(3);
  await expect(page.locator('.fact.lesson')).toContainText('report.docx');
  const all = page.getByRole('button', { name: 'Forget them all' });
  await all.click();
  await expect(page.getByRole('button', { name: 'Sure?' })).toBeVisible();
  expect((await w.calls()).filter(c => c.cmd === 'memory_clear')).toHaveLength(0);
  await page.getByRole('button', { name: 'Sure?' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'memory_clear').length).toBe(1);
  await page.locator('.fact', { hasText: 'Izmir' }).getByRole('button', { name: 'Forget' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'memory_delete').map(c => c.args)).toEqual([{ text: 'I live in Izmir' }]);
});

test('what it understood wrongly is listed with what was meant, and can be removed', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { memory_list: [{ text: 'pil kaç', said: 'bizimkinin canı ne alemde', kind: 'meant', at: 1 }] } });
  await toPage(page, 'MoonAgent');
  const row = page.locator('.fact.lesson');
  await expect(row).toContainText('bizimkinin canı ne alemde');
  await expect(row).toContainText('pil kaç');
  await row.locator('button').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'memory_delete').map(c => c.args)).toEqual([{ text: 'pil kaç', said: 'bizimkinin canı ne alemde' }]);
});

test('Dictation: how the words are written is chosen here', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE });
  await toPage(page, 'Dictation');
  await page.locator('.field', { hasText: 'Writing style' }).locator('select').selectOption('formal');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'settings_set').map(c => (c.args as { value: { dict_style?: string } }).value.dict_style).at(-1)).toBe('formal');
});

test('Speech: a cloned voice removed is no longer used by any engine, and the engine that speaks stays', async ({ page }) => {
  const comp = (id: string) => ({ id, name: id, source: '', size: '1 GB', installed: true, path: '', recommended: false });
  const clip = { id: 'v1', name: 'My voice', path: 'C:\\voice.wav', secs: 8.2 };
  const w = await open(page, 'settings', { size: SIZE, answers: {
    settings_get: { ...SETTINGS, tts_engine: 'windows', tts_voice: { moss: 'v1', chatterbox: 'v1' } },
    components_list: [comp('moss'), comp('chatterbox')], voice_clips: [clip],
    voice_hardware: { gpu: '', vram_mb: 0, ram_mb: 16384, cores: 8, suggest: 'windows' },
  } });
  await toPage(page, 'Speech');
  await page.locator('.eng').filter({ has: page.locator('.eh b', { hasText: /^Chatterbox$/ }) }).click();
  // Chatterbox is not the one speaking, so none of its voices is ticked
  await expect(page.locator('.vrow.on')).toHaveCount(0);
  await page.locator('.vrow', { hasText: 'My voice' }).getByRole('button', { name: 'Remove' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'voice_clip_remove').map(c => c.args)).toEqual([{ id: 'v1' }]);
  const saved = () => w.calls().then(c => c.filter(x => x.cmd === 'settings_set').map(x => (x.args as { value: { tts_engine: string; tts_voice: Record<string, string> } }).value).at(-1));
  await expect.poll(saved).toMatchObject({ tts_engine: 'windows', tts_voice: { moss: '', chatterbox: '' } });
});

test('a downloaded model that could not be deleted says why, and the next try clears it', async ({ page }) => {
  const model = (id: string, name: string) => ({ model: { id, name, role: 'agent', size_gb: 6.6, need_gb: 8, sees: true, en: '', tr: '' }, fit: 'gpu', installed: true, source: 'foolmoon' });
  const advice = { pc: { gpu: 'NVIDIA GeForce RTX 4070', vram_mb: 12282, ram_mb: 32768, cores: 16 }, agent: 'qwen3.5:9b', vision: '', dir: 'D:\\models', free: 2e11, pulling: [], loaded: null,
    models: [model('qwen3.5:9b', 'Qwen3.5 9B'), model('qwen3.5:4b', 'Qwen3.5 4B')] };
  const busy = 'The process cannot access the file because it is being used by another process. (os error 32)';
  const w = await open(page, 'settings', { size: SIZE, answers: { models_advice: advice, model_remove: { __err: busy }, settings_get: { ...SETTINGS, moon_model: 'qwen3.5:9b' } } });
  await toPage(page, 'MoonAgent');
  await page.getByRole('button', { name: 'All models' }).click();
  const row = page.locator('.mrow2', { hasText: 'Qwen3.5 4B' });
  await row.getByRole('button', { name: 'Delete' }).click();
  await expect(row).toContainText('Delete it?');
  await row.getByRole('button', { name: 'Delete' }).click();
  await expect(page.locator('.adv .note.bad')).toContainText('os error 32');
  expect((await w.calls()).filter(c => c.cmd === 'model_remove').map(c => c.args)).toEqual([{ id: 'qwen3.5:4b' }]);
  await w.answer('model_remove', null);
  await row.getByRole('button', { name: 'Delete' }).click();
  await row.getByRole('button', { name: 'Delete' }).click();
  await expect(page.locator('.adv .note.bad')).toHaveCount(0);
});

test('Components: a double click on Install installs and does not cancel, and Remove asks once more and says why it failed', async ({ page }) => {
  const comps = [
    { id: 'whisper', name: 'Whisper', source: 'https://github.com/ggml-org/whisper.cpp', size: '480 MB', installed: true, path: '', recommended: true },
    { id: 'ytdlp', name: 'yt-dlp', source: 'https://github.com/yt-dlp/yt-dlp', size: '18 MB', installed: false, path: '', recommended: false },
  ];
  const w = await open(page, 'settings', { size: SIZE, answers: { components_list: comps, component_install: { __wait: 'installed' }, component_remove: { __err: 'The file is in use by another program.' } } });
  await toPage(page, 'Components');
  const ytdlp = page.locator('.comp', { hasText: 'yt-dlp' });
  await ytdlp.getByRole('button', { name: 'Install' }).dblclick();
  await expect(ytdlp.getByRole('button', { name: 'Cancel' })).toBeVisible();
  await page.waitForTimeout(200);
  const calls = (cmd: string) => w.calls().then(c => c.filter(x => x.cmd === cmd));
  expect(await calls('component_cancel')).toHaveLength(0);
  await expect(ytdlp.locator('.bad')).toHaveCount(0);
  await w.emit('installed', null);
  await expect(ytdlp.getByRole('button', { name: 'Cancel' })).toHaveCount(0);
  // Remove: once asks, twice removes; a failure is said
  const whisper = page.locator('.comp', { hasText: 'Whisper' });
  await whisper.getByRole('button', { name: 'Remove' }).click();
  await expect(whisper.getByRole('button', { name: 'Remove it?' })).toBeVisible();
  expect(await calls('component_remove')).toHaveLength(0);
  await whisper.getByRole('button', { name: 'Remove it?' }).click();
  await expect(whisper.locator('.bad')).toHaveText('The file is in use by another program.');
  expect((await calls('component_remove')).map(c => c.args)).toEqual([{ id: 'whisper' }]);
});

test('a pack and a linked service are removed only when asked twice, and a removed pack takes its pet with it', async ({ page }) => {
  const pack = { id: 'p1', name: 'Autumn', author: 'Ece', theme: false, swatch: ['#b33', '#f90'], pet: 'Fox', preview: '' };
  const mail = { name: 'mail', config: {}, state: 'ready', error: '', tools: ['mail_list'] };
  const w = await open(page, 'settings', { size: SIZE, answers: { packs_list: [pack], mcp_list: [mail], settings_get: { ...SETTINGS, pet_pack: 'p1' } } });
  const calls = (cmd: string) => w.calls().then(c => c.filter(x => x.cmd === cmd).map(x => x.args));
  await toPage(page, 'Appearance');
  const row = page.locator('.pack', { hasText: 'Autumn' });
  await row.hover();
  await row.getByRole('button', { name: 'Remove' }).click();
  await expect(row.getByRole('button', { name: 'Remove it?' })).toBeVisible();
  expect(await calls('pack_remove')).toHaveLength(0);
  await row.getByRole('button', { name: 'Remove it?' }).click();
  await expect.poll(() => calls('pack_remove')).toEqual([{ id: 'p1' }]);
  const saved = (await w.calls()).filter(c => c.cmd === 'settings_set').map(c => (c.args as { value: { pet_pack: string } }).value.pet_pack);
  expect(saved.at(-1)).toBe('');
  await toPage(page, 'Connections');
  const link = page.locator('.lk-srv', { hasText: 'mail' });
  await link.getByRole('button', { name: 'Remove' }).click();
  await expect(link.getByRole('button', { name: 'Remove it?' })).toBeVisible();
  expect(await calls('mcp_remove')).toHaveLength(0);
  await link.getByRole('button', { name: 'Remove it?' }).click();
  await expect.poll(() => calls('mcp_remove')).toEqual([{ name: 'mail' }]);
});

test('a backup whose look was spoilt by hand is still restored, and the look on screen stays as it was', async ({ page }) => {
  await page.addInitScript(() => { if (!sessionStorage.getItem('seeded')) { sessionStorage.setItem('seeded', '1'); localStorage.setItem('fm.look', JSON.stringify({ accent: '#ff6b6b' })); } });
  const w = await open(page, 'settings', { size: SIZE, answers: { backup_import: { prefs: { 'fm.look': '{"accent": ', 'fm.theme': 'dark' }, items: 4 } } });
  await toPage(page, 'About');
  const gets = async () => (await w.calls()).filter(c => c.cmd === 'settings_get').length;
  const before = await gets();
  await page.getByRole('button', { name: 'Import' }).click();
  await expect(page.locator('.toast')).toHaveText('Restored · 4 snippets and links');
  await expect.poll(gets).toBeGreaterThan(before);
  expect(await page.evaluate(() => [localStorage.getItem('fm.look'), localStorage.getItem('fm.theme')])).toEqual([JSON.stringify({ accent: '#ff6b6b' }), 'dark']);
});

test('a backup in the other language turns the windows to it; one in the same language leaves them be', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { backup_import: { prefs: { 'fm.lang': 'tr' }, items: 0 } } });
  await toPage(page, 'About');
  const langs = async () => (await w.calls()).filter(c => c.cmd === 'plugin:event|emit' && (c.args as { event: string; payload: { k: string } }).event === 'fm-pref' && (c.args as { payload: { k: string } }).payload.k === 'lang').map(c => (c.args as { payload: unknown }).payload);
  await w.answer('backup_import', { prefs: { 'fm.lang': 'en' }, items: 0 });
  await page.getByRole('button', { name: 'Import' }).click();
  await expect(page.locator('.toast')).toContainText('Restored');
  expect(await langs()).toEqual([]);
  await w.answer('backup_import', { prefs: { 'fm.lang': 'tr' }, items: 0 });
  await page.getByRole('button', { name: 'Import' }).click();
  await expect.poll(langs).toEqual([{ k: 'lang', v: 'tr' }]);
});

test('a restored backup passes on the agent picked, the Win key and the pet, as picking them here does', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { backup_import: { prefs: { 'fm.agent': 'claude', 'fm.winkey': '0', 'fm.pet': '{"size":"L"}' }, items: 0 } } });
  await toPage(page, 'About');
  await page.getByRole('button', { name: 'Import' }).click();
  await expect(page.locator('.toast')).toContainText('Restored');
  const calls = await w.calls();
  expect(calls.filter(c => c.cmd === 'agent_choose').map(c => c.args)).toEqual([{ id: 'claude' }]);
  expect(calls.filter(c => c.cmd === 'winkey_enable').map(c => c.args)).toEqual([{ on: false }]);
  const told = calls.filter(c => c.cmd === 'plugin:event|emit' && (c.args as { event: string }).event === 'fm-pref').map(c => (c.args as { payload: { k: string } }).payload.k);
  expect(told).toEqual(expect.arrayContaining(['agent', 'winkey', 'pet']));
});

test('a model download stopped part way shows, to continue or to delete what came', async ({ page }) => {
  const model = (id: string, name: string, extra: object) => ({ model: { id, name, role: 'agent', size_gb: 6.6, need_gb: 8, sees: true, en: '', tr: '' }, fit: 'gpu', ...extra });
  const advice = { pc: { gpu: 'NVIDIA GeForce RTX 4070', vram_mb: 12282, ram_mb: 32768, cores: 16 }, agent: 'qwen3.5:9b', vision: '', dir: 'D:\\models', free: 2e11, pulling: [], loaded: null,
    models: [model('qwen3.5:9b', 'Qwen3.5 9B', { installed: true, source: 'foolmoon', partial: 0 }), model('qwen3.5:4b', 'Qwen3.5 4B', { installed: false, source: '', partial: 2.1e9 })] };
  const w = await open(page, 'settings', { size: SIZE, answers: { models_advice: advice, settings_get: { ...SETTINGS, moon_model: 'qwen3.5:9b' } } });
  await toPage(page, 'MoonAgent');
  await page.getByRole('button', { name: 'All models' }).click();
  const row = page.locator('.mrow2', { hasText: 'Qwen3.5 4B' });
  await expect(row.getByRole('button', { name: 'Continue' })).toHaveAttribute('title', '2.1 GB is here; it continues from there.');
  await row.getByRole('button', { name: 'Delete the unfinished download' }).click();
  await expect(row).toContainText('Delete it?');
  await w.answer('models_advice', { ...advice, models: [advice.models[0], model('qwen3.5:4b', 'Qwen3.5 4B', { installed: false, source: '', partial: 0 })] });
  await row.getByRole('button', { name: 'Delete it?' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'model_remove').map(c => c.args)).toEqual([{ id: 'qwen3.5:4b' }]);
  await expect(row.getByRole('button', { name: 'Download' })).toBeVisible();
  await expect(row.getByRole('button', { name: 'Continue' })).toHaveCount(0);
});

test('Components: what downloads stopped part way hold is shown and deleted when asked twice', async ({ page }) => {
  const comps = [{ id: 'model-turbo', name: 'Whisper turbo', source: 'https://huggingface.co/ggerganov/whisper.cpp', size: '1.6 GB', installed: false, path: '', recommended: true }];
  const w = await open(page, 'settings', { size: SIZE, answers: { components_list: comps, components_leftovers: 1.2e9, components_clear: 1.2e9 } });
  await toPage(page, 'Components');
  const line = page.locator('.leftover');
  await expect(line).toContainText('Downloads stopped part way take 1.2 GB; Install continues them from there.');
  await line.getByRole('button', { name: 'Remove' }).click();
  await expect(line.getByRole('button', { name: 'Remove it?' })).toBeVisible();
  expect((await w.calls()).filter(c => c.cmd === 'components_clear')).toHaveLength(0);
  await w.answer('components_leftovers', 0);
  await line.getByRole('button', { name: 'Remove it?' }).click();
  await expect(page.locator('.toast')).toHaveText('1.2 GB freed.');
  await expect(line).toHaveCount(0);
});


test('a screen reader hears which page is open and which option is chosen', async ({ page }) => {
  await open(page, 'settings', { size: SIZE });
  const nav = page.locator('nav > button');
  await expect(nav.filter({ hasText: 'Home' })).toHaveAttribute('aria-current', 'page');
  await toPage(page, 'Appearance');
  await expect(nav.filter({ hasText: 'Appearance' })).toHaveAttribute('aria-current', 'page');
  await expect(nav.filter({ hasText: 'Home' })).not.toHaveAttribute('aria-current');
  // in a row of options, the chosen one says so, and choosing another moves it
  const group = page.locator('.seg').filter({ has: page.getByRole('button', { name: 'Reduced' }) }).first();
  const pressed = group.getByRole('button', { pressed: true });
  await expect(pressed).toHaveCount(1);
  const before = await pressed.innerText();
  const other = group.getByRole('button', { pressed: false }).first();
  const name = await other.innerText();
  await other.click();
  await expect(group.getByRole('button', { pressed: true })).toHaveText(name);
  expect(name).not.toBe(before);
});

test('Voice commands: what works with no model is in one place, tried before it is said, and the user’s own are added, turned off and removed', async ({ page }) => {
  const catalog = [{ title: 'Timers & alarms', items: [{ title: 'Timer', say: ['set a timer for 10 minutes', 'timer 25 minutes'] }] }];
  const explain = { __by: 'text', map: {
    'set a timer for 10 minutes': { what: 'Starts a 10 min timer' }, 'open spotify': { what: 'Opens Spotify' }, lock: { what: 'Locks the PC' },
    'work time': { own: 0 },
  } };
  const w = await open(page, 'settings', { size: SIZE, answers: { voice_catalog: catalog, voice_explain: explain, apps_list: [{ name: 'Spotify', id: 'spotify', uses: 3 }] } });
  const saved = async () => (await w.calls()).filter(c => c.cmd === 'settings_set').map(c => (c.args as { value: { voice_cmds?: unknown[] } }).value.voice_cmds).at(-1);
  await toPage(page, 'Voice commands');
  await expect(page.locator('main h1')).toHaveText('Voice commands');
  await expect(page.getByText('You have no commands of your own yet.')).toBeVisible();

  // a sentence of the list is tried by a click; anything else says it needs a model
  await page.locator('.vc-g').getByRole('button', { name: 'set a timer for 10 minutes' }).click();
  await expect(page.getByLabel('Try')).toHaveValue('set a timer for 10 minutes');
  await expect(page.locator('.vc-res')).toHaveText('Starts a 10 min timer');
  await page.getByLabel('Try').fill('make coffee');
  await expect(page.locator('.vc-res')).toHaveText(/Not understood without a model/);

  // several commands in one: each line says whether it is done without a model
  await page.getByRole('button', { name: 'Add a command' }).click();
  await expect(page.getByLabel('When I say')).toBeFocused();
  await page.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByRole('alert')).toHaveText('Write what you will say.');
  await page.getByLabel('When I say').fill('focus mode,  work time ,');
  await page.getByRole('radio', { name: /Several commands/ }).click();
  await page.getByLabel('Several commands').fill('open spotify\n\nmake coffee');
  await expect(page.locator('.vc-steps li.ok')).toContainText('Opens Spotify');
  await expect(page.locator('.vc-steps li.no')).toContainText('Not understood without a model');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(saved).toEqual([{ say: 'focus mode, work time', kind: 'do', arg: 'open spotify\n\nmake coffee', off: false }]);
  const row = page.locator('.vc-row', { hasText: 'focus mode · work time' });
  await expect(row).toContainText('Does 2 commands in turn');
  await page.getByLabel('Try').fill('work time');
  await expect(page.locator('.vc-res')).toHaveText('Your command: Does 2 commands in turn');

  // the same words as another of the user's commands are refused; a ready command's give way, which is said
  await page.getByRole('button', { name: 'Add a command' }).click();
  await page.getByLabel('When I say').fill('work time');
  // a list does not run another of the user's lists, which its line says
  await page.getByRole('radio', { name: /Several commands/ }).click();
  await page.getByLabel('Several commands').fill('work time');
  await expect(page.locator('.vc-steps li.no')).toContainText('A list does not run another list');
  await page.getByRole('radio', { name: /Open a site or folder/ }).click();
  await expect(page.getByLabel('Open a site or folder')).toHaveValue('');
  await page.getByLabel('Open a site or folder').fill('javascript:alert(1)');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByRole('alert')).toHaveText('This address cannot be opened.');
  await page.getByLabel('Open a site or folder').fill('github.com');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByRole('alert')).toHaveText('“work time” is already one of your commands.');
  await page.getByLabel('When I say').fill('lock');
  await page.getByRole('radio', { name: /A FoolMoon command/ }).click();
  await page.getByLabel('A FoolMoon command').selectOption({ label: 'Lock Screen' });
  await page.getByRole('button', { name: 'Save' }).click();
  await expect(page.locator('.vc-note')).toHaveText('“lock” was a ready command (locks the PC); yours takes its place.');
  await expect.poll(saved).toHaveLength(2);
  expect((await saved())?.[1]).toEqual({ say: 'lock', kind: 'cmd', arg: 'sys:lock', off: false });
  await expect(page.locator('.vc-row', { hasText: 'lock' })).toContainText('Lock Screen');

  // turned off, then removed only when asked twice
  await row.getByRole('switch').click();
  await expect.poll(async () => ((await saved()) as { off: boolean }[])[0].off).toBe(true);
  await expect(row).toHaveClass(/\boff\b/);
  await row.getByRole('button', { name: 'Remove' }).click();
  await expect(row.getByRole('button', { name: 'Remove it?' })).toBeVisible();
  await expect.poll(saved).toHaveLength(2);
  await row.getByRole('button', { name: 'Remove it?' }).click();
  await expect.poll(saved).toEqual([{ say: 'lock', kind: 'cmd', arg: 'sys:lock', off: false }]);
  await expect(page.locator('.vc-row')).toHaveCount(1);
});

test('Voice commands: one being edited keeps its place when another is removed, and its switch as it was set meanwhile', async ({ page }) => {
  const cmds = [
    { say: 'first', kind: 'open', arg: 'example.com', off: false },
    { say: 'second', kind: 'open', arg: 'example.org', off: false },
  ];
  const w = await open(page, 'settings', { size: SIZE, answers: { settings_get: { ...SETTINGS, voice_cmds: cmds } } });
  const saved = async () => (await w.calls()).filter(c => c.cmd === 'settings_set').map(c => (c.args as { value: { voice_cmds?: unknown[] } }).value.voice_cmds).at(-1);
  await toPage(page, 'Voice commands');
  const second = page.locator('.vc-row', { hasText: 'second' });
  await second.getByRole('button', { name: 'Edit' }).click();
  await page.getByLabel('Open a site or folder').fill('example.net');
  // switched off from its row while the form is open
  await second.getByRole('switch').click();
  await expect.poll(async () => ((await saved()) as { off: boolean }[] | undefined)?.[1]?.off).toBe(true);
  const first = page.locator('.vc-row', { hasText: 'first' });
  await first.getByRole('button', { name: 'Remove' }).click();
  await first.getByRole('button', { name: 'Remove it?' }).click();
  await expect.poll(saved).toEqual([{ say: 'second', kind: 'open', arg: 'example.org', off: true }]);
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(saved).toEqual([{ say: 'second', kind: 'open', arg: 'example.net', off: true }]);
});

test('with no account service behind it, Settings has no Account page and never speaks of one', async ({ page }) => {
  await open(page, 'settings', { size: SIZE, answers: { cloud_status: { configured: false, signedIn: false } } });
  await toPage(page, 'Guide');
  await expect(page.locator('.guide-chip')).toHaveText(['All', 'Notch', 'Launcher', 'MoonBrowser', 'Apps', 'Security']);
  await expect(page.locator('nav > button', { hasText: 'Account' })).toHaveCount(0);
  await expect(page.locator('main')).not.toContainText('FoolMoon Account');
  await page.locator('nav input').fill('account');
  await expect(page.locator('.fhit', { hasText: 'FoolMoon Account' })).toHaveCount(0);
});

const NOBODY = { configured: true, signedIn: false, step: false, way: '', need: '', email: '', name: '', second: false, locked: false, again: false, hasCode: false, backup: '', newer: false, call: false, callHere: false, callKnown: false, lastSyncMs: 0 };
const AY = { ...NOBODY, signedIn: true, email: 'a@b.co', name: 'Ay' }, KEPT = { ...AY, backup: '2026-12-24T01:00:00Z', lastSyncMs: 1782000000000 };

test('in with an account from elsewhere: a password for the backup, then the first one is made', async ({ page }) => {
  const IN = { ...AY, way: 'discord', need: 'make' };
  const w = await open(page, 'settings', { size: SIZE, answers: { cloud_ways: ['google', 'discord'], cloud_way: IN, cloud_lock: { ...IN, need: '' }, cloud_push: { ...KEPT, way: 'discord' } } });
  await toPage(page, 'Account');
  await expect(page.locator('main .acct-way')).toHaveText(['Continue with Google', 'Continue with Discord']);
  // with email switched off there is no form for it
  await expect(page.locator('main input')).toHaveCount(0);
  await page.getByRole('button', { name: 'Continue with Discord' }).click();
  await expect(page.locator('main .acct-vhead h3')).toHaveText('Choose a password for your backup');
  expect((await w.calls()).some(c => c.cmd === 'cloud_push')).toBe(false);
  await page.locator('main input[type=password]').fill('moon-and-stars');
  await page.getByRole('button', { name: 'Set the password' }).click();
  await expect(page.locator('main .acct-shead')).toContainText('Last backup');
  await expect(page.locator('main .acct-pinfo')).toContainText('Signed in with Discord');
  expect((await w.calls()).filter(c => ['cloud_way', 'cloud_lock'].includes(c.cmd)).map(c => c.args)).toEqual([{ way: 'discord' }, { password: 'moon-and-stars' }]);
});

test('an account from elsewhere with a backup: its password opens it, or the recovery code does', async ({ page }) => {
  const IN = { ...KEPT, way: 'google', need: 'open', locked: true, newer: true };
  const w = await open(page, 'settings', { size: SIZE, answers: { cloud_way: IN, cloud_unlock: { ...IN, locked: false, need: 'make' }, cloud_lock: { ...IN, locked: false, need: '' } } });
  await toPage(page, 'Account');
  await page.getByRole('button', { name: 'Continue with Google' }).click();
  await expect(page.locator('main .acct-vhead h3')).toHaveText(['Your backup is waiting', 'I do not remember the password']);
  await page.locator('main .acct-code').fill('abcd-efgh-jkmn-pqrs-tvwx');
  await page.getByRole('button', { name: 'Open the backup' }).last().click();
  await expect(page.locator('main .acct-vhead h3')).toHaveText('Choose a password for your backup');
  await page.locator('main input[type=password]').fill('moon-and-stars');
  await page.getByRole('button', { name: 'Set the password' }).click();
  await expect(page.locator('main .acct-vhead h3')).toHaveText('You have a backup');
  expect((await w.calls()).some(c => c.cmd === 'cloud_push')).toBe(false);
});

test('with every way in switched off, it says accounts are not open', async ({ page }) => {
  await open(page, 'settings', { size: SIZE, answers: { cloud_ways: [] } });
  await toPage(page, 'Account');
  await expect(page.locator('main [role=status]')).toContainText('not open yet');
  await expect(page.locator('main .acct-submit')).toHaveCount(0);
});

test('a new account: the code from the email, and the first backup is made by itself', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { cloud_signup: null, cloud_verify_otp: AY, cloud_push: KEPT } });
  await toPage(page, 'Account');
  await page.locator('main').getByLabel('Your name').fill('Ay');
  await page.locator('main input[type=email]').fill('a@b.co');
  await page.locator('main input[type=password]').fill('moon-and-stars');
  await page.getByRole('button', { name: 'Create my account' }).click();
  await expect(page.locator('main [role=status]')).toContainText('Check your inbox');
  // the password is still known: only the code is asked for
  await page.locator('main .acct-code').fill('123456');
  await page.getByRole('button', { name: 'Verify and continue' }).click();
  await expect(page.locator('main .acct-shead')).toContainText('Last backup');
  const calls = (await w.calls()).filter(c => ['cloud_signup', 'cloud_verify_otp'].includes(c.cmd)).map(c => c.args);
  expect(calls).toEqual([{ email: 'a@b.co', password: 'moon-and-stars', name: 'Ay' }, { email: 'a@b.co', token: '123456', password: 'moon-and-stars' }]);
});

test('a forgotten password: a new one signs in, and the recovery code opens the old backup', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { cloud_recover: null, cloud_reset: { ...KEPT, locked: true, newer: true }, cloud_unlock: KEPT } });
  await toPage(page, 'Account');
  await page.locator('main .acct-seg').getByRole('button', { name: 'Sign in' }).click();
  await page.getByRole('button', { name: 'Forgot password' }).click();
  await page.locator('main input[type=email]').fill('a@b.co');
  await page.getByRole('button', { name: 'Send code' }).click();
  await page.locator('main .acct-code').fill('12a34-56');
  await page.locator('main input[type=password]').fill('new-pass-9');
  await page.getByRole('button', { name: 'Change password and sign in' }).click();
  await expect(page.locator('main [role=status]')).toContainText('signed in');
  expect((await w.calls()).find(c => c.cmd === 'cloud_reset')?.args).toEqual({ email: 'a@b.co', token: '123456', password: 'new-pass-9' });
  // locked: nothing is written over it by itself
  expect((await w.calls()).some(c => c.cmd === 'cloud_push')).toBe(false);
  await page.getByLabel('Recovery code').fill('abcd-efgh-jkmn-pqrs-tvwx');
  await page.getByRole('button', { name: 'Open the backup' }).click();
  await expect(page.locator('main [role=status]')).toContainText('open');
  expect((await w.calls()).find(c => c.cmd === 'cloud_unlock')?.args).toEqual({ code: 'ABCD-EFGH-JKMN-PQRS-TVWX' });
});

test('the second step: asked for when signing in, and a lost phone has a way', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { cloud_signin: { ...NOBODY, step: true }, cloud_step: { ...KEPT, second: true, hasCode: true } } });
  await toPage(page, 'Account');
  await page.locator('main .acct-seg').getByRole('button', { name: 'Sign in' }).click();
  await page.locator('main input[type=email]').fill('a@b.co');
  await page.locator('main input[type=password]').fill('moon-and-stars');
  await page.locator('main .acct-submit').click();
  await expect(page.locator('main h3')).toHaveText('Second step');
  await page.getByRole('button', { name: "I don't have my phone" }).click();
  await expect(page.getByLabel('Recovery code')).toBeVisible();
  await page.getByRole('button', { name: "Enter the app's code" }).click();
  await page.locator('main .acct-code').fill('654321');
  await page.locator('main .acct-submit').click();
  await expect(page.locator('main .acct-profile')).toContainText('Two-step');
  expect((await w.calls()).find(c => c.cmd === 'cloud_step')?.args).toEqual({ code: '654321', lost: false });
});

test('switching the second step on: first a recovery code, then the square to scan', async ({ page }) => {
  const path = Array.from({ length: 200 }, (_, i) => `M${(i * 7) % 29} ${(i * 3) % 29}h1v1h-1z`).join('');
  const w = await open(page, 'settings', { size: SIZE, answers: { cloud_status: KEPT, cloud_new_code: { code: 'ABCD-EFGH-JKMN-PQRS-TVWX', status: { ...KEPT, hasCode: true } }, cloud_second_start: { size: 29, path, secret: 'JBSWY3DPEHPK3PXP' }, cloud_second_on: { ...KEPT, hasCode: true, second: true } } });
  await toPage(page, 'Account');
  await page.getByRole('button', { name: 'Turn on' }).click();
  await expect(page.locator('output')).toHaveText('ABCD-EFGH-JKMN-PQRS-TVWX');
  await page.getByRole('button', { name: 'I kept it' }).click();
  await expect(page.getByRole('img', { name: 'QR code' })).toBeVisible();
  await expect(page.locator('.acct-scan code')).toHaveText('JBSW Y3DP EHPK 3PXP');
  await page.locator('main .acct-code').fill('111222');
  await page.getByRole('button', { name: 'Turn on' }).click();
  await expect(page.locator('main [role=status]')).toContainText('is on');
  await expect(page.getByRole('button', { name: 'Turn off' })).toBeVisible();
  expect((await w.calls()).filter(c => c.cmd.startsWith('cloud_second')).map(c => c.cmd)).toEqual(['cloud_second_start', 'cloud_second_on']);
});

test('everybody can delete the account: with its password, or by coming in once more through the browser', async ({ page }) => {
  // came in through Google and never chose a password for the backup
  const w = await open(page, 'settings', { size: SIZE, answers: { cloud_status: { ...KEPT, way: 'google', need: 'make', backup: '' }, cloud_delete: null, cloud_way_stop: null } });
  await toPage(page, 'Account');
  await page.getByRole('button', { name: 'Delete account' }).click();
  await expect(page.locator('main')).toContainText('sign in with Google in your browser once more');
  // given up in the browser: nothing happened
  await page.getByRole('button', { name: 'Delete for good' }).click();
  await expect(page.getByRole('button', { name: 'Delete for good' })).toBeEnabled();
  await w.answer('cloud_delete', NOBODY);
  await page.getByRole('button', { name: 'Delete for good' }).click();
  await expect(page.locator('main [role=status]').first()).toContainText('has been deleted');
  // a backup that does not open is no reason to stay
  const page2 = await page.context().newPage();
  const l = await open(page2, 'settings', { size: SIZE, answers: { cloud_status: { ...KEPT, locked: true }, cloud_delete: NOBODY } });
  await toPage(page2, 'Account');
  await page2.getByRole('button', { name: 'Delete account' }).click();
  await page2.getByLabel('Password', { exact: true }).fill('moon-and-stars');
  await page2.getByRole('button', { name: 'Delete for good' }).click();
  await expect(page2.locator('main [role=status]').first()).toContainText('has been deleted');
  expect((await l.calls()).find(c => c.cmd === 'cloud_delete')?.args).toEqual({ password: 'moon-and-stars' });
});

test('a new PC is offered the backup, with MoonCall or without; writing over it takes two presses', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { cloud_status: { ...KEPT, newer: true, call: true, callKnown: true }, cloud_pull: { prefs: { 'fm.test': '1', other: 'x' }, items: 2, status: { ...KEPT, call: true, callHere: true } } } });
  await toPage(page, 'Account');
  await expect(page.locator('main')).toContainText('take the place of');
  await page.getByRole('button', { name: 'Back up this PC instead' }).click();
  expect((await w.calls()).some(c => c.cmd === 'cloud_push')).toBe(false);
  await page.getByRole('button', { name: 'Bring it to this PC' }).click();
  await expect(page.locator('main [role=status]')).toContainText('on this PC');
  expect((await w.calls()).find(c => c.cmd === 'cloud_pull')?.args).toEqual({ call: true });
  expect(await page.evaluate(() => [localStorage.getItem('fm.test'), localStorage.getItem('other')])).toEqual(['1', null]);
});

test('Home has the looks, how much FoolMoon may take, and the switches used most', async ({ page }) => {
  const w = await open(page, 'settings', { size: [1100, 760], answers: { settings_get: { ...SETTINGS, wake_word: true, widgets: false, engines_idle: 10 } } });
  const saved = async () => (await w.calls()).filter(c => c.cmd === 'settings_set').map(c => (c.args as { value: Record<string, unknown> }).value);
  // the three add up to what is on: these are the balanced ones
  await expect(page.getByRole('radio', { name: 'Balanced' })).toHaveAttribute('aria-checked', 'true');
  await page.getByRole('radio', { name: 'Light', exact: true }).click();
  await expect(page.getByRole('radio', { name: 'Light', exact: true })).toHaveAttribute('aria-checked', 'true');
  await expect.poll(async () => (await saved()).at(-1)).toMatchObject({ pet_off: true, widgets: false, wake_word: false, engines_idle: 5 });
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem('fm.look')!).anim)).toBe('reduced');
  await w.answer('settings_get', (await saved()).at(-1));
  // hearing a wake word is not switched on by asking for more
  await page.getByRole('radio', { name: 'Full', exact: true }).click();
  await expect.poll(async () => (await saved()).at(-1)).toMatchObject({ pet_off: false, widgets: true, wake_word: false, engines_idle: 10 });
  // a ready look is on with one press, and one step back
  await page.getByRole('button', { name: 'Harbour' }).click();
  await expect(page.getByRole('button', { name: 'Harbour' })).toHaveAttribute('aria-pressed', 'true');
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem('fm.look')!).material)).toBe('titanium');
  // a tile's switch does it there; its name opens the page with all of it
  await page.getByRole('switch', { name: 'Messages in the notch' }).click();
  await expect.poll(async () => (await saved()).at(-1)).toMatchObject({ msg_watch: true });
  await page.getByRole('button', { name: /^MoonCall/ }).last().click();
  await expect(page.locator('nav button', { hasText: 'MoonCall' })).toHaveAttribute('aria-current', 'page');
});

test('Notifications: who gets through, who is silenced and what waits, all in one place', async ({ page }) => {
  const m = { id: 9, app: 'WhatsApp', from: 'Ece', text: 'Did you read it?', time: Date.now() };
  const w = await open(page, 'settings', { size: SIZE, answers: { notices: { quiet: [{ app: 'Mail', from: '', until: 0 }], close: [{ app: 'WhatsApp', from: 'Ada', until: 0 }], later: [{ at: Date.now() + 3_600_000, m }] } } });
  await toPage(page, 'Notifications');
  await expect(page.locator('.nt-list li')).toHaveCount(3);
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/notices.png` });
  await page.getByRole('button', { name: 'Hear again' }).click();
  await page.getByLabel('A person’s or group’s name').fill('Can');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  const calls = (await w.calls()).filter(c => c.cmd.startsWith('notices_')).map(c => [c.cmd, c.args]);
  expect(calls).toEqual([['notices_quiet', { name: 'Mail', from: '', until: null }], ['notices_close', { name: 'WhatsApp', from: 'Can', on: true }]]);
});

test('Speech: a Piper voice is added by dropping its files or by its link, is chosen, and can be removed', async ({ page }) => {
  const piper = (id: string, name: string, lang: string, note: string, ready: boolean) => ({ id, name, lang, gender: '', note, ready });
  const LJ = piper('en_US-ljspeech-medium', 'Ljspeech', 'en-US', 'medium', false), AYLA = piper('tr_TR-ayla-medium', 'Ayla', 'tr-TR', 'own', true), CEM = piper('tr_TR-cem-high', 'Cem', 'tr-TR', 'own', true);
  const w = await open(page, 'settings', { size: SIZE, answers: {
    components_list: [{ id: 'piper', name: 'Piper', source: '', size: '85 MB', installed: true, path: '', recommended: false }],
    voices_list: [LJ], voice_hardware: { gpu: '', vram_mb: 0, ram_mb: 16384, cores: 8, suggest: 'kokoro' },
  } });
  const saved = () => w.calls().then(c => c.filter(x => x.cmd === 'settings_set').map(x => (x.args as { value: { tts_engine: string; tts_voice: Record<string, string> } }).value).at(-1));
  const calls = (cmd: string) => w.calls().then(c => c.filter(x => x.cmd === cmd).map(x => x.args));
  await toPage(page, 'Speech');
  // dropped while another engine is open: Piper's page comes up by itself
  await w.answer('voice_piper_add', ['tr_TR-ayla-medium']); await w.answer('voices_list', [LJ, AYLA]);
  await w.emit('tauri://drag-drop', { paths: ['C:\\ayla.onnx', 'C:\\ayla.onnx.json'], position: { x: 1, y: 1 } });
  await expect.poll(() => calls('voice_piper_add')).toEqual([{ paths: ['C:\\ayla.onnx', 'C:\\ayla.onnx.json'] }]);
  await expect(page.locator('.drop')).toContainText('Ayla is added and chosen.');
  await expect.poll(saved).toMatchObject({ tts_engine: 'piper', tts_voice: { piper: 'tr_TR-ayla-medium' } });
  await expect(page.locator('.vrow', { hasText: 'Ayla' })).toContainText('added by you');
  // what is wrong with a file is said, and nothing is chosen
  await w.answer('voice_piper_add', { __err: 'This isn’t a Piper voice, or it is damaged.' });
  await w.emit('tauri://drag-drop', { paths: ['C:\\notes.onnx'], position: { x: 1, y: 1 } });
  await expect(page.locator('.drop .bad')).toHaveText('This isn’t a Piper voice, or it is damaged.');
  // a link, pasted into the box
  await w.answer('component_install', { __wait: 'fetched' });
  const link = page.getByLabel('The voice’s Hugging Face link');
  await link.fill('https://huggingface.co/x/piper-cem');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.locator('.drop .pbar')).toBeVisible();
  await expect(page.locator('.drop .bad')).toHaveCount(0);
  await w.answer('voices_list', [LJ, AYLA, CEM]);
  await w.emit('fetched', null);
  await expect.poll(saved).toMatchObject({ tts_voice: { piper: 'tr_TR-cem-high' } });
  expect((await calls('component_install')).at(-1)).toEqual({ id: 'piper:https://huggingface.co/x/piper-cem' });
  await expect(link).toHaveValue('');
  // removed: Piper goes back to a voice of its own choice; one not downloaded has nothing to remove
  await expect(page.locator('.vrow', { hasText: 'Ljspeech' }).getByRole('button', { name: 'Remove' })).toHaveCount(0);
  await page.locator('.vrow', { hasText: 'Cem' }).getByRole('button', { name: 'Remove' }).click();
  await expect.poll(() => calls('voice_piper_remove')).toEqual([{ id: 'tr_TR-cem-high' }]);
  await expect.poll(saved).toMatchObject({ tts_voice: { piper: '' } });
});

test('who MoonAgent asks is put in order: OpenRouter first, then this PC, then an agent', async ({ page }) => {
  const lms = { kind: 'lmstudio', name: 'LM Studio', base: 'http://127.0.0.1:1234/v1', models: ['qwen3.5-9b'], running: true, installed: true };
  const router = { kind: 'custom:or', name: 'OpenRouter', base: 'https://openrouter.ai/api/v1', models: ['z-ai/glm-latest:free'], running: true, installed: true };
  const agents = [{ id: 'moon', name: 'MoonAgent', installed: true }, { id: 'chatgpt', name: 'ChatGPT', installed: true }, { id: 'hermes', name: 'Hermes Agent', installed: true }, { id: 'opencode', name: 'opencode', installed: true }, { id: 'codex', name: 'Codex', installed: false }];
  const w = await open(page, 'settings', { size: SIZE, answers: { moon_detect: [lms, router], agents_list: agents, settings_get: { ...SETTINGS, moon_provider: 'lmstudio', moon_model: 'qwen3.5-9b' } } });
  await toPage(page, 'MoonAgent');
  const list = page.getByRole('list', { name: 'Who to ask' });
  const more = page.locator('.askmore button');
  const names = () => list.locator('li b').allTextContents();
  const saved = async () => ((await w.calls()).filter(c => c.cmd === 'settings_set').at(-1)?.args as { value: { moon_order?: string[]; moon_provider: string } }).value;
  // one: the one chosen, with nothing to move
  expect(await names()).toEqual(['The model on this PC']);
  await expect(list.locator('button')).toHaveCount(0);
  // ChatGPT only talks, MoonAgent is who asks, Codex is not here
  await expect(more).toHaveText(['OpenRouter', 'Hermes Agent', 'opencode']);
  await more.filter({ hasText: 'OpenRouter' }).click();
  await more.filter({ hasText: 'Hermes' }).click();
  expect((await saved()).moon_order).toEqual(['pc', 'custom:or', 'hermes']);
  await list.getByRole('button', { name: 'OpenRouter: move up' }).click();
  expect((await saved()).moon_order).toEqual(['custom:or', 'pc', 'hermes']);
  expect(await names()).toEqual(['OpenRouter', 'The model on this PC', 'Hermes Agent']);
  await expect(list.getByRole('button', { name: 'OpenRouter: move up' })).toBeDisabled();
  await expect(list.getByRole('button', { name: 'Hermes Agent: move down' })).toBeDisabled();
  // back to the chosen one alone: no order is kept
  await list.getByRole('button', { name: 'OpenRouter: take off the list' }).click();
  await list.getByRole('button', { name: 'Hermes Agent: take off the list' }).click();
  expect((await saved()).moon_order).toEqual([]);
  expect(await names()).toEqual(['The model on this PC']);
});

test('Test beside a voice engine is heard, and a second press stops it', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { tts_check: { engine: 'windows', ok: true, ms: 900, took_ms: 400, error: '' }, tts_test: 900 } });
  await toPage(page, 'Speech');
  const card = page.locator('.eng', { hasText: 'Windows' }).first();
  await card.getByRole('button', { name: 'Test', exact: true }).click();
  await expect(card.getByRole('button', { name: 'Stop' })).toBeVisible();
  const cmds = async (c: string) => (await w.calls()).filter(x => x.cmd === c);
  expect((await cmds('tts_test')).at(-1)?.args).toMatchObject({ engine: 'windows', lang: 'en' });
  await card.getByRole('button', { name: 'Stop' }).click();
  await expect(card.getByRole('button', { name: 'Test', exact: true })).toBeVisible();
  expect((await cmds('tts_stop')).length).toBeGreaterThan(0);
  // all of them at once: only looked at
  const n = (await cmds('tts_test')).length;
  await page.getByRole('button', { name: 'Test all' }).click();
  await expect(card.getByText('Works')).toBeVisible();
  expect((await cmds('tts_test')).length).toBe(n);
});

test('the same settings on every PC: a switch, and what another one changed is there at once', async ({ page }) => {
  const w = await open(page, 'settings', { size: SIZE, answers: { cloud_status: { ...KEPT, sync: true }, cloud_sync: { ...KEPT, sync: false }, cloud_chats: { on: true, quiet: false, size: 5_242_880, room: 26_214_400 }, call_state: { on: true, runs: true, me: { id: 'a'.repeat(64), name: 'Serra', hue: 224 }, friends: [], groups: [] } } });
  await toPage(page, 'Account');
  await page.getByRole('switch', { name: 'Keep my settings the same on my PCs' }).click();
  expect((await w.calls()).find(c => c.cmd === 'cloud_sync')!.args).toEqual({ on: false });
  await expect(page.getByRole('switch', { name: 'Keep my settings the same on my PCs' })).toHaveAttribute('aria-checked', 'false');
  await expect(page.locator('main')).toContainText('5 MB of 25 MB used');
  await page.getByRole('button', { name: 'Manage' }).click();
  expect((await w.calls()).some(c => c.cmd === 'call_open')).toBe(true);
});
