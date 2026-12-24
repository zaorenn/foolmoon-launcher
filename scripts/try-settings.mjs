// Tries an app's settings for real: starts the program in a corner of its own (its own settings, its own shared folder), changes every
// setting its sheet offers from outside, as FoolMoon's Settings does, puts each one back, and watches the program's memory meanwhile.
// It fails when a change is not carried out, when something is not as it was afterwards, when the program ends, or when it keeps growing.
//
//   node scripts/try-settings.mjs moonfiles <moonfiles.exe> [--only <regex>] [--secs 90] [--times 1] [--keep] [--list]
//
// Settings that reach into Windows itself (its taskbar, its start-up, its keys) are left alone: this runs on somebody's PC.
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [app, exe, ...rest] = process.argv.slice(2);
const flag = (name, or) => (rest.includes(name) ? (rest[rest.indexOf(name) + 1] ?? true) : or);
/** What each app needs to run beside the user's own copy of it. */
const APPS = {
  moonfiles: {
    env: at => ({ MOONFILES_CONFIG_DIR: at('config'), MOONFILES_MULTI_INSTANCE: '1', MOONFILES_NO_DOCK: '1' }),
    args: () => ['--no-window'],
    only: '^(general/(operations|seasonal)|appearance/|tabs/|files/(view|layout|behaviour|delete|copy|archives|sizes)|contextmenu/|input/scrolling|general/language)',
  },
  moonterm: { env: at => ({ MOONTERM_INSTANCE_HOME: at('home'), APPDATA: at('config'), XDG_CONFIG_HOME: at('config') }), args: () => [], only: '.' },
  moontask: { env: at => ({ APPDATA: at('config'), LOCALAPPDATA: at('local') }), args: () => ['--identifier', 'try.moontask'], only: '^(?!autostart|updateC|[a-zA-Z]+Monitor\\.enabled)' },
  moonget: { env: () => ({}), args: at => ['serve', '--data', at('data'), '--downloads', at('downloads')], only: '.' },
};
/** More than this on top of what it took once it had settled is a leak. */
const GROWTH_MB = 60;

if (!APPS[app] || !exe || !existsSync(exe)) {
  console.error(`node scripts/try-settings.mjs <${Object.keys(APPS).join('|')}> <program> [--only <regex>] [--secs 90] [--keep]`);
  process.exit(2);
}

const root = mkdtempSync(join(tmpdir(), `try-${app}-`));
const at = name => {
  const dir = join(root, name);
  mkdirSync(dir, { recursive: true });
  return dir;
};
const shared = at('shared');
const sheetFile = join(shared, `settings.${app}.json`);
const wishFile = join(shared, `settings.${app}.wish.json`);
const sleep = ms => new Promise(r => setTimeout(r, ms));
const same = (a, b) => (typeof a === 'number' && typeof b === 'number' ? Math.abs(a - b) < 1e-3 : JSON.stringify(a) === JSON.stringify(b));

const child = spawn(exe, APPS[app].args(at), { env: { ...process.env, ...APPS[app].env(at), FOOLMOON_SHARED: shared }, stdio: 'ignore' });
let gone = false;
child.on('exit', () => (gone = true));

/** Its private memory in MB (what it asked Windows for, not what happens to be resident). */
function memory() {
  try {
    const out = execFileSync('powershell', ['-NoProfile', '-Command', `(Get-Process -Id ${child.pid}).PrivateMemorySize64`], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
    return Math.round(Number(out) / 1048576);
  } catch {
    return NaN;
  }
}

async function rows() {
  for (let i = 0; i < 40; i++) {
    try {
      return new Map(JSON.parse(readFileSync(sheetFile, 'utf8')).pages.flatMap(p => p.items).map(i => [i.key, i]));
    } catch {
      await sleep(25); // (being written this moment)
    }
  }
  throw new Error('the sheet cannot be read');
}

/** Another value it can have; undefined for one this cannot make up (free text). */
function other(i) {
  switch (i.kind ?? 'switch') {
    case 'switch':
      return !i.value;
    case 'choice':
      return i.choices?.find(c => !same(c.value, i.value))?.value;
    case 'slider':
    case 'number': {
      const step = i.range?.step || 1;
      return i.range && i.value + step > i.range.max ? i.value - step : i.value + step;
    }
    case 'color':
      return i.value === '#336699' ? '#446688' : '#336699';
  }
}

/** Wishes for one value; how long it took in ms, or -1. */
async function wish(key, value) {
  // (the app strikes the last one out first: written over that, this one would be lost. FoolMoon holds a lock for it)
  for (let i = 0; i < 100 && existsSync(wishFile) && !/^\s*(\{\s*\})?\s*$/.test(readFileSync(wishFile, 'utf8')); i++) await sleep(20);
  const began = Date.now();
  writeFileSync(`${wishFile}.new`, JSON.stringify({ [key]: value }));
  for (let i = 0; ; i++) {
    try {
      renameSync(`${wishFile}.new`, wishFile);
      break;
    } catch (e) {
      if (i > 20) throw e;
      await sleep(20); // (the app is reading it)
    }
  }
  while (Date.now() - began < 6000 && !gone) {
    await sleep(30);
    if (same((await rows()).get(key)?.value, value)) return Date.now() - began;
  }
  return -1;
}

const wrong = [];
let done = 0;
let good = 0;
let slowest = 0;
let took = [];
const end = Date.now() + 1000 * Number(flag('--secs', 90));
try {
  for (let i = 0; i < 120 && !existsSync(sheetFile) && !gone; i++) await sleep(250);
  if (!existsSync(sheetFile)) throw new Error('no settings were put up within 30 s');
  const was = await rows();
  const only = new RegExp(flag('--only', APPS[app].only));
  if (rest.includes('--list')) for (const i of was.values()) console.log(i.key, '|', i.title, '|', i.kind ?? 'switch', JSON.stringify(i.value), only.test(i.key) ? '' : '(left alone)');
  const once = [...was.values()].filter(i => only.test(i.key) && i.value != null && other(i) !== undefined);
  const list = Array.from({ length: Number(flag('--times', 1)) }, () => once).flat();
  for (const i of rest.includes('--list') ? [] : list) {
    if (gone || Date.now() > end || wrong.length > 9) break;
    const ms = await wish(i.key, other(i));
    if (ms < 0) wrong.push(`${i.key} (${i.title}) was not changed`);
    else good++;
    if ((await wish(i.key, i.value)) < 0) wrong.push(`${i.key} (${i.title}) was not put back`);
    slowest = Math.max(slowest, ms);
    if (++done % 10 === 0) took.push(memory());
  }
  await sleep(1500);
  took.push(memory());
  if (gone) wrong.push(`the program ended after ${done} settings`);
  else for (const [key, now] of await rows()) if (was.has(key) && !same(was.get(key).value, now.value)) wrong.push(`${key} is ${JSON.stringify(now.value)} now, it was ${JSON.stringify(was.get(key).value)}`);
  const grown = took.at(-1) - took[0];
  if (grown > GROWTH_MB) wrong.push(`it grew by ${grown} MB`);
  console.log(`${app}: ${good} of ${list.length} settings changed and put back, the slowest in ${slowest} ms; memory ${took.join(' → ')} MB`);
} catch (e) {
  wrong.push(e.message);
} finally {
  child.kill();
  await sleep(500);
  if (!rest.includes('--keep')) rmSync(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  else console.log(root);
}
for (const w of wrong) console.log(`  ✗ ${w}`);
process.exit(wrong.length ? 1 : 0);
