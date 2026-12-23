// The shelf's gate (.github/workflows/shelf.yml): an issue with a look's or a widget's code in it becomes an entry of
// market/index.json once somebody who looks after this repository gives it the label "shelf".
//
// What is in an issue is a stranger's: it is only ever read as data here, never run, and FoolMoon checks every entry
// again before it shows one (src-tauri/src/market.rs, src/widgets/spec.ts).

import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { decode } from '../src/widgets/spec.ts';

const LIST = 'market/index.json';
export const TAGS = ['dark', 'light', 'glass', 'calm', 'colour', 'work'];
const MAX_CODE = 40_000;
const line = (s, max) => [...String(s ?? '').replace(/[\p{C}\s]+/gu, ' ').trim()].slice(0, max).join('');
/** A name as an entry's id: small letters, numbers and single dashes. */
export const idOf = s => line(s, 60).normalize('NFKD').replace(/\p{M}/gu, '').replace(/ı/g, 'i').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40);

/** What an issue offers: the code, a line about it and its tags; or why it cannot be taken. */
export function offered(body) {
  const text = String(body ?? ''), code = /foolmoon:\/\/(pack|widget)\/([A-Za-z0-9_-]+)/.exec(text);
  if (!code) return { error: 'There is no FoolMoon code in it.' };
  if (code[0].length > MAX_CODE) return { error: 'The code is too long.' };
  const field = k => line(new RegExp(`^${k}:(.*)$`, 'im').exec(text)?.[1], 140);
  const said = { code: code[0], about: field('about'), tags: field('tags').toLowerCase().split(/[\s,]+/).filter(t => TAGS.includes(t)).slice(0, 4) };
  if (code[1] === 'widget') {
    const w = decode(code[0]);
    return w ? { ...said, kind: 'widget', name: w.name, by: field('by').slice(0, 60) } : { error: 'The widget in it cannot be read.' };
  }
  let p;
  try { p = JSON.parse(Buffer.from(code[2], 'base64url').toString('utf8')); } catch { return { error: 'The look in it cannot be read.' }; }
  if (!p || typeof p !== 'object' || !(p.moonpack >= 1) || !line(p.name, 60) || !p.theme || p.pet) return { error: 'It is not a look.' };
  return { ...said, kind: 'look', name: line(p.name, 60), by: line(p.author, 60) };
}

/** The list with one more entry; the same code twice is one entry, and a name that is taken gets a number. */
export function added(list, o) {
  const items = Array.isArray(list?.items) ? list.items : [];
  if (items.some(i => i.code === o.code)) return { list: { v: 1, items }, id: items.find(i => i.code === o.code).id, was: true };
  const base = idOf(o.name) || o.kind;
  let id = base;
  for (let n = 2; items.some(i => i.id === id); n++) id = `${base}-${n}`;
  const entry = { id, about: o.about, tags: o.tags, ...(o.kind === 'widget' && o.by ? { by: o.by } : {}), code: o.code };
  // the newest first
  return { list: { v: 1, items: [entry, ...items] }, id, was: false };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { issue } = JSON.parse(readFileSync(process.env.GITHUB_EVENT_PATH, 'utf8'));
  const o = offered(issue.body);
  const say = (ok, text) => writeFileSync(process.env.GITHUB_OUTPUT, `ok=${ok}\ntext=${text}\n`, { flag: 'a' });
  if (o.error) say(false, o.error);
  else {
    const { list, id, was } = added(JSON.parse(readFileSync(LIST, 'utf8')), o);
    // (one entry a line, so a change is easy to look at)
    if (!was) writeFileSync(LIST, `{ "v": 1, "items": [\n${list.items.map(i => '  ' + JSON.stringify(i)).join(',\n')}\n] }\n`);
    say(true, was ? `It is on the shelf already, as ${id}.` : `It is on the shelf now, as ${id}. Thank you! It shows in Settings within a few minutes.`);
  }
}
