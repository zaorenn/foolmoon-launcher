// A card let go on the notch's shelf (a look or a widget, sent as a picture or as its code) is
// recognised there and tried with one press. Pictures are read once, on this PC.
import { useEffect, useState } from 'react';
import { motion } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { lang } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { type Try, tryOut } from '../settings/try';
import { TEXT } from '../i18n/notch/remake';
import type { ShelfItem } from './panels';

const T = TEXT[lang()];
const PICTURE = /\.(png|jpe?g|webp|bmp)$/i;
const CODE = /^foolmoon:\/\/(pack|widget)\/\S+$/;
type Card = Try & { name: string; by: string; colors: string[] };

const seen = new Map<string, Promise<Card | null>>();
const ofCode = async (code: string): Promise<Card | null> => {
  if (!CODE.test(code)) return null;
  if (code.startsWith('foolmoon://widget/')) {
    const w = (await import('../widgets/spec')).decode(code);
    return w && { kind: 'widget', code, name: w.name, by: '', colors: [] };
  }
  const p = await invoke<{ name?: string; author?: string; theme?: { colors?: Record<string, string>; look?: { accent?: string; stone?: string } } } | null>('market_peek', { code });
  if (!p) return null;
  const c = p.theme?.colors ?? {}, l = p.theme?.look ?? {};
  return { kind: 'look', code, name: p.name ?? '', by: p.author ?? '', colors: [l.stone ?? c.bg, c.ink, l.accent ?? c.acc].filter((x): x is string => !!x && /^#[0-9a-f]{3,8}$/i.test(x)) };
};
const look = (it: ShelfItem) => {
  const key = it.path + '|' + it.added;
  let p = seen.get(key);
  if (!p) {
    p = (it.kind === 'file' ? (it.exists && PICTURE.test(it.name) ? invoke<string>('postcard_read', { path: it.path }).then(ofCode) : Promise.resolve(null)) : ofCode(it.path.trim())).catch(() => null);
    if (seen.size > 200) seen.clear();
    seen.set(key, p);
  }
  return p;
};

/** The newest card on the shelf, if there is one. */
export function useFound(items: ShelfItem[], on: boolean): Card | null {
  const [card, setCard] = useState<Card | null>(null);
  const key = items.map(i => i.path + i.added).join('|');
  useEffect(() => {
    let live = true;
    if (!on || !items.length) { setCard(null); return; }
    (async () => {
      for (const it of [...items].sort((a, b) => b.added - a.added).slice(0, 12)) {
        const c = await look(it);
        if (!live) return;
        if (c) return setCard(c);
      }
      setCard(null);
    })();
    return () => { live = false; };
  }, [key, on]); // eslint-disable-line react-hooks/exhaustive-deps
  return card;
}

export function Found({ c }: { c: Card }) {
  return (
    <motion.div className="rmk found" layout="position" initial={{ opacity: 0, y: -6 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.18 }}>
      <div>
        {c.colors.length ? <span className="fdots" aria-hidden="true">{c.colors.map((x, i) => <i key={i} style={{ background: x }} />)}</span> : <Ic n={c.kind === 'widget' ? 'square' : 'palette'} sw={2} size={14} />}
        <span className="rmk-who" title={c.name}><b>{c.name || (c.kind === 'look' ? T.look : T.widget)}</b> · {c.kind === 'look' ? T.look : T.widget}{c.by && ` · ${c.by}`}</span>
        <button className="sbtn go" onClick={() => tryOut({ kind: c.kind, code: c.code })}>{T.tryIt}</button>
      </div>
    </motion.div>
  );
}
