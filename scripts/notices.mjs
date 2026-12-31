// Writes THIRD_PARTY.txt: everything the installed app is made of besides this repository's own code,
// with its licence and the words that licence asks to be passed on. Run it after changing dependencies:
// node scripts/notices.mjs
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const texts = new Map(); // the words of a licence → who comes with exactly these
const list = [];
const flat = t => t.replace(/\r/g, '').replace(/[ \t]+$/gm, '').trim();

function add(name, version, licence, home, dir) {
  list.push(`${name} ${version} | ${licence || 'see its page'}${home ? ` | ${home}` : ''}`);
  if (!existsSync(dir)) return;
  for (const f of readdirSync(dir).filter(f => /^(licen[cs]e|copying|notice|unlicense|copyright)/i.test(f) && !/\.(rs|js|ts|json|html)$/i.test(f)).sort()) {
    // of two licences to choose from, the short one is enough
    if (/apache/i.test(f) && /\bMIT\b|BSD|Zlib|ISC/i.test(licence ?? '')) continue;
    let t;
    try { t = flat(readFileSync(join(dir, f), 'utf8')); } catch { continue; }
    if (t) texts.set(t, [...(texts.get(t) ?? []), `${name} ${version}`]);
  }
}

const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', 'x86_64-pc-windows-msvc', '--manifest-path', 'src-tauri/Cargo.toml'], { maxBuffer: 1 << 28 }));
// what is linked in: followed from the app over normal dependencies, not those of tests and build scripts
const nodes = new Map(meta.resolve.nodes.map(n => [n.id, n])), used = new Set();
const walk = id => { if (used.has(id)) return; used.add(id); for (const d of nodes.get(id).deps) if (d.dep_kinds.some(k => !k.kind)) walk(d.pkg); };
walk(meta.resolve.root ?? meta.packages.find(p => p.name === 'foolmoon').id);
for (const p of meta.packages.filter(p => used.has(p.id) && p.source).sort((a, b) => a.name.localeCompare(b.name))) add(p.name, p.version, p.license, p.repository, dirname(p.manifest_path));

const lock = JSON.parse(readFileSync('package-lock.json', 'utf8')).packages;
for (const [at, p] of Object.entries(lock).sort()) if (at && !p.dev && !p.optional && existsSync(join(at, 'package.json'))) {
  const own = JSON.parse(readFileSync(join(at, 'package.json'), 'utf8')), home = typeof own.repository === 'string' ? own.repository : own.repository?.url;
  add(own.name, own.version, own.license, home?.replace(/^git\+/, '').replace(/\.git$/, ''), at);
}

// the model that understands commands (crates/moonmean, made as scripts/meaning/README.md says)
list.push('paraphrase-multilingual-MiniLM-L12-v2, trained further and made smaller by FoolMoon (moon-meaning.bin) | Apache-2.0 | https://huggingface.co/sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2');
list.push('Gemma 4 E4B by Google and Qwen3.5 9B by Alibaba, which wrote and checked sentences moon-meaning.bin learned from; neither is part of FoolMoon | Apache-2.0 | https://huggingface.co/google/gemma-4-E4B-it');
list.push('MASSIVE 1.1 by Amazon, sentences moon-meaning.bin learned from | CC-BY-4.0 | https://github.com/alexa/massive');

// the model that tells voices apart (crates/moonwho)
list.push('Voice encoder by Resemble AI (after Corentin Jemine\'s Resemblyzer), made smaller by FoolMoon (moon-who.bin) | MIT | https://github.com/resemble-ai/chatterbox');
list.push('ReDimNet2-B3 by Palabra.ai, made smaller by FoolMoon (known.onnx, tells the user\'s voice from others) | MIT | https://github.com/PalabraAI/redimnet2');

// Luna's own model: no part of the installer, but the app downloads it for those with Luna
list.push('mmBERT by Johns Hopkins University, trained further and made smaller by FoolMoon (Luna\'s own model, downloaded by the app for members) | MIT | https://huggingface.co/jhu-clsp/mmBERT-base');
list.push('MASSIVE 1.1 by Amazon, sentences Luna\'s own model learned from | CC-BY-4.0 | https://github.com/alexa/massive');

// the headings of the first-run setup
list.push('Bricolage Grotesque | OFL-1.1 | https://github.com/ateliertriay/bricolage');
texts.set(flat(readFileSync('src/onboarding/fonts/OFL.txt', 'utf8')), ['Bricolage Grotesque']);

// the 3D companion (public/hero)
list.push('VRoid Studio sample bodies and hair, under the 3D companion\'s clothes | CC0-1.0 | https://opengameart.org/content/vroid-studio-cc0-models');

const line = '-'.repeat(100);
writeFileSync('THIRD_PARTY.txt', [
  'FoolMoon is made with the work of others. These are the parts inside the app, each with its licence;',
  'below them are the words of those licences. FoolMoon\'s own code is under the GNU AGPL-3.0-or-later (LICENSE), with the additional terms in NOTICE.', '',
  ...list, '',
  ...[...texts].flatMap(([t, who]) => [line, who.join(', '), line, '', t, '']),
].join('\n'));
console.log(`${list.length} parts, ${texts.size} texts`);
