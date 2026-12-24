import { useEffect, useMemo, useState } from 'react';
import { api, memory, moon, on, type Fact, type Settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/settings/persona';

const TEXT = i18n.TEXT;

/** Languages MoonAgent can be told to always answer in; "" follows the language the user speaks. */
export const REPLY_LANGS = ['', 'tr', 'en', 'de', 'fr', 'es', 'it', 'pt', 'ru', 'ar', 'ja', 'zh', 'hi'];

/** The reply language picker, shared by Settings ▸ MoonAgent and Settings ▸ Speech. */
export function ReplyLang({ L, s, save }: { L: 'tr' | 'en'; s: Settings; save: (n: Settings) => void }) {
  const names = useMemo(() => { try { return new Intl.DisplayNames([L], { type: 'language' }); } catch { return null; } }, [L]);
  const name = (c: string) => { const n = names?.of(c) ?? c; return n.charAt(0).toLocaleUpperCase(L) + n.slice(1); };
  return (
    <select className="sel" value={s.reply_lang ?? ''} onChange={e => save({ ...s, reply_lang: e.target.value })}>
      {REPLY_LANGS.map(c => <option key={c} value={c}>{c ? name(c) : TEXT[L].replyAuto}</option>)}
    </select>
  );
}

const TONES = ['friendly', 'professional', 'playful', 'calm', 'direct'] as const;
const LENGTHS = ['short', 'balanced', 'detailed'] as const;

/** MoonAgent's personality and memory (Settings ▸ MoonAgent). Every choice goes into its prompt. */
export function PersonaCard({ L, s, save }: { L: 'tr' | 'en'; s: Settings; save: (n: Settings) => void }) {
  const T = TEXT[L];
  const [facts, setFacts] = useState<Fact[]>([]);
  const [sample, setSample] = useState<{ busy: boolean; text: string; err?: boolean }>({ busy: false, text: '' });
  const [sure, setSure] = useState(false);
  const [introErr, setIntroErr] = useState('');
  const lessons = facts.filter(f => f.kind);
  const about = facts.filter(f => !f.kind);
  useEffect(() => {
    const load = () => memory.list().then(setFacts);
    load();
    const u = on('memory-changed', load);
    return () => { u.then(f => f()); };
  }, []);
  const tone = s.agent_tone || 'friendly';
  const length = s.agent_length || 'short';
  const text = (k: 'agent_name' | 'user_name', v: string) => { if ((s[k] ?? '') !== v.trim()) save({ ...s, [k]: v.trim() }); };
  const tryIt = () => {
    setSample({ busy: true, text: '' });
    moon.preview(T.tryQ).then(t => setSample({ busy: false, text: t }), e => setSample({ busy: false, text: String(e), err: true }));
  };

  return (
    <>
      <div className="grp">{T.who}</div>
      <div className="persona">
        <div className="prow2">
          <label><span>{T.name}</span><input key={s.agent_name} className="inp" defaultValue={s.agent_name} placeholder="MoonAgent" maxLength={32} spellCheck={false} onBlur={e => text('agent_name', e.target.value)} onKeyDown={e => { if (e.key === 'Enter') e.currentTarget.blur(); }} /><small>{T.nameSub}</small></label>
          <label><span>{T.you}</span><input key={s.user_name} className="inp" defaultValue={s.user_name} placeholder={T.yourName} maxLength={40} spellCheck={false} onBlur={e => text('user_name', e.target.value)} onKeyDown={e => { if (e.key === 'Enter') e.currentTarget.blur(); }} /><small>{T.youSub}</small></label>
        </div>
        <span className="plabel">{T.tone}</span>
        <div className="tones">
          {TONES.map(t => (
            <button key={t} aria-pressed={tone === t} className={'tone' + (tone === t ? ' on' : '')} onClick={() => save({ ...s, agent_tone: t })}>
              <b>{T.tones[t][0]}</b><small>{T.tones[t][1]}</small>
            </button>
          ))}
        </div>
        <div className="prow">
          <span className="plabel">{T.length}</span>
          <div className="seg">{LENGTHS.map(v => <button key={v} aria-pressed={length === v} className={length === v ? 'on' : ''} onClick={() => save({ ...s, agent_length: v })}>{T.lengths[v]}</button>)}</div>
        </div>
        <div className="prow">
          <span className="plabel">{T.formal}<small>{T.formalSub}</small></span>
          <button className={'sw' + (s.agent_formal ? ' on' : '')} role="switch" aria-checked={s.agent_formal} aria-label={T.formal} onClick={e => { e.currentTarget.dataset.moved = '1'; save({ ...s, agent_formal: !s.agent_formal }); }} />
        </div>
        <div className="prow">
          <span className="plabel">{T.reply}<small>{T.replySub}</small></span>
          <ReplyLang L={L} s={s} save={save} />
        </div>
        <label className="pnotes"><span className="plabel">{T.notes}<small>{T.notesSub}</small></span>
          <textarea key={s.agent_notes} className="inp" rows={3} defaultValue={s.agent_notes} placeholder={T.notesPh} maxLength={2000} data-ctx onBlur={e => { if (e.target.value.trim() !== (s.agent_notes ?? '')) save({ ...s, agent_notes: e.target.value.trim() }); }} />
        </label>
        <div className="ptry">
          <button className="btn ghost sm" disabled={sample.busy} onClick={tryIt}><Ic n="sparkle" sw={1.8} size={13} />{T.tryT}</button>
          {(sample.busy || sample.text) && (
            <div className={'psample' + (sample.err ? ' bad' : '')}>
              {sample.busy ? <span className="muted"><span className="spin" />{T.trying}</span> : <>
                <p>{sample.text}</p>
                {!sample.err && <button className="link" onClick={() => api.speak(sample.text, L)}><Ic n="vol" sw={1.8} size={12} />{T.listen}</button>}
              </>}
            </div>
          )}
        </div>
      </div>

      <div className="grp">{T.mem}</div>
      <p className="muted msub">{T.memSub}</p>
      <div className="facts">
        {!about.length && <p className="muted">{T.memEmpty}</p>}
        {about.map(f => (
          <div className="fact" key={f.text + f.at}>
            <span>{f.text}</span>
            <button className="x" title={T.forget} aria-label={T.forget} onClick={() => memory.remove(f.text)}><Ic n="x" sw={2} size={11} /></button>
          </div>
        ))}
        {about.length > 1 && <button className="btn ghost sm danger" onClick={() => { if (sure) { memory.clear(); setSure(false); } else { setSure(true); setTimeout(() => setSure(false), 2500); } }}>{sure ? T.sure : T.forgetAll}</button>}
      </div>

      <div className="grp">{T.learned}</div>
      <p className="muted msub">{T.learnedSub}</p>
      <div className="facts">
        {!lessons.length && <p className="muted">{T.learnedEmpty}</p>}
        {lessons.map(f => (
          <div className="fact lesson" key={f.text + f.at}>
            <Ic n="bulb" sw={1.8} size={13} />
            <span>{f.said ? T.meant(f.said, f.text) : f.text}</span>
            <button className="x" title={T.forget} aria-label={T.forget} onClick={() => memory.remove(f.text, f.said)}><Ic n="x" sw={2} size={11} /></button>
          </div>
        ))}
      </div>

      <div className="grp">{T.intro}</div>
      <div className="intro">
        <p className="muted">{s.intro_done ? T.introDone : T.introTodo}</p>
        <button className="btn ghost sm" onClick={() => { setIntroErr(''); memory.intro().catch(() => setIntroErr(T.introBusy)); }}><Ic n="sparkle" sw={1.8} size={13} />{s.intro_done ? T.introAgain : T.introNow}</button>
        {introErr && <small className="bad">{introErr}</small>}
      </div>
    </>
  );
}
