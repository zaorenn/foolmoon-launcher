// Each window loads a few style sheets: the shared tokens, its own, and some views bring one along.
// A class two of them define means one quietly undoes the other, depending on load order. These
// checks follow every window's imports to the sheets it loads and look for a rule written twice.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';

const ROOT = new URL('..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const SRC = join(ROOT, 'src');
const rel = (f: string) => relative(SRC, f).replace(/\\/g, '/');

/** The style sheets a window loads, in order, following its relative imports. */
function sheets(entry: string): string[] {
  const seen = new Set<string>();
  const css: string[] = [];
  const visit = (f: string) => {
    if (seen.has(f)) return;
    seen.add(f);
    const code = readFileSync(f, 'utf8');
    const found = [
      ...code.matchAll(/^\s*import\s+(?:[^'"]*?\s+from\s+)?['"](\.{1,2}\/[^'"]+)['"]/gm),
      // views loaded on demand
      ...code.matchAll(/\bimport\(\s*['"](\.{1,2}\/[^'"]+)['"]\s*\)/g),
    ];
    for (const m of found) {
      const p = resolve(dirname(f), m[1]);
      if (p.endsWith('.css')) {
        // what a sheet brings in comes before it
        for (const i of readFileSync(p, 'utf8').matchAll(/^@import\s+'(\.{1,2}\/[^']+\.css)'/gm)) if (!css.includes(resolve(dirname(p), i[1]))) css.push(resolve(dirname(p), i[1]));
        if (!css.includes(p)) css.push(p);
        continue;
      }
      const file = [p, p + '.ts', p + '.tsx'].find(x => /\.tsx?$/.test(x) && existsSync(x));
      if (file) visit(file);
    }
  };
  visit(entry);
  return css;
}

/** `alone`: the selector is its rule's only one, not one of a group sharing declarations. */
type Rule = { file: string; line: number; at: string; selector: string; alone: boolean };

/** Every selector of a sheet with the at-rules around it; keyframe steps are left out. */
function rules(file: string): { rules: Rule[]; keyframes: Rule[] } {
  const text = readFileSync(file, 'utf8').replace(/\/\*[\s\S]*?\*\//g, m => m.replace(/[^\n]/g, ' '));
  const out: Rule[] = [];
  const keyframes: Rule[] = [];
  const stack: string[] = [];
  let i = 0;
  let start = 0;
  const lineAt = (n: number) => text.slice(0, n).split('\n').length;
  while (i < text.length) {
    const ch = text[i];
    if (ch === '{') {
      const head = text.slice(start, i).trim();
      const line = lineAt(start + text.slice(start, i).search(/\S/));
      if (head.startsWith('@')) {
        if (/^@(-\w+-)?keyframes\s/.test(head)) {
          keyframes.push({ file, line, at: stack.join(' '), selector: head.replace(/\s+/g, ' '), alone: true });
          // skip the whole block: its steps are not selectors
          let depth = 1;
          i++;
          while (i < text.length && depth) depth += text[i] === '{' ? 1 : text[i] === '}' ? -1 : 0, i++;
          start = i;
          continue;
        }
        stack.push(head.replace(/\s+/g, ' '));
      } else {
        stack.push('');
        let depth = 0;
        let part = '';
        const list: string[] = [];
        for (const c of head + ',') {
          if (c === ',' && depth === 0) {
            if (part.trim()) list.push(part.trim().replace(/\s+/g, ' '));
            part = '';
            continue;
          }
          depth += c === '(' ? 1 : c === ')' ? -1 : 0;
          part += c;
        }
        const at = stack.slice(0, -1).filter(Boolean).join(' ');
        for (const selector of list) out.push({ file, line, at, selector, alone: list.length === 1 });
      }
      start = i + 1;
    } else if (ch === '}') {
      stack.pop();
      start = i + 1;
    } else if (ch === ';' && stack.length === 0) {
      start = i + 1;
    }
    i++;
  }
  return { rules: out, keyframes };
}

const ENTRIES = readdirSync(SRC)
  .map(d => join(SRC, d, 'main.tsx'))
  .filter(existsSync);

// Written twice on purpose, each with its reason.
const ALLOWED = new Map<string, string>([
  ['|:root', 'tokens.css keeps the materials’ variables next to the rules that use them, apart from the theme colours'],
]);

test('no window loads two sheets that style the same thing', () => {
  assert.ok(ENTRIES.length >= 6, 'every window has a main.tsx');
  const problems: string[] = [];
  for (const entry of ENTRIES) {
    const win = rel(dirname(entry));
    const css = sheets(entry);
    assert.ok(css.length > 0, `${win} loads a style sheet`);
    const byKey = new Map<string, Rule[]>();
    const frames = new Map<string, Rule[]>();
    for (const f of css) {
      const r = rules(f);
      for (const x of r.rules) {
        const k = `${x.at}|${x.selector}`;
        byKey.set(k, [...(byKey.get(k) ?? []), x]);
      }
      for (const x of r.keyframes) frames.set(x.selector, [...(frames.get(x.selector) ?? []), x]);
    }
    for (const [k, list] of byKey) {
      const files = [...new Set(list.map(x => x.file))];
      // The shared sheet sets the page itself up (html, body, headings) and each window then
      // makes it its own; a class, though, belongs to one sheet.
      const base = /^[a-z][a-z0-9]*$/.test(k.split('|')[1]) && files.length === 2 && files.some(f => rel(f) === 'ui/tokens.css');
      if (files.length > 1 && !base && !ALLOWED.has(k))
        problems.push(`${win}: “${k.split('|')[1]}” is styled in ${list.map(x => `${rel(x.file)}:${x.line}`).join(' and ')}`);
    }
    for (const [name, list] of frames)
      if (list.length > 1) problems.push(`${win}: ${name} is defined in ${list.map(x => `${rel(x.file)}:${x.line}`).join(' and ')}`);
  }
  assert.deepEqual([...new Set(problems)], []);
});

// A class a sheet styles on its own (`.more{…}`) is that sheet's piece. Another of the window's
// sheets may place it in context (`.card .more`) or give it a variant (`.more.big`), but defining it
// again, or using the name for a variant of something else (`.link.more`), is one name doing two
// jobs: the second picks up the first one's look.
test('a class belongs to one of a window’s own sheets', () => {
  const problems: string[] = [];
  for (const entry of ENTRIES) {
    const win = rel(dirname(entry));
    const own = new Map<string, Set<string>>();
    const variant = new Map<string, Set<string>>();
    const add = (m: Map<string, Set<string>>, k: string, f: string) => m.set(k, (m.get(k) ?? new Set()).add(f));
    for (const f of sheets(entry)) {
      const file = rel(f);
      for (const x of rules(f).rules) {
        const compound = x.selector.replace(/::?[\w-]+(\((?:[^()]|\([^()]*\))*\))?/g, '').replace(/\[[^\]]*\]/g, '');
        if (/[\s>+~]/.test(compound.trim())) continue;
        const classes = [...compound.matchAll(/\.([\w-]+)/g)].map(m => m[1]);
        if (classes.length === 1) add(own, classes[0], file);
        for (const c of classes.slice(1)) add(variant, c, file);
      }
    }
    for (const [cls, files] of own) {
      // the shared sheet's pieces (.kb, .btn…) are each window's to adjust
      const mine = [...files].filter(f => f !== 'ui/tokens.css');
      if (mine.length > 1 && !ALLOWED.has(`.${cls}`)) problems.push(`${win}: .${cls} is defined in ${mine.join(' and ')}`);
      const others = [...(variant.get(cls) ?? [])].filter(f => !files.has(f));
      if (others.length && !ALLOWED.has(`.${cls}`)) problems.push(`${win}: .${cls} belongs to ${[...files].join(', ')} but ${others.join(', ')} uses the name for a variant`);
    }
  }
  assert.deepEqual([...new Set(problems)], []);
});

test('no sheet writes the same rule twice', () => {
  const problems: string[] = [];
  const files = [...new Set(ENTRIES.flatMap(sheets))];
  for (const f of files) {
    const seen = new Map<string, number>();
    // A selector that shares one rule with others and then gets one of its own is the usual way to
    // write what they have in common once; two rules for the selector alone should be one.
    for (const x of rules(f).rules.filter(x => x.alone)) {
      const k = `${x.at}|${x.selector}`;
      const first = seen.get(k);
      if (first === undefined) seen.set(k, x.line);
      else if (!ALLOWED.has(k)) problems.push(`${rel(f)}:${x.line}: “${x.selector}”${x.at ? ` in ${x.at}` : ''} was already styled at line ${first}`);
    }
  }
  assert.deepEqual(problems, []);
});
