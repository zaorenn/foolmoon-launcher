// Copies crates/foolmoon-core into another FoolMoon app's repository, whole, and leaves a
// fingerprint there (crates/foolmoon-core/FROM) that its tests compare: the copy is never edited
// in place, the original here is.
//
//   node scripts/core.mjs ../moonfiles ../moontask       copy
//   node scripts/core.mjs --check [folder]               is this copy as it was made?
import { createHash } from 'node:crypto';
import { cpSync, existsSync, readdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SRC = resolve(dirname(fileURLToPath(import.meta.url)), '../crates/foolmoon-core');
const SKIP = new Set(['target', 'FROM', 'Cargo.lock']);
const text = /\.(rs|toml|md|mjs|json|nsi|svg)$|LICENSE$/;

export function print(dir) {
  const h = createHash('sha256');
  const walk = rel => {
    for (const e of readdirSync(join(dir, rel), { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
      if (SKIP.has(e.name)) continue;
      const p = rel ? rel + '/' + e.name : e.name;
      if (e.isDirectory()) { walk(p); continue; }
      const b = readFileSync(join(dir, p));
      // line ends differ between a checkout on Windows and one elsewhere; what is said does not
      h.update(p + '\n').update(text.test(e.name) ? b.toString('utf8').replace(/\r\n/g, '\n') : b);
    }
  };
  walk('');
  return h.digest('hex');
}

const args = process.argv.slice(2);
if (args[0] === '--check') {
  const dir = resolve(args[1] ?? '.', 'crates/foolmoon-core');
  const was = readFileSync(join(dir, 'FROM'), 'utf8').trim(), is = print(dir);
  if (was !== is) { console.error('crates/foolmoon-core was changed in this copy. Change it in foolmoon-launcher and copy it with scripts/core.mjs.'); process.exit(1); }
  console.log('foolmoon-core is as it was copied');
} else {
  for (const to of args) {
    const dir = join(resolve(to), 'crates/foolmoon-core');
    if (!existsSync(resolve(to))) throw new Error(`${to} is not there`);
    rmSync(dir, { recursive: true, force: true });
    cpSync(SRC, dir, { recursive: true, filter: p => !SKIP.has(p.split(/[\\/]/).pop()) });
    // (a copy keeps the time of its original, which may lie before that app's last build: cargo would take it for built)
    const now = new Date();
    for (const p of readdirSync(dir, { recursive: true })) utimesSync(join(dir, p), now, now);
    writeFileSync(join(dir, 'FROM'), print(dir) + '\n');
    console.log(`${dir}  ${print(dir).slice(0, 12)}`);
  }
}
