import { invoke } from '@tauri-apps/api/core';
import type { Edge, Face, Pattern, SpringId } from './ndress';
import { listen, emit, type UnlistenFn } from '@tauri-apps/api/event';

// What fails in a window with nothing there to catch it leaves a line in ui.log instead of no
// trace at all; a few dozen at most, so one thing failing over and over cannot fill the log.
let logLeft = 40;
/** A line in ui.log, for a failure a window carries on past. */
export const uiLog = (line: string) => { if (logLeft-- > 0) invoke('ui_log', { line: line.slice(0, 500) }).catch(() => {}); };
const failure = (r: unknown) => (r instanceof Error ? `${r.name}: ${r.message}` : String(r));
if (typeof window !== 'undefined') {
  window.addEventListener('unhandledrejection', e => uiLog(failure(e.reason)));
  // (the browser's note that a size observed again within a frame is told in the next one: no fault of anything)
  window.addEventListener('error', e => /^ResizeObserver loop/.test(e.message) || uiLog(`${e.message} (${(e.filename ?? '').split('/').pop()}:${e.lineno})`));
}

export type App = { name: string; id: string; uses: number };
export type AgentInfo = { id: string; name: string; installed: boolean };
export type Word = { start_ms: number; from: number; to: number };
export type TtsStart = { id: number; text: string; words: Word[] };
export type Voice = { name: string; lang: string };

/* ACP session/update payloads, as the agent sends them */
export type ContentBlock = { type: string; text?: string; [k: string]: unknown };
export type ToolContent = { type: 'content'; content: ContentBlock } | { type: 'diff'; path: string; oldText?: string | null; newText: string } | { type: 'terminal'; terminalId: string } | { type: string; [k: string]: unknown };
export type AcpUpdate =
  | { sessionUpdate: 'agent_message_chunk' | 'agent_thought_chunk' | 'user_message_chunk'; content: ContentBlock; messageId?: string }
  | { sessionUpdate: 'tool_call'; toolCallId: string; title: string; kind?: string; status?: string; content?: ToolContent[]; locations?: { path: string; line?: number }[]; rawInput?: unknown }
  | { sessionUpdate: 'tool_call_update'; toolCallId: string; title?: string; kind?: string; status?: string; content?: ToolContent[]; locations?: { path: string; line?: number }[] }
  | { sessionUpdate: 'plan'; entries: { content: string; priority?: string; status: string }[] }
  | { sessionUpdate: string; [k: string]: unknown };
export type PermOption = { optionId: string; name: string; kind: string };
/** A question in the notch; `wait` marks a step only the user can do (signing in), not a permission. */
export type Permission = { agent: string; id: unknown; wait?: boolean; phrase?: string | null; hold?: boolean; toolCall: { toolCallId: string; title?: string; kind?: string; rawInput?: unknown; detail?: string | null }; options: PermOption[] };

export const api = {
  apps: () => invoke<App[]>('apps_list'),
  icons: (ids: string[]) => invoke<Record<string, string>>('app_icons', { ids }),
  launch: (id: string, admin = false) => invoke<void>('app_launch', { id, admin }),
  refreshApps: () => invoke<void>('apps_refresh'),
  typeText: (text: string) => invoke<void>('type_text', { text }),
  /** Ends FoolMoon. Not `sure`: it says what is going on instead, when something is. */
  quit: (sure = false) => invoke<string>('app_quit', { sure }),
  winkey: (on: boolean) => invoke<void>('winkey_enable', { on }),
  /** The setup's page about this key is in front: a press is told to it ("win-lesson") and opens nothing. */
  winkeyLesson: (on: boolean) => invoke<void>('winkey_lesson', { on }),
  reveal: (path: string) => invoke<void>('file_reveal', { path }),
  peek: (path: string) => invoke<void>('file_peek', { path }),
  findApp: (name: string) => invoke<App | null>('app_find', { name }),
  open: (target: string) => invoke<void>('open_target', { target }),
  winRead: (text: string) => invoke<Ran | null>('win_read', { text }),
  winRun: (text: string, admin: boolean) => invoke<void>('win_run', { text, admin }),
  hideLauncher: () => invoke<void>('launcher_hide'),
  launcherLook: (width: number) => invoke<void>('launcher_look', { width }),
  /** The launcher as the search bar alone (false) or with its results below (true). */
  launcherFit: (open: boolean) => invoke<void>('launcher_fit', { open }),
  speak: (text: string, lang: string, voice?: string) => invoke<number>('tts_speak', { text, lang, voice: voice ?? null }),
  prepareSpeak: (text: string, lang: string) => invoke<void>('tts_prepare', { text, lang }),
  stopSpeak: () => invoke<void>('tts_stop'),
  voices: () => invoke<Voice[]>('tts_voices'),
  agents: () => invoke<AgentInfo[]>('agents_list'),
  agentInstall: (id: string) => invoke<void>('agent_install', { id }),
  prompt: (agent: string, text: string, files?: string[]) => invoke<string>('agent_prompt', files?.length ? { agent, text, files } : { agent, text }),
  cancel: (agent: string) => invoke<void>('agent_cancel', { agent }),
  permission: (agent: string, id: unknown, option: string | null) => invoke<void>('agent_permission', { agent, id, option }),
  notchBeside: (x: number, y: number, w: number, h: number) => invoke<void>('notch_beside', { x, y, w, h }),
  notchIsles: (rects: (readonly [number, number, number, number])[]) => invoke<void>('notch_isles', { rects }),
  notchHit: (x: number, y: number, w: number, h: number) => invoke<void>('notch_hit', { x, y, w, h }),
  notchFocus: () => invoke<void>('notch_focus'),
  /** Gives the keyboard back to the window that had it before the notch took it. */
  notchLeave: () => invoke<void>('notch_leave'),
  habitsSnapshot: () => invoke<HabitSnapshot>('habits_snapshot'),
  habitsRecord: (query: string, key: string) => invoke<void>('habits_record', { query, key }),
};

export type HabitSnapshot = { boosts: Record<string, number>; queries: Record<string, [string, number][]> };

/** An MCP server as written in mcp.json (Claude Desktop format). */
export type McpConfig = { command?: string; args?: string[]; env?: Record<string, string>; url?: string; headers?: Record<string, string>; disabled?: boolean };
export type McpInfo = { name: string; config: McpConfig; state: 'off' | 'connecting' | 'ready' | 'error'; error: string; tools: string[] };
export type Skill = { name: string; description: string; path: string };
export const links = {
  list: () => invoke<McpInfo[]>('mcp_list'),
  save: (name: string, config: McpConfig) => invoke<void>('mcp_save', { name, config }),
  remove: (name: string) => invoke<void>('mcp_remove', { name }),
  toggle: (name: string, on: boolean) => invoke<void>('mcp_toggle', { name, on }),
  skills: () => invoke<Skill[]>('skills_list'),
  importSkill: (path: string) => invoke<Skill>('skills_import', { path }),
  skillsFolder: () => invoke<void>('skills_folder'),
};

export type Provider = { kind: 'foolmoon' | 'lmstudio' | 'ollama' | `custom:${string}`; name: string; base: string; models: string[]; running: boolean; installed: boolean };
export const moon = {
  /** The model servers on this PC; with start, the one named by kind (or every installed one) is started first. */
  detect: (start = false, kind = '') => invoke<Provider[]>('moon_detect', { start, kind }),
  reset: () => invoke<void>('moon_reset'),
  preview: (text: string) => invoke<string>('moon_preview', { text }),
};

/** A model server added by address: another computer's LM Studio or Ollama, or a hosted service with the user's key. */
export type Server = { id: string; name: string; base: string; model: string };
export type ServerView = Server & { has_key: boolean; problem: string };
export type Probe = { ok: boolean; models: string[]; error: string };
/** A part of the frozen screen, in its pixels. */
export type LensRect = { x: number; y: number; w: number; h: number };
export type LensAction = 'text' | 'translate' | 'search' | 'copy' | 'shelf' | 'ask';
/** Lens: the screen frozen in a window over it, to search a part of it. */
/** Moon Live: MoonAgent sees the screen with every message. */
export const live = {
  /** Seeing on and a conversation started, listening. */
  start: () => invoke<void>('live_start'),
  set: (on: boolean) => invoke<void>('live_set', { on }),
  get: () => invoke<boolean>('live_get'),
};

/** Takes something from the screen: 'snap' a part or a window, 'snap:text' words, 'snap:color', 'snap:full', 'snap:film' (again: stop), 'snap:draw' draws over it. */
export const snap = { start: (cmd: string) => invoke<void>('snap_start', { cmd }) };

/** A screenshot on this PC (src-tauri/src/snap/shots.rs); `text` is what is written on it, once `read`. */
export type ShotFile = { path: string; name: string; time: number; size: number; w: number; h: number; app: string; text: string; read: boolean };
export const shots = {
  list: () => invoke<ShotFile[]>('shots_list'),
  watch: (open: boolean) => invoke<void>('shots_watch', { open }),
  /** The picture the list was opened for, if it was opened for one. */
  wish: () => invoke<string | null>('shots_wish'),
  thumb: (path: string) => invoke<string | null>('shot_thumb', { path }),
  image: (path: string) => invoke<ArrayBuffer>('shot_image', { path }),
  copy: (path: string) => invoke<void>('shot_copy', { path }),
  paste: (path: string) => invoke<void>('shot_paste', { path }),
  words: (path: string) => invoke<number>('shot_words', { path }),
  /** Where something private is written on it, in its own pixels. */
  private: (path: string) => invoke<[number, number, number, number][]>('shot_private', { path }),
  pin: (path: string) => invoke<void>('shot_pin', { path }),
  remove: (path: string) => invoke<void>('shot_delete', { path }),
  /** Opens the window for drawing on it. */
  mark: (path: string) => invoke<void>('shot_mark', { path }),
  markPath: () => invoke<string | null>('mark_path'),
  markClose: () => invoke<void>('mark_close'),
  /** Keeps a drawn-on picture next to the one it was made from, and copies it. */
  save: (from: string, png: Uint8Array) => invoke<string>('shot_save', png, { headers: { 'x-from': encodeURIComponent(from) } }),
};

export const lens = {
  open: () => invoke<void>('lens_open'),
  shot: () => invoke<{ url: string; w: number; h: number }>('lens_shot'),
  ready: () => invoke<void>('lens_ready'),
  close: () => invoke<void>('lens_close'),
  /** What to show back: the text read, the translation, or a short word on what was done. */
  act: (action: LensAction, rect: LensRect, ask?: string) => invoke<string>('lens_act', { action, rect, ask: ask ?? null }),
};

export const servers = {
  list: () => invoke<ServerView[]>('servers_list'),
  /** key: undefined keeps the saved one, '' removes it. */
  save: (server: Server, key?: string) => invoke<Server>('server_save', { server, key: key ?? null }),
  remove: (id: string) => invoke<void>('server_remove', { id }),
  probe: (base: string, key?: string, id?: string) => invoke<Probe>('server_probe', { base, key: key || null, id: id || null }),
};

export type Component = { id: string; name: string; source: string; size: string; installed: boolean; path: string; recommended: boolean };
export const components = {
  list: () => invoke<Component[]>('components_list'),
  install: (id: string) => invoke<void>('component_install', { id }),
  cancel: (id?: string) => invoke<void>('component_cancel', { id: id ?? null }),
  remove: (id: string) => invoke<void>('component_remove', { id }),
  /** Bytes held by downloads stopped part way; Install continues them. */
  leftovers: () => invoke<number>('components_leftovers'),
  clear: () => invoke<number>('components_clear'),
};

export type VoiceInfo = { id: string; name: string; lang: string; gender: string; note: string; ready: boolean };
export type VoiceClip = { id: string; name: string; path: string; secs: number };
export type Hardware = { gpu: string; vram_mb: number; ram_mb: number; cores: number; suggest: string };
export type SpeechCheck = { engine: string; ok: boolean; ms: number; took_ms: number; error: string };
export const speech = {
  voices: (engine: string) => invoke<VoiceInfo[]>('voices_list', { engine }),
  test: (text: string, lang: string, engine: string, voice: string) => invoke<number>('tts_test', { text, lang, engine, voice }),
  stop: () => invoke<void>('tts_stop'),
  onEnd: (fn: () => void) => listen('tts-end', () => fn()),
  clips: () => invoke<VoiceClip[]>('voice_clips'),
  addClip: (path: string, name: string) => invoke<VoiceClip>('voice_clip_add', { path, name }),
  removeClip: (id: string) => invoke<void>('voice_clip_remove', { id }),
  /** Piper voices from files, folders or packed ones; the ids they got. */
  addPiper: (paths: string[]) => invoke<string[]>('voice_piper_add', { paths }),
  removePiper: (id: string) => invoke<void>('voice_piper_remove', { id }),
  hardware: () => invoke<Hardware>('voice_hardware'),
  /** Makes a short sentence with an engine without playing it: does it really work here? */
  check: (engine: string, lang: string) => invoke<SpeechCheck>('tts_check', { engine, lang }),
};

export const system = {
  run: (action: string) => invoke<void>('system_run', { action }),
  state: () => invoke<{ volume: number; muted: boolean; dark: boolean }>('system_state'),
};

export type Timer = { id: number; label: string; ends: number; secs: number; alarm?: boolean };
/** A focus session: a timer, with brown noise under it when asked for. */
export const focus = {
  noise: (on: boolean, timer?: number) => invoke<boolean>('focus_noise', { on, timer: timer ?? null }),
  playing: () => invoke<boolean>('focus_playing'),
};

/** A place the sound can come out of (src-tauri/src/outputs.rs). */
export type Output = { id: string; name: string; kind: 'speakers' | 'headphones' | 'screen' | 'other'; on: boolean };

export const timers = {
  list: () => invoke<Timer[]>('timers_list'),
  start: (duration: string, label = '') => invoke<Timer>('timer_start', { duration, label }),
  cancel: (id: number) => invoke<void>('timer_cancel', { id }),
  extend: (id: number, secs: number) => invoke<Timer | null>('timer_extend', { id, secs }),
};

export const on = <T,>(ev: string, fn: (p: T) => void): Promise<UnlistenFn> => listen<T>(ev, e => fn(e.payload));
export { emit };

/** UI language: the user's choice if any, otherwise the system's (Turkish or English). */
export const lang = (): 'tr' | 'en' => {
  const o = localStorage.getItem('fm.lang');
  if (o === 'tr' || o === 'en') return o;
  return navigator.language.toLowerCase().startsWith('tr') ? 'tr' : 'en';
};
/** The program behind the pages speaks the language they are in; the two could part, and its messages then came in the other one. */
export const oneLanguage = async () => {
  const o = localStorage.getItem('fm.lang'), seen = o === 'tr' || o === 'en' ? o : '';
  const s = await settings.get();
  if ((s.lang ?? '') !== seen) await settings.set({ ...s, lang: seen });
};
/** A number with `d` decimals, with the decimal comma in Turkish. */
export const dec = (n: number, d: number) => (lang() === 'tr' ? n.toFixed(d).replace('.', ',') : n.toFixed(d));
/** A percentage the way the language writes it: %72 in Turkish, 72% in English. */
export const pct = (n: number | string) => (lang() === 'tr' ? `%${n}` : `${n}%`);

export type Snippet = { id: string; name: string; keyword: string; text: string; uses: number };
export type Quicklink = { id: string; name: string; keyword: string; url: string; uses: number };
export type Note = { id: string; text: string; pinned: boolean; created: number; updated: number };
export type Todo = { id: string; text: string; done: boolean; due?: number | null; created: number; done_at?: number | null };
export type Message = {
  id: number; app: string; from: string; text: string; time: number; conv?: string;
  /** It can be answered; the app's own buttons; it can be opened in its app. */
  reply?: boolean; buttons?: string[]; open?: boolean;
  /** The phone it came to, when it did not come to this PC. */
  phone?: string | null;
  /** "phone:<package>" or a Windows app's id, for its picture. */
  icon?: string | null;
  /** "call" while somebody rings, "pair" for a device that wants to be paired, "offer" for files. */
  kind?: string;
  /** The pairing's six digits, or the one-time code it brings. */
  code?: string | null;
  /** What the user wrote back. */
  answered?: string | null;
  /** Its sender is silenced; somebody close; put off by the user and back now (src-tauri/src/notices.rs). */
  quiet?: boolean; close?: boolean; later?: boolean;
};
/** An app, or one person in it; `until` in Unix ms, 0 for always. */
export type NoticeRule = { app: string; from: string; until: number };
export type Notices = { quiet: NoticeRule[]; close: NoticeRule[]; later: { at: number; m: Message }[] };
export const notices = {
  get: () => invoke<Notices | null>('notices'),
  quiet: (name: string, from: string, until: number | null) => invoke<void>('notices_quiet', { name, from, until }),
  close: (name: string, from: string, on: boolean) => invoke<void>('notices_close', { name, from, on }),
  later: (id: number, backNow: boolean) => invoke<void>('notices_later', { id, backNow }).catch(() => {}),
  putOff: (id: number, at: number) => invoke<void>('inbox_later', { id, at }),
};
/** The notifications FoolMoon keeps (src-tauri/src/inbox.rs) and the words to a paired device (phone.rs). */
export const inbox = {
  list: () => invoke<Message[]>('inbox_list'),
  reply: (id: number, text: string) => invoke<void>('inbox_reply', { id, text }),
  press: (id: number, index: number) => invoke<void>('inbox_press', { id, index }),
  open: (id: number) => invoke<void>('inbox_open', { id }),
  dismiss: (id: number) => invoke<void>('inbox_dismiss', { id }).catch(() => {}),
  clear: () => invoke<void>('inbox_clear').catch(() => {}),
  ask: (peer: string | null, what: object) => invoke<void>('phone_ask', { peer, what }),
};
export type Device = { id: string; name: string; os: string; here: boolean; /** Where the PC stands beside this one ('' for nowhere); missing: this MoonFiles cannot do it. */ side?: string | null; battery?: { percent: number; charging: boolean } | null };
/** Ay Köprüsü as MoonFiles keeps it (src-tauri/src/phone.rs). */
export type PhoneState = {
  installed: boolean; on: boolean; problem: string | null; name: string | null; link: string | null; remote: boolean;
  /** Whether copied text goes to the paired PCs too; missing: this MoonFiles cannot do it. */
  clips?: boolean | null;
  /** The PC beside this one that has the pointer now, or that did not let it in at `at`. */
  beside?: { id: string; name: string; side: string; state: 'there' | 'off' | 'lost'; at?: number } | null;
  /** The link as a QR code's rows of 0s and 1s, with its quiet zone. */
  qr?: string[] | null;
  asks?: { key: string; kind: 'pair' | 'offer'; title: string; lines: string[]; code: string | null; no: string; yes: string }[] | null;
  devices: Device[]; nearby: { id: string; name: string; os?: string }[];
  media: { peer: string; title: string; artist: string; playing: boolean; cover?: string | null } | null;
};
export const notes = {
  list: () => invoke<Note[]>('notes_list'),
  save: (note: Partial<Note> & { text: string }) => invoke<Note | null>('note_save', { note: { id: '', pinned: false, created: 0, updated: 0, ...note } }),
  remove: (id: string) => invoke<void>('note_delete', { id }),
  todos: () => invoke<Todo[]>('todos_list'),
  saveTodo: (todo: Partial<Todo> & { text: string }) => invoke<Todo | null>('todo_save', { todo: { id: '', done: false, due: null, created: 0, done_at: null, ...todo } }),
  removeTodo: (id: string) => invoke<void>('todo_delete', { id }),
};

/** Something a FoolMoon app did lately (src-tauri/src/seen.rs, foolmoon_core::recent). */
export type SeenHit = { app: string; kind: string; title: string; sub: string; at: number; opens: boolean };
/** Recordings written down person by person (src-tauri/src/meet.rs). */
export type MeetState = { since: number | null; work: [string, number] | null };
export type MeetBrief = { id: string; at: number; secs: number; title: string; people: number; first: string; /** Said in a call: no sound is kept. */ call?: boolean };
/** A line that answers a question: which turn of which conversation. */
export type MeetHit = { id: string; turn: number; at: number; title: string; call: boolean; who: string; text: string };
export type Meet = { id: string; at: number; secs: number; title: string; names: string[]; turns: { who: number; from: number; to: number; text: string }[]; sum: string; no_words: boolean; call?: boolean };
export const meet = {
  said: (x: { at: number; title: string; who: string; text: string; from: number; to: number }) => invoke<void>('meet_said', x),
  /** `near`: nothing was said at that hour, these are of the rest of that day. */
  find: (q: string) => invoke<{ near: boolean; hits: MeetHit[] }>('meet_find', { q }),
  ask: (q: string) => invoke<string>('meet_ask', { q }),
  state: () => invoke<MeetState>('meet_state'),
  toggle: () => invoke<void>('meet_toggle'),
  list: () => invoke<MeetBrief[]>('meet_list'),
  get: (id: string) => invoke<Meet>('meet_get', { id }),
  name: (id: string, who: number, name: string) => invoke<Meet>('meet_name', { id, who, name }),
  title: (id: string, title: string) => invoke<Meet>('meet_title', { id, title }),
  del: (id: string) => invoke<void>('meet_delete', { id }),
  play: (id: string) => invoke<void>('meet_play', { id }),
  text: (id: string) => invoke<string>('meet_text', { id }),
  note: (id: string) => invoke<void>('meet_note', { id }),
  sum: (id: string) => invoke<Meet>('meet_sum', { id }),
};

export const seen = {
  find: (query: string) => invoke<SeenHit[]>('seen_find', { query }),
  since: (since: number) => invoke<SeenHit[]>('seen_since', { since }),
  open: (app: string, at: number) => invoke<void>('seen_open', { app, at }),
  keep: (on?: boolean) => invoke<boolean>('seen_keep', { on: on ?? null }),
};

/** A line of a MoonNotes document that says the words (src-tauri/src/moonnotes.rs). */
export type NoteHit = { doc: string; title: string; at: string; text: string };
/** MoonNotes, the family's notes app: where notes go when it is installed. */
export const moonnotes = {
  here: () => invoke<boolean>('moonnotes_here'),
  capture: (text: string) => invoke<boolean>('moonnotes_capture', { text }),
  find: (query: string) => invoke<NoteHit[]>('moonnotes_find', { query }),
  /** A document at a block; with nothing given, the Inbox. */
  open: (doc = '', at = '') => invoke<boolean>('moonnotes_open', { doc, at }),
  /** The launcher's own notes moved into the Inbox; how many. */
  moveAll: () => invoke<number>('moonnotes_move_all'),
};

export const store = {
  snippets: () => invoke<Snippet[]>('snippets_list'),
  saveSnippet: (snippet: Snippet) => invoke<Snippet>('snippet_save', { snippet }),
  deleteSnippet: (id: string) => invoke<void>('snippet_delete', { id }),
  pasteSnippet: (id: string) => invoke<void>('snippet_paste', { id }),
  preview: (text: string) => invoke<string>('snippet_preview', { text }),
  links: () => invoke<Quicklink[]>('links_list'),
  saveLink: (link: Quicklink) => invoke<Quicklink>('link_save', { link }),
  deleteLink: (id: string) => invoke<void>('link_delete', { id }),
  openLink: (id: string, query: string) => invoke<void>('link_open', { id, query }),
  linkUrl: (id: string, query: string) => invoke<string>('link_url', { id, query }),
  copy: (text: string) => invoke<boolean>('clip_set', { text }),
};

export type Clip = { id: string; kind: 'text' | 'link' | 'code' | 'color' | 'image' | 'files'; text: string; files: string[]; w: number; h: number; app: string; time: number; pinned: boolean; copies: number };
export const clip = {
  list: () => invoke<Clip[]>('clip_list'),
  image: (id: string) => invoke<string | null>('clip_image', { id }),
  copy: (id: string) => invoke<void>('clip_copy', { id }),
  paste: (id: string) => invoke<void>('clip_paste', { id }),
  remove: (id: string) => invoke<void>('clip_delete', { id }),
  pin: (id: string) => invoke<void>('clip_pin', { id }),
  clear: () => invoke<void>('clip_clear'),
  /** Stop keeping copies for some minutes (0 resumes); resolves to until when (ms), 0 if not paused. */
  pause: (minutes: number) => invoke<number>('clip_pause', { minutes }),
  paused: () => invoke<number>('clip_paused'),
  ocr: (id: string) => invoke<string>('clip_ocr', { id }),
};

export type FileHit = { path: string; name: string; dir: boolean; mtime: number; size: number };
/** A file whose text says the words (MoonFind), with the passage that says them: before, the words as written, after. */
export type InsideHit = { path: string; name: string; mtime: number; size: number; before: string; match: string; after: string };
/** Where file searches come from: Everything for the whole PC, or FoolMoon's own index. */
/** What a file looks like (src-tauri/src/preview.rs); kind is '' when there is only its icon. */
export type FilePreview = { kind: '' | 'text' | 'list' | 'image' | 'model'; text?: string; image?: string; items?: { name: string; dir: boolean; size: number }[]; total?: number; pixels?: [number, number]; pages?: number; faces?: number; span?: [number, number, number] };
const hexOf = (rgb: string) => '#' + (rgb.match(/[\d.]+/g) ?? ['150', '150', '160']).slice(0, 3).map(v => Math.round(Number(v)).toString(16).padStart(2, '0')).join('');
export type FileStatus = { ready: boolean; count: number; everything: boolean; installed?: boolean };
export const files = {
  search: (query: string) => invoke<FileHit[]>('files_search', { query }),
  /** Files whose text says the words; none while MoonFind is not running. */
  inside: (query: string) => invoke<InsideHit[]>('files_inside', { query }),
  status: () => invoke<FileStatus>('files_status'),
  /** Installs Everything with winget; Windows asks for permission first. */
  everything: () => invoke<void>('everything_install'),
  reindex: () => invoke<void>('files_reindex'),
  preview: (path: string) => invoke<FilePreview>('file_preview', { path }),
  /** The pixels of a 3D model seen from one side; empty when it cannot be drawn. */
  model: (path: string, from: { yaw: number; pitch: number; zoom: number }, w: number, h: number, color: string) => invoke<ArrayBuffer>('file_model', { path, ...from, w, h, color: hexOf(color) }),
  icons: (paths: string[]) => invoke<Record<string, string>>('file_icons', { paths }),
  reveal: (path: string) => invoke<void>('file_reveal', { path }),
  peek: (path: string) => invoke<void>('file_peek', { path }),
  trash: (path: string) => invoke<void>('file_trash', { path }),
  copy: (paths: string[]) => invoke<boolean>('file_copy', { paths }),
  exists: (path: string) => invoke<boolean>('path_is_dir', { path }),
  /** The Windows folder picker; null when cancelled. */
  pickFolder: (start?: string) => invoke<string | null>('folder_pick', { start }),
};
/** The other FoolMoon apps (src-tauri/src/family.rs). why: '' fine, 'hidden' a private repository, 'none' nothing released, 'offline'. */
export type FamilyApp = { id: string; name: string; repo: string; license: string; exe: string; installed: boolean; version: string; running: boolean; memory: number; newer: boolean; why: '' | 'hidden' | 'none' | 'offline'; error: string; retired: boolean; latest: { version: string; notes: string; page: string; size: number; beta: boolean } | null };
export type FamilyPage = { apps: FamilyApp[]; checking: boolean; checked: number; key: boolean; task: boolean };
export type Health = { id: string; cpu: number | null; crashes: number; last: number };
export const family = {
  health: () => invoke<Health[]>('family_health'),
  page: () => invoke<FamilyPage>('family_page'),
  check: () => invoke<void>('family_check'),
  install: (id: string) => invoke<void>('family_install', { id }),
  cancel: (id: string) => invoke<void>('job_cancel', { id: 'app:' + id }),
  open: (id: string) => invoke<void>('family_open', { id }),
  close: (id: string, hard: boolean) => invoke<void>('family_close', { id, hard }),
  remove: (id: string) => invoke<void>('family_remove', { id }),
  /** Keeps a GitHub key in Credential Manager; an empty one forgets it. */
  key: (key: string) => invoke<void>('family_key', { key }),
  taskKey: (on: boolean) => invoke<void>('family_task_key', { on }),
};
export const wm = (cmd: string) => invoke<void>('wm_run', { cmd });

/** One of the user's own voice commands (settings.rs VoiceCmd): `say` holds its phrases, separated by commas. */
export type VoiceCmd = { say: string; kind: 'app' | 'open' | 'type' | 'cmd' | 'do' | ''; arg: string; off: boolean };
/** What saying something does with no model: one of the user's commands by its place, one of FoolMoon's in words, or null. */
export type VoiceMeaning = { own: number | null } | { what: string; /** Something is done later, not only told. */ wait?: boolean } | null;
export type VoiceGroup = { title: string; items: { title: string; say: string[] }[] };
/** What a key with another job does (src-tauri/src/keymap.rs). */
export type KeyJob = { tap: string; hold: string };
export type Settings = { keymap?: Record<string, KeyJob>; corners?: Record<string, string>; corner_ms?: number; widgets?: boolean; call?: boolean; hotkeys: Record<string, string>; win_keys?: Record<string, boolean>; snap_no_file?: boolean; snap_no_card?: boolean; replay?: boolean; no_dues?: boolean; no_codes?: boolean; engine_fast?: boolean; no_errors?: boolean; voice_cmds?: VoiceCmd[]; gap: number; roots: string[]; autostart: boolean; moon_provider: string; moon_model: string; moon_order?: string[]; moon_ctx?: number; agent_quick?: boolean; dict_key: string; agent_key: string; dict_mic: string; dict_engine: string; dict_style?: string; dict_lang: string; mic_gain: number; vad_ms: number; dict_model: string; dict_words?: string[]; dict_fillers_keep?: boolean; dict_history_off?: boolean; lang: string; onboarded: boolean; aliases: Record<string, string>; tts_engine: string; tts_voice: Record<string, string>; tts_speed: number; pet_off: boolean; pet_home: string; pet_replies: string; pet_pack: string; wake_word: boolean; wake_in_games: boolean; msg_watch: boolean; msg_all?: boolean; computer_off: boolean; game_input?: boolean; music_player?: boolean; tool_modes?: Record<string, string>; agent_steps?: number; agent_minutes?: number; hook_off?: boolean; hook_in_games?: boolean; update_off?: boolean; vision_model: string; many_models: boolean; agent_name: string; agent_tone: string; agent_length: string; agent_formal: boolean; user_name: string; agent_notes: string; intro_done: boolean; intro_offers: number; reply_lang: string; wake_phrase: string; talk_auto: boolean; barge_off: boolean; early_off?: boolean; clip_skip?: string[]; clip_days?: number; focus_sites?: string[] | null; plain_files?: boolean; engines_idle?: number; update_beta?: boolean; update_leave_beta?: boolean; quiet_shell?: boolean };
/** A shortcut's state: registered (and, after a test, delivered), owned by another app, not a valid combination, or pressed but not delivered. */
export type KeyCheck = { cmd: string; combo: string; state: 'ok' | 'taken' | 'invalid' | 'silent' };
/** Voice commands done with no model (intent.rs). */
export const voice = {
  catalog: () => invoke<VoiceGroup[] | null>('voice_catalog'),
  explain: (text: string) => invoke<VoiceMeaning>('voice_explain', { text }),
};

export const settings = {
  get: () => invoke<Settings>('settings_get'),
  checkKeys: (press: boolean) => invoke<KeyCheck[]>('hotkeys_check', { press }),
  tryKey: (cmd: string) => invoke<void>('hotkey_try', { cmd }),
  set: (value: Settings) => invoke<string[]>('settings_set', { value }),
  open: (page?: string) => invoke<void>('settings_open', { page: page ?? null }),
  finishOnboarding: () => invoke<void>('onboarding_done'),
  dataDir: () => invoke<string>('data_dir'),
};

/**
 * Theme and pet packs: one .moonpack file with a colour theme, a pet, or both (see packs.rs).
 * A pet has drawings for its moods, each one picture or a few frames played in a loop.
 */
export type PackInfo = { id: string; name: string; author: string; theme: boolean; swatch: string[]; pet: string; preview: string };
export type PackAnim = { frames: string[]; fps: number };
export type PetPack = { name: string; faces: 'left' | 'right'; moods: Partial<Record<string, PackAnim>>; /** made in the studio (src/pet/made.ts) */ recipe?: unknown; /** drawn by hand (src/pet/sketch.ts) */ layers?: Record<string, string> };
export type ThemePack = {
  base: string;
  colors: Record<string, string>;
  look: {
    notch?: 'card' | 'pill' | 'glass' | 'frost' | 'paper' | 'minimal' | 'perch' | 'grain';
    grain?: boolean;
    blur?: boolean;
    opacity?: number;
    /** One of ui/material.ts MATERIALS; packs from before 0.9 may name an older one. */
    material?: string;
    stone?: string;
    finish?: Record<string, number>;
    paper?: string;
    notchColor?: string;
    place?: 'island' | 'top' | 'bottom' | 'taskbar';
    idleShow?: 'clock' | 'date' | 'moon';
    notchRadius?: number;
    notchScale?: number;
    tabsPlace?: 'inside' | 'top' | 'side';
    /** What the notch wears (ui/ndress.ts). */
    notchEdge?: Edge;
    notchGlow?: number;
    notchPattern?: Pattern;
    notchSpring?: SpringId;
    notchFace?: Face;
    notchWidth?: number;
    hoverOpen?: boolean;
    wheel?: boolean;
    music?: boolean;
    lyrics?: boolean;
    musicTint?: boolean;
    shelf?: boolean;
    weather?: boolean;
    sys?: boolean;
    compact?: boolean;
    width?: number;
    font?: number;
    anim?: 'full' | 'reduced' | 'off';
  };
};
/** How the dock looks and sits, as a pack carries it; every part may be left out. */
export type DockLook = {
  position?: string; size?: string; autohide?: boolean; backdropAlways?: boolean; maximizedBackdrop?: string; cornerRadius?: number;
  opaque?: boolean; opacity?: number; adaptiveTone?: boolean; magnify?: string; hyperisland?: boolean; labels?: boolean; windowTitles?: boolean;
  appsLeft?: boolean; search?: string; trayCompact?: boolean; iconShadow?: boolean; runningDivider?: boolean;
  tint?: string;
};
export type Pack = { moonpack: number; name: string; author?: string; theme?: ThemePack; pet?: PetPack; dock?: DockLook };
export const packs = {
  list: () => invoke<PackInfo[]>('packs_list'),
  get: (id: string) => invoke<Pack | null>('pack_get', { id }),
  /** Imports the file at the path given (dropped on Settings), or one the user picks; null when the picker was cancelled. */
  import: (path?: string) => invoke<PackInfo | null>('pack_import', { path: path ?? null }),
  remove: (id: string) => invoke<void>('pack_remove', { id }),
  /** Saves the pack where the user picks; the path, or null when cancelled. */
  save: (pack: Pack) => invoke<string | null>('pack_export', { pack }),
  /** Saves a Studio pack directly into the user's packs list. */
  saveLocal: (pack: Pack) => invoke<PackInfo>('pack_save_local', { pack }),
  /** Encodes a pack's theme & Notch setup into a compact 1-click `foolmoon://pack/...` link. */
  encodeShare: (pack: Pack) => invoke<string>('pack_share_encode', { pack }),
  /** Imports a 1-click `foolmoon://pack/...` share code into the user's packs list. */
  importShare: (code: string) => invoke<PackInfo>('pack_share_import', { code }),
};

/** What dictation can use on this PC: Windows dictation languages, Whisper, the microphone. */
export type Mic = { id: string; name: string; default: boolean };
/** What was typed, as Windows' Run box takes it (src-tauri/src/winrun.rs). */
export type Ran = { kind: 'folder' | 'file' | 'place' | 'share' | 'program' | 'part'; target: string; args: string; sure: boolean; inside: { name: string; path: string; dir: boolean }[] };
export type DictStatus = { windows: string[]; whisper: boolean; mic: string | null; mics: Mic[]; engine: '' | 'windows' | 'whisper'; lang: 'tr' | 'en'; problem: string | null };
export const dictation = {
  status: () => invoke<DictStatus | null>('dictation_status'),
  /** Listens to a microphone for a few seconds; its level comes as "mic-level" events, -1 at the end. */
  testMic: (id: string) => invoke<void>('mic_test', { id }),
};

/** Follows a fix-it link from an error: "settings:voice" opens that Settings page, anything else opens as is. */
export const openFix = (action: string) => (action.startsWith('settings:') ? settings.open(action.slice(9)) : invoke<void>('open_target', { target: action }));

export type ModelInfo = { id: string; name: string; role: 'agent' | 'vision'; size_gb: number; need_gb: number; sees: boolean; en: string; tr: string };
export type ModelFit = 'gpu' | 'mixed' | 'cpu' | 'no';
export type Advice = { pc: { gpu: string; vram_mb: number; ram_mb: number; cores: number }; agent: string; vision: string; dir: string; free: number; pulling: string[]; loaded: string | null; models: { model: ModelInfo; fit: ModelFit; installed: boolean; source: '' | 'foolmoon' | 'ollama'; partial?: number; /** Writing fast: its file can, another file of it can, or neither. */ fast?: FastWay; fast_gb?: number | null }[];
  /** FoolMoon's own engine is here; LM Studio's models, opened where they lie (src-tauri/src/lmfiles.rs). `why`: what keeps the engine from opening one. */
  engine?: boolean; lm?: { id: string; size: number; sees: boolean; why: string; fast?: boolean }[] };
export type FastWay = 'ready' | 'get' | 'none';
/** A download in progress: status is starting, engine, model, vision, success, cancelled or error. */
export type ModelPull = { id: string; status: string; pct: number; done: number; total: number };
export const models = {
  advice: () => invoke<Advice | null>('models_advice'),
  /** Downloads the engine alone; told through 'model-pull' under the id "engine". */
  getEngine: () => invoke<void>('engine_get'),
  /** Fast writing with FoolMoon's engine; downloads the model's other file when it is needed. */
  fast: (id: string, on: boolean) => invoke<void>('engine_fast', { id, on }),
  pull: (id: string) => invoke<void>('model_pull', { id }),
  cancel: (id?: string) => invoke<void>('model_cancel', { id: id ?? null }),
  remove: (id: string) => invoke<void>('model_remove', { id }),
  /** Picks another folder for the models and moves them there; null when cancelled. */
  move: () => invoke<string | null>('models_move'),
  use: (id: string, role: 'agent' | 'vision') => invoke<void>('model_use', { id, role }),
};

/** Facts MoonAgent keeps about the user between conversations. */
/** `kind` is "lesson" for something learned on this PC from the user's corrections. */
export type Fact = { text: string; at: number; kind?: string; said?: string };
export const memory = {
  list: () => invoke<Fact[]>('memory_list'),
  remove: (text: string, said?: string) => invoke<void>('memory_delete', { text, said }),
  clear: () => invoke<void>('memory_clear'),
  /** MoonAgent asks its getting-to-know-you questions again, in the notch. */
  intro: () => invoke<void>('moon_intro'),
};

export type BrowserTab = { id: number; title: string; url: string; active?: boolean };
export type BrowserVisited = { title: string; url: string; at?: number };
export type BrowserSearch = { running: boolean; tabs: BrowserTab[]; visited: BrowserVisited[] };
export const browser = {
  search: (query: string) => invoke<BrowserSearch>('browser_search', { query }),
  go: (id: number) => invoke<boolean>('browser_tab_go', { id }),
  close: (id: number) => invoke<boolean>('browser_tab_close', { id }),
};

export type YtVideo = { id: string; title: string; channel: string; duration: string; views: string; thumb: string };
export const youtube = {
  search: (query: string, limit = 6) => invoke<YtVideo[]>('youtube_search', { query, limit }),
  thumb: (id: string) => invoke<string | null>('youtube_thumb', { id }),
  playNow: (id: string, music: boolean, bg?: boolean) => invoke<string>('youtube_play_now', { id, music, bg: bg ?? null }),
};
