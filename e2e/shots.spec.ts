// Pictures of every window and page with believable content, in both languages, for looking the
// app over by eye: `$env:SHOTS=1; npm run test:ui -- shots` writes them to test-results/shots.
import { readFileSync } from 'node:fs';
import { test, expect, open, SETTINGS, PAGES, toPage } from './tauri';
import { CAN, DO, ELIF, friend, SNAP, t0 } from './callers';
import type { Page } from '@playwright/test';

test.skip(!process.env.SHOTS, 'only when asked for (SHOTS=1)');

const now = Date.UTC(2026, 11, 8, 14, 30);
const RICH: Record<string, unknown> = {
  clip_list: [{ id: 'a', kind: 'text', text: 'Toplantı cuma 10:00, sunum dosyası ekte', files: [], w: 0, h: 0, app: 'Slack', time: 3, pinned: false, copies: 1 }, { id: 'b', kind: 'color', text: '#e5484d', files: [], w: 0, h: 0, app: 'Figma', time: 2, pinned: false, copies: 1 }, { id: 'c', kind: 'link', text: 'https://github.com/zaorenn/moonbrowser', files: [], w: 0, h: 0, app: 'MoonBrowser', time: 1, pinned: false, copies: 1 }],
  apps_list: [
    { name: 'Visual Studio Code', id: 'code', uses: 40 }, { name: 'Spotify', id: 'spotify', uses: 31 }, { name: 'Discord', id: 'discord', uses: 22 },
    { name: 'Microsoft Edge', id: 'edge', uses: 18 }, { name: 'Steam', id: 'steam', uses: 9 }, { name: 'Notepad', id: 'notepad', uses: 4 },
  ],
  app_icons: {},
  clip_list: [
    { id: '1', kind: 'text', text: 'Meeting moved to Friday 10:00, same room.', files: [], w: 0, h: 0, app: 'Outlook', time: now - 60_000, pinned: true, copies: 3 },
    { id: '2', kind: 'link', text: 'https://github.com/zaorenn/foolmoon/releases', files: [], w: 0, h: 0, app: 'Edge', time: now - 600_000, pinned: false, copies: 1 },
    { id: '3', kind: 'color', text: '#E5383B', files: [], w: 0, h: 0, app: 'Figma', time: now - 3_600_000, pinned: false, copies: 2 },
    { id: '4', kind: 'files', text: '', files: ['C:\\Users\\someone\\Documents\\report.pdf', 'C:\\Users\\someone\\Pictures\\moon.png'], w: 0, h: 0, app: 'Explorer', time: now - 7_200_000, pinned: false, copies: 1 },
  ],
  notes_list: [
    { id: 'n1', text: 'Groceries\nmilk, eggs, coffee beans', pinned: true, created: now - 86_400_000, updated: now - 3_600_000 },
    { id: 'n2', text: 'Ideas for the weekend: hike, finish the book', pinned: false, created: now - 2 * 86_400_000, updated: now - 2 * 86_400_000 },
  ],
  todos_list: [
    { id: 't1', text: 'Call the dentist', done: false, due: now + 86_400_000, created: now - 86_400_000 },
    { id: 't2', text: 'Send the invoice', done: true, created: now - 2 * 86_400_000, done_at: now - 3_600_000 },
  ],
  timers_list: [{ id: 1, label: 'tea', ends: Date.now() + 240_000, secs: 300 }],
  snippets_list: [{ id: 's1', name: 'Address', keyword: ';addr', text: 'Moon Street 12, Istanbul', uses: 5 }],
  links_list: [
    ['google', 'Google', 'g', 'https://www.google.com/search?q={query}'], ['youtube', 'YouTube', 'yt', 'https://www.youtube.com/results?search_query={query}'],
    ['wikipedia', 'Wikipedia', 'w', 'https://www.wikipedia.org/w/index.php?search={query}'], ['github', 'GitHub', 'gh', 'https://github.com/search?q={query}'],
    ['maps', 'Google Maps', 'map', 'https://www.google.com/maps/search/{query}'], ['translate', 'Google Translate', 'tr', 'https://translate.google.com/?sl=auto&text={query}'],
  ].map(([id, name, keyword, url]) => ({ id, name, keyword, url, uses: 0 })),
  chats_list: [
    { id: 'c1', title: 'Weekend plans', updated: now - 600_000, asked: 4, last: 'Saturday looks sunny.', current: true },
    { id: 'c2', title: 'Fix the build', updated: now - 86_400_000, asked: 9, last: 'The test passes now.', current: false },
  ],
  moon_history: [
    { role: 'user', text: 'What is the weather like on Saturday?' },
    { role: 'assistant', text: 'Saturday in **Istanbul** looks sunny, around 14 °C, with a light wind in the afternoon.\n\n- Morning: 9 °C\n- Afternoon: 14 °C' },
  ],
  memory_list: [{ text: 'Prefers short answers', at: now - 86_400_000 }, { text: 'Works with Rust and TypeScript', at: now - 2 * 86_400_000, kind: 'lesson' }],
  dictation_status: { windows: ['tr-TR', 'en-US'], whisper: true, mic: 'Microphone', mics: [{ id: 'mic1', name: 'Microphone', default: true }], engine: 'whisper', lang: 'en', problem: null },
  agents_list: [['moon', 'MoonAgent', true], ['claude', 'Claude Code', true], ['gemini', 'Gemini CLI', false], ['codex', 'Codex', false], ['opencode', 'opencode', false]]
    .map(([id, name, installed]) => ({ id, name, installed })),
  voice_hardware: { gpu: 'NVIDIA GeForce RTX 4070', vram_mb: 12282, ram_mb: 32768, cores: 16, suggest: 'kokoro' },
  models_advice: {
    pc: { gpu: 'NVIDIA GeForce RTX 4070', vram_mb: 12282, ram_mb: 32768, cores: 16 }, agent: 'qwen3.5:9b', vision: 'qwen3-vl:8b', dir: 'D:\\models', free: 2e11, pulling: [], loaded: 'qwen3.5:9b',
    models: ([
      ['qwen3.5:4b', 'Qwen3.5 4B', 'agent', 3.4, 5, 'gpu', false, 'Quick and capable, sees images; good on 6 GB cards or 16 GB of RAM.'],
      ['qwen3.5:9b', 'Qwen3.5 9B', 'agent', 6.6, 8, 'gpu', true, 'The best everyday choice: reliable tool use and vision on 8 GB cards.'],
      ['qwen3.5:27b', 'Qwen3.5 27B', 'agent', 17, 20, 'mixed', false, 'Plans long tasks well; needs a 24 GB card.'],
      ['qwen3-vl:8b', 'Qwen3-VL 8B', 'vision', 6.1, 8, 'gpu', false, 'Sharper screen understanding and grounding on 8 GB cards.'],
    ] as const).map(([id, name, role, size_gb, need_gb, fit, installed, en]) => ({ model: { id, name, role, size_gb, need_gb, sees: true, en, tr: en }, fit, installed, source: installed ? 'foolmoon' : '' })),
  },
  components_list: [
    { id: 'whisper', name: 'Whisper', source: 'whisper.cpp', size: '480 MB', installed: true, path: 'D:\\models\\whisper', recommended: true },
    { id: 'ytdlp', name: 'yt-dlp', source: 'github.com/yt-dlp', size: '18 MB', installed: false, path: '', recommended: false },
  ],
};

async function shot(page: Page, name: string) {
  await page.waitForTimeout(350);
  await page.screenshot({ path: `test-results/shots/${name}.png` });
}

for (const lang of ['en', 'tr'] as const) {
  test(`launcher ${lang}`, async ({ page }) => {
    await open(page, 'launcher', { size: [750, 474], lang, answers: RICH });
    await shot(page, `launcher-${lang}-01-empty`);
    const q = page.locator('.sbar input');
    for (const [i, text] of ['spo', '2+2*3', '150+20%', '5 km to mi', '100 usd to try', 'timer 10m tea', 'uuid', '#e5383b', 'emoji heart', 'what is the capital of france', 'yt lofi', '30 c to f', '2h30m'].entries()) {
      await q.fill(text);
      await shot(page, `launcher-${lang}-${String(i + 2).padStart(2, '0')}-${text.replace(/[^a-z0-9]+/gi, '_')}`);
    }
    await q.fill('');
    await page.keyboard.press('F1');
    await shot(page, `launcher-${lang}-20-help`);
    await page.keyboard.press('Escape');
    await q.fill('spo');
    await page.keyboard.press('Control+k');
    await shot(page, `launcher-${lang}-21-actions`);
    await page.keyboard.press('Escape');
    await q.fill('');
  });

  test(`launcher views ${lang}`, async ({ page }) => {
    const w = await open(page, 'launcher', { size: [750, 474], lang, answers: RICH });
    for (const [i, v] of ['clip', 'emoji', 'files', 'notes', 'todo'].entries()) {
      await expect(async () => {
        await w.emit('launcher-open', v);
        await expect(page.locator('.lch:not(.help) .sbar input')).not.toHaveAttribute('placeholder', /Search for apps|Uygulama/, { timeout: 300 });
      }).toPass();
      await shot(page, `launcher-${lang}-3${i}-${v}`);
      await page.keyboard.press('Escape');
    }
    for (const [i, cmd] of (lang === 'tr' ? ['snippet oluştur', 'hızlı bağlantı oluştur'] : ['create snippet', 'create quicklink']).entries()) {
      await page.locator('.sbar input').fill(cmd);
      await page.keyboard.press('Enter');
      await shot(page, `launcher-${lang}-4${i}-form`);
      await page.keyboard.press('Escape');
    }
  });

  test(`settings ${lang}`, async ({ page }) => {
    await open(page, 'settings', { size: [960, 680], lang, answers: RICH });
    for (let i = 0; i < PAGES.length; i++) {
      if (i) await page.keyboard.press('Control+Tab');
      await shot(page, `settings-${lang}-${String(i).padStart(2, '0')}`);
      const more = page.locator('main .more:not(.open) .moreb');
      if (await more.count()) {
        await more.first().click();
        await page.locator('main .more').first().scrollIntoViewIfNeeded();
        await shot(page, `settings-${lang}-${String(i).padStart(2, '0')}-advanced`);
      }
    }
  });

  test(`chat ${lang}`, async ({ page }) => {
    await open(page, 'chat', { size: [900, 640], lang, answers: RICH });
    await page.waitForTimeout(1200);
    await shot(page, `chat-${lang}`);
  });

  test(`notch ${lang}`, async ({ page }) => {
    const w = await open(page, 'notch', { size: [680, 420], lang, answers: { ...RICH, agent_prompt: { __wait: 'turn-end' } } });
    await shot(page, `notch-${lang}-1-idle`);
    await w.emit('notch-keys');
    await page.waitForTimeout(1200);
    await page.keyboard.press('1');
    await page.waitForTimeout(400);
    await shot(page, `notch-${lang}-2-open`);
    for (const [i, k] of ['ArrowRight', 'ArrowRight', 'ArrowRight', 'ArrowRight', 'ArrowRight'].entries()) { await page.keyboard.press(k); await shot(page, `notch-${lang}-2-open-${i + 1}`); }
    await page.keyboard.press('Escape');
    await w.emit('dict-state', { state: 'listening', agent: false, engine: 'whisper', text: '' });
    for (const l of [0.2, 0.5, 0.8, 0.4, 0.6, 0.3, 0.7, 0.5]) await w.emit('dict-level', l);
    await w.emit('dict-text', { text: lang === 'tr' ? 'Toplantı cumaya kaydı' : 'The meeting moved to Friday' });
    await shot(page, `notch-${lang}-3-dictation`);
    await w.emit('dict-state', { state: 'error', agent: false, engine: 'whisper', text: lang === 'tr' ? 'Mikrofon bulunamadı.' : 'No microphone found.' });
    await shot(page, `notch-${lang}-4-dict-error`);
    await w.emit('dict-state', { state: 'idle', agent: false, engine: '', text: '' });
    await w.emit('message', { id: 1, app: 'WhatsApp', from: 'Deniz', text: lang === 'tr' ? 'Akşam yemeğe geliyor musun?' : 'Are you coming to dinner tonight?', time: Date.now() });
    await shot(page, `notch-${lang}-5-message`);
    await page.reload();
    await page.waitForTimeout(1200);
    const tr = lang === 'tr', t = now - 3 * 3_600_000;
    await w.emit('away', { since: t, until: t + 78 * 60_000, more: 2, things: [
      { kind: 'call', at: t + 9e5, n: 2, who: 'Can', app: 'MoonCall', text: '', conv: 'c1' }, { kind: 'message', at: t + 1e6, n: 3, who: 'Deniz', app: 'WhatsApp', text: tr ? 'Akşam yemeğe geliyor musun?' : 'Are you coming to dinner?', conv: null },
      { kind: 'agent', at: t + 2e6, n: 1, who: tr ? 'indirilenleri düzenle' : 'tidy up my downloads', app: 'MoonAgent', text: '', conv: null }, { kind: 'timer', at: t + 3e6, n: 1, who: tr ? 'çay' : 'tea', app: '', text: '', conv: null },
      { kind: 'download', at: t + 4e6, n: 2, who: 'ubuntu.iso', app: 'MoonGet', text: 'film.mkv, ubuntu.iso', conv: null }] });
    await shot(page, `notch-${lang}-9-away`);
    await page.reload();
    await page.waitForTimeout(1200);
    await w.emit('update-available', { version: '1.6.1' });
    await shot(page, `notch-${lang}-6-update`);
    await page.reload();
    await page.waitForTimeout(1200);
    await w.emit('agent-ask', { agent: 'moon', text: lang === 'tr' ? "Masaüstündeki eski raporu sil" : "Delete the old report on the desktop" });
    await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'tool_call', toolCallId: 'f1', title: lang === 'tr' ? "Dosya aranıyor" : "Looking for files", kind: 'search', status: 'completed' } });
    await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'tool_call', toolCallId: 't1', title: lang === 'tr' ? "report.pdf silinecek" : "Delete report.pdf", kind: 'delete', status: 'pending' } });
    await w.emit('acp-permission', { agent: 'moon', id: 7, toolCall: { toolCallId: 't1', title: lang === 'tr' ? "report.pdf silinecek" : "Delete report.pdf", kind: 'delete', detail: 'C:\Users\someone\Desktop\report.pdf' }, options: [{ optionId: 'allow', name: lang === 'tr' ? "İzin ver" : "Allow", kind: 'allow_once' }, { optionId: 'deny', name: lang === 'tr' ? "Reddet" : "Deny", kind: 'reject_once' }] });
    await shot(page, `notch-${lang}-7-permission`);
    await w.emit('acp-permission-done', { id: 7 });
    await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'tool_call_update', toolCallId: 't1', status: 'completed' } });
    await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: lang === 'tr' ? "Masaüstündeki report.pdf geri dönüşüm kutusuna taşındı." : "I moved report.pdf from the desktop to the Recycle Bin." } } });
    await w.emit('turn-end', 'end_turn');
    await page.waitForTimeout(1500);
    await shot(page, `notch-${lang}-8-answer`);
  });

  test(`onboarding ${lang}`, async ({ page }) => {
    await open(page, 'onboarding', { size: [1000, 680], lang, answers: { ...RICH, settings_get: { ...SETTINGS, onboarded: false } } });
    await page.waitForTimeout(1500);
    await shot(page, `onboarding-${lang}-0`);
    for (let i = 1; i <= 9; i++) {
      await page.locator('.obf .btn.main').click();
      await page.waitForTimeout(1800);
      await shot(page, `onboarding-${lang}-${i}`);
    }
  });
}

test('pet', async ({ page }) => {
  await open(page, 'pet', { size: [260, 260] });
  await shot(page, 'pet');
});

// The same windows with nothing in them yet: a first start.
test('empty', async ({ page }) => {
  const w = await open(page, 'launcher', { size: [750, 474], lang: 'tr' });
  await shot(page, 'empty-launcher');
  for (const v of ['clip', 'emoji', 'files', 'notes', 'todo']) {
    await expect(async () => {
      await w.emit('launcher-open', v);
      await expect(page.locator('.sbar input')).not.toHaveAttribute('placeholder', /Uygulama ve komut/, { timeout: 300 });
    }).toPass();
    if (v === 'files') await page.locator('.sbar input').fill('rapor');
    if (v === 'emoji') await page.locator('.sbar input').fill('zzzz');
    await shot(page, `empty-${v}`);
    await page.keyboard.press('Escape');
  }
  await open(page, 'chat', { size: [900, 640], lang: 'tr' });
  await page.waitForTimeout(800);
  await shot(page, 'empty-chat');
});

// The README's pictures, twice as sharp: `-g readme`, then docs/pictures.mjs makes them into docs/*.webp.
test.describe('readme', () => {
  test.use({ deviceScaleFactor: 2 });
  const WALL = 'radial-gradient(90% 120% at 78% 100%,#5a1f2b,transparent 60%),radial-gradient(90% 100% at 15% 0,#26304f,transparent 60%),#100d14';
  const backed = (page: Page) => page.addStyleTag({ content: `html{background:${WALL}!important}` });
  const NONE = { cloud_status: { configured: false, signedIn: false } };

  test('launcher', async ({ page }) => {
    const w = await open(page, 'launcher', { size: [750, 474], answers: RICH });
    await backed(page);
    await page.locator('.sbar input').fill('5 km to mi');
    await shot(page, 'readme-launcher');
    await page.locator('.sbar input').fill('');
    await expect(async () => {
      await w.emit('launcher-open', 'clip');
      await expect(page.locator('.lch:not(.help) .sbar input')).not.toHaveAttribute('placeholder', /Search for apps/, { timeout: 300 });
    }).toPass();
    await shot(page, 'readme-clipboard');
  });

  // the free looks, and what Luna adds to them
  for (const [n, look] of Object.entries({ plain: { material: 'glass', notch: 'glass', accent: '#5B8DEF' }, ceramic: { material: 'ceramic', notch: 'card', accent: '#C9518B' }, frost: { material: 'frost', notch: 'glass', accent: '#2FA38F' }, paper: { material: 'paper', notch: 'card', accent: '#D9662B' }, crystal: { material: 'crystal', notch: 'glass', accent: '#7C5CE0' }, titanium: { material: 'titanium', notch: 'card', accent: '#C99A3B' }, luna: { material: 'grain', notch: 'grain' } })) test(`Luna: ${n}`, async ({ page, context }) => {
    await page.addInitScript(l => { localStorage.setItem('fm.luna', '1'); localStorage.setItem('fm.look', JSON.stringify({ v: 2, anim: 'full', ...l })); }, look);
    const answers = { ...RICH, luna_state: { has: true, left: 0, forever: true } };
    await open(page, 'launcher', { size: [750, 474], answers });
    await backed(page);
    await page.locator('.sbar input').fill('5 km to mi');
    await page.waitForTimeout(900);
    await shot(page, `readme-${n}`);
    const p2 = await context.newPage();
    const w = await open(p2, 'notch', { size: [760, 300], answers });
    await w.emit('dict-state', { state: 'listening', agent: false, engine: 'whisper', text: '' });
    for (const l of [0.2, 0.5, 0.8, 0.4, 0.6, 0.3, 0.7, 0.5]) await w.emit('dict-level', l);
    await w.emit('dict-text', { text: 'The meeting moved to Friday' });
    await p2.waitForTimeout(500);
    await shot(p2, `readme-${n}-notch`);
  });

  test('downloads', async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, notch: 'pill' })));
    const row = (id: string, name: string, total: number, done: number, o = {}) => ({ kind: 'get', id, name, total, done, speed: 0, state: 'active', path: null, ...o });
    const w = await open(page, 'notch', { size: [800, 500], answers: { ...RICH, loads_list: { get: 'on', list: [
      row('1', 'ubuntu-26.04.iso', 5e9, 3.1e9, { speed: 41e6 }), row('2', 'holiday-film.mp4', 640e6, 210e6, { speed: 12e6 }), row('3', 'textures.zip', 9e8, 3e8, { state: 'paused' }), row('4', 'slides.pdf', 2.4e6, 2.4e6, { state: 'complete', path: 'C:\\D\\slides.pdf' }),
    ] } } });
    await backed(page);
    await w.emit('notch-hover', true);
    await page.locator('.pager').getByRole('button', { name: 'Downloads' }).click();
    await page.waitForTimeout(700);
    await shot(page, 'readme-downloads');
  });

  test('keyboard mode', async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ keys: true })));
    await open(page, 'launcher', { size: [750, 474], answers: RICH });
    await backed(page);
    await page.locator('.sbar input').fill('s');
    await shot(page, 'readme-keyboard');
  });

  test('server', async ({ page }) => {
    await open(page, 'settings', { size: [1100, 820], answers: { ...RICH, ...NONE, server_probe: { ok: true, models: ['qwen3.5-9b', 'gemma-4-e4b'], error: '' } } });
    await toPage(page, 'MoonAgent');
    await page.getByRole('button', { name: 'Add a server' }).click();
    const form = page.locator('.srvform');
    await form.locator('select').first().selectOption('lms');
    await form.locator('input.mono').first().fill('192.168.1.20');
    await form.getByRole('button', { name: 'Test connection' }).click();
    await form.scrollIntoViewIfNeeded();
    await page.waitForTimeout(500);
    await shot(page, 'readme-settings-server');
  });

  test('notch', async ({ page }) => {
    const w = await open(page, 'notch', { size: [760, 300], answers: { ...RICH, agent_prompt: { __wait: 'turn-end' } } });
    await backed(page);
    await w.emit('dict-state', { state: 'listening', agent: false, engine: 'whisper', text: '' });
    for (const l of [0.2, 0.5, 0.8, 0.4, 0.6, 0.3, 0.7, 0.5]) await w.emit('dict-level', l);
    await w.emit('dict-text', { text: 'The meeting moved to Friday' });
    await shot(page, 'readme-voice');
    await w.emit('dict-state', { state: 'idle', agent: false, engine: '', text: '' });
    await w.emit('agent-ask', { agent: 'moon', text: 'Delete the old report on the desktop' });
    await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'tool_call', toolCallId: 'f1', title: 'Looking for files', kind: 'search', status: 'completed' } });
    await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'tool_call', toolCallId: 't1', title: 'Delete report.pdf', kind: 'delete', status: 'pending' } });
    await w.emit('acp-permission', { agent: 'moon', id: 7, toolCall: { toolCallId: 't1', title: 'Delete report.pdf', kind: 'delete', detail: 'C:\\Users\\someone\\Desktop\\report.pdf' }, options: [{ optionId: 'allow', name: 'Allow', kind: 'allow_once' }, { optionId: 'deny', name: 'Deny', kind: 'reject_once' }] });
    await page.waitForTimeout(900);
    await shot(page, 'readme-agent');
  });

  test('settings', async ({ page }) => {
    await open(page, 'settings', { size: [1100, 820], answers: { ...RICH, ...NONE, winshell_set_dock: null, family_list: [] } });
    for (const [tab, name] of [['Notch', 'notch'], ['Taskbar', 'dock'], ['MoonAgent', 'settings-models'], ['Discover', 'discover']]) {
      await toPage(page, tab);
      await page.waitForTimeout(700);
      await shot(page, `readme-${name}`);
    }
  });

  test('desks', async ({ page }) => {
    const icon = (n: string) => 'data:image/svg+xml;base64,' + readFileSync(`crates/foolmoon-core/kit/icons/${n}.svg`).toString('base64');
    const seat = (name: string, i: string, at: number[], screen = 0) => ({ name, icon: icon(i), screen, at, stands: 'free' });
    const areas = [[0, 0, 2560, 1400], [2560, 200, 4480, 1240]];
    const desk = (id: string, name: string, seats: unknown[]) => ({ id, name, screens: 2, areas, start: false, others: true, seats });
    const desks_list = [
      desk('w', 'Work', [seat('MoonBrowser', 'moonbrowser', [380, 0, 620, 1000]), seat('MoonNotes', 'moonnotes', [0, 0, 380, 1000]), seat('MoonFiles', 'moonfiles', [70, 120, 560, 620], 1)]),
      desk('s', 'Study', [seat('MoonNotes', 'moonnotes', [0, 0, 500, 1000]), seat('MoonBrowser', 'moonbrowser', [500, 0, 500, 1000])]),
    ];
    await open(page, 'settings', { size: [1100, 820], answers: { ...RICH, ...NONE, desks_list, desk_now: desk('', '', [seat('MoonFiles', 'moonfiles', [120, 160, 480, 560]), seat('MoonBrowser', 'moonbrowser', [430, 90, 500, 700])]) } });
    await toPage(page, 'Windows');
    await page.locator('.dk-card', { hasText: 'Work' }).getByRole('button', { name: 'Edit' }).click();
    await page.waitForTimeout(700);
    await shot(page, 'readme-desks');
  });

  test('corners and keys', async ({ page }) => {
    const settings_get = { ...SETTINGS, corners: { tl: 'sys:tasks', tr: 'clip', br: 'sys:desktop' }, keymap: { CapsLock: { tap: 'key:Escape', hold: 'ctrl' }, Insert: { tap: 'clip', hold: '' }, Pause: { tap: 'sys:lock', hold: '' } } };
    await open(page, 'settings', { size: [1100, 860], answers: { ...RICH, ...NONE, settings_get } });
    await toPage(page, 'Windows');
    await page.locator('.cr').evaluate(e => e.scrollIntoView({ block: 'start' }));
    await page.waitForTimeout(700);
    await shot(page, 'readme-corners');
    await toPage(page, 'Shortcuts');
    await page.locator('.km').evaluate(e => e.scrollIntoView({ block: 'start' }));
    await page.waitForTimeout(700);
    await shot(page, 'readme-keys');
  });

  test('waits', async ({ page }) => {
    const wait_choices = { downloads: true, song: null, battery: null, plugged: true, net: false, phone: false, friends: [{ id: ELIF, name: 'pixelfox' }], programs: ['Blender', 'DaVinci Resolve', 'Visual Studio Code', 'Steam'].map(name => ({ exe: name + '.exe', name })) };
    const w = await open(page, 'notch', { size: [760, 300], answers: { ...RICH, wait_choices } });
    await backed(page);
    await expect(async () => { await w.emit('notch-hover', true); await expect(page.locator('.pager .pg').first()).toBeVisible({ timeout: 600 }); }).toPass();
    await page.locator('.pager').getByRole('tab', { name: 'Focus' }).or(page.locator('.pager').getByRole('button', { name: 'Focus' })).first().click();
    await page.getByRole('button', { name: 'Wait for something' }).click();
    await page.getByRole('button', { name: 'A program is done' }).click();
    await page.getByRole('button', { name: 'Blender' }).click();
    await page.getByRole('radio', { name: 'Shut down' }).click();
    await page.waitForTimeout(700);
    await shot(page, 'readme-waits');
  });

  test('widgets', async ({ page }) => {
    const weather = { place: 'Istanbul', temp: 14.2, feels: 13, humidity: 55, wind: 9, code: 2, text: 'Partly cloudy', day: true, days: [{ date: '2026-12-22', code: 2, text: '', max: 15, min: 8, rain: 10 }, { date: '2026-12-23', code: 61, text: '', max: 13, min: 7, rain: 80 }] };
    const track = { app: 'Spotify.exe', title: 'Clair de Lune', artist: 'Debussy', album: '', playing: true, pos: 60_000, dur: 300_000, at: Date.now() };
    await open(page, 'settings', { size: [1100, 820], answers: { ...RICH, ...NONE, weather_now: weather, media_now: { track, cover: null }, settings_get: { ...SETTINGS, widgets: true } } });
    await toPage(page, 'Widgets');
    await page.locator('.wp-set').nth(2).click();
    await page.waitForTimeout(700);
    await page.locator('main').evaluate(m => m.scrollTo(0, 0));
    await shot(page, 'readme-widgets');
  });

  test('MoonCall', async ({ page }) => {
    const talk = [
      { id: '1', from: ELIF, at: t0, text: 'The pictures from the lake are ready.', to: [] },
      { id: '2', from: ELIF, at: t0 + 60_000, file: { name: 'lake.zip', size: 184_000_000, way: 'offered' } },
      { id: '3', at: t0 + 120_000, text: 'Taking them now. Shall we look at them together tonight?', to: [ELIF], got: [ELIF], seen: [ELIF], react: { [ELIF]: '👍' } },
      { id: '4', from: ELIF, at: t0 + 180_000, text: 'Yes! I will share my screen at nine.', re: '3' },
    ];
    const friends = [friend(ELIF, 'pixelfox', 350, { last: talk[3] }), friend(CAN, 'n0ctis', 95, { live: null }), friend('e'.repeat(64), 'driftwood_', 190)];
    const groups = [{ ...SNAP.groups[0], name: 'Film night', joined: true }];
    await open(page, 'call', { size: [1000, 640], answers: { call_state: { ...SNAP, me: { ...SNAP.me, name: 'moonrat' }, friends, groups }, call_do: { ...DO, map: { ...DO.map, page: talk } } } });
    await page.getByRole('button', { name: /pixelfox/ }).first().click();
    await page.waitForTimeout(700);
    await shot(page, 'readme-mooncall');
  });

  test('first run', async ({ page }) => {
    await open(page, 'onboarding', { size: [1200, 750], answers: { ...RICH, settings_get: { ...SETTINGS, onboarded: false } } });
    await page.locator('.obf .btn.main').click();
    await page.waitForTimeout(2500);
    await shot(page, 'readme-first-run');
  });
});
