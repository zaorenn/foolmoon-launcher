// Ortak zaman çizelgesi: "what was I doing yesterday at two?" The pages, commands, folders, notes and downloads of every
// FoolMoon app on one line of the day, an hour at a time (src-tauri/src/seen.rs, foolmoon_core::recent). Kept on this PC only;
// turned off here, which deletes what was kept.
import { useEffect, useMemo, useRef, useState } from 'react';
import { lang, seen, type SeenHit } from '../../ui/bridge';
import { loose } from '../../ui/text';
import { Ic } from '../../ui/icons';
import * as i18n from '../../i18n/launcher/views/time';

const L = lang();
const T = i18n.T[L];
const locale = L === 'tr' ? 'tr-TR' : 'en-US';
const DAY = 86_400_000;
const ICON: Record<string, string> = { page: 'globe', command: 'term', folder: 'folder', note: 'pen', download: 'down' };
const APP: Record<string, string> = { moonbrowser: 'MoonBrowser', moonterm: 'MoonTerm', moonfiles: 'MoonFiles', moonnotes: 'MoonNotes', moonget: 'MoonGet' };

/** Midnight of the day `back` days before today. */
export const dayStart = (back: number, now = Date.now()) => { const d = new Date(now); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() - back); return d.getTime(); };
const dayName = (back: number) => back === 0 ? T.today : back === 1 ? T.yesterday : new Date(dayStart(back)).toLocaleDateString(locale, { weekday: 'short', day: 'numeric' });
const clock = (t: number) => new Date(t).toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });

/** The day's items by the hour, the latest hour first. Pure. */
export function byHour(list: SeenHit[], from: number, to: number) {
  const out: { hour: number; items: SeenHit[] }[] = [];
  for (const h of list.filter(i => i.at >= from && i.at < to).sort((a, b) => b.at - a.at)) {
    const hour = new Date(h.at).getHours();
    const last = out[out.length - 1];
    if (last?.hour === hour) last.items.push(h); else out.push({ hour, items: [h] });
  }
  return out;
}

export function TimeView({ onBack, hide, initial = 0 }: { onBack: () => void; hide: () => void; initial?: number }) {
  const [back, setBack] = useState(initial);
  const [all, setAll] = useState<SeenHit[]>([]);
  const [q, setQ] = useState('');
  const [keep, setKeep] = useState<boolean | null>(null);
  const [say, setSay] = useState('');
  const input = useRef<HTMLInputElement>(null);
  // a week back, read once; the day buttons only filter
  const load = () => seen.since(dayStart(6)).then(l => setAll(l ?? []), () => {});
  useEffect(() => { load(); seen.keep().then(setKeep, () => {}); }, []);
  const hours = useMemo(() => {
    const words = loose(q.trim()).split(/\s+/).filter(Boolean);
    const kept = all.filter(i => { const hay = loose(`${i.title} ${i.sub} ${T.kind[i.kind] ?? ''} ${APP[i.app] ?? ''}`); return words.every(w => hay.includes(w)); });
    return byHour(kept, dayStart(back), dayStart(back) + DAY);
  }, [all, back, q]);
  const tell = (s: string) => { setSay(s); setTimeout(() => setSay(''), 2500); };
  const open = (h: SeenHit) => {
    if (!h.opens) { navigator.clipboard.writeText(h.kind === 'page' ? h.sub : h.title).then(() => tell(T.copied), () => {}); return; }
    seen.open(h.app, h.at).then(hide, () => tell(T.gone));
  };
  const toggle = () => { const on = !keep; seen.keep(on).then(v => { setKeep(v); if (!v) setAll([]); }, () => {}); };
  const key = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') { e.preventDefault(); if (q) setQ(''); else onBack(); }
    if (e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) { e.preventDefault(); setBack(b => Math.max(0, Math.min(6, b + (e.key === 'ArrowLeft' ? 1 : -1)))); }
  };
  return (
    <div className="lch slab rimmed timeline" onKeyDown={key}>
      <div className="sbar">
        <button type="button" className="bk" onClick={onBack} aria-label={T.back} title={T.back}><Ic n="back" sw={2} /></button>
        <span className="chip"><Ic n="timer" sw={1.8} />{T.title}</span>
        <input ref={input} autoFocus value={q} placeholder={T.ph} spellCheck={false} onChange={e => setQ(e.target.value)} />
      </div>
      <div className="tldays" role="tablist">
        {[6, 5, 4, 3, 2, 1, 0].map(b => (
          <button key={b} role="tab" aria-selected={b === back} className={'tlday' + (b === back ? ' on' : '')} onClick={() => setBack(b)}>{dayName(b)}</button>
        ))}
        <span className="sp" />
        {keep !== null && <button type="button" className={'tlkeep' + (keep ? ' on' : '')} aria-pressed={keep} title={T.keepTip} onClick={toggle}>{keep ? T.keep : T.kept}</button>}
      </div>
      <div className="list tlbody">
        {hours.map(h => (
          <section key={h.hour}>
            <div className="sec">{String(h.hour).padStart(2, '0')}:00</div>
            {h.items.map(i => (
              <button type="button" className={'tlrow' + (i.opens ? '' : ' flat')} key={i.app + i.at} onClick={() => open(i)} title={i.opens ? '' : T.copy}>
                <span className="tlic"><Ic n={ICON[i.kind] ?? 'doc'} sw={1.8} size={14} /></span>
                <span className="tlt">{i.title}</span>
                <span className="tls">{(T.kind[i.kind] ?? i.kind) + ' · ' + (APP[i.app] ?? i.app)}</span>
                <span className="tlc">{clock(i.at)}</span>
              </button>
            ))}
          </section>
        ))}
        {!hours.length && <p className="hnone">{keep === false ? T.noneOff : T.none}</p>}
      </div>
      {say && <div className="tlsay">{say}</div>}
    </div>
  );
}
