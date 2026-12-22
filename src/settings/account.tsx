import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { Logo } from '../ui/logo';
import { lang } from '../ui/bridge';
import { T as ALL_T } from '../i18n/settings/account';

const L = lang();
const T = ALL_T[L];

type CloudStatus = {
  configured: boolean;
  projectUrl: string;
  signedIn: boolean;
  email: string;
  username: string;
  displayName: string;
  emailVerified: boolean;
  lastSyncMs: number;
};

type Mode = 'in' | 'up' | 'verify' | 'forgot' | 'reset';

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

function passwordScore(pw: string): number {
  if (!pw) return 0;
  let score = 0;
  if (pw.length >= 8) score++;
  if (pw.length >= 12) score++;
  if (/[A-Z]/.test(pw) && /[a-z]/.test(pw)) score++;
  if (/\d/.test(pw) || /[^A-Za-z0-9]/.test(pw)) score++;
  return Math.max(1, Math.min(4, score));
}

function initialsOf(st: CloudStatus): string {
  const src = (st.displayName || st.username || st.email || 'FM').trim();
  const parts = src.replace(/@.*/, '').split(/[\s._-]+/).filter(Boolean);
  if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
  return src.slice(0, 2).toUpperCase();
}

export function AccountTab({ onRestored }: { onRestored?: () => void }) {
  const [st, setSt] = useState<CloudStatus | null>(null);
  const [mode, setMode] = useState<Mode>('up');
  const [displayName, setDisplayName] = useState('');
  const [username, setUsername] = useState('');
  const [email, setEmail] = useState('');
  const [pw, setPw] = useState('');
  const [pw2, setPw2] = useState('');
  const [showPw, setShowPw] = useState(false);
  const [code, setCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState('');
  const [err, setErr] = useState('');

  useEffect(() => {
    invoke<CloudStatus>('cloud_status').then(s => {
      if (s) setSt(s);
    }, () => {});
  }, []);

  // a build without the service behind it says so, rather than taking a password it cannot use
  const shut = !!st && !st.configured && !st.signedIn;
  const clear = () => { setMsg(''); setErr(''); };
  const switchMode = (m: Mode) => { setMode(m); clear(); };

  const submitSignIn = async (e: React.FormEvent) => {
    e.preventDefault(); clear(); setBusy(true);
    try {
      const s = await invoke<CloudStatus>('cloud_signin', { email, password: pw });
      setSt(s); setPw('');
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const submitSignUp = async (e: React.FormEvent) => {
    e.preventDefault(); clear();
    if (pw !== pw2) { setErr(T.pwMismatch); return; }
    setBusy(true);
    try {
      const res = await invoke<{ needsConfirm: boolean; status: CloudStatus }>('cloud_signup', {
        email,
        password: pw,
        username,
        displayName,
      });
      setSt(res.status);
      setPw('');
      setPw2('');
      if (res.needsConfirm) {
        setMode('verify');
        setMsg(T.confirmSent);
      }
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const submitVerify = async (e: React.FormEvent) => {
    e.preventDefault(); clear();
    const cleanCode = code.replace(/\D/g, '');
    if (!email.trim()) { setErr(T.needEmail); return; }
    if (cleanCode.length < 6) { setErr(T.needCode); return; }
    setBusy(true);
    try {
      const s = await invoke<CloudStatus>('cloud_verify_otp', { email, token: cleanCode });
      setSt(s);
      setCode('');
      setMsg(T.verifiedDone);
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const resend = async () => {
    clear();
    if (!email.trim()) { setErr(T.needEmail); return; }
    setBusy(true);
    try {
      await invoke('cloud_resend', { email });
      setMsg(T.resendSent);
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const submitForgot = async (e: React.FormEvent) => {
    e.preventDefault(); clear();
    if (!email.trim()) { setErr(T.needEmail); return; }
    setBusy(true);
    try {
      await invoke('cloud_recover', { email });
      setPw(''); setCode('');
      setMode('reset');
      setMsg(T.resetSent);
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const submitReset = async (e: React.FormEvent) => {
    e.preventDefault(); clear();
    if (code.length < 6) { setErr(T.needCode); return; }
    setBusy(true);
    try {
      setSt(await invoke<CloudStatus>('cloud_reset', { email, token: code, password: pw }));
      setPw(''); setCode('');
      setMsg(T.resetDone);
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const signOut = async () => {
    clear(); setBusy(true);
    try {
      const s = await invoke<CloudStatus>('cloud_signout');
      setSt(s);
      setMode('in');
      setMsg(T.signedOut);
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const push = async () => {
    clear(); setBusy(true);
    try {
      const s = await invoke<CloudStatus>('cloud_push', { prefs: collectPrefs() });
      setSt(s);
      setMsg(T.pushed);
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const pull = async () => {
    clear(); setBusy(true);
    try {
      const r = await invoke<{ prefs: Record<string, string>; items: number; status: CloudStatus }>('cloud_pull');
      for (const [k, v] of Object.entries(r.prefs || {})) {
        if (k.startsWith('fm.') && typeof v === 'string') localStorage.setItem(k, v);
      }
      setSt(r.status);
      setMsg(T.pulled(r.items));
      onRestored?.();
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const score = passwordScore(pw);
  const last = st && st.lastSyncMs > 0
    ? T.lastSync(new Date(st.lastSyncMs).toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US'))
    : T.neverSynced;

  if (st?.signedIn) {
    const titleName = st.displayName || st.username || st.email;
    const handle = st.username ? `@${st.username} · ${st.email}` : st.email;
    return (
      <div className="acct-wrap">
        <div className="acct-profile">
          <div className="acct-avatar" aria-hidden="true">{initialsOf(st)}</div>
          <div className="acct-pinfo">
            <b>{titleName}</b>
            <small>{handle}</small>
          </div>
          <span className={'acct-badge' + (st.emailVerified ? ' ok' : '')}>
            <Ic n={st.emailVerified ? 'check' : 'alert'} sw={2.2} size={12} />
            {st.emailVerified ? T.verified : T.unverified}
          </span>
          <button type="button" className="btn ghost sm" disabled={busy} onClick={signOut}>{T.signOut}</button>
        </div>

        <div className="acct-card">
          <div className="acct-shead">
            <div>
              <b>{T.syncTitle}</b>
              <small>{last}</small>
            </div>
          </div>

          <div className="acct-syncgrid">
            <div className="acct-syncitem"><Ic n="palette" size={14} sw={1.9} /><span>{T.syncLook}</span></div>
            <div className="acct-syncitem"><Ic n="keyb" size={14} sw={1.9} /><span>{T.syncKeys}</span></div>
            <div className="acct-syncitem"><Ic n="link" size={14} sw={1.9} /><span>{T.syncLinks}</span></div>
            <div className="acct-syncitem"><Ic n="doc" size={14} sw={1.9} /><span>{T.syncPrefs}</span></div>
          </div>

          <div className="acct-acts">
            <button type="button" className="btn" disabled={busy || !st.emailVerified} onClick={push}>
              <Ic n="upload" sw={1.9} size={14} />{T.push}
            </button>
            <button type="button" className="btn ghost" disabled={busy} onClick={pull}>
              <Ic n="down" sw={1.9} size={14} />{T.pull}
            </button>
          </div>
        </div>

        {msg && <p className="acct-ok" role="status">{msg}</p>}
        {err && <p className="err" role="alert">{err}</p>}
      </div>
    );
  }

  return (
    <div className="acct-wrap">
      <div className="acct-hero">
        <div className="acct-hero-top">
          <Logo size={42} />
          <div className="acct-hero-copy">
            <h2>{T.title}</h2>
            <p>{T.sub}</p>
          </div>
        </div>
        <div className="acct-perks">
          <span className="acct-perk"><Ic n="palette" size={13} sw={2} />{T.perkLook}</span>
          <span className="acct-perk"><Ic n="link" size={13} sw={2} />{T.perkLinks}</span>
          <span className="acct-perk"><Ic n="shield" size={13} sw={2} />{T.perkSafe}</span>
        </div>
      </div>

      {shut && <p className="acct-card muted" role="status">{T.shut}</p>}
      {!shut && mode === 'up' && (
        <form className="acct-card" onSubmit={submitSignUp}>
          <div className="seg acct-seg">
            <button type="button" className="on" aria-pressed="true" onClick={() => switchMode('up')}>{T.signUp}</button>
            <button type="button" aria-pressed="false" onClick={() => switchMode('in')}>{T.signIn}</button>
          </div>

          <div className="acct-grid2">
            <label className="acct-field">
              <span className="acct-lbl">{T.displayName}</span>
              <div className="acct-input">
                <input required value={displayName} placeholder={T.displayNamePh} autoComplete="name" onChange={e => setDisplayName(e.target.value)} />
              </div>
            </label>
            <label className="acct-field">
              <span className="acct-lbl">{T.username}</span>
              <div className="acct-input">
                <span className="acct-prefix" aria-hidden="true">@</span>
                <input required minLength={3} maxLength={24} value={username} placeholder={T.usernamePh} autoComplete="username" spellCheck={false} onChange={e => setUsername(e.target.value.replace(/\s+/g, ''))} />
              </div>
              <small className="acct-hint">{T.usernameHint}</small>
            </label>
          </div>

          <label className="acct-field">
            <span className="acct-lbl">{T.email}</span>
            <div className="acct-input">
              <input type="email" required value={email} placeholder={T.emailPh} autoComplete="email" onChange={e => setEmail(e.target.value)} />
            </div>
          </label>

          <div className="acct-field">
            <span className="acct-lbl">{T.password}</span>
            <div className="acct-input">
              <input aria-label={T.password} type={showPw ? 'text' : 'password'} required minLength={8} value={pw} placeholder={T.passwordPh} autoComplete="new-password" onChange={e => setPw(e.target.value)} />
              <button type="button" className={'acct-eye' + (showPw ? ' on' : '')} aria-label={showPw ? T.hidePw : T.showPw} onClick={() => setShowPw(v => !v)}>
                <Ic n="eye" size={15} sw={1.9} />
              </button>
            </div>
            {pw && (
              <div className="acct-meter" aria-live="polite">
                <div className={`acct-bars s${score}`}>
                  <span className="acct-bar" />
                  <span className="acct-bar" />
                  <span className="acct-bar" />
                  <span className="acct-bar" />
                </div>
                <span className="acct-meter-lbl">{T.strength[score - 1]}</span>
              </div>
            )}
          </div>

          <label className="acct-field">
            <span className="acct-lbl">{T.passwordConfirm}</span>
            <div className="acct-input">
              <input type={showPw ? 'text' : 'password'} required minLength={8} value={pw2} placeholder={T.passwordConfirmPh} autoComplete="new-password" onChange={e => setPw2(e.target.value)} />
            </div>
          </label>

          <button type="submit" className="btn acct-submit" disabled={busy}>{T.createSubmit}</button>
          <div className="acct-foot">
            <button type="button" className="acct-link" disabled={busy} onClick={() => switchMode('verify')}>{T.haveCode}</button>
          </div>
        </form>
      )}

      {!shut && mode === 'in' && (
        <form className="acct-card" onSubmit={submitSignIn}>
          <div className="seg acct-seg">
            <button type="button" aria-pressed="false" onClick={() => switchMode('up')}>{T.signUp}</button>
            <button type="button" className="on" aria-pressed="true" onClick={() => switchMode('in')}>{T.signIn}</button>
          </div>

          <label className="acct-field">
            <span className="acct-lbl">{T.email}</span>
            <div className="acct-input">
              <input type="email" required value={email} placeholder={T.emailPh} autoComplete="email" onChange={e => setEmail(e.target.value)} />
            </div>
          </label>

          <div className="acct-field">
            <span className="acct-lbl-row">
              <span className="acct-lbl">{T.password}</span>
              <button type="button" className="acct-link" disabled={busy} onClick={() => switchMode('forgot')}>{T.forgot}</button>
            </span>
            <div className="acct-input">
              <input aria-label={T.password} type={showPw ? 'text' : 'password'} required minLength={8} value={pw} placeholder={T.passwordPh} autoComplete="current-password" onChange={e => setPw(e.target.value)} />
              <button type="button" className={'acct-eye' + (showPw ? ' on' : '')} aria-label={showPw ? T.hidePw : T.showPw} onClick={() => setShowPw(v => !v)}>
                <Ic n="eye" size={15} sw={1.9} />
              </button>
            </div>
          </div>

          <button type="submit" className="btn acct-submit" disabled={busy}>{T.signInSubmit}</button>
          <div className="acct-foot">
            <button type="button" className="acct-link" disabled={busy} onClick={() => switchMode('verify')}>{T.haveCode}</button>
          </div>
        </form>
      )}

      {!shut && mode === 'verify' && (
        <form className="acct-card" onSubmit={submitVerify}>
          <div className="acct-vhead">
            <div className="acct-vicon" aria-hidden="true"><Ic n="shield" size={20} sw={1.9} /></div>
            <div>
              <h3>{T.verifyTitle}</h3>
              <p>{T.verifySub(email.trim() || T.emailPh)}</p>
            </div>
          </div>

          <label className="acct-field">
            <span className="acct-lbl">{T.email}</span>
            <div className="acct-input">
              <input type="email" required value={email} placeholder={T.emailPh} autoComplete="email" onChange={e => setEmail(e.target.value)} />
            </div>
          </label>

          <label className="acct-field">
            <span className="acct-lbl">{T.codeLabel}</span>
            <input
              className="acct-code"
              inputMode="numeric"
              autoComplete="one-time-code"
             
              required
              value={code}
              placeholder={T.codePh}
              onChange={e => setCode(e.target.value.replace(/\D/g, '').slice(0, 6))}
            />
          </label>

          <button type="submit" className="btn acct-submit" disabled={busy}>{T.verifySubmit}</button>
          <div className="acct-foot">
            <button type="button" className="acct-link" disabled={busy} onClick={resend}>{T.resend}</button>
            <button type="button" className="acct-link" disabled={busy} onClick={() => switchMode('in')}>{T.backToSignIn}</button>
          </div>
        </form>
      )}

      {!shut && mode === 'forgot' && (
        <form className="acct-card" onSubmit={submitForgot}>
          <div className="acct-vhead">
            <div className="acct-vicon" aria-hidden="true"><Ic n="lock" size={20} sw={1.9} /></div>
            <div>
              <h3>{T.forgotTitle}</h3>
              <p>{T.forgotSub}</p>
            </div>
          </div>

          <label className="acct-field">
            <span className="acct-lbl">{T.email}</span>
            <div className="acct-input">
              <input type="email" required value={email} placeholder={T.emailPh} autoComplete="email" onChange={e => setEmail(e.target.value)} />
            </div>
          </label>

          <button type="submit" className="btn acct-submit" disabled={busy}>{T.forgotSubmit}</button>
          <div className="acct-foot">
            <button type="button" className="acct-link" disabled={busy} onClick={() => switchMode('in')}>{T.backToSignIn}</button>
          </div>
        </form>
      )}

      {!shut && mode === 'reset' && (
        <form className="acct-card" onSubmit={submitReset}>
          <div className="acct-vhead">
            <div className="acct-vicon" aria-hidden="true"><Ic n="lock" size={20} sw={1.9} /></div>
            <div>
              <h3>{T.resetTitle}</h3>
              <p>{T.resetSub(email.trim())}</p>
            </div>
          </div>

          <label className="acct-field">
            <span className="acct-lbl">{T.codeLabel}</span>
            <input className="acct-code" inputMode="numeric" autoComplete="one-time-code" required value={code} placeholder={T.codePh} onChange={e => setCode(e.target.value.replace(/\D/g, '').slice(0, 6))} />
          </label>

          <div className="acct-field">
            <span className="acct-lbl">{T.newPassword}</span>
            <div className="acct-input">
              <input aria-label={T.newPassword} type={showPw ? 'text' : 'password'} required minLength={8} value={pw} placeholder={T.passwordPh} autoComplete="new-password" onChange={e => setPw(e.target.value)} />
              <button type="button" className={'acct-eye' + (showPw ? ' on' : '')} aria-label={showPw ? T.hidePw : T.showPw} onClick={() => setShowPw(v => !v)}>
                <Ic n="eye" size={15} sw={1.9} />
              </button>
            </div>
          </div>

          <button type="submit" className="btn acct-submit" disabled={busy}>{T.resetSubmit}</button>
          <div className="acct-foot">
            <button type="button" className="acct-link" disabled={busy} onClick={() => switchMode('forgot')}>{T.resend}</button>
            <button type="button" className="acct-link" disabled={busy} onClick={() => switchMode('in')}>{T.backToSignIn}</button>
          </div>
        </form>
      )}

      {msg && <p className="acct-ok" role="status">{msg}</p>}
      {err && <p className="err" role="alert">{err}</p>}
    </div>
  );
}
