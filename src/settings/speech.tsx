import { useEffect, useMemo, useRef, useState } from 'react';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { api, dec, speech, type VoiceClip as Clip, type Component, type Hardware, type Settings, type SpeechCheck, type VoiceInfo } from '../ui/bridge';
import { ReplyLang } from './persona';
import { fold } from '../ui/text';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/settings/speech';

export type Engine = 'windows' | 'piper' | 'kokoro' | 'serce' | 'pocket' | 'moss' | 'chatterbox';
type Prog = Record<string, [number, number, string]>;

const TX = i18n.TX;

const ENGINES: { id: Engine; icon: string; tags: (keyof typeof TX.en.tags)[] }[] = [
  { id: 'windows', icon: 'win', tags: ['offline', 'tr', 'light'] },
  { id: 'piper', icon: 'vol', tags: ['offline', 'own', 'light'] },
  { id: 'kokoro', icon: 'sparkle', tags: ['offline'] },
  { id: 'serce', icon: 'sparkle', tags: ['offline', 'tr', 'mix', 'light'] },
  { id: 'pocket', icon: 'note', tags: ['offline', 'tr', 'clone', 'light'] },
  { id: 'moss', icon: 'globe', tags: ['offline', 'tr', 'clone'] },
  { id: 'chatterbox', icon: 'mic', tags: ['offline', 'tr', 'clone', 'gpu'] },
];

const GREET: Record<string, string> = {
  tr: 'Merhaba, ben FoolMoon. Bugün sana nasıl yardım edebilirim?',
  en: 'Hi, I’m FoolMoon. How can I help you today?',
  es: 'Hola, soy FoolMoon. ¿En qué puedo ayudarte hoy?',
  fr: 'Bonjour, je suis FoolMoon. Comment puis-je t’aider aujourd’hui ?',
  it: 'Ciao, sono FoolMoon. Come posso aiutarti oggi?',
  pt: 'Olá, eu sou o FoolMoon. Como posso ajudar hoje?',
  de: 'Hallo, ich bin FoolMoon. Wie kann ich dir heute helfen?',
  ja: 'こんにちは、FoolMoonです。今日はどうしましたか？',
  zh: '你好，我是 FoolMoon。今天有什么可以帮你的吗？',
  hi: 'नमस्ते, मैं FoolMoon हूँ। आज मैं आपकी क्या मदद कर सकता हूँ?',
  ru: 'Привет, я FoolMoon. Чем могу помочь сегодня?',
  ar: 'مرحبًا، أنا FoolMoon. كيف يمكنني مساعدتك اليوم؟',
  nl: 'Hallo, ik ben FoolMoon. Waarmee kan ik je vandaag helpen?',
};
const lang2 = (l: string) => (l || '').slice(0, 2).toLowerCase();
// Engines that speak only some languages; the others read everything.
const SPEAKS: Partial<Record<Engine, string[]>> = {
  kokoro: ['en', 'es', 'fr', 'hi', 'it', 'ja', 'pt', 'zh'],
  serce: ['tr', 'en'],
  pocket: ['tr', 'en', 'fr', 'de', 'pt', 'it', 'es', 'nl'],
};
// Engines that clone a voice from a dropped clip.
const CLONES: Engine[] = ['pocket', 'moss', 'chatterbox'];
// Engines whose speed is fixed.
const FIXED_SPEED: Engine[] = ['pocket', 'moss'];

export function SpeechTab({ L, s, save, comps, prog, compErr, install, cancel }: {
  L: 'tr' | 'en'; s: Settings; save: (n: Settings) => void; comps: Component[]; prog: Prog; compErr: Record<string, string>;
  install: (id: string) => Promise<boolean>; cancel: (id: string) => void;
}) {
  const T = TX[L];
  const latest = useRef(s);
  latest.current = s;
  const engine = (s.tts_engine || 'windows') as Engine;
  const [view, setView] = useState<Engine>(engine);
  const [hw, setHw] = useState<Hardware | null>(null);
  const [voices, setVoices] = useState<Record<string, VoiceInfo[]>>({});
  const [vErr, setVErr] = useState('');
  const [q, setQ] = useState('');
  const [scope, setScope] = useState<'mine' | 'all'>('mine');
  const [playing, setPlaying] = useState('');
  const [clips, setClips] = useState<Clip[]>([]);
  const [drag, setDrag] = useState(false);
  const [dropErr, setDropErr] = useState('');
  const [url, setUrl] = useState('');
  const [adding, setAdding] = useState<'' | 'file' | 'link'>('');
  const [added, setAdded] = useState('');
  const [text, setText] = useState(T.sample);
  const [checks, setChecks] = useState<Partial<Record<Engine, SpeechCheck | 'busy'>>>({});
  const runCheck = async (e: Engine, aloud = false) => {
    setChecks(c => ({ ...c, [e]: 'busy' }));
    const r = await speech.check(e, s.reply_lang || L).catch(err => ({ engine: e, ok: false, ms: 0, took_ms: 0, error: String(err) }));
    setChecks(c => ({ ...c, [e]: r }));
    if (!aloud || !r.ok) return;
    // what works is heard too, in the voice chosen for it
    const l = s.reply_lang || L;
    setPlaying('check:' + e);
    speech.test(GREET[l] ?? GREET.en, l, e, voiceOf(e)).catch(err => { setPlaying(''); setChecks(c => ({ ...c, [e]: { ...r, ok: false, error: String(err) } })); });
  };
  const checkAll = async () => { for (const e of ENGINES.map(x => x.id).filter(installed)) await runCheck(e); };
  const installed = (id: Engine) => id === 'windows' || comps.some(c => c.id === id && c.installed);
  const voiceOf = (e: Engine) => s.tts_voice?.[e] ?? '';
  const speed = s.tts_speed > 0 ? s.tts_speed : 1;

  useEffect(() => { speech.hardware().then(setHw); speech.clips().then(setClips); }, []);
  const loadVoices = (e: Engine) => {
    if (!installed(e) && e !== 'piper') return;
    setVErr('');
    speech.voices(e).then(v => setVoices(o => ({ ...o, [e]: v }))).catch(err => setVErr(String(err)));
  };
  useEffect(() => { if (installed(view) || view === 'piper') loadVoices(view); }, [view, comps]);

  /** Voices brought along: Piper itself comes first when it is not here yet, then they are kept and the first one speaks. */
  const addPiper = async (how: 'file' | 'link', bring: () => Promise<string[]>) => {
    if (adding) return;
    setView('piper'); setDropErr(''); setAdded(''); setAdding(how);
    try {
      if (!installed('piper') && !(await install('piper'))) return;
      const ids = await bring();
      const now = await speech.voices('piper');
      setVoices(o => ({ ...o, piper: now }));
      const got = now.filter(v => ids.includes(v.id));
      if (got.length) { setAdded(T.added(got.map(v => v.name).join(', '))); setQ(''); choose('piper', got[0].id); }
    } catch (e) { setDropErr(String(e)); }
    finally { setAdding(''); }
  };
  const addLink = (link = url) => {
    link = link.trim();
    if (!link) return;
    setUrl(link);
    addPiper('link', async () => {
      const before = new Set((await speech.voices('piper').catch(() => [])).filter(v => v.ready).map(v => v.id));
      if (!(await install('piper:' + link))) return [];
      setUrl('');
      return (await speech.voices('piper')).filter(v => v.ready && !before.has(v.id)).map(v => v.id);
    });
  };
  // a link copied in the browser and pasted anywhere on the page, not only in the box
  useEffect(() => {
    if (view !== 'piper') return;
    const paste = (e: ClipboardEvent) => {
      if ((e.target as HTMLElement).closest?.('input,textarea')) return;
      const t = e.clipboardData?.getData('text').trim() ?? '';
      if (/^https:\/\/\S+$/.test(t)) { e.preventDefault(); addLink(t); }
    };
    window.addEventListener('paste', paste);
    return () => window.removeEventListener('paste', paste);
  });
  const removePiper = (id: string) => speech.removePiper(id).then(() => {
    setAdded(''); loadVoices('piper');
    if (voiceOf('piper') === id) save({ ...s, tts_voice: { ...(s.tts_voice ?? {}), piper: '' } });
  }, err => setDropErr(String(err)));

  // Drag and drop: the webview reports the dropped files' paths. A recording is cloned by an engine that can;
  // anything else is looked through for Piper voices, whichever engine is open.
  type Drop = Parameters<Parameters<ReturnType<typeof getCurrentWebview>['onDragDropEvent']>[0]>[0]['payload'];
  const onDrop = useRef<(p: Drop) => void>(() => {});
  onDrop.current = async p => {
    if (p.type === 'enter' || p.type === 'over') setDrag(true);
    else if (p.type === 'leave') setDrag(false);
    else if (p.type === 'drop') {
      setDrag(false); setDropErr('');
      // (a picture may be a card: sharecard.tsx looks into it)
      if (p.paths.every(x => /\.(png|jpe?g|webp|bmp)$/i.test(x))) return;
      const sound = p.paths.filter(x => /\.(wav|mp3|flac|ogg|m4a)$/i.test(x));
      if (!CLONES.includes(view) || !sound.length) { if (p.paths.length) addPiper('file', () => speech.addPiper(p.paths)); return; }
      let last: Clip | null = null;
      for (const path of sound) {
        try { last = await speech.addClip(path, ''); } catch (e) { setDropErr(T.errs[String(e)] ?? String(e)); }
      }
      const list = await speech.clips();
      setClips(list);
      if (last) choose(view, last.id);
    }
  };
  // listened to once: listening anew at every change heard one drop twice in between
  useEffect(() => {
    let gone = false;
    const un = getCurrentWebview().onDragDropEvent(ev => { if (!gone) onDrop.current(ev.payload); });
    return () => { gone = true; un.then(f => f()); };
  }, []);

  /** A recording removed: an engine that cloned it goes back to its own voice; which engine speaks does not change. */
  const removeClip = (id: string) => speech.removeClip(id).then(() => {
    speech.clips().then(setClips);
    const tts_voice = Object.fromEntries(Object.entries(s.tts_voice ?? {}).map(([e, v]) => [e, v === id ? '' : v]));
    if (Object.entries(s.tts_voice ?? {}).some(([, v]) => v === id)) save({ ...s, tts_voice });
  }, err => setDropErr(T.errs[String(err)] ?? String(err)));

  const choose = (e: Engine, voice?: string) => {
    // (a download may have come in between: what was set meanwhile stays)
    const cur = latest.current, tts_voice = { ...(cur.tts_voice ?? {}) };
    if (voice !== undefined) tts_voice[e] = voice;
    save({ ...cur, tts_engine: e, tts_voice });
  };

  const preview = async (e: Engine, v: VoiceInfo | { id: string; lang: string }) => {
    const key = e + ':' + v.id;
    if (playing === key) { speech.stop(); setPlaying(''); return; }
    if (e === 'piper' && !('ready' in v && v.ready)) { await install('piper:' + v.id); loadVoices('piper'); }
    const l = CLONES.includes(e) ? L : lang2(v.lang) || L;
    setPlaying(key);
    speech.test(GREET[l] ?? GREET.en, l, e, v.id).catch(() => setPlaying(''));
  };
  useEffect(() => { const u = speech.onEnd(() => setPlaying('')); return () => { u.then(f => f()); }; }, []);

  const pick = async (e: Engine, v: VoiceInfo) => {
    if (e === 'piper' && !v.ready) { const ok = await install('piper:' + v.id); loadVoices('piper'); if (!ok) return; }
    choose(e, v.id);
  };

  const names = useMemo(() => { try { return new Intl.DisplayNames([L], { type: 'language' }); } catch { return null; } }, [L]);
  const langName = (code: string) => { if (!code) return '—'; try { return names?.of(code) ?? code; } catch { return code; } };

  const list = (voices[view] ?? []).filter(v => {
    if (v.note === 'clone') return false; // cloned voices have their own card
    if (q &&!fold(v.name + ' ' + v.id + ' ' + langName(v.lang)).includes(fold(q))) return false;
    if (view === 'piper' && scope === 'mine' && v.note !== 'own' && !['tr', 'en'].includes(lang2(v.lang))) return false;
    return true;
  });
  const groups = list.reduce<Record<string, VoiceInfo[]>>((g, v) => { (g[v.lang] ??= []).push(v); return g; }, {});
  const order = Object.keys(groups).sort((a, b) => {
    const rank = (x: string) => (lang2(x) === L ? 0 : lang2(x) === 'en' ? 1 : 2);
    return rank(a) - rank(b) || langName(a).localeCompare(langName(b));
  });

  const mb = (n: number) => dec(n / 1e6, n > 1e8 ? 0 : 1) + ' MB';
  const progRow = (id: string) => {
    const p = prog[id];
    if (!p) return null;
    return <>
      <span className={'pbar' + (p[1] ? '' : ' ind')}><i style={{ width: p[1] ? (p[0] / p[1]) * 100 + '%' : undefined }} /></span>
      <small className="mono plog">{p[1] ? mb(p[0]) + ' / ' + mb(p[1]) : p[2] || T.installing}</small>
    </>;
  };

  return <>
    <p className="lead">{T.lead}</p>
    {hw && <div className="hw">
      <Ic n="chip" sw={1.8} size={14} />
      <span>{T.pc}: <b>{hw.gpu ? `${hw.gpu} · ${(hw.vram_mb / 1024).toFixed(0)} GB VRAM` : T.noGpu}</b> · {(hw.ram_mb / 1024).toFixed(0)} GB RAM · {hw.cores} {T.cores}</span>
      <span className="hws">{T.suggest}: <b>{T.e[hw.suggest as Engine]?.[0]}</b></span>
    </div>}

    <div className="field">
      <div className="ft"><b>{T.reply}</b><small>{T.replySub}</small></div>
      <div className="fc" role="group" aria-label={T.reply}><ReplyLang L={L} s={s} save={save} /></div>
    </div>
    {SPEAKS[engine] && !SPEAKS[engine]!.includes(s.reply_lang || L) && <div className="hint">
      <Ic n="bulb" sw={1.8} size={14} /><span>{T.noLang(T.e[engine][0], langName(s.reply_lang || L))}</span>
      <button className="btn ghost sm" onClick={() => save({ ...s, reply_lang: 'en' })}>{T.makeEn}</button>
    </div>}
    {engine === 'pocket' && /[\\/.]/.test(voiceOf('pocket')) && (s.reply_lang || L) !== 'tr' && <div className="hint">
      <Ic n="bulb" sw={1.8} size={14} /><span>{T.cloneTr(langName(s.reply_lang || L))}</span>
      <button className="btn ghost sm" onClick={() => save({ ...s, reply_lang: 'tr' })}>{T.makeTr}</button>
    </div>}

    <div className="vbar">
      <div className="grp">{T.engines}</div>
      <button className="btn ghost sm" disabled={Object.values(checks).includes('busy')} onClick={checkAll}><Ic n="check" sw={1.8} size={12} />{T.checkAll}</button>
    </div>
    <div className="engines">
      {ENGINES.map(e => {
        const ok = installed(e.id);
        return (
          <div key={e.id} className={'eng' + (view === e.id ? ' picked' : '') + (engine === e.id ? ' on' : '')} onClick={() => setView(e.id)}
            role="button" tabIndex={0} aria-pressed={view === e.id} onKeyDown={ev => { if (ev.target === ev.currentTarget && (ev.key === 'Enter' || ev.key === ' ')) { ev.preventDefault(); setView(e.id); } }}>
            <div className="eh">
              <span className="ei"><Ic n={e.icon} sw={1.8} size={15} /></span>
              <b>{T.e[e.id][0]}</b>
              {hw?.suggest === e.id && <span className="badge acc">{T.suggest}</span>}
              {engine === e.id && <span className="badge ok">{T.active}</span>}
            </div>
            <p>{T.e[e.id][1]}</p>
            <div className="tags">{e.tags.map(t => <span key={t}>{T.tags[t]}</span>)}{e.id !== 'windows' && comps.find(c => c.id === e.id)?.size && <span className="mono">{comps.find(c => c.id === e.id)?.size}</span>}</div>
            {progRow(e.id)}
            {compErr[e.id] && <small className="bad">{compErr[e.id]}</small>}
            {ok && checks[e.id] && <small className={'chk ' + (checks[e.id] === 'busy' ? 'muted' : (checks[e.id] as SpeechCheck).ok ? 'good' : 'bad')}>
              {checks[e.id] === 'busy' ? <><span className="spin" />{T.checking}</> : (checks[e.id] as SpeechCheck).ok ? <><Ic n="check" sw={2.2} size={11} />{T.works((checks[e.id] as SpeechCheck).took_ms)}</> : <><Ic n="x" sw={2.2} size={11} />{T.broken}: {(checks[e.id] as SpeechCheck).error}</>}
            </small>}
            <div className="ea" onClick={ev => ev.stopPropagation()}>
              {prog[e.id] ? <button className="btn ghost sm" onClick={ev => { if (ev.detail < 2) cancel(e.id); }}>{T.cancel}</button>
                : !ok ? <button className="btn sm" onClick={() => { setView(e.id); install(e.id).then(ok => { if (ok) choose(e.id); }); }}>{T.install}</button>
                : <>{engine !== e.id && <button className="btn ghost sm" onClick={() => { setView(e.id); choose(e.id); }}>{T.use}</button>}
                  <button className="btn ghost sm" disabled={checks[e.id] === 'busy'} onClick={() => { if (playing === 'check:' + e.id) { speech.stop(); setPlaying(''); } else runCheck(e.id, true); }}>{playing === 'check:' + e.id ? T.stop : T.check}</button></>}
            </div>
          </div>
        );
      })}
    </div>

    <div className="field">
      <div className="ft"><b>{T.speed}</b>{FIXED_SPEED.includes(engine) && <small>{T.noSpeed}</small>}</div>
      <div className="fc"><div className="range"><input type="range" aria-label={T.speed} style={{ '--v': (speed - 0.5) / 1.50 } as React.CSSProperties} min={0.5} max={2} step={0.05} value={speed} onChange={e => save({ ...s, tts_speed: Number(e.target.value) })} /><span>{dec(speed, 2)}×</span></div></div>
    </div>

    {CLONES.includes(view) && installed(view) && <>
      <div className={'drop' + (drag ? ' over' : '')}>
        <span className="di"><Ic n="mic" sw={1.6} size={22} /></span>
        <b>{drag ? T.dropHere : T.drop}</b>
        <small>{T.dropSub}</small>
        {view === 'pocket' && <small>{T.trOnly}</small>}
        {dropErr && <small className="bad">{dropErr}</small>}
      </div>
      <div className="grp">{T.clones}</div>
      <div className="card">
        {view === 'chatterbox' && <VoiceRow name={T.def} sub="" on={engine === view && voiceOf(view) === ''} playing={playing === view + ':'} onPlay={() => preview(view, { id: '', lang: L })} onPick={() => choose(view, '')} T={T} />}
        {clips.map(c => (
          <VoiceRow key={c.id} name={c.name} sub={c.secs ? dec(c.secs, 1) + T.secs : ''} on={engine === view && voiceOf(view) === c.id} playing={playing === view + ':' + c.id}
            onPlay={() => preview(view, { id: c.id, lang: L })} onPick={() => choose(view, c.id)}
            onRemove={() => removeClip(c.id)} T={T} />
        ))}
        {!clips.length && <div className="empty muted">{T.noClones}</div>}
      </div>
    </>}

    {view === 'piper' && <>
      <div className={'drop' + (drag ? ' over' : '')}>
        <span className="di">{adding ? <span className="spin" /> : <Ic n="plus" sw={1.8} size={22} />}</span>
        <b>{drag ? T.dropHere : adding === 'file' ? T.addingV : T.dropV}</b>
        <small>{T.dropVSub}</small>
        <form className="vlink" onSubmit={e => { e.preventDefault(); addLink(); }}>
          <input className="inp" type="url" aria-label={T.link} placeholder={T.link} value={url} disabled={!!adding} onChange={e => { setUrl(e.target.value); setDropErr(''); }} />
          {adding === 'link' ? <button type="button" className="btn ghost" onClick={() => { cancel('piper:' + url); cancel('piper'); }}>{T.cancel}</button> : <button className="btn" disabled={!url.trim() || !!adding}>{T.add}</button>}
        </form>
        {progRow('piper:' + url.trim())}
        <button className="btn ghost sm" onClick={() => api.open('https://huggingface.co/models?other=piper&language=' + L)}><Ic n="search" sw={1.8} size={12} />{T.find}</button>
        {added && !dropErr && <small className="good" role="status">{added}</small>}
        {(dropErr || compErr['piper:' + url.trim()]) && <small className="bad" role="alert">{dropErr || compErr['piper:' + url.trim()]}</small>}
      </div>
    </>}

    {view !== 'chatterbox' && (installed(view) || view === 'piper') && <>
      <div className="vbar">
        <div className="grp">{T.voices} <span className="muted">{list.length}</span></div>
        {view === 'piper' && <div className="seg">{(['mine', 'all'] as const).map(x => <button key={x} aria-pressed={scope === x} className={scope === x ? 'on' : ''} onClick={() => setScope(x)}>{x === 'mine' ? T.mine : T.all}</button>)}</div>}
        <input className="inp vq" placeholder={T.search} value={q} onChange={e => setQ(e.target.value)} />
      </div>
      {vErr && <p className="bad note">{vErr}</p>}
      <div className="vgroups">
        {order.map(code => <div key={code}>
          <div className="vlang">{langName(code)}</div>
          <div className="card">
            {groups[code].map(v => (
              <VoiceRow key={v.id} name={v.name} sub={[v.gender === 'female' ? T.female : v.gender === 'male' ? T.male : '', v.note === 'own' ? T.own : v.note, view === 'piper' && !v.ready ? '↓' : ''].filter(Boolean).join(' · ')}
                on={engine === view && voiceOf(view) === v.id} playing={playing === view + ':' + v.id} busy={!!prog['piper:' + v.id]}
                onPlay={() => preview(view, v)} onPick={() => (installed(view) ? pick(view, v) : undefined)} onRemove={view === 'piper' && v.ready ? () => removePiper(v.id) : undefined} T={T} />
            ))}
          </div>
        </div>)}
      </div>
    </>}

    <div className="grp">{T.test}</div>
    <div className="tryit">
      <textarea className="inp" rows={2} value={text} onChange={e => setText(e.target.value)} />
      <button className="btn" onClick={() => { if (playing === 'try') { speech.stop(); setPlaying(''); } else { setPlaying('try'); speech.test(text, L, engine, voiceOf(engine)).catch(() => setPlaying('')); } }}>
        <Ic n={playing === 'try' ? 'x' : 'vol'} sw={2} size={13} />{playing === 'try' ? T.stop : T.listen}
      </button>
    </div>
  </>;
}

function VoiceRow({ name, sub, on, playing, busy, onPlay, onPick, onRemove, T }: {
  name: string; sub: string; on: boolean; playing: boolean; busy?: boolean; onPlay: () => void; onPick: () => void; onRemove?: () => void; T: typeof TX.en;
}) {
  return (
    <div className={'vrow' + (on ? ' on' : '')} onClick={onPick} role="button" tabIndex={0} aria-pressed={on}
      onKeyDown={ev => { if (ev.target === ev.currentTarget && (ev.key === 'Enter' || ev.key === ' ')) { ev.preventDefault(); onPick(); } }}>
      <button aria-pressed={playing} className={'play' + (playing ? ' on' : '')} aria-label={T.listen} onClick={e => { e.stopPropagation(); onPlay(); }}>
        {busy ? <span className="spin" /> : playing ? <span className="eq"><i /><i /><i /></span> : <Ic n="play" sw={2} size={11} />}
      </button>
      <span className="vn">{name}</span>
      {sub && <span className="vs">{sub}</span>}
      {on && <span className="vcheck"><Ic n="check" sw={2.4} size={12} /></span>}
      {onRemove && <button className="x" aria-label={T.remove} title={T.remove} onClick={e => { e.stopPropagation(); onRemove(); }}><Ic n="trash" sw={1.8} size={12} /></button>}
    </div>
  );
}
