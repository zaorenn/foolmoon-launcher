// The speed guard: a new build may not start slower or hold more memory than the one that is out. Both are started in turns on the
// same PC, each in a corner of its own (its own settings, none of the user's), so a slow PC is slow for both of them.
//
//   node scripts/speed.mjs <moonfiles|moonterm|moontask|moonget> <new.exe> [<old.exe>] [--runs 5]
//
// Without an old one it only measures. "Ready" is the first visible window, or for MoonGet, which has none, the line with its address.
// Memory is what the program and the ones it started asked Windows for, four seconds later.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const APPS = {
  moonfiles: { env: d => ({ MOONFILES_CONFIG_DIR: d, MOONFILES_MULTI_INSTANCE: '1', MOONFILES_NO_DOCK: '1' }), args: () => '' },
  moonterm: { env: d => ({ MOONTERM_INSTANCE_HOME: d, APPDATA: d, XDG_CONFIG_HOME: d }), args: () => '' },
  moontask: { env: d => ({ APPDATA: d, LOCALAPPDATA: d }), args: () => '--identifier try.speed' },
  moonget: { env: () => ({}), args: d => `serve --data "${d}\\data" --downloads "${d}\\downloads"`, says: true },
};
/** What a start may differ by through chance alone. */
const SLOWER = 1.15, SLOWER_MS = 40, MORE = 1.1, MORE_MB = 8;

const all = process.argv.slice(2), n = all.indexOf('--runs');
const runs = n < 0 ? 5 : Number(all.splice(n, 2)[1]);
const [app, ...exes] = all;
if (!APPS[app] || !exes.length || exes.length > 2 || exes.some(e => !existsSync(e)) || !(runs > 0)) {
  console.error(`node scripts/speed.mjs <${Object.keys(APPS).join('|')}> <new.exe> [<old.exe>] [--runs 5]`);
  process.exit(2);
}

const PS = `
$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {
  delegate bool F(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(F f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  struct R { public int l, t, r, b; }
  public static bool Shown(uint pid) {
    bool yes = false;
    EnumWindows((h, l) => { uint p; R r; GetWindowThreadProcessId(h, out p);
      if (p == pid && IsWindowVisible(h) && GetWindowRect(h, out r) && r.r - r.l > 200 && r.b - r.t > 120) yes = true;
      return !yes; }, IntPtr.Zero);
    return yes;
  }
}
'@
[void][W]::Shown(0)
$i = New-Object Diagnostics.ProcessStartInfo $env:SPEED_EXE, $env:SPEED_ARGS
$i.UseShellExecute = $false
$says = $env:SPEED_SAYS
if ($says) { $i.RedirectStandardError = $true }
$t = [Diagnostics.Stopwatch]::StartNew()
$p = [Diagnostics.Process]::Start($i)
try {
  if ($says) { [void]$p.StandardError.ReadLine() }
  while (-not $says -and -not [W]::Shown($p.Id)) {
    if ($p.HasExited -or $t.ElapsedMilliseconds -gt 20000) { throw 'it did not come up' }
    [Threading.Thread]::Sleep(2)
  }
  $ms = $t.ElapsedMilliseconds
  Start-Sleep -Seconds ([int]$env:SPEED_REST)
  if ($p.HasExited) { throw 'it ended by itself' }
} finally {
  $l = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, PrivatePageCount, CreationDate
  $mine = @($p.Id); $sum = 0
  for ($k = 0; $k -lt $mine.Count; $k++) { foreach ($x in $l) { if ($x.ParentProcessId -eq $mine[$k] -and $mine -notcontains $x.ProcessId -and $x.CreationDate -ge $p.StartTime.AddSeconds(-1)) { $mine += $x.ProcessId } } }
  foreach ($x in $l) { if ($mine -contains $x.ProcessId) { $sum += $x.PrivatePageCount } }
  [array]::Reverse($mine)
  foreach ($q in $mine) { try { Stop-Process -Id $q -Force } catch {} }
}
"$ms $([math]::Round($sum / 1MB))"
`;

// each program keeps its corner from one start to the next, as it does with somebody who uses it
const corners = new Map();
function once(exe, rest = 4) {
  if (!corners.has(exe)) corners.set(exe, mkdtempSync(join(tmpdir(), `speed-${app}-`)));
  const dir = corners.get(exe), shared = join(dir, 'shared');
  mkdirSync(shared, { recursive: true });
  {
    const a = APPS[app];
    const env = { ...process.env, ...a.env(dir), FOOLMOON_SHARED: shared, SPEED_EXE: resolve(exe), SPEED_ARGS: a.args(dir), SPEED_SAYS: a.says ? '1' : '', SPEED_REST: String(rest) };
    const r = spawnSync('powershell', ['-NoProfile', '-NonInteractive', '-Command', PS], { env, encoding: 'utf8', timeout: 60_000 });
    const m = /^(\d+) (\d+)\s*$/m.exec(r.stdout ?? '');
    if (!m) throw new Error(`${exe}: ${(r.stderr || 'no answer').trim().split('\n')[0]}`);
    return [Number(m[1]), Number(m[2])];
  }
}
process.on('exit', () => {
  for (const dir of corners.values()) try { rmSync(dir, { recursive: true, force: true, maxRetries: 8, retryDelay: 200 }); } catch { /* still held; it is in the temp folder */ }
});

const middle = l => [...l].sort((a, b) => a - b)[Math.floor(l.length / 2)];
const got = exes.map(() => []);
// the first start of each reads it from the disk and sets itself up; it is not counted
exes.forEach(e => once(e, 11));
for (let i = 0; i < runs; i++) for (const k of i % 2 ? exes.keys() : [...exes.keys()].reverse()) got[k].push(once(exes[k]));
const [now, was] = got.map(l => ({ ms: middle(l.map(x => x[0])), mb: middle(l.map(x => x[1])) }));
const say = (name, x) => console.log(`${app} ${name}: ready in ${x.ms} ms, ${x.mb} MB (middle of ${runs})`);
say('new', now);
if (was) {
  say('old', was);
  const bad = [];
  if (now.ms > was.ms * SLOWER + SLOWER_MS) bad.push(`it starts ${now.ms - was.ms} ms slower`);
  if (now.mb > was.mb * MORE + MORE_MB) bad.push(`it holds ${now.mb - was.mb} MB more`);
  if (bad.length) { console.error(`${app}: ${bad.join(', ')}`); process.exitCode = 1; } else console.log(`${app}: no slower and no heavier than the one that is out`);
}
