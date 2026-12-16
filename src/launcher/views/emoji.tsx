import { useMemo, useState } from 'react';
import { api, store, lang } from '../../ui/bridge';
import { readJSON, storedList } from '../../ui/safe';
import { loose } from '../../ui/text';
import { Split, Dropdown, type Item } from './split';
import catalog from '../emoji.json';
import * as i18n from '../../i18n/launcher/views/emoji';

type E = { u: string; g: number; n: string; k: string; tn?: string; tk?: string; s?: string[] };

/**
 * The list leaves out emoji newer than this PC's emoji font: those show as an empty box. A single
 * character the font lacks is drawn as the font's "missing" glyph, as wide as one that can never
 * exist (U+10FFFF). If the check finds too many, it is not working here and nothing is left out.
 */
function drawable(list: E[]): E[] {
  const ctx = typeof document === 'undefined' ? null : document.createElement('canvas').getContext('2d');
  if (!ctx) return list;
  ctx.font = '32px "Segoe UI Emoji", "Segoe UI Symbol", sans-serif';
  const box = ctx.measureText('\u{10FFFF}').width;
  const single = (u: string) => { const c = [...u]; return c.length === 1 || (c.length === 2 && c[1] === '️'); };
  const out = list.filter(e => !single(e.u) || Math.abs(ctx.measureText(e.u).width - box) > 0.5);
  return list.length - out.length > list.length * 0.05 ? list : out;
}
/**
 * Measuring the whole catalogue takes most of a second, and the answer changes only with Windows'
 * emoji font, so it is kept: which emoji to leave out, for this Windows build and this catalogue.
 * Nothing is measured while the launcher starts; the first time, it is done when the PC has a
 * moment (`warmEmoji`) or when an emoji is asked for, whichever comes first.
 */
const KEPT = 'fm.emojiMissing';
const stamp = () => `${/Windows NT [\d.]+/.exec(navigator.userAgent)?.[0] ?? ''}|${/(?:Edg|Chrome)\/(\d+)/.exec(navigator.userAgent)?.[1] ?? ''}|${catalog.emojis.length}`;
let all: E[] | null = null;
const every = (): E[] => {
  if (all) return all;
  const list = catalog.emojis as E[];
  const kept = readJSON<{ for?: string; out?: unknown }>(localStorage.getItem(KEPT), {});
  if (kept.for === stamp() && Array.isArray(kept.out)) {
    const out = new Set(kept.out);
    return (all = list.filter(e => !out.has(e.u)));
  }
  all = drawable(list);
  const there = new Set(all.map(e => e.u));
  localStorage.setItem(KEPT, JSON.stringify({ for: stamp(), out: list.filter(e => !there.has(e.u)).map(e => e.u) }));
  return all;
};
/** Has the list ready before it is needed, once the launcher is up and the PC has a moment. */
export const warmEmoji = () => {
  if (all) return;
  if ('requestIdleCallback' in window) window.requestIdleCallback(every, { timeout: 20_000 });
  else setTimeout(every, 4000);
};
const L = lang();
const T = i18n.T[L];

const norm = loose;
export const nameOf = (e: E) => (L === 'tr' && e.tn ? e.tn : e.n);

// The ones people reach for most win ties, so "kalp" gives ❤️ before 🫀.
const POPULAR = new Set(['❤️', '😂', '👍', '🔥', '😍', '🙏', '😭', '😊', '🎉', '✅', '👏', '💯', '😎', '🤔', '😅', '🥰', '😘', '👀', '✨', '💀']);

/** An emoji's words made ready for searching, once each. */
const words = new WeakMap<E, { hay: string; name: string }>();
const ready = (e: E) => {
  let r = words.get(e);
  if (!r) {
    r = { hay: ' ' + norm(`${e.tn ?? ''} ${e.tk ?? ''} ${e.n} ${e.k}`).replace(/[^\p{L}\p{N}]+/gu, ' '), name: norm(nameOf(e)) };
    words.set(e, r);
  }
  return r;
};

/** Emoji whose Turkish or English names and keywords hold every word of the query, best first. */
export function findEmoji(q: string): E[] {
  const qq = norm(q.trim());
  const parts = qq.split(/\s+/).filter(Boolean);
  if (!parts.length) return [];
  return every().map(e => {
    // Words must start a word: "ateş" finds 🔥, not "domates".
    const { hay, name } = ready(e);
    if (!parts.every(w => hay.includes(' ' + w))) return null;
    // The last word names the thing ("kırmızı kalp" is a heart, "kalp gözlü" is a face).
    const s = name === qq ? 5 : name.endsWith(' ' + qq) ? 4.5 : name.split(' ').includes(qq) ? 4 : name.startsWith(qq) ? 3 : name.includes(qq) ? 2 : 1;
    return { e, s: s + (POPULAR.has(e.u) ? 1.5 : 0) };
  }).filter((x): x is { e: E; s: number } => !!x).sort((a, b) => b.s - a.s).map(x => x.e);
}

/** The skin tone picked in the emoji view, applied where the emoji has one. */
export const toned = (e: E) => { const t = localStorage.getItem('fm.tone') ?? '0'; return t !== '0' && e.s ? e.s[Number(t) - 1] ?? e.u : e.u; };

/** Remembers an emoji as recently used, for the top of the emoji view. */
export function rememberEmoji(u: string) {
  const r = storedList('fm.emojiRecent');
  localStorage.setItem('fm.emojiRecent', JSON.stringify([u, ...r.filter(x => x !== u)].slice(0, 24)));
}

export function EmojiView({ onBack, hide, initial = '' }: { onBack: () => void; hide: () => void; initial?: string }) {
  const [q, setQ] = useState(initial);
  const [tone, setTone] = useState(localStorage.getItem('fm.tone') ?? '0');
  const [recent, setRecent] = useState<string[]>(() => storedList('fm.emojiRecent'));
  const [cur, setCur] = useState<string>('');

  const use = (u: string) => { const r = [u, ...recent.filter(x => x !== u)].slice(0, 24); setRecent(r); localStorage.setItem('fm.emojiRecent', JSON.stringify(r)); };
  const withTone = (e: E) => (tone !== '0' && e.s ? e.s[Number(tone) - 1] ?? e.u : e.u);

  const list = useMemo(() => {
    const qq = norm(q.trim());
    if (!qq) {
      const list = every();
      const rec = recent.map(u => list.find(e => e.u === u || e.s?.includes(u))).filter(Boolean) as E[];
      return [...rec.map(e => ({ e, sec: T.recent })), ...list.map(e => ({ e, sec: T.groups[e.g] || '' }))];
    }
    return findEmoji(qq).map(e => ({ e, sec: '' }));
  }, [q, recent]);

  // built once per list, not on every arrow key that only moves the selection
  const items: Item[] = useMemo(() => list.map(({ e, sec }, i) => {
    const u = withTone(e);
    return {
      key: sec === T.recent ? 'r' + i : e.u,
      section: sec,
      icon: <span className="emo">{u}</span>,
      title: nameOf(e),
      acts: [
        { id: 'paste', title: T.paste, icon: 'enter', keys: ['↵'], run: () => { use(u); api.typeText(u); } },
        { id: 'copy', title: T.copy, icon: 'copy', keys: ['Ctrl', '↵'], run: () => { use(u); store.copy(u); hide(); } },
        { id: 'name', title: T.copyName, icon: 'copy', keys: ['Ctrl', 'Shift', 'C'], run: () => { store.copy(nameOf(e)); hide(); } },
      ],
    };
  }), [list, tone, recent]);
  const sel = items.find(i => i.key === cur);

  return (
    <Split chip={T.chip} placeholder={T.ph} query={q} onQuery={setQ} items={items} grid={8} onBack={onBack} empty={T.none(q.trim().slice(0, 40))} onSelect={it => setCur(it?.key ?? '')}
      footerLeft={<span className="gtitle">{sel ? <><span className="emo sm">{(sel.icon as { props: { children: string } }).props.children}</span>{sel.title}</> : ''}</span>}
      filter={<Dropdown value={tone} onChange={v => { setTone(v); localStorage.setItem('fm.tone', v); }} options={T.tones.map((t, i) => ({ v: String(i), label: t }))} />} />
  );
}
