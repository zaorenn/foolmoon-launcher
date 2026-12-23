// The account: sign up with a code from the email, sign in (with a second step if wanted), and the backup that only its owner opens.
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { Logo } from '../ui/logo';
import { lang } from '../ui/bridge';
import { collectPrefs } from '../ui/prefs';
import { T as ALL_T } from '../i18n/settings/account';
import { Toggle } from './field';

const L = lang();
const T = ALL_T[L];

type CloudStatus = {
  configured: boolean; signedIn: boolean; step: boolean; email: string; name: string; second: boolean; locked: boolean; again: boolean; hasCode: boolean;
  backup: string; newer: boolean; call: boolean; callHere: boolean; callKnown: boolean; lastSyncMs: number;
};
type Mode = 'in' | 'up' | 'verify' | 'forgot' | 'reset';
/** What is open under "safety". */
type Panel = '' | 'code' | 'scan' | 'off' | 'password' | 'delete';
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
  const [callToo, setCallToo] = useState(true);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState('');
  const [err, setErr] = useState('');

  const load = useCallback(() => { invoke<CloudStatus | null>('cloud_status').then(s => { if (s) setSt(s); }, () => {}); }, []);
  // a backup made by itself meanwhile shows when the window is looked at again
  useEffect(() => { load(); addEventListener('focus', load); return () => removeEventListener('focus', load); }, [load]);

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
    if (!s.locked && !s.backup) setSt(await invoke<CloudStatus>('cloud_push', { prefs: collectPrefs() }));
  };
  const push = () => run(async () => { setSt(await invoke<CloudStatus>('cloud_push', { prefs: collectPrefs() })); return T.pushed; });
  const pull = (call: boolean) => run(async () => {
    const r = await invoke<{ prefs: Record<string, string>; status: CloudStatus }>('cloud_pull', { call });
    for (const [k, v] of Object.entries(r.prefs || {})) if (k.startsWith('fm.') && typeof v === 'string') localStorage.setItem(k, v);
    setSt(r.status);
    onRestored?.();
    return T.pulled;
  });
  const signOut = (then?: Mode) => run(async () => { const was = st!.email; setSt(await invoke<CloudStatus>('cloud_signout')); setMode(then ?? 'in'); setEmail(was); setPanel(''); return then ? '' : T.signedOut; });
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
    return (
      <div className="acct-wrap">
        <div className="acct-profile">
          <div className="acct-avatar" aria-hidden="true">{title.slice(0, 2).toUpperCase()}</div>
          <div className="acct-pinfo"><b>{title}</b>{st.name && <small>{st.email}</small>}</div>
          {st.second && <span className="acct-badge ok"><Ic n="shield" sw={2.2} size={12} />{T.second}</span>}
          <button type="button" className="btn ghost sm" disabled={busy} onClick={() => signOut()}>{T.signOut}</button>
        </div>

        {st.again && (
          <div className="acct-card">
            <Head icon="lock" title={T.againTitle} sub={T.againSub} />
            <button type="button" className="btn acct-submit" disabled={busy} onClick={() => signOut('in')}>{T.signIn}</button>
          </div>
        )}

        {!st.again && st.locked && (
          <form className="acct-card" onSubmit={form(async () => { setSt(await invoke<CloudStatus>('cloud_unlock', { code })); setCode(''); return T.unlocked; })}>
            <Head icon="lock" title={T.lockedTitle} sub={T.lockedSub} />
            <Rescue value={code} onChange={setCode} />
            <button type="submit" className="btn acct-submit" disabled={busy}>{T.unlock}</button>
            <div className="acct-foot"><Sure className="acct-link" disabled={busy} ask={T.fresh} sure={T.freshSure} onSure={() => run(async () => { setSt(await invoke<CloudStatus>('cloud_fresh')); return T.pushed; })} /></div>
          </form>
        )}

        {!st.again && !st.locked && st.newer && (
          <div className="acct-card">
            <Head icon="down" title={T.offerTitle} sub={T.offerSub(when(st.backup))} />
            {st.call && !st.callHere && <div className="acct-row"><Ic n="phone" size={17} sw={1.8} /><div><b>{T.callToo}</b><small>{T.callTooSub}{st.callKnown && callToo ? ' ' + T.callOver : ''}</small></div><Toggle on={callToo} onChange={setCallToo} label={T.callToo} /></div>}
            <div className="acct-acts">
              <button type="button" className="btn" disabled={busy} onClick={() => pull(callToo)}><Ic n="down" sw={1.9} size={14} />{T.bring}</button>
              <Sure className="btn ghost" disabled={busy} ask={T.keepThis} sure={T.keepSure} onSure={push} />
            </div>
          </div>
        )}
        {!st.again && !st.locked && !st.newer && (
          <div className="acct-card">
            <div className="acct-shead"><div><b>{T.syncTitle}</b><small>{st.lastSyncMs > 0 ? T.lastSync(when(st.lastSyncMs)) : T.neverSynced}</small></div></div>
            {st.call && !st.callHere && <div className="acct-row"><Ic n="phone" size={17} sw={1.8} /><div><b>{T.callAway}</b><small>{T.callTooSub}{st.callKnown ? ' ' + T.callOver : ''}</small></div>{btn(T.callHere, () => pull(true))}</div>}
            <div className="acct-acts">
              <button type="button" className="btn" disabled={busy} onClick={push}><Ic n="upload" sw={1.9} size={14} />{T.push}</button>
              {st.backup && <button type="button" className="btn ghost" disabled={busy} onClick={() => pull(false)}><Ic n="down" sw={1.9} size={14} />{T.pull}</button>}
            </div>
          </div>
        )}

        {!st.again && !st.locked && (
          <div className="acct-card">
            {panel === '' && <>
              {row('doc', T.rescue, T.rescueSub, btn(st.hasCode ? T.rescueNew : T.rescueMake, () => makeCode(false)))}
              {row('shield', T.second, st.second ? T.secondOn : T.secondOff, st.second ? btn(T.turnOff, () => open('off')) : btn(T.turnOn, () => (st.hasCode ? run(startScan) : makeCode(true))))}
              {row('lock', T.change, T.changeSub, btn(T.changeGo, () => open('password')))}
              {row('trash', T.del, T.delSub, btn(T.del, () => open('delete')))}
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
            {panel === 'delete' && (
              <form className="acct-panel" onSubmit={form(async () => { setSt(await invoke<CloudStatus>('cloud_delete', { password: old })); setMode('up'); open(''); return T.deleted; })}>
                <Head icon="trash" title={T.del} sub={T.delSub} />
                <Password value={old} onChange={setOld} />
                <div className="acct-acts"><button type="submit" className="btn danger" disabled={busy}>{T.delGo}</button>{cancel}</div>
              </form>
            )}
          </div>
        )}
        {said}
      </div>
    );
  }

  // a build without the service behind it says so, rather than taking a password it cannot use
  const shut = !!st && !st.configured;
  const tabs = <div className="seg acct-seg">{(['up', 'in'] as const).map(m => <button key={m} type="button" className={mode === m ? 'on' : ''} aria-pressed={mode === m} onClick={() => go(m)}>{m === 'up' ? T.signUp : T.signIn}</button>)}</div>;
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
        <form className="acct-card" onSubmit={form(async () => came(await invoke<CloudStatus>('cloud_step', { code, lost })))}>
          <Head icon="shield" title={T.stepTitle} sub={lost ? T.lostSub : T.stepSub} />
          {lost ? <Rescue value={code} onChange={setCode} /> : <Code value={code} onChange={setCode} />}
          {submit(T.stepGo)}
          <div className="acct-foot">{link(lost ? T.useApp : T.lost, () => { setLost(!lost); setCode(''); clear(); })}{link(T.backToSignIn, () => run(async () => { setSt(await invoke<CloudStatus>('cloud_step_back')); go('in'); }))}</div>
        </form>
      )}
      {!shut && !st?.step && mode === 'up' && (
        <form className="acct-card" onSubmit={form(async () => { await invoke('cloud_signup', { email, password: pw, name }); setMode('verify'); return T.confirmSent; })}>
          {tabs}
          <label className="acct-field"><span className="acct-lbl">{T.displayName}</span><span className="acct-input"><input required maxLength={40} value={name} placeholder={T.displayNamePh} autoComplete="name" onChange={e => setName(e.target.value)} /></span></label>
          <Email value={email} onChange={setEmail} />
          <Password value={pw} onChange={setPw} fresh />
          {submit(T.createSubmit)}
          <div className="acct-foot">{link(T.haveCode, () => go('verify'))}</div>
        </form>
      )}
      {!shut && !st?.step && mode === 'in' && (
        <form className="acct-card" onSubmit={form(async () => came(await invoke<CloudStatus>('cloud_signin', { email, password: pw })))}>
          {tabs}
          <Email value={email} onChange={setEmail} />
          <Password value={pw} onChange={setPw} side={link(T.forgot, () => go('forgot'))} />
          {submit(T.signInSubmit)}
          <div className="acct-foot">{link(T.haveCode, () => go('verify'))}</div>
        </form>
      )}
      {!shut && !st?.step && mode === 'verify' && (
        <form className="acct-card" onSubmit={form(async () => { await came(await invoke<CloudStatus>('cloud_verify_otp', { email, token: code, password: pw })); return T.verifiedDone; })}>
          <Head icon="shield" title={T.verifyTitle} sub={T.verifySub(email.trim() || T.emailPh)} />
          <Email value={email} onChange={setEmail} />
          <Password value={pw} onChange={setPw} />
          <Code value={code} onChange={setCode} />
          {submit(T.verifySubmit)}
          <div className="acct-foot">{link(T.resend, () => (email.trim() ? run(async () => { await invoke('cloud_resend', { email }); return T.resendSent; }) : setErr(T.needEmail)))}{link(T.backToSignIn, () => go('in'))}</div>
        </form>
      )}
      {!shut && !st?.step && mode === 'forgot' && (
        <form className="acct-card" onSubmit={form(async () => { await invoke('cloud_recover', { email }); setPw(''); setMode('reset'); return T.resetSent; })}>
          <Head icon="lock" title={T.forgotTitle} sub={T.forgotSub} />
          <Email value={email} onChange={setEmail} />
          {submit(T.forgotSubmit)}
          <div className="acct-foot">{link(T.backToSignIn, () => go('in'))}</div>
        </form>
      )}
      {!shut && !st?.step && mode === 'reset' && (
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
