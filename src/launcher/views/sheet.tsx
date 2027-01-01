// Hesap sayfası: a page of sums that is worked out while it is typed. What a line comes to stands beside it; a name keeps a number for the lines below.
import { useEffect, useMemo, useRef, useState } from 'react';
import { lang } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import { pref } from '../../ui/look';
import { loadRates } from '../convert';
import { sheet, type Line } from '../sheet';
import * as i18n from '../../i18n/launcher/views/sheet';

const L = lang();
const T = i18n.T[L];
const shown = (l: Line) => {
  if (l.text) return l.text;
  if (l.value === null) return l.pending ? '…' : '';
  const v = new Intl.NumberFormat(L === 'tr' ? 'tr-TR' : 'en-US', { maximumFractionDigits: l.unit ? 2 : 8 }).format(l.value);
  return /^[$€£]$/.test(l.unit) && L === 'en' ? v.replace(/^-?/, m => m + l.unit) : l.unit ? `${v} ${l.unit}` : v;
};

export function SheetView({ onBack }: { onBack: () => void }) {
  const [text, setText] = useState(() => pref.get('sheet', ''));
  const [was, setWas] = useState<string | null>(null);
  const [say, setSay] = useState('');
  const [rates, setRates] = useState(0);
  const out = useRef<HTMLDivElement>(null);
  const lines = useMemo(() => sheet(text, L), [text, rates]);
  const waits = lines.some(l => l.pending);
  useEffect(() => { if (waits) loadRates().then(r => { if (r) setRates(n => n + 1); }); }, [waits]);
  const write = (t: string) => { setText(t); pref.set('sheet', t); };
  const copy = (t: string) => { navigator.clipboard.writeText(t).then(() => { setSay(T.copied); setTimeout(() => setSay(''), 1600); }, () => {}); };
  const all = () => copy(text.split('\n').map((l, i) => (shown(lines[i]) ? `${l.trimEnd()}\t${shown(lines[i])}` : l)).join('\n'));
  return (
    <div className="lch slab rimmed sheet" onKeyDown={e => { if (e.key === 'Escape') { e.preventDefault(); onBack(); } }}>
      <div className="sbar">
        <button type="button" className="bk" onClick={onBack} aria-label={T.back} title={T.back}><Ic n="back" sw={2} /></button>
        <span className="chip"><Ic n="calc" sw={1.8} />{T.title}</span>
        <span className="sp" />
        {was !== null && !text ? <button type="button" className="tlday" onClick={() => { write(was); setWas(null); }}>{T.undo}</button>
          : text && <><button type="button" className="tlday" onClick={all}>{T.copy}</button><button type="button" className="tlday" onClick={() => { setWas(text); write(''); }}>{T.clear}</button></>}
      </div>
      <div className="shpage">
        <textarea autoFocus wrap="off" spellCheck={false} value={text} placeholder={T.ph} aria-label={T.page} onChange={e => write(e.target.value)} onScroll={e => { if (out.current) out.current.scrollTop = e.currentTarget.scrollTop; }} />
        <div className="shout" ref={out} role="group" aria-label={T.results}>
          {lines.map((l, i) => { const s = shown(l); return s && s !== '…' ? <button type="button" key={i} title={T.tip} onClick={() => copy(l.value !== null ? String(l.value) : s)}>{s}</button> : <span key={i}>{s}</span>; })}
        </div>
      </div>
      {say && <div className="tlsay" role="status">{say}</div>}
    </div>
  );
}
