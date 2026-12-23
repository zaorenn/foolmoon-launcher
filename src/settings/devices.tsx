// Settings ▸ Devices: Ay Köprüsü (Moon Bridge), which joins this PC to the user's phone and other PCs. MoonFiles'
// Ferry does the talking (src-tauri/src/phone.rs); this page turns it on, pairs, and sends things.

import { useEffect, useMemo, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { AnimatePresence, motion } from 'motion/react';
import { api, clip as clips, family, inbox, lang, on, type Device, type PhoneState } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/settings/devices';
import { Field, Toggle } from './field';
import { Beside } from './beside';
import './devices.css';

const T = i18n.T[lang()];
const APP_PAGE = 'https://github.com/zaorenn/moonfiles/releases';
const isPhone = (d: { os?: string }) => d.os === 'android' || d.os === 'ios';

/** The pairing link as a QR code: dark squares on white, whatever the theme (cameras read that best). */
function Qr({ rows }: { rows: string[] }) {
  const d = useMemo(() => rows.flatMap((r, y) => [...r.matchAll(/1+/g)].map(m => `M${m.index} ${y}h${m[0].length}v1h-${m[0].length}z`)).join(''), [rows]);
  return <svg className="dv-qr" viewBox={`0 0 ${rows.length} ${rows.length}`} role="img" aria-label={T.qr} shapeRendering="crispEdges"><path d={d} /></svg>;
}

/** A phone, a PC and the moon that goes between them. */
function Bridge({ on: lit }: { on: boolean }) {
  return (
    <svg className={'dv-art' + (lit ? ' on' : '')} viewBox="0 0 260 120" aria-hidden="true">
      <path className="arc" d="M52 62C84 8 160 8 190 48" />
      <g className="ph"><rect x="22" y="44" width="40" height="66" rx="9" /><path d="M37 103h10" /></g>
      <g className="pc"><rect x="146" y="40" width="96" height="58" rx="8" /><path d="M178 110h32M194 98v12" /><path className="nt" d="M178 40h32c0 6-3 9-8 9h-16c-5 0-8-3-8-9z" /></g>
      <circle className="moon" r="6.5"><animateMotion dur="3.6s" repeatCount="indefinite" keyPoints="0;1;0" keyTimes="0;.5;1" calcMode="spline" keySplines=".45 0 .55 1;.45 0 .55 1" path="M52 62C84 8 160 8 190 48" /></circle>
    </svg>
  );
}

function DeviceRow({ d, flash }: { d: Device; flash: (t: string, bad?: boolean) => void }) {
  const [busy, setBusy] = useState('');
  const [sure, setSure] = useState(false);
  const [ringing, setRinging] = useState(false);
  const run = (what: string, go: () => Promise<unknown>) => { setBusy(what); go().catch(e => flash(String(e), true)).finally(() => setBusy('')); };
  const files = () => run('files', () => invoke<number>('phone_send', { peer: d.id }).then(n => { if (n) flash(T.sent(n)); }));
  const clip = () => run('clip', () => clips.list().then(l => { const c = l[0]; if (!c || c.kind === 'image' || c.kind === 'files') { flash(T.noClip, true); return; } return inbox.ask(d.id, { msg: { type: 'clip', text: c.text } }).then(() => flash(T.clipSent)); }));
  const page = () => run('page', () => invoke<string>('device_do', { what: 'page', id: d.id, name: d.name }).then(t => flash(t)));
  const ring = () => run('ring', () => inbox.ask(d.id, { msg: { type: 'ring', on: !ringing } }).then(() => setRinging(r => !r)));
  useEffect(() => { if (!ringing) return; const t = setTimeout(() => setRinging(false), 30_000); return () => clearTimeout(t); }, [ringing]);
  const p = d.battery?.percent;
  return (
    <motion.li layout="position" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, x: 20 }} className={'dv-dev' + (d.here ? ' here' : '')}>
      <span className="dv-ic"><Ic n={isPhone(d) ? 'mobile' : 'screen'} sw={1.8} size={20} /></span>
      <span className="dv-n"><b>{d.name}</b><small><i />{d.here ? T.here : T.away}{p != null && <> · {lang() === 'tr' ? `%${p}` : `${p}%`}{d.battery?.charging ? ` · ${T.charging}` : ''}</>}</small></span>
      {sure ? <>
        <span className="dv-sure">{T.forgetSure}</span>
        <button className="btn danger" onClick={() => { setSure(false); run('forget', () => inbox.ask(d.id, { do: 'forget' })); }}>{T.forget}</button>
        <button className="btn ghost" onClick={() => setSure(false)}>{T.keep}</button>
      </> : <>
        {d.here && <button className="btn ghost" disabled={!!busy} onClick={files}><Ic n="upload" size={14} />{T.files}</button>}
        {d.here && <button className="ib" disabled={!!busy} onClick={page} title={T.page} aria-label={T.page}><Ic n="globe" sw={1.9} size={15} /></button>}
        {d.here && <button className="ib" disabled={!!busy} onClick={clip} title={T.clip} aria-label={T.clip}><Ic n="clip" sw={1.9} size={15} /></button>}
        {d.here && isPhone(d) && <button className={'ib' + (ringing ? ' on' : '')} aria-pressed={ringing} disabled={!!busy} onClick={ring} title={ringing ? T.ringOff : T.ring} aria-label={ringing ? T.ringOff : T.ring}><Ic n="vol" sw={1.9} size={15} /></button>}
        <button className="ib" onClick={() => setSure(true)} title={T.forget} aria-label={`${T.forget}: ${d.name}`}><Ic n="trash" sw={1.9} size={15} /></button>
      </>}
    </motion.li>
  );
}

export function DevicesTab({ flash }: { flash: (t: string, bad?: boolean) => void }) {
  const [st, setSt] = useState<PhoneState | null>(null);
  const [busy, setBusy] = useState('');
  const [copied, setCopied] = useState(false);
  const [seen, setSeen] = useState(false);
  const [adds, setAdds] = useState<'phone' | 'pc'>('phone');
  const load = () => invoke<PhoneState | null>('phone_state').then(s => s && setSt(s), () => {});
  useEffect(() => {
    load();
    const un = on<PhoneState>('phone', setSt);
    // a MoonFiles that was closed says nothing: looked at again now and then
    const t = setInterval(load, 5000);
    return () => { clearInterval(t); un.then(f => f()); };
  }, []);
  // who is on the network is asked anew when the page opens
  useEffect(() => { if (st?.on) inbox.ask(null, { do: 'refresh' }).catch(() => {}); }, [st?.on]);
  if (!st) return null;
  const doing = (what: string) => { setBusy(what); inbox.ask(null, { do: what }).then(load, e => flash(String(e), true)).finally(() => setBusy('')); };
  const install = () => { setBusy('install'); family.install('moonfiles').then(load, e => flash(String(e), true)).finally(() => setBusy('')); };
  const answer = (key: string, yes: boolean) => inbox.ask(null, { do: `${yes ? 'yes' : 'no'}:${key}` }).catch(e => flash(String(e), true));
  const asks = st.asks ?? [];
  if (!st.on) return (
    <section className="dv-hero">
      <Bridge on={false} />
      <h2>{T.lead}</h2>
      <ul>{([['chats', T.p1], ['clip', T.p2], ['mobile', T.p3]] as const).map(([n, t]) => <li key={n}><Ic n={n} sw={1.8} size={17} /><span>{t}</span></li>)}</ul>
      {st.installed
        ? <button className="btn dv-go" disabled={!!busy} onClick={() => doing('on')}>{busy ? T.turning : T.turnOn}</button>
        : <><button className="btn dv-go" disabled={!!busy} onClick={install}>{busy ? T.installing : T.install}</button><small>{T.need}</small></>}
      {st.problem && <p className="err" role="alert">{st.problem}</p>}
      <p className="dv-safe"><Ic n="lock" sw={1.8} size={13} />{T.safe}</p>
    </section>
  );
  const show = () => { doing('everyone'); setSeen(true); setTimeout(() => setSeen(false), 600_000); };
  const which = (
    <div className="seg" role="group" aria-label={T.addTitle}>
      {(['phone', 'pc'] as const).map(k => <button key={k} className={adds === k ? 'on' : ''} aria-pressed={adds === k} onClick={() => setAdds(k)}>{k === 'pc' ? T.aPc : T.aPhone}</button>)}
    </div>
  );
  const add = adds === 'pc' ? (
    <section className="dv-add" key="add">
      <div className="dv-two" aria-hidden="true"><Ic n="screen" sw={1.5} size={52} /><i /><Ic n="screen" sw={1.5} size={52} /></div>
      <div>
        <div className="dv-head"><h3>{T.addTitle}</h3>{which}</div>
        <ol><li>{T.c1}</li><li>{T.c2}</li><li>{T.c3}</li></ol>
        <div className="dv-btns"><button className="btn ghost" disabled={seen || !!busy} onClick={show}><Ic n="eye" size={14} />{seen ? T.shown : T.show}</button></div>
      </div>
    </section>
  ) : (
    <section className="dv-add" key="add">
      {st.qr?.length ? <Qr rows={st.qr} /> : <div className="dv-qr none">{T.noAddress}</div>}
      <div>
        <div className="dv-head"><h3>{T.addTitle}</h3>{which}</div>
        <ol><li>{T.s1}</li><li>{T.s2}</li><li>{T.s3}</li></ol>
        <div className="dv-btns">
          <button className="btn ghost" onClick={() => api.open(APP_PAGE).catch(e => flash(String(e), true))}><Ic n="down" size={14} />{T.getApp}</button>
          {st.link && <button className="btn ghost" onClick={() => { navigator.clipboard.writeText(st.link!).then(() => { setCopied(true); setTimeout(() => setCopied(false), 1600); }, () => {}); }}><Ic n={copied ? 'check' : 'copy'} size={14} />{copied ? T.copied : T.copyLink}</button>}
        </div>
      </div>
    </section>
  );
  const mine = (
    <section key="mine">
      <h3>{T.mine}</h3>
      {st.devices.length ? <ul className="dv-list"><AnimatePresence initial={false}>{[...st.devices].sort((a, b) => Number(b.here) - Number(a.here)).map(d => <DeviceRow key={d.id} d={d} flash={flash} />)}</AnimatePresence></ul> : <p className="dv-none">{T.none}</p>}
    </section>
  );
  return (
    <>
      <AnimatePresence>
        {asks.map(a => (
          <motion.section key={a.key} className="dv-ask" role="alertdialog" aria-label={a.title} initial={{ opacity: 0, y: -10 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, scale: 0.97 }}>
            <div><b>{a.title}</b>{a.lines.map(l => <small key={l}>{l}</small>)}</div>
            {a.code && <span className="dv-code">{a.code}</span>}
            <span className="dv-btns"><button className="btn ghost" onClick={() => answer(a.key, false)}>{a.no}</button><button className="btn" onClick={() => answer(a.key, true)}>{a.yes}</button></span>
          </motion.section>
        ))}
      </AnimatePresence>
      {st.devices.length ? [mine, <Beside key="beside" st={st} flash={flash} />, add] : [add, mine]}
      {st.nearby.length > 0 && <section>
        <h3>{T.near}</h3>
        <p className="dv-none">{T.nearSub}</p>
        <ul className="dv-list">{st.nearby.map(d => <li key={d.id} className="dv-dev here"><span className="dv-ic"><Ic n={isPhone(d) ? 'mobile' : 'screen'} sw={1.8} size={20} /></span><span className="dv-n"><b>{d.name}</b></span><button className="btn ghost" onClick={() => inbox.ask(d.id, { do: 'pair' }).catch(e => flash(String(e), true))}>{T.pair}</button></li>)}</ul>
      </section>}
      <Field title={T.on} sub={st.name ? `${T.onSub}. ${T.name(st.name)}` : T.onSub}><Toggle on label={T.on} onChange={() => { if (!busy) doing('off'); }} /></Field>
      <Field title={T.remote} sub={T.remoteSub}><Toggle on={st.remote} label={T.remote} onChange={v => { if (!busy) doing(v ? 'remote_on' : 'remote_off'); }} /></Field>
      {st.clips != null && <Field title={T.clips} sub={T.clipsSub}><Toggle on={st.clips} label={T.clips} onChange={v => { if (!busy) doing(v ? 'clips_on' : 'clips_off'); }} /></Field>}
      <Field title={T.everyone} sub={T.everyoneSub}><button className="btn ghost" disabled={seen || !!busy} onClick={show}>{seen ? T.shown : T.show}</button></Field>
      <p className="dv-safe"><Ic n="lock" sw={1.8} size={13} />{T.safe}</p>
    </>
  );
}
