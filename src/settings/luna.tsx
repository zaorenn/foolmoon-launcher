// Settings ▸ Luna: what it opens, the code that opens it for a week, and, for whoever makes FoolMoon, new codes to give away.
import { useEffect, useState, type FormEvent } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { Logo } from '../ui/logo';
import type { LunaState } from '../ui/luna';
import { TEXT } from '../i18n/settings/luna';
import './luna.css';

export function LunaTab({ L, go }: { L: 'tr' | 'en'; go: (page: 'look' | 'notch') => void }) {
  const T = TEXT[L];
  const [s, setS] = useState<LunaState | null>(null), [code, setCode] = useState(''), [err, setErr] = useState(''), [said, setSaid] = useState(''), [busy, setBusy] = useState(false), [made, setMade] = useState('');
  useEffect(() => { invoke<LunaState>('luna_state').then(setS).catch(() => {}); const off = on<LunaState>('luna', setS); return () => { off.then(f => f()); }; }, []);
  const use = async (e: FormEvent) => {
    e.preventDefault(); setErr(''); setSaid(''); setBusy(true);
    try { setS(await invoke<LunaState>('luna_use', { code })); setCode(''); setSaid(T.opened); } catch (x) { setErr(String(x)); }
    setBusy(false);
  };
  const make = async () => { setErr(''); setSaid(''); try { setMade(await invoke<string>('luna_code')); } catch (x) { setErr(String(x)); } };
  const copy = () => { navigator.clipboard.writeText(made).then(() => setSaid(T.copied), () => {}); };
  const left = s?.left ?? 0, time = left > 86_400 ? T.days(Math.ceil(left / 86_400)) : T.hours(Math.max(1, Math.ceil(left / 3600)));
  const parts = [['palette', T.grain, T.grainSub, 'look'], ['notch', T.notch, T.notchSub, 'notch'], ['mic', T.voice, T.voiceSub, 'notch']] as const;
  return (
    <div className="lunap">
      <div className="luna-top"><Logo size={92} /><div><p className="luna-say">{T.sub}</p>
        {s && <p className={'luna-is' + (s.has ? ' on' : '')} role="status">{s.maker ? T.maker : left > 0 ? `${T.on} · ${time}` : s.has ? T.on : s.tried ? T.over : T.soon}</p>}</div></div>
      <ul className="luna-parts">{parts.map(([icon, name, sub, page]) => <li key={name}><Ic n={icon as never} sw={1.8} size={20} /><span><b>{name}</b><small>{sub}</small></span><button type="button" className="btn ghost sm" onClick={() => go(page)}>{T.see}</button></li>)}</ul>
      {s && !s.maker && (
        <form className="luna-code" onSubmit={use}>
          <label htmlFor="luna-code">{T.code}</label>
          <span><input id="luna-code" value={code} placeholder={T.ph} spellCheck={false} autoComplete="off" onChange={e => { setCode(e.target.value); setErr(''); }} /><button type="submit" className="btn" disabled={busy || !code.trim()}>{T.use}</button></span>
        </form>
      )}
      {s?.maker && (
        <div className="luna-code">
          <b>{T.makeT}</b><p>{T.makeSub}</p>
          {made && <output className="luna-made">{made}</output>}
          <span><button type="button" className={'btn' + (made ? ' ghost' : '')} onClick={make}>{T.make}</button>{made && <button type="button" className="btn" onClick={copy}>{T.copy}</button>}</span>
          <p>{T.warn}</p>
        </div>
      )}
      {err && <p className="err" role="alert">{err}</p>}
      {said && <p className="luna-said" role="status">{said}</p>}
    </div>
  );
}
