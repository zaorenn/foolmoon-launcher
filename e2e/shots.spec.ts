// Pictures of every window and page with believable content, in both languages, for looking the
// app over by eye: `$env:SHOTS=1; npm run test:ui -- shots` writes them to test-results/shots.
import { test, expect, open, SETTINGS } from './tauri';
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
    const tabs = page.locator('nav > button');
    const n = await tabs.count();
    for (let i = 0; i < n; i++) {
      await tabs.nth(i).click();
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
    for (let i = 1; i <= 6; i++) {
      const next = page.locator('.btn.cta, .obf .btn:not(.ghost)').last();
      if (!(await next.count())) break;
      await next.click();
      await page.waitForTimeout(700);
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
