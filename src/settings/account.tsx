// The account: in through one somebody has already (Google, Discord, GitHub) or with an email address, a second step if wanted, and the
// backup that only its owner opens.
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { Logo } from '../ui/logo';
import { emit, lang } from '../ui/bridge';
import { collectPrefs } from '../ui/prefs';
import { T as ALL_T } from '../i18n/settings/account';
import { Toggle } from './field';
import { Handle } from '../call/people';
import { M, room, type Snap, Face } from '../call/parts';
import { learn } from '../call/looks';
import { ProfileCard } from './lunacard';

const L = lang();
const T = ALL_T[L];

type CloudStatus = {
  configured: boolean; signedIn: boolean; step: boolean; way?: string; need?: '' | 'make' | 'open'; email: string; name: string; second: boolean; locked: boolean; again: boolean; hasCode: boolean;
  backup: string; newer: boolean; call: boolean; callHere: boolean; callKnown: boolean; lastSyncMs: number; /** What is set on one PC is set on the others. */ sync?: boolean;
};
type Mode = 'in' | 'up' | 'verify' | 'forgot' | 'reset';
/** What is open under "safety". */
type Panel = '' | 'code' | 'scan' | 'off' | 'password' | 'delete';
/** The accounts elsewhere one can come in with; which of them are on, the service says. */
const WAYS: Record<string, { name: string; art: React.ReactNode }> = {
  google: { name: 'Google', art: <svg viewBox="0 0 24 24"><path fill="#4285F4" d="M23.5 12.27c0-.85-.08-1.67-.22-2.45H12v4.63h6.45a5.5 5.5 0 0 1-2.39 3.62v3h3.87c2.26-2.08 3.57-5.15 3.57-8.8z" /><path fill="#34A853" d="M12 24c3.24 0 5.96-1.07 7.94-2.91l-3.87-3c-1.08.72-2.45 1.15-4.07 1.15-3.13 0-5.78-2.11-6.73-4.96H1.28v3.09A12 12 0 0 0 12 24z" /><path fill="#FBBC05" d="M5.27 14.28a7.2 7.2 0 0 1 0-4.56V6.62H1.28a12 12 0 0 0 0 10.76z" /><path fill="#EA4335" d="M12 4.76c1.76 0 3.34.61 4.59 1.8l3.43-3.43A11.97 11.97 0 0 0 1.28 6.62l3.99 3.1C6.22 6.87 8.87 4.76 12 4.76z" /></svg> },
  discord: { name: 'Discord', art: <svg viewBox="0 0 24 24"><path fill="#5865F2" d="M20.32 4.37A19.8 19.8 0 0 0 15.43 2.86a.07.07 0 0 0-.08.04c-.21.37-.44.86-.61 1.25a18.3 18.3 0 0 0-5.49 0 12.6 12.6 0 0 0-.61-1.25.08.08 0 0 0-.08-.04 19.7 19.7 0 0 0-4.88 1.51.07.07 0 0 0-.03.03C.53 9.05-.32 13.58.1 18.06a.08.08 0 0 0 .03.05 19.9 19.9 0 0 0 5.99 3.03.08.08 0 0 0 .08-.03c.46-.63.87-1.3 1.23-1.99a.08.08 0 0 0-.04-.11 13.1 13.1 0 0 1-1.87-.89.08.08 0 0 1-.01-.13l.37-.29a.07.07 0 0 1 .08-.01c3.93 1.79 8.18 1.79 12.06 0a.07.07 0 0 1 .08.01l.37.29a.08.08 0 0 1-.01.13c-.6.35-1.22.64-1.87.89a.08.08 0 0 0-.04.11c.36.7.77 1.36 1.23 1.99a.08.08 0 0 0 .08.03 19.8 19.8 0 0 0 6-3.03.08.08 0 0 0 .03-.05c.5-5.18-.84-9.67-3.55-13.66a.06.06 0 0 0-.03-.03zM8.02 15.33c-1.18 0-2.16-1.09-2.16-2.42s.96-2.42 2.16-2.42c1.21 0 2.18 1.1 2.16 2.42 0 1.33-.96 2.42-2.16 2.42zm7.97 0c-1.18 0-2.16-1.09-2.16-2.42s.96-2.42 2.16-2.42c1.21 0 2.18 1.1 2.16 2.42 0 1.33-.95 2.42-2.16 2.42z" /></svg> },
  github: { name: 'GitHub', art: <svg viewBox="0 0 24 24"><path fill="currentColor" d="M12 .3a12 12 0 0 0-3.79 23.39c.6.11.82-.26.82-.58v-2.23c-3.34.73-4.04-1.42-4.04-1.42-.55-1.39-1.33-1.76-1.33-1.76-1.09-.75.08-.73.08-.73 1.21.09 1.84 1.24 1.84 1.24 1.07 1.84 2.81 1.31 3.5 1 .1-.78.42-1.31.76-1.61-2.67-.3-5.47-1.33-5.47-5.93 0-1.31.47-2.38 1.24-3.22-.13-.3-.54-1.52.11-3.18 0 0 1.01-.32 3.3 1.23a11.5 11.5 0 0 1 6.01 0c2.29-1.55 3.3-1.23 3.3-1.23.65 1.66.24 2.88.12 3.18.77.84 1.23 1.91 1.23 3.22 0 4.61-2.8 5.63-5.48 5.92.43.37.82 1.1.82 2.22v3.29c0 .32.21.7.82.58A12 12 0 0 0 12 .3z" /></svg> },
};
type Scan = { size: number; path: string; secret: string };

const when = (x: string | number) => new Date(x).toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US', { dateStyle: 'medium', timeStyle: 'short' });
const six = (s: string) => s.replace(/\D/g, '').slice(0, 6);
function passwordScore(pw: string): number {
  const n = [pw.length >= 8, pw.length >= 12, /[A-Z]/.test(pw) && /[a-z]/.test(pw), /\d/.test(pw) || /[^A-Za-z0-9]/.test(pw)].filter(Boolean).length;
  return pw ? Math.max(1, n) : 0;
}

function Code({ value, onChange, label = T.codeLabel }: { value: string; onChange: (v: string) => void; label?: string }) {
  return <label className="acct-field"><span className="acct-lbl">{label}</span><input className="acct-code" inputMode="numeric" autoComplete="one-time-code" required value={value} placeholder={T.codePh} onChange={e => onChange(six(e.target.value))} /></label>;
}
function Email({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return <label className="acct-field"><span className="acct-lbl">{T.email}</span><span className="acct-input"><input type="email" required value={value} placeholder={T.emailPh} autoComplete="email" onChange={e => onChange(e.target.value)} /></span></label>;
}
function Password({ value, onChange, label = T.password, fresh, side }: { value: string; onChange: (v: string) => void; label?: string; fresh?: boolean; side?: React.ReactNode }) {
  const [show, setShow] = useState(false), score = fresh ? passwordScore(value) : 0;
  return (
    <div className="acct-field">
      <span className="acct-lbl-row"><span className="acct-lbl">{label}</span>{side}</span>
      <div className="acct-input">
        <input aria-label={label} type={show ? 'text' : 'password'} required minLength={8} value={value} placeholder={T.passwordPh} autoComplete={fresh ? 'new-password' : 'current-password'} onChange={e => onChange(e.target.value)} />
        <button type="button" className={'acct-eye' + (show ? ' on' : '')} aria-label={show ? T.hidePw : T.showPw} onClick={() => setShow(v => !v)}><Ic n="eye" size={15} sw={1.9} /></button>
      </div>
      {score > 0 && <div className="acct-meter" aria-live="polite"><div className={`acct-bars s${score}`}>{[1, 2, 3, 4].map(i => <span key={i} className="acct-bar" />)}</div><span className="acct-meter-lbl">{T.strength[score - 1]}</span></div>}
    </div>
  );
}
function Rescue({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return <label className="acct-field"><span className="acct-lbl">{T.rescue}</span><input className="acct-code long" required value={value} placeholder="XXXX-XXXX-XXXX-XXXX-XXXX" spellCheck={false} autoComplete="off" onChange={e => onChange(e.target.value.toUpperCase().slice(0, 32))} /></label>;
}
function Head({ icon, title, sub }: { icon: string; title: string; sub: string }) {
  return <div className="acct-vhead"><div className="acct-vicon" aria-hidden="true"><Ic n={icon} size={20} sw={1.9} /></div><div><h3>{title}</h3><p>{sub}</p></div></div>;
}
/** Pressed twice for what cannot be taken back. */
function Sure({ ask, sure, disabled, className, onSure }: { ask: string; sure: string; disabled: boolean; className: string; onSure: () => void }) {
  const [on, setOn] = useState(false);
  return <button type="button" className={className} disabled={disabled} onBlur={() => setOn(false)} onClick={() => { if (on) { setOn(false); onSure(); } else setOn(true); }}>{on ? sure : ask}</button>;
}

export function AccountTab({ onRestored }: { onRestored?: () => void }) {
  const [st, setSt] = useState<CloudStatus | null>(null);
  const [mode, setMode] = useState<Mode>('up');
  const [panel, setPanel] = useState<Panel>('');
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const [pw, setPw] = useState('');
  const [old, setOld] = useState('');
  const [code, setCode] = useState('');
  const [lost, setLost] = useState(false);
  const [mine, setMine] = useState('');
  const [then, setThen] = useState(false);
  const [scan, setScan] = useState<Scan | null>(null);
  const [ways, setWays] = useState<string[] | null>(null);
  const [far, setFar] = useState('');
  const [out, setOut] = useState('');
  const [callToo, setCallToo] = useState(true);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState('');
  const [err, setErr] = useState('');
  // one person, one profile: the one made in MoonCall
  const [mooncall, setMooncall] = useState<Snap['me']>();
  const [chats, setChats] = useState<{ on: boolean; quiet: boolean; size: number; room: number } | null>(null);
  const inside = !!st?.signedIn;
  useEffect(() => { if (inside) invoke<Snap | null>('call_state').then(s => { if (s?.me) { learn(s); setMooncall(s.me); } }, () => {}); }, [inside]);
  useEffect(() => { if (!inside) return; const ask = () => { invoke<typeof chats>('cloud_chats').then(setChats, () => {}); }; ask(); addEventListener('focus', ask); return () => removeEventListener('focus', ask); }, [inside]);

  const load = useCallback(() => { invoke<CloudStatus | null>('cloud_status').then(s => { if (s) setSt(s); }, () => {}); }, []);
  // a backup made by itself meanwhile shows when the window is looked at again
  useEffect(() => { load(); addEventListener('focus', load); return () => removeEventListener('focus', load); }, [load]);

  // which ways in are on now; asked only while nobody is signed in
  const asks = !!st && st.configured && !st.signedIn;
  const askWays = useCallback(() => { setFar(''); invoke<string[]>('cloud_ways').then(w => setWays(w ?? []), e => setFar(String(e))); }, []);
  useEffect(() => { if (asks) askWays(); }, [asks, askWays]);
  // leaving the page ends the wait for the browser
  useEffect(() => () => { invoke('cloud_way_stop').catch(() => {}); }, []);

  const clear = () => { setMsg(''); setErr(''); };
  const go = (m: Mode) => { setMode(m); setCode(''); clear(); };
  const open = (p: Panel) => { setPanel(p); setCode(''); setPw(''); setOld(''); clear(); };
  /** One thing at a time; what goes wrong is said in words. */
  const run = async (f: () => Promise<string | void>) => {
    clear(); setBusy(true);
    try { setMsg((await f()) || ''); } catch (e) { setErr(String(e)); }
    setBusy(false);
  };
  const form = (f: () => Promise<string | void>) => (e: React.FormEvent) => { e.preventDefault(); run(f); };
  /** Signed in: the first backup is made at once; one that is there already is offered. */
  const came = async (s: CloudStatus) => {
    setSt(s); setCode(''); setLost(false);
    if (!s.signedIn) return;
    setPw('');
    if (!s.locked && !s.need && !s.backup) setSt(await invoke<CloudStatus>('cloud_push', { prefs: collectPrefs() }));
  };
  const through = (way: string) => run(async () => {
    setOut(way);
    try { const s = await invoke<CloudStatus | null>('cloud_way', { way }); if (s) await came(s); } finally { setOut(''); }
  });
  const push = () => run(async () => { setSt(await invoke<CloudStatus>('cloud_push', { prefs: collectPrefs() })); return T.pushed; });
  const pull = (call: boolean) => run(async () => {
    const r = await invoke<{ prefs: Record<string, string>; status: CloudStatus }>('cloud_pull', { call });
    for (const [k, v] of Object.entries(r.prefs || {})) if (k.startsWith('fm.') && typeof v === 'string') localStorage.setItem(k, v);
    setSt(r.status);
    onRestored?.();
    return T.pulled;
  });
  const signOut = (then?: Mode) => run(async () => { const was = st!.way ? '' : st!.email; setSt(await invoke<CloudStatus>('cloud_signout')); setMode(then ?? 'in'); setEmail(was); setPanel(''); return then ? '' : T.signedOut; });
  const startScan = async () => { setScan(await invoke<Scan>('cloud_second_start')); open('scan'); };
  const makeCode = (second: boolean) => run(async () => {
    const r = await invoke<{ code: string; status: CloudStatus }>('cloud_new_code');
    setSt(r.status); open('code'); setMine(r.code); setThen(second);
  });

  const said = <>{msg && <p className="acct-ok" role="status">{msg}</p>}{err && <p className="err" role="alert">{err}</p>}</>;

  if (st?.signedIn) {
    const title = st.name || st.email;
    const row = (icon: string, t: string, sub: string, act: React.ReactNode) => <div className="acct-row"><Ic n={icon} size={17} sw={1.8} /><div><b>{t}</b><small>{sub}</small></div>{act}</div>;
    const btn = (t: string, f: () => void, on = true) => <button type="button" className="btn ghost sm" disabled={busy || !on} onClick={f}>{t}</button>;
    const cancel = <button type="button" className="btn ghost" disabled={busy} onClick={() => open('')}>{T.cancel}</button>;
    // everybody can leave, also with a backup that does not open or has no password yet; who has no password for the account shows it in the browser
    const goRow = row('trash', T.del, T.delSub, btn(T.del, () => open('delete')));
    const goPanel = (
      <form className="acct-panel" onSubmit={form(async () => {
        if (st.way) setOut(st.way);
        try { const s = await invoke<CloudStatus | null>('cloud_delete', { password: old }); if (!s) return; setSt(s); setMode('up'); open(''); return T.deleted; } finally { setOut(''); }
      })}>
        <Head icon="trash" title={T.del} sub={st.way ? (out ? T.waitSub(WAYS[st.way]?.name ?? st.way) : T.delWay(WAYS[st.way]?.name ?? st.way)) : T.delSub} />
        {!st.way && <Password value={old} onChange={setOld} />}
        <div className="acct-acts"><button type="submit" className="btn danger" disabled={busy}>{T.delGo}</button>{out ? <button type="button" className="btn ghost" onClick={() => { invoke('cloud_way_stop').catch(() => {}); }}>{T.cancel}</button> : cancel}</div>
      </form>
    );
    return (
      <div className="acct-wrap">
        <div className="acct-profile">
          {mooncall ? <Face who={mooncall.id} hue={mooncall.hue} on size={46} /> : <div className="acct-avatar" aria-hidden="true">{title.slice(0, 2).toUpperCase()}</div>}
          <div className="acct-pinfo"><b>{mooncall?.name || title}</b>{(st.name || st.way) && <small>{st.name ? st.email : ''}{st.name && st.way ? ' · ' : ''}{st.way ? T.through(WAYS[st.way]?.name ?? st.way) : ''}</small>}</div>
          {st.second && <span className="acct-badge ok"><Ic n="shield" sw={2.2} size={12} />{T.second}</span>}
          <button type="button" className="btn ghost sm" disabled={busy} onClick={() => signOut()}>{T.signOut}</button>
        </div>

        {!st.again && <ProfileCard who={(mooncall?.name || st.name || '').split(' ')[0]} />}
        {!st.again && <div className="acct-card of"><Handle /></div>}

        {st.again && (
          <div className="acct-card">
            <Head icon="lock" title={T.againTitle} sub={T.againSub} />
            <button type="button" className="btn acct-submit" disabled={busy} onClick={() => signOut('in')}>{T.signIn}</button>
          </div>
        )}

        {!st.again && st.need && (
          <form className="acct-card" onSubmit={form(async () => { const s = await invoke<CloudStatus>('cloud_lock', { password: pw }); await came(s); return st.need === 'open' ? T.unlocked : T.ownDone; })}>
            <Head icon="lock" title={st.need === 'open' ? T.ownOpenTitle : T.ownTitle} sub={st.need === 'open' ? T.ownOpenSub : T.ownSub} />
            <Password value={pw} onChange={setPw} label={T.own} fresh={st.need === 'make'} />
            <button type="submit" className="btn acct-submit" disabled={busy}>{st.need === 'open' ? T.unlock : T.ownGo}</button>
          </form>
        )}
        {!st.again && st.locked && (
          <form className="acct-card" onSubmit={form(async () => { setSt(await invoke<CloudStatus>('cloud_unlock', { code })); setCode(''); return T.unlocked; })}>
            <Head icon="lock" title={st.need ? T.ownLost : T.lockedTitle} sub={st.need ? T.ownLostSub : T.lockedSub} />
            <Rescue value={code} onChange={setCode} />
            <button type="submit" className="btn acct-submit" disabled={busy}>{T.unlock}</button>
            <div className="acct-foot"><Sure className="acct-link" disabled={busy} ask={T.fresh} sure={T.freshSure} onSure={() => run(async () => { setSt(await invoke<CloudStatus>('cloud_fresh')); return T.pushed; })} /></div>
          </form>
        )}

        {!st.again && !st.locked && !st.need && st.newer && (
          <div className="acct-card">
            <Head icon="down" title={T.offerTitle} sub={T.offerSub(when(st.backup))} />
            {st.call && !st.callHere && <div className="acct-row"><Ic n="phone" size={17} sw={1.8} /><div><b>{T.callToo}</b><small>{T.callTooSub}{st.callKnown && callToo ? ' ' + T.callOver : ''}</small></div><Toggle on={callToo} onChange={setCallToo} label={T.callToo} /></div>}
            <div className="acct-acts">
              <button type="button" className="btn" disabled={busy} onClick={() => pull(callToo)}><Ic n="down" sw={1.9} size={14} />{T.bring}</button>
              <Sure className="btn ghost" disabled={busy} ask={T.keepThis} sure={T.keepSure} onSure={push} />
            </div>
          </div>
        )}
        {!st.again && !st.locked && !st.need && !st.newer && (
          <div className="acct-card">
            <div className="acct-shead"><div><b>{T.syncTitle}</b><small>{st.lastSyncMs > 0 ? T.lastSync(when(st.lastSyncMs)) : T.neverSynced}</small></div></div>
            {st.call && !st.callHere && <div className="acct-row"><Ic n="phone" size={17} sw={1.8} /><div><b>{T.callAway}</b><small>{T.callTooSub}{st.callKnown ? ' ' + T.callOver : ''}</small></div>{btn(T.callHere, () => pull(true))}</div>}
            <div className="acct-acts">
              <button type="button" className="btn" disabled={busy} onClick={push}><Ic n="upload" sw={1.9} size={14} />{T.push}</button>
              {st.backup && <button type="button" className="btn ghost" disabled={busy} onClick={() => pull(false)}><Ic n="down" sw={1.9} size={14} />{T.pull}</button>}
            </div>
            <div className="acct-row"><Ic n="refresh" size={17} sw={1.8} /><div><b>{T.same}</b><small>{T.sameSub}</small></div><Toggle on={st.sync !== false} onChange={on => run(async () => { setSt(await invoke<CloudStatus>('cloud_sync', { on })); })} label={T.same} /></div>
            {mooncall && chats && row('chats', T.chats, chats.on ? M.acUsed(room(chats.size), room(chats.room)) : T.chatsOff, btn(T.chatsGo, () => { invoke('call_open', { conv: null }).then(() => emit('call-setup', 'keep')).catch(() => {}); }))}
          </div>
        )}

        {!st.again && !st.locked && !st.need && (
          <div className="acct-card">
            {panel === '' && <>
              {row('doc', T.rescue, T.rescueSub, btn(st.hasCode ? T.rescueNew : T.rescueMake, () => makeCode(false)))}
              {row('shield', T.second, st.second ? T.secondOn : T.secondOff, st.second ? btn(T.turnOff, () => open('off')) : btn(T.turnOn, () => (st.hasCode ? run(startScan) : makeCode(true))))}
              {row('lock', st.way ? T.own : T.change, T.changeSub, btn(T.changeGo, () => open('password')))}
              {goRow}
            </>}
            {panel === 'code' && <>
              <Head icon="doc" title={T.rescue} sub={T.rescueSave} />
              <output className="acct-code long">{mine}</output>
              <div className="acct-acts">
                <button type="button" className="btn" disabled={busy} onClick={() => { setMine(''); if (then) run(startScan); else open(''); }}>{T.saved}</button>
                <button type="button" className="btn ghost" onClick={() => navigator.clipboard.writeText(mine).then(() => setMsg(T.copied), () => {})}><Ic n="copy" sw={1.9} size={14} />{T.copy}</button>
              </div>
            </>}
            {panel === 'scan' && scan && (
              <form className="acct-panel" onSubmit={form(async () => { setSt(await invoke<CloudStatus>('cloud_second_on', { code })); open(''); return T.secondDone; })}>
                <Head icon="shield" title={T.second} sub={T.scan} />
                <div className="acct-scan">
                  <svg viewBox={`-3 -3 ${scan.size + 6} ${scan.size + 6}`} role="img" aria-label={T.qr} shapeRendering="crispEdges"><path d={scan.path} /></svg>
                  <div><small>{T.scanText}</small><code>{scan.secret.replace(/(.{4})(?=.)/g, '$1 ')}</code><Code value={code} onChange={setCode} label={T.codeLabel} /></div>
                </div>
                <div className="acct-acts"><button type="submit" className="btn" disabled={busy}>{T.turnOn}</button>{cancel}</div>
              </form>
            )}
            {panel === 'off' && (
              <form className="acct-panel" onSubmit={form(async () => { setSt(await invoke<CloudStatus>('cloud_second_off', { code })); open(''); return T.secondGone; })}>
                <Head icon="shield" title={T.second} sub={T.offSub} />
                <Code value={code} onChange={setCode} />
                <div className="acct-acts"><button type="submit" className="btn" disabled={busy}>{T.turnOff}</button>{cancel}</div>
              </form>
            )}
            {panel === 'password' && (
              <form className="acct-panel" onSubmit={form(async () => { setSt(await invoke<CloudStatus>('cloud_password', { old, new: pw })); open(''); return T.changed; })}>
                <Password value={old} onChange={setOld} label={T.oldPassword} />
                <Password value={pw} onChange={setPw} label={T.newPassword} fresh />
                <div className="acct-acts"><button type="submit" className="btn" disabled={busy}>{T.changeGo}</button>{cancel}</div>
              </form>
            )}
            {panel === 'delete' && goPanel}
          </div>
        )}
        {!st.again && (st.locked || !!st.need) && <div className="acct-card">{panel === 'delete' ? goPanel : goRow}</div>}
        {said}
      </div>
    );
  }

  // a build without the service behind it says so, rather than taking a password it cannot use
  const shut = !!st && !st.configured;
  const tabs = <div className="seg acct-seg">{(['up', 'in'] as const).map(m => <button key={m} type="button" className={mode === m ? 'on' : ''} aria-pressed={mode === m} onClick={() => go(m)}>{m === 'up' ? T.signUp : T.signIn}</button>)}</div>;
  const byMail = !!ways?.includes('email'), others = ways?.filter(w => w in WAYS) ?? [];
  const elsewhere = others.length > 0 && (
    <div className="acct-ways">
      {others.map(w => <button key={w} type="button" className="btn ghost acct-way" disabled={busy} onClick={() => through(w)}><span aria-hidden="true">{WAYS[w].art}</span>{T.goWith(WAYS[w].name)}</button>)}
      {byMail && <div className="acct-or"><span>{T.orMail}</span></div>}
    </div>
  );
  // the pages with an email address in them, while that way is on
  const first = !shut && !st?.step && !out && (mode === 'up' || mode === 'in' || !byMail);
  const link = (t: string, f: () => void) => <button type="button" className="acct-link" disabled={busy} onClick={f}>{t}</button>;
  const submit = (t: string) => <button type="submit" className="btn acct-submit" disabled={busy}>{t}</button>;
  return (
    <div className="acct-wrap">
      <div className="acct-hero">
        <div className="acct-hero-top"><Logo size={42} /><div className="acct-hero-copy"><h2>{T.title}</h2><p>{T.sub}</p></div></div>
        <div className="acct-perks">
          <span className="acct-perk"><Ic n="palette" size={13} sw={2} />{T.perkLook}</span>
          <span className="acct-perk"><Ic n="link" size={13} sw={2} />{T.perkLinks}</span>
          <span className="acct-perk"><Ic n="shield" size={13} sw={2} />{T.perkSafe}</span>
        </div>
      </div>

      {shut && <p className="acct-card muted" role="status">{T.shut}</p>}
      {!shut && st?.step && (
        <form className="acct-card" onSubmit={form(async () => { const s = await invoke<CloudStatus>('cloud_step', { code, lost }); await came(s); return lost && s.signedIn ? T.codeSpent : ''; })}>
          <Head icon="shield" title={T.stepTitle} sub={lost ? T.lostSub : T.stepSub} />
          {lost ? <Rescue value={code} onChange={setCode} /> : <Code value={code} onChange={setCode} />}
          {submit(T.stepGo)}
          <div className="acct-foot">{link(lost ? T.useApp : T.lost, () => { setLost(!lost); setCode(''); clear(); })}{link(T.backToSignIn, () => run(async () => { setSt(await invoke<CloudStatus>('cloud_step_back')); go('in'); }))}</div>
        </form>
      )}
      {out && (
        <div className="acct-card">
          <Head icon="link" title={T.waitTitle} sub={T.waitSub(WAYS[out].name)} />
          <button type="button" className="btn ghost acct-submit" onClick={() => { invoke('cloud_way_stop').catch(() => {}); }}>{T.cancel}</button>
        </div>
      )}
      {first && !ways && (far
        ? <div className="acct-card"><p className="err" role="alert">{far}</p><button type="button" className="btn ghost acct-submit" onClick={askWays}>{T.again}</button></div>
        : <p className="acct-card muted" role="status">{T.asking}</p>)}
      {first && ways && !byMail && <div className="acct-card">{others.length ? <>{elsewhere}<p className="acct-note">{T.waysNote}</p></> : <p className="muted" role="status">{T.shut}</p>}</div>}
      {first && byMail && mode === 'up' && (
        <form className="acct-card" onSubmit={form(async () => { await invoke('cloud_signup', { email, password: pw, name }); setMode('verify'); return T.confirmSent; })}>
          {tabs}
          {elsewhere}
          <label className="acct-field"><span className="acct-lbl">{T.displayName}</span><span className="acct-input"><input required maxLength={40} value={name} placeholder={T.displayNamePh} autoComplete="name" onChange={e => setName(e.target.value)} /></span></label>
          <Email value={email} onChange={setEmail} />
          <Password value={pw} onChange={setPw} fresh />
          {submit(T.createSubmit)}
          <div className="acct-foot">{link(T.haveCode, () => go('verify'))}</div>
        </form>
      )}
      {first && byMail && mode === 'in' && (
        <form className="acct-card" onSubmit={form(async () => came(await invoke<CloudStatus>('cloud_signin', { email, password: pw })))}>
          {tabs}
          {elsewhere}
          <Email value={email} onChange={setEmail} />
          <Password value={pw} onChange={setPw} side={link(T.forgot, () => go('forgot'))} />
          {submit(T.signInSubmit)}
          <div className="acct-foot">{link(T.haveCode, () => go('verify'))}</div>
        </form>
      )}
      {!shut && !st?.step && byMail && mode === 'verify' && (
        <form className="acct-card" onSubmit={form(async () => { await came(await invoke<CloudStatus>('cloud_verify_otp', { email, token: code, password: pw })); return T.verifiedDone; })}>
          <Head icon="shield" title={T.verifyTitle} sub={T.verifySub(email.trim() || T.emailPh)} />
          <Email value={email} onChange={setEmail} />
          <Password value={pw} onChange={setPw} />
          <Code value={code} onChange={setCode} />
          {submit(T.verifySubmit)}
          <div className="acct-foot">{link(T.resend, () => (email.trim() ? run(async () => { await invoke('cloud_resend', { email }); return T.resendSent; }) : setErr(T.needEmail)))}{link(T.backToSignIn, () => go('in'))}</div>
        </form>
      )}
      {!shut && !st?.step && byMail && mode === 'forgot' && (
        <form className="acct-card" onSubmit={form(async () => { await invoke('cloud_recover', { email }); setPw(''); setMode('reset'); return T.resetSent; })}>
          <Head icon="lock" title={T.forgotTitle} sub={T.forgotSub} />
          <Email value={email} onChange={setEmail} />
          {submit(T.forgotSubmit)}
          <div className="acct-foot">{link(T.backToSignIn, () => go('in'))}</div>
        </form>
      )}
      {!shut && !st?.step && byMail && mode === 'reset' && (
        <form className="acct-card" onSubmit={form(async () => { const s = await invoke<CloudStatus>('cloud_reset', { email, token: code, password: pw }); await came(s); return s.signedIn ? T.resetDone : ''; })}>
          <Head icon="lock" title={T.resetTitle} sub={T.resetSub(email.trim())} />
          <Code value={code} onChange={setCode} />
          <Password value={pw} onChange={setPw} label={T.newPassword} fresh />
          {submit(T.resetSubmit)}
          <div className="acct-foot">{link(T.resend, () => go('forgot'))}{link(T.backToSignIn, () => go('in'))}</div>
        </form>
      )}
      {said}
    </div>
  );
}
