import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { lang } from '../ui/bridge';
import { T as ALL_T } from '../i18n/settings/account';

const L = lang();
const T = ALL_T[L];

type CloudStatus = {
  configured: boolean;
  projectUrl: string;
  signedIn: boolean;
  email: string;
  emailVerified: boolean;
  lastSyncMs: number;
};

function collectPrefs(): Record<string, string> {
  const out: Record<string, string> = {};
  for (let i = 0; i < localStorage.length; i++) {
    const k = localStorage.key(i);
    if (k && k.startsWith('fm.')) {
      const v = localStorage.getItem(k);
      if (v !== null) out[k] = v;
    }
  }
  return out;
}

export function AccountTab({ onRestored }: { onRestored?: () => void }) {
  const [st, setSt] = useState<CloudStatus | null>(null);
  const [url, setUrl] = useState('');
  const [mode, setMode] = useState<'in' | 'up'>('in');
  const [email, setEmail] = useState('');
  const [pw, setPw] = useState('');
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState('');
  const [err, setErr] = useState('');

  useEffect(() => {
    invoke<CloudStatus>('cloud_status').then(s => {
      if (s) {
        setSt(s);
        setUrl(s.projectUrl || '');
      }
    }, () => {});
  }, []);

  const clear = () => { setMsg(''); setErr(''); };

  const saveUrl = async () => {
    clear(); setBusy(true);
    try {
      const s = await invoke<CloudStatus>('cloud_set_url', { url });
      setSt(s); setUrl(s.projectUrl); setMsg(T.urlSaved);
    } catch (e) { setErr(String(e)); } finally { setBusy(false); }
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault(); clear(); setBusy(true);
    try {
      if (mode === 'up') {
        const res = await invoke<{ needsConfirm: boolean; status: CloudStatus }>('cloud_signup', { email, password: pw });
        setSt(res.status);
        setMsg(T.confirmSent);
        setPw('');
      } else {
        const s = await invoke<CloudStatus>('cloud_signin', { email, password: pw });
        setSt(s); setPw('');
      }
    } catch (ex) { setErr(String(ex)); } finally { setBusy(false); }
  };

  const resend = async () => {
    clear();
    if (!email.trim()) { setErr(T.needEmail); return; }
    setBusy(true);
    try { await invoke('cloud_resend', { email }); setMsg(T.resendSent); } catch (e) { setErr(String(e)); } finally { setBusy(false); }
  };

  const recover = async () => {
    clear();
    if (!email.trim()) { setErr(T.needEmail); return; }
    setBusy(true);
    try { await invoke('cloud_recover', { email }); setMsg(T.resetSent); } catch (e) { setErr(String(e)); } finally { setBusy(false); }
  };

  const signOut = async () => {
    clear(); setBusy(true);
    try { const s = await invoke<CloudStatus>('cloud_signout'); setSt(s); setMsg(T.signedOut); } catch (e) { setErr(String(e)); } finally { setBusy(false); }
  };

  const push = async () => {
    clear(); setBusy(true);
    try {
      const s = await invoke<CloudStatus>('cloud_push', { prefs: collectPrefs() });
      setSt(s); setMsg(T.pushed);
    } catch (e) { setErr(String(e)); } finally { setBusy(false); }
  };

  const pull = async () => {
    clear(); setBusy(true);
    try {
      const r = await invoke<{ prefs: Record<string, string>; items: number; status: CloudStatus }>('cloud_pull');
      for (const [k, v] of Object.entries(r.prefs || {})) {
        if (k.startsWith('fm.') && typeof v === 'string') localStorage.setItem(k, v);
      }
      setSt(r.status); setMsg(T.pulled(r.items)); onRestored?.();
    } catch (e) { setErr(String(e)); } finally { setBusy(false); }
  };

  const last = st && st.lastSyncMs > 0
    ? T.lastSync(new Date(st.lastSyncMs).toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US'))
    : T.neverSynced;

  return (
    <div className="acct-wrap">
      <div className="field">
        <div className="ft">
          <span className="fth"><b>{T.title}</b></span>
          <small>{T.sub}</small>
        </div>
      </div>

      <div className="acct-card">
        <div className="acct-note">
          <Ic n="shield" sw={1.9} size={15} />
          <span>{T.safeNote}</span>
        </div>

        <label className="acct-lbl">{T.urlTitle}</label>
        <small className="acct-hint">{T.urlSub}</small>
        <div className="acct-row">
          <input value={url} placeholder={T.urlPh} spellCheck={false} onChange={e => setUrl(e.target.value)} />
          <button className="btn sm" disabled={busy} onClick={saveUrl}>{T.saveUrl}</button>
        </div>
      </div>

      {st?.configured && !st.signedIn && (
        <form className="acct-card" onSubmit={submit}>
          <div className="seg">
            <button type="button" className={mode === 'in' ? 'on' : ''} aria-pressed={mode === 'in'} onClick={() => { setMode('in'); clear(); }}>{T.signIn}</button>
            <button type="button" className={mode === 'up' ? 'on' : ''} aria-pressed={mode === 'up'} onClick={() => { setMode('up'); clear(); }}>{T.signUp}</button>
          </div>
          <label className="acct-lbl">{T.email}</label>
          <input type="email" required value={email} placeholder={T.emailPh} onChange={e => setEmail(e.target.value)} />
          <label className="acct-lbl">{T.password}</label>
          <input type="password" required minLength={8} value={pw} placeholder={T.passwordPh} onChange={e => setPw(e.target.value)} />
          <div className="acct-acts">
            <button type="submit" className="btn" disabled={busy}>{mode === 'up' ? T.signUp : T.signIn}</button>
            <button type="button" className="btn ghost sm" disabled={busy} onClick={resend}>{T.resend}</button>
            <button type="button" className="btn ghost sm" disabled={busy} onClick={recover}>{T.forgot}</button>
          </div>
        </form>
      )}

      {st?.signedIn && (
        <div className="acct-card">
          <div className="acct-head">
            <div>
              <b>{st.email}</b>
              <small>{last}</small>
            </div>
            <span className={'acct-badge' + (st.emailVerified ? ' ok' : '')}>
              <Ic n={st.emailVerified ? 'check' : 'alert'} sw={2.2} size={12} />
              {st.emailVerified ? T.verified : T.unverified}
            </span>
          </div>
          <div className="acct-acts">
            <button type="button" className="btn" disabled={busy || !st.emailVerified} onClick={push}><Ic n="upload" sw={1.9} size={14} />{T.push}</button>
            <button type="button" className="btn ghost" disabled={busy} onClick={pull}><Ic n="down" sw={1.9} size={14} />{T.pull}</button>
            <button type="button" className="btn ghost sm" disabled={busy} onClick={signOut}>{T.signOut}</button>
          </div>
        </div>
      )}

      {msg && <p className="acct-ok" role="status">{msg}</p>}
      {err && <p className="err" role="alert">{err}</p>}
    </div>
  );
}
