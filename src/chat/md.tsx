// The little Markdown small models write (bold, lists, code, headings, links, tables), drawn as
// elements: no HTML from the answer ever reaches the page.
import { Fragment, memo, useEffect, useRef, useState, type ReactNode } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/chat/md';
import './md.css';

export { plain } from './plain';


// A link may hold balanced brackets, as Wikipedia's do (Mercury_(planet)); the link used to end at the
// first ")" and opened a page that is not there.
const URL_PART = String.raw`(?:[^\s()<>]|\([^\s()<>]*\))`;
const INLINE = new RegExp(
  String.raw`(\`[^\`\n]+\`)|(\*\*[^*\n]+\*\*)|(__[^_\n]+__)|(\*[^*\s][^*\n]*\*)|(\[[^\]\n]+\]\((https?:\/\/${URL_PART}+)\))|(https?:\/\/${URL_PART}*(?:[^\s.,;:!?()<>'"]|\([^\s()<>]*\)))`,
  'g',
);

function inline(text: string, key: string): ReactNode[] {
  const out: ReactNode[] = [];
  let last = 0;
  let i = 0;
  for (const m of text.matchAll(INLINE)) {
    const at = m.index ?? 0;
    if (at > last) out.push(text.slice(last, at));
    const k = `${key}.${i++}`;
    const [all] = m;
    if (m[1]) out.push(<code key={k}>{all.slice(1, -1)}</code>);
    else if (m[2] || m[3]) out.push(<strong key={k}>{inline(all.slice(2, -2), k)}</strong>);
    else if (m[4]) out.push(<em key={k}>{inline(all.slice(1, -1), k)}</em>);
    else if (m[5]) out.push(<Link key={k} href={m[6]}>{m[5].slice(1, m[5].indexOf(']'))}</Link>);
    else out.push(<Link key={k} href={all}>{all}</Link>);
    last = at + all.length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

function Link({ href, children }: { href: string; children: ReactNode }) {
  return <a href={href} onClick={e => { e.preventDefault(); invoke('open_link', { target: href }).catch(() => {}); }} title={href}>{children}</a>;
}

type Block = { t: 'p' | 'h' | 'ul' | 'ol' | 'code' | 'quote' | 'table'; lines: string[]; lang?: string };

const row = (l: string) => l.trim().replace(/^\|/, '').replace(/\|$/, '').split('|').map(c => c.trim());
const isRule = (l: string) => /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/.test(l);

function blocks(src: string): Block[] {
  const out: Block[] = [];
  const lines = src.replace(/\r\n/g, '\n').split('\n');
  let cur: Block | null = null;
  const flush = () => { if (cur) out.push(cur); cur = null; };
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i];
    const fence = /^\s*```\s*([\w+#.-]*)/.exec(l);
    if (fence) {
      flush();
      const code: string[] = [];
      while (++i < lines.length && !/^\s*```/.test(lines[i])) code.push(lines[i]);
      out.push({ t: 'code', lines: code, lang: fence[1].toLowerCase() });
      continue;
    }
    if (!l.trim()) { flush(); continue; }
    // | a | b | over |---|---|: a table, its rows until the first line that is not one
    if (l.includes('|') && i + 1 < lines.length && isRule(lines[i + 1])) {
      flush();
      const rows = [l];
      i++;
      while (i + 1 < lines.length && lines[i + 1].includes('|') && lines[i + 1].trim()) rows.push(lines[++i]);
      out.push({ t: 'table', lines: rows });
      continue;
    }
    const h = /^\s{0,3}#{1,4}\s+(.*)$/.exec(l);
    if (h) { flush(); out.push({ t: 'h', lines: [h[1]] }); continue; }
    const ul = /^\s*[-*•]\s+(.*)$/.exec(l);
    const ol = /^\s*\d+[.)]\s+(.*)$/.exec(l);
    const q = /^\s*>\s?(.*)$/.exec(l);
    const t: Block['t'] = ul ? 'ul' : ol ? 'ol' : q ? 'quote' : 'p';
    const body = ul ? ul[1] : ol ? ol[1] : q ? q[1] : l;
    // a line that carries on a list item (indented, no marker) belongs to it
    if (cur && (cur.t === 'ul' || cur.t === 'ol') && t === 'p' && /^\s+/.test(l)) { cur.lines[cur.lines.length - 1] += ' ' + l.trim(); continue; }
    if (!cur || cur.t !== t) { flush(); cur = { t, lines: [] }; }
    cur.lines.push(body);
  }
  flush();
  return out;
}

/* ---------- code ---------- */

const NAMES: Record<string, string> = { js: 'JavaScript', jsx: 'JSX', ts: 'TypeScript', tsx: 'TSX', py: 'Python', python: 'Python', rs: 'Rust', rust: 'Rust', ps1: 'PowerShell', powershell: 'PowerShell', pwsh: 'PowerShell', sh: 'Shell', bash: 'Bash', cmd: 'CMD', bat: 'Batch', json: 'JSON', html: 'HTML', css: 'CSS', sql: 'SQL', c: 'C', cpp: 'C++', 'c++': 'C++', cs: 'C#', 'c#': 'C#', java: 'Java', go: 'Go', yaml: 'YAML', yml: 'YAML', toml: 'TOML', md: 'Markdown', xml: 'XML' };
const KEYWORDS = new Set(('const let var function return if else for while do switch case break continue new class extends import export from default async await try catch finally throw typeof instanceof in of ' +
  'def lambda pass elif not and or is None True False with as yield global self print ' +
  'fn mut impl struct enum trait pub use mod match loop where crate super Self dyn ref move unsafe ' +
  'null undefined true false this void static public private protected interface type package func go defer ' +
  'select insert update delete where join into values create table drop alter set ' +
  'param foreach begin process end echo then fi done esac local').split(' '));
// strings, comments (// # -- /* */), numbers, words
const TOKEN = /("(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|`(?:[^`\\]|\\.)*`)|(\/\/[^\n]*|\/\*[\s\S]*?\*\/|(?:^|\s)#[^\n]*|--[^\n]*)|(\b\d[\d_]*(?:\.\d+)?\b)|(\$?[A-Za-z_][\w-]*)/g;

/** A light colouring: strings, comments, numbers and the usual keywords, no grammar. */
function highlight(code: string, lang: string): ReactNode[] {
  if (code.length > 20000 || lang === 'text' || lang === 'txt') return [code];
  const hashComments = /^(py|python|sh|bash|ps1|powershell|pwsh|yaml|yml|toml|r|rb|ruby)$/.test(lang);
  const out: ReactNode[] = [];
  let last = 0;
  let i = 0;
  for (const m of code.matchAll(TOKEN)) {
    const at = m.index ?? 0;
    const [all] = m;
    let cls = '';
    if (m[1]) cls = 's';
    else if (m[2]) {
      // # starts a comment only in languages that use it (in CSS or C# it means something else)
      if (all.trimStart().startsWith('#') && !hashComments) continue;
      if (all.startsWith('--') && lang !== 'sql' && lang !== 'lua') continue;
      cls = 'c';
    } else if (m[3]) cls = 'n';
    else if (m[4] && (KEYWORDS.has(all.toLowerCase()) || (all.startsWith('$') && all.length > 1))) cls = all.startsWith('$') ? 'v' : 'k';
    if (!cls) continue;
    if (at > last) out.push(code.slice(last, at));
    out.push(<span key={i++} className={'tk-' + cls}>{all}</span>);
    last = at + all.length;
  }
  if (last < code.length) out.push(code.slice(last));
  return out;
}

function Copy({ text }: { text: string }) {
  const [done, setDone] = useState(false);
  const t = useRef(0);
  useEffect(() => () => clearTimeout(t.current), []);
  const T = i18n.T[document.documentElement.lang === 'tr' ? 'tr' : 'en'];
  return (
    <button className={'cbcopy' + (done ? ' done' : '')} aria-label={T.copy} title={T.copy}
      onClick={() => { navigator.clipboard.writeText(text).then(() => { setDone(true); clearTimeout(t.current); t.current = window.setTimeout(() => setDone(false), 1400); }, () => {}); }}>
      <span className="cbi a"><Ic n="copy" sw={1.8} /></span>
      <span className="cbi b"><Ic n="check" sw={2.2} /></span>
      <span className="cbt">{done ? T.copied : T.copy}</span>
    </button>
  );
}

function Code({ lines, lang }: { lines: string[]; lang: string }) {
  const code = lines.join('\n');
  return (
    <div className="cb">
      <div className="cbh"><span className="cblang">{NAMES[lang] ?? (lang || 'code')}</span><Copy text={code} /></div>
      <pre><code>{highlight(code, lang)}</code></pre>
    </div>
  );
}

function Table({ lines, k }: { lines: string[]; k: string }) {
  const [head, ...body] = lines.map(row);
  return (
    <div className="tbl">
      <table>
        <thead><tr>{head.map((c, j) => <th key={j}>{inline(c, `${k}.h${j}`)}</th>)}</tr></thead>
        <tbody>{body.map((r, i) => <tr key={i}>{head.map((_, j) => <td key={j}>{inline(r[j] ?? '', `${k}.${i}.${j}`)}</td>)}</tr>)}</tbody>
      </table>
    </div>
  );
}

/** Kept between renders while its text stays the same: typing in the box no longer redraws
 * every answer of a long conversation. */
export const Md = memo(function Md({ text }: { text: string }) {
  return (
    <>
      {blocks(text).map((b, i) => {
        const k = String(i);
        if (b.t === 'code') return <Code key={k} lines={b.lines} lang={b.lang ?? ''} />;
        if (b.t === 'table') return <Table key={k} lines={b.lines} k={k} />;
        if (b.t === 'h') return <h4 key={k}>{inline(b.lines[0], k)}</h4>;
        if (b.t === 'ul' || b.t === 'ol') {
          const L = b.t;
          return <L key={k}>{b.lines.map((l, j) => <li key={j}>{inline(l, `${k}.${j}`)}</li>)}</L>;
        }
        if (b.t === 'quote') return <blockquote key={k}>{b.lines.map((l, j) => <Fragment key={j}>{j > 0 && <br />}{inline(l, `${k}.${j}`)}</Fragment>)}</blockquote>;
        return <p key={k}>{b.lines.map((l, j) => <Fragment key={j}>{j > 0 && <br />}{inline(l, `${k}.${j}`)}</Fragment>)}</p>;
      })}
    </>
  );
});
