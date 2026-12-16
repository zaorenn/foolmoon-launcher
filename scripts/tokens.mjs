// Writes what ui/material.ts works out for the starting theme, and the curves that cannot be
// written by hand, into ui/tokens.css. `npm run tokens`; tests/material.test.ts fails when the sheet
// and the engine no longer agree.
import { readFileSync, writeFileSync } from 'node:fs';
import { blocks } from '../src/ui/tokens.ts';
import { looks } from '../tests/looks.ts';

const file = new URL('../src/ui/tokens.css', import.meta.url);
let css = readFileSync(file, 'utf8').replace(/\r\n/g, '\n');
for (const [name, body] of Object.entries(blocks())) {
  const a = `/* ${name}:start */`, b = `/* ${name}:end */`;
  const i = css.indexOf(a), j = css.indexOf(b);
  if (i < 0 || j < i) throw new Error(`tokens.css has no ${name} block`);
  css = css.slice(0, i + a.length) + '\n' + body + '\n' + css.slice(j);
}
writeFileSync(file, css);
// the same looks for the Rust side to check itself against (crates/foolmoon-core/tests/looks.rs)
writeFileSync(new URL('../crates/foolmoon-core/tests/looks.json', import.meta.url), '[\n' + looks().map(x => JSON.stringify(x)).join(',\n') + '\n]\n');
console.log('tokens.css and looks.json are up to date');
