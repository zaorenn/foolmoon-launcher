// A stand-in for the app's Rust side, so a window's page runs in a plain browser: every command
// gets a believable answer, events can be sent in, and the commands the page called are kept for
// the test to look at. Nothing here touches the PC.
import { test as base, expect, type Page } from '@playwright/test';

export const SETTINGS = {
  hotkeys: { clip: 'Ctrl+Shift+V' }, gap: 8, roots: [], autostart: false, moon_provider: '', moon_model: '',
  dict_key: 'RightAlt', agent_key: '', dict_mic: '', dict_engine: '', dict_lang: '', mic_gain: 1, vad_ms: 1200,
  dict_model: '', lang: '', onboarded: true, aliases: {}, tts_engine: 'windows', tts_voice: {}, tts_speed: 1,
  pet_off: false, pet_home: '', pet_replies: '', pet_pack: '', wake_word: true, wake_in_games: false,
  msg_watch: false, computer_off: false, tool_modes: {}, agent_steps: 0, agent_minutes: 0, hook_off: false,
  hook_in_games: false, update_off: false, vision_model: '', many_models: false, agent_name: 'Moon',
  agent_tone: '', agent_length: '', agent_formal: false, user_name: '', agent_notes: '', intro_done: true,
  intro_offers: 0, reply_lang: '', wake_phrase: '', talk_auto: false, barge_off: false, clip_skip: [],
  clip_days: 30, plain_files: false, engines_idle: 10, update_beta: false,
};

/** Answers for the commands windows ask on opening; anything else gets [] for a list, or null. */
export const ANSWERS: Record<string, unknown> = {
  settings_get: SETTINGS,
  settings_set: [],
  update_status: { current: '1.6.0', latest: null, checking: false, progress: null, error: '', checked: 1_765_000_000_000, held: null, beta: false },
  resources: { parts: [{ kind: 'app', mb: 41, cpu: 0.2, procs: 2 }, { kind: 'windows', mb: 468, cpu: 0.4, procs: 8 }], mb: 509, cpu: 0.6 },
  data_dir: 'C:\\Users\\someone\\AppData\\Roaming\\app.foolmoon',
  keyboard_health: { on: true, user_off: false, game: '', drops: 0, slow: 0, worst_ms: 0 },
  models_advice: { pc: { gpu: 'NVIDIA GeForce RTX 4070', vram_mb: 12282, ram_mb: 32768, cores: 16 }, agent: '', vision: '', dir: 'D:\\models', free: 2e11, pulling: [], loaded: null, models: [] },
  dictation_status: { windows: ['tr-TR', 'en-US'], whisper: false, mic: null, mics: [{ id: 'mic1', name: 'Microphone', default: true }], engine: '', lang: 'en', problem: null },
  myvoice_state: { known: false, on: false, steps: 4, said: 0 },
  wake_status: { on: false, listening: false, engine: '', names: ['Hey Moon'], problem: '' },
  voice_hardware: { gpu: '', vram_mb: 0, ram_mb: 32768, cores: 16, suggest: 'windows' },
  tts_check: { engine: 'windows', ok: true, ms: 0, took_ms: 0, error: '' },
  system_state: { volume: 40, muted: false, playing: null },
  sys_stats: { cpu: 3, ram_used_mb: 13000, ram_total_mb: 32768, gpu: null, vram_used_mb: null, vram_total_mb: 0, gpu_name: '', model: null },
  weather_now: null,
  media_now: { track: null, cover: null },
  habits_snapshot: { boosts: {}, queries: {} },
  files_status: { ready: false, count: 18342, everything: false },
  family_health: [],
  family_page: { apps: [], checking: false, checked: 1_765_000_000_000, key: false, task: false },
  appsets: [],
  clip_paused: 0,
  shots_wish: null,
  mark_path: null, wallpaper_thumb: null, store_list: [], own_apps: ['mooncall'],
  win_keys: [
    { id: 'start', keys: [['Ctrl', 'Esc']], on: true },
    { id: 'hold', keys: [['Win']], on: true },
    { id: 'snap', keys: [['Win', 'Shift', 'S']], on: true }, { id: 'print', keys: [['PrtSc']], on: true }, { id: 'full', keys: [['Win', 'PrtSc']], on: true },
    { id: 'words', keys: [['Win', 'Shift', 'T']], on: true }, { id: 'color', keys: [['Win', 'Shift', 'C']], on: true },
    { id: 'clip', keys: [['Win', 'V']], on: true }, { id: 'emoji', keys: [['Win', '.'], ['Win', ';']], on: true },
  ],
  router_state: null, account_stop: null, chatgpt_state: { on: false, email: '', model: '' }, chatgpt_models: [],
  update_check: null, veil_get: '', trophies_get: null, luna_state: { has: true, maker: false, forever: false, left: 500_000, tried: true, account: true }, luna_code: 'LUNA-abc', mind_state: { there: false, version: 0, before: 0, notes: null, size: 0, off: false, busy: false, done: 0, of: 0, checked: 0, err: '', maker: false },
  // lists whose command does not end in _list
  hotkeys_check: [], tts_voices: [], moon_detect: [], voice_clips: [], files_search: [], files_inside: [], agent_tool_groups: [],
  moon_history: [], shelf_note: [], shelf_add: [], shelf_clear: [], shelf_remove: [],
  focus_default_sites: [], youtube_search: [], browser_search: { running: false, tabs: [], visited: [] },
  cloud_ways: ['google', 'discord', 'github', 'email'], cloud_way_stop: null,
  cloud_status: { configured: true, signedIn: false, step: false, way: '', need: '', email: '', name: '', second: false, locked: false, again: false, hasCode: false, backup: '', newer: false, call: false, callHere: false, callKnown: false, lastSyncMs: 0 },
  winshell_status: {
    moonfilesInstalled: false,
    moontaskInstalled: false,
    shellGuardAvailable: false,
    shellGuardEnabled: false,
    explorerIsShell: true,
    hasShellAppRuntime: true,
    taskMgrReplace: false,
    dock: {
      enabled: false, position: 'bottom', size: 'small', autohide: true, autohideSlide: false,
      backdropAlways: false, maximizedBackdrop: 'merge_bar', cornerRadius: 16, opaque: false, opacity: 66,
      adaptiveTone: true, magnify: 'subtle', hyperisland: true, labels: false, windowTitles: false,
      appsLeft: false, search: 'field', trayCompact: false, iconShadow: true, lively: true,
      runningDivider: true, ownStart: true, ownControlCentre: true, ownCalendar: true, activeStyle: '', configExists: false, sizePct: 85, tint: '',
      leftCentre: false, rightCentre: false, gap: 48, float: 4, rim: 0, iconStyle: 'own', runningMark: 'dot', handle: false, startIcon: '', statusHidden: [],
      hoverPreviews: true, scrollVolume: true, allMonitors: true, thinWhenMaximized: true, startGrow: true,
      wearTheme: false, media: true, startCols: 6, startIcons: 100, startHeight: 100, startNames: true, startBand: true, startPlates: false, startRecommended: true, startHeadings: true, startPhone: true, startLayout: 0, startPlaces: 0, panelCorner: 255, panelForm: 0, panelCards: false, panelEdge: false, sliderThick: false, mediaCover: false, calDense: false, calBar: false, trayCols: 6, iconPlate: 0, clockLine: false, clockPlate: false,
    },
    tweaks: { classicContextMenu: false, disableBingSearch: false, cleanTaskbarBloat: false, showFileExtensions: false, fastAnimations: false },
  },
  awake_state: { on: false, until: 0 }, desk_now: null,
  quick_controls_get: { volume: 64, muted: false, darkMode: true },
  family_health: [],
  family_page: { apps: [], checking: false, checked: 0, key: false, task: false },
  widgets_covered: false,
  audio_sessions_list: [], active_space_now: null,
};

export type Opened = {
  calls: () => Promise<{ cmd: string; args: unknown; headers?: Record<string, string> }[]>;
  emit: (event: string, payload?: unknown) => Promise<void>;
  /** Changes what a command answers from now on, as the app's state changes mid-test. */
  answer: (cmd: string, value: unknown) => Promise<void>;
};

/** Every test: a page error, or a window showing its "something went wrong" card, fails it. */
export const test = base.extend<{ errors: string[] }>({
  errors: [
    async ({ page }, use) => {
      const errors: string[] = [];
      page.on('pageerror', e => errors.push(e.message));
      page.on('console', m => {
        // a missing file is reported below, with its address
        if (m.type() === 'error' && !/React DevTools|Failed to load resource/.test(m.text())) errors.push(m.text());
      });
      page.on('response', r => {
        if (r.status() >= 400) errors.push(`${r.status()} ${new URL(r.url()).pathname}`);
      });
      await use(errors);
      await expect(page.locator('.fm-crash')).toHaveCount(0);
      expect(errors).toEqual([]);
    },
    { auto: true },
  ],
});
export { expect };

/** Opens a window's page with the stand-in in place. */
export async function open(page: Page, window: string, opts: { tours?: boolean; lang?: 'tr' | 'en'; answers?: Record<string, unknown>; size?: [number, number] } = {}): Promise<Opened> {
  await page.addInitScript(
    ({ label, lang, answers, tours }) => {
      localStorage.setItem('fm.lang', lang);
      // the cards of a first visit would lie over what a test presses
      if (!tours && !localStorage.getItem('fm.tours')) localStorage.setItem('fm.tours', '{"off":true}');
      const calls: { cmd: string; args: unknown; headers?: Record<string, string> }[] = [];
      const callbacks = new Map<number, (x: unknown) => void>();
      const listeners = new Map<string, Set<number>>();
      // an answer of { __wait: 'name' } holds the call until emit('name', result), like a long agent turn;
      // { __err: 'text' } fails it the way a Rust command's Err does; { __by: 'arg', map } answers by
      // what one of its arguments says, null for anything else; { __rgba: [r, g, b, a] } is a picture;
      // { __file: 'base64' } is a file's bytes; { __node: true } asks the test itself, through __node
      const waiting = new Map<string, ((x: unknown) => void)[]>();
      let next = 1;
      const w = window as unknown as Record<string, unknown>;
      w.__fm = {
        calls,
        emit(event: string, payload: unknown) {
          for (const done of waiting.get(event) ?? []) done(payload);
          waiting.delete(event);
          for (const id of listeners.get(event) ?? []) callbacks.get(id)?.({ event, id, payload });
        },
        answer(cmd: string, value: unknown) {
          answers[cmd] = value;
        },
      };
      w.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label }, currentWebview: { windowLabel: label, label } },
        transformCallback(cb: (x: unknown) => void, once?: boolean) {
          const id = next++;
          callbacks.set(id, x => {
            if (once) callbacks.delete(id);
            cb?.(x);
          });
          return id;
        },
        unregisterCallback(id: number) {
          callbacks.delete(id);
        },
        convertFileSrc: (p: string) => p,
        async invoke(cmd: string, args: Record<string, unknown> = {}, options?: { headers?: Record<string, string> }) {
          calls.push(options?.headers ? { cmd, args, headers: options.headers } : { cmd, args });
          if (cmd === 'plugin:event|listen') {
            const set = listeners.get(args.event as string) ?? new Set<number>();
            set.add(args.handler as number);
            listeners.set(args.event as string, set);
            return args.handler;
          }
          if (cmd.startsWith('plugin:')) {
            if (/size|position/.test(cmd)) return { width: 750, height: 474, x: 0, y: 0, type: 'Physical' };
            if (/scale_factor/.test(cmd)) return 1;
            return null;
          }
          const a = answers[cmd] as { __wait?: string; __err?: string; __by?: string; __rgba?: number[]; __file?: string; __node?: boolean; map?: Record<string, unknown> } | undefined;
          if (a && typeof a === 'object' && a.__err) throw a.__err;
          if (a && typeof a === 'object' && a.__node) return (w.__node as (c: string, a: unknown) => Promise<unknown>)(cmd, args);
          if (a && typeof a === 'object' && a.__by) return structuredClone(a.map?.[String(a.__by.split('.').reduce<unknown>((o, k) => (o as Record<string, unknown> | null)?.[k], args))] ?? null);
          if (a && typeof a === 'object' && a.__wait) { const name = a.__wait; return new Promise(r => waiting.set(name, [...(waiting.get(name) ?? []), r])); }
          if (a && typeof a === 'object' && a.__file) return Uint8Array.from(atob(a.__file), c => c.charCodeAt(0)).buffer;
          // a picture of plain pixels, as large as was asked for
          if (a && typeof a === 'object' && a.__rgba) { const px = new Uint8Array((args.w as number) * (args.h as number) * 4); for (let i = 0; i < px.length; i++) px[i] = a.__rgba[i % 4]; return px.buffer; }
          if (cmd in answers) return structuredClone(answers[cmd]);
          return /_list$/.test(cmd) ? [] : null;
        },
      };
      w.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
    },
    { label: window, lang: opts.lang ?? 'en', answers: { ...ANSWERS, ...opts.answers }, tours: !!opts.tours },
  );
  if (opts.size) await page.setViewportSize({ width: opts.size[0], height: opts.size[1] });
  await page.goto(`/${window}.html`);
  await page.locator('#root > *').first().waitFor();
  return {
    calls: () => page.evaluate(() => (window as unknown as { __fm: { calls: { cmd: string; args: unknown }[] } }).__fm.calls),
    emit: (event, payload) => page.evaluate(([e, p]) => (window as unknown as { __fm: { emit: (e: string, p: unknown) => void } }).__fm.emit(e as string, p), [event, payload] as const),
    answer: (cmd, value) => page.evaluate(([c, v]) => (window as unknown as { __fm: { answer: (c: string, v: unknown) => void } }).__fm.answer(c as string, v), [cmd, value] as const),
  };
}

/** Every page of Settings (English), in the order Ctrl+Tab goes through them, and the group each is in. */
const GROUPS: Record<string, string[]> = { Desktop: ['Appearance', 'Notch', 'Taskbar', 'Widgets'], Moon: ['MoonAgent', 'Speech', 'Dictation', 'Voice commands', 'Connections'], Together: ['Notifications', 'Devices', 'MoonCall'], 'This PC': ['Windows', 'Shortcuts', 'File Search', 'Components'] };
export const PAGES = ['Home', 'Discover', ...Object.values(GROUPS).flat(), 'Privacy', 'Account', 'Guide', 'About'];

/** Opens a page of Settings from the left, through its group where that is folded. */
export async function toPage(page: Page, name: string) {
  const line = page.locator('nav > button').filter({ hasText: new RegExp(`^${name}$`) });
  if (!(await line.count())) await page.locator('nav > button.gr', { hasText: Object.keys(GROUPS).find(g => GROUPS[g].includes(name)) ?? name }).click();
  await line.click();
}
