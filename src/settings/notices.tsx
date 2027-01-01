// Settings ▸ Notifications: what the notch may read, who is silenced, who gets through a focus session, and what
// waits for its time. The rules are made on a notification's own card (src/notch/putoff.tsx) or here.

import { useState, type ReactNode } from 'react';
import { notices, type Message, type Notices, type Settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { TEXT } from '../i18n/settings/notices';
import { useNotices, when } from '../notch/putoff';
import { Field, Toggle } from './field';
import './notices.css';

type L10n = 'tr' | 'en';

export function NoticesTab({ L, s, save, go }: { L: L10n; s: Settings; save: (s: Settings) => void; go: (page: 'devices' | 'notch') => void }) {
  const T = TEXT[L], n = useNotices();
  const [name, setName] = useState(''), [what, setWhat] = useState<'quiet' | 'close'>('close'), [app, setApp] = useState('WhatsApp');
  const add = () => {
    const from = name.trim();
    if (what === 'close' && !from) return;
    (what === 'close' ? notices.close(app, from, true) : notices.quiet(app, from, 0)).then(() => setName(''), () => {});
  };
  const list = (rules: Notices['quiet'], none: string, off: (r: Notices['quiet'][number]) => void, offText: string) => rules.length
    ? <ul className="nt-list">{rules.map(r => (
      <Row key={r.app + '\u0001' + r.from} title={r.from || r.app} sub={[r.from ? r.app : T.whole, r.until ? T.until(when(r.until)) : ''].filter(Boolean).join(' · ')}>
        <button type="button" className="btn ghost sm" onClick={() => off(r)}>{offText}</button>
      </Row>
    ))}</ul>
    : <p className="muted note">{none}</p>;
  return (
    <>
      <p className="lead">{T.lead}</p>
      <Field title={T.chats} sub={T.chatsSub}><Toggle on={!!s.msg_watch} onChange={v => save({ ...s, msg_watch: v })} /></Field>
      {/* allowing every app's notifications turns reading on; with reading off it shows as off */}
      <Field title={T.all} sub={T.allSub}><Toggle on={!!s.msg_watch && !!s.msg_all} onChange={v => save({ ...s, msg_all: v, msg_watch: v || !!s.msg_watch })} /></Field>
      <Field title={T.codes} sub={T.codesSub}><Toggle on={!!s.msg_watch && !s.no_codes} onChange={v => save({ ...s, no_codes: !v, msg_watch: v || !!s.msg_watch })} /></Field>
      <Field title={T.phone} sub={T.phoneSub}><button type="button" className="btn ghost sm" onClick={() => go('devices')}><Ic n="mobile" sw={1.8} size={13} />{T.phoneGo}</button></Field>
      <div className="grp">{T.closeTitle}</div>
      <p className="muted note">{T.closeTitleSub}</p>
      {list(n.close, T.closeNone, r => notices.close(r.app, r.from, false), T.remove)}
      <div className="grp">{T.quietTitle}</div>
      <p className="muted note">{T.quietTitleSub}</p>
      {list(n.quiet, T.quietNone, r => notices.quiet(r.app, r.from, null), T.hear)}
      <form className="nt-add" onSubmit={e => { e.preventDefault(); add(); }}>
        <span className="seg" role="group" aria-label={T.add}>
          <button type="button" className={what === 'close' ? 'on' : ''} aria-pressed={what === 'close'} onClick={() => setWhat('close')}>{T.asClose}</button>
          <button type="button" className={what === 'quiet' ? 'on' : ''} aria-pressed={what === 'quiet'} onClick={() => setWhat('quiet')}>{T.asQuiet}</button>
        </span>
        <input className="inp" value={name} maxLength={80} placeholder={what === 'close' ? T.person : T.personOpt} aria-label={what === 'close' ? T.person : T.personOpt} onChange={e => setName(e.target.value)} />
        <input className="inp nt-app" value={app} maxLength={60} list="nt-apps" placeholder={T.app} aria-label={T.app} onChange={e => setApp(e.target.value)} />
        <datalist id="nt-apps">{['WhatsApp', 'Telegram', 'Discord', 'Signal', 'Messenger', 'Instagram', 'Slack', 'Teams', 'MoonCall', 'Mail', 'Outlook', 'Steam'].map(a => <option key={a} value={a} />)}</datalist>
        <button type="submit" className="btn sm" disabled={!app.trim() || (what === 'close' && !name.trim())}><Ic n="plus" sw={2} size={13} />{T.add}</button>
      </form>
      <div className="grp">{T.laterTitle}</div>
      <p className="muted note">{T.laterTitleSub}</p>
      {n.later.length
        ? <ul className="nt-list">{n.later.map(l => (
          <Row key={l.m.id} title={label(l.m)} sub={when(l.at) + ' · ' + l.m.text}>
            <button type="button" className="btn ghost sm" onClick={() => notices.later(l.m.id, true)}>{T.now}</button>
            <button type="button" className="btn ghost sm" onClick={() => notices.later(l.m.id, false)}>{T.forget}</button>
          </Row>
        ))}</ul>
        : <p className="muted note">{T.laterNone}</p>}
    </>
  );
}

const label = (m: Message) => (m.from ? `${m.from} · ${m.app}` : m.app);
const Row = ({ title, sub, children }: { title: string; sub: string; children: ReactNode }) => <li><span className="nt-n"><b>{title}</b><small>{sub}</small></span>{children}</li>;
