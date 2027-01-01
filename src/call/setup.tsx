// MoonCall's own settings, in its own window: what one sounds and looks like, how the window is laid out, what happens with
// files, and how PCs find each other. The same things are in FoolMoon's Settings ▸ MoonCall, for when this window is not there.
import { useEffect, useRef, useState } from 'react';
import { api } from '../ui/bridge';
import { withLuna } from '../ui/luna';
import { Ic } from '../ui/icons';
import { Ways } from '../settings/call';
import { allTo, DeviceRows, ShareRows, useAll, useDevices } from './devices';
import { Through } from './gate';
import { buttonOf, type Held, heldKey, holdKey, keyOf } from './ptt';
import { HIGH, LOW, voicing } from './voicing';
import { Backup } from './backup';
import { Profile } from './profile';
import { ask, L, M, say, type Snap, T } from './parts';
import { type Call, openMic, voice, type Voice } from './rtc';
import { SheetBox } from './sheets';

const pct = (n: number) => (L === 'tr' ? `%${n}` : `${n}%`);
export type Page = 'keep' | 'me' | 'sound' | 'chat' | 'files' | 'ways';
const PAGES: [Page, string, string][] = [['me', 'smile', T.dMe], ['sound', 'mic', T.dSound], ['chat', 'chats', T.dChat], ['files', 'attach', T.dFiles], ['keep', 'shield', T.dKeep], ['ways', 'globe', T.dWays]];
/** How large the words of a conversation are, in per cent. */
export const WORDS = [90, 100, 115, 130];
export const wordsNow = () => { const n = Number(localStorage.getItem('call.words')); return WORDS.includes(n) ? n : 100; };

const Sw = ({ on, onChange, label }: { on: boolean; onChange: (v: boolean) => void; label?: string }) => <button type="button" className="sw2" role="switch" aria-checked={on} aria-label={label} onClick={() => onChange(!on)}><i /></button>;
const Row = ({ title, sub, children }: { title: string; sub?: string; warn?: string; children: React.ReactNode }) => <div className="srow"><span><b>{title}</b>{sub && <small>{sub}</small>}</span>{children}</div>;

/** Push to talk: on, and the key it waits for. */
function Ptt({ call, onKey }: { call: Call | null; onKey: (h: Held | null) => void }) {
  const [key, setKey] = useState(heldKey);
  const [ask, setAsk] = useState(false);
  const put = (h: Held | null) => { holdKey(h); setKey(h); setAsk(false); call?.ptt(); onKey(h); };
  useEffect(() => {
    if (!ask) return;
    const stop = (e: Event) => { e.preventDefault(); e.stopPropagation(); };
    const press = (e: KeyboardEvent) => { stop(e); if (e.key === 'Escape') { setAsk(false); return; } const h = keyOf(e); if (h) put(h); };
    const click = (e: MouseEvent) => { const h = buttonOf(e.button); if (h) { stop(e); put(h); } };
    addEventListener('keydown', press, true); addEventListener('mousedown', click, true);
    return () => { removeEventListener('keydown', press, true); removeEventListener('mousedown', click, true); };
  }, [ask]);
  return <Row title={T.dPtt} sub={ask ? T.dPttAsk : key ? T.dPttHow(key.name) : T.dPttSub}>
    {(key || ask) && <button className="act" aria-live="polite" onClick={() => setAsk(a => !a)}>{ask ? T.dPttPress : key!.name}</button>}
    <Sw on={!!key || ask} label={T.dPtt} onChange={v => { if (v) setAsk(true); else put(null); }} />
  </Row>;
}

/** The chosen microphone, listened to only while it is tried (or in a call) and only by this window: how loud it is, and from
 *  where on it is a voice. */
function TryMic({ call }: { call: Call | null }) {
  const [dev] = useDevices(call);
  const [on, setOn] = useState(false);
  const [bad, setBad] = useState(false);
  const [how, setHow] = useState(voicing);
  const [ptt, setPtt] = useState(heldKey);
  const bar = useRef<HTMLElement>(null), box = useRef<HTMLDivElement>(null), own = useRef<Through | null>(null);
  const part = (db: number) => Math.min(1, Math.max(0, (db - LOW) / (0 - LOW)));
  useEffect(() => {
    if (!on && !call) return;
    let over = false, id = 0;
    setBad(false);
    // in a call it is open already
    if (on && !call) openMic().then(s => Through.of(s.getAudioTracks()[0])).then(t => { if (over) t.stop(); else own.current = t; }, () => { if (!over) { setBad(true); setOn(false); } });
    const look = () => {
      const l = call?.line ?? own.current;
      if (bar.current) bar.current.style.transform = `scaleX(${part(l?.db ?? LOW).toFixed(3)})`;
      box.current?.classList.toggle('open', !!l?.open);
      if (l) box.current?.style.setProperty('--at', part(l.at).toFixed(3));
      id = requestAnimationFrame(look);
    };
    look();
    return () => { over = true; cancelAnimationFrame(id); own.current?.stop(); own.current = null; if (bar.current) bar.current.style.transform = ''; box.current?.classList.remove('open'); };
  }, [on, call, dev.mic]);
  const set = (k: 'gate' | 'gateat' | 'gain', v: string) => { localStorage.setItem('call.' + k, v); setHow(voicing()); (call?.line ?? own.current)?.set(); };
  const at = how.at ?? -48;
  return <>
    <label className="vol2"><span>{T.dGain}</span><input type="range" min={0} max={2} step={0.05} value={how.gain} onChange={e => set('gain', e.target.value)} /><output>{pct(Math.round(how.gain * 100))}</output></label>
    <Ptt call={call} onKey={h => { setPtt(h); setHow(voicing()); (call?.line ?? own.current)?.set(); }} />
    {!ptt && <Row title={T.dGate} sub={T.dGateSub}><Sw on={how.on} label={T.dGate} onChange={v => set('gate', v ? '1' : '0')} /></Row>}
    {how.on && <Row title={T.dGateAuto} sub={how.at === null ? T.dGateAutoSub : T.dGateOwn}><Sw on={how.at === null} label={T.dGateAuto} onChange={v => set('gateat', v ? '' : String(Math.round((call?.line ?? own.current)?.at ?? -48)))} /></Row>}
    <div className="gatew" ref={box} style={{ ['--at' as string]: part(at) }}>
      <span className="lvl" aria-hidden="true"><i ref={bar} /></span>
      {how.on && <u aria-hidden="true" />}
      {how.on && how.at !== null && <input type="range" min={LOW} max={0} step={1} value={at} aria-label={T.dGateAt} aria-valuetext={`${at} dB`} onChange={e => { const n = Math.min(HIGH, Number(e.target.value)); box.current?.style.setProperty('--at', String(part(n))); set('gateat', String(n)); }} />}
    </div>
    {!call && <div className="tmic"><button className="act" aria-pressed={on} onClick={() => setOn(o => !o)}><Ic n={on ? 'stop' : 'mic'} size={15} />{on ? T.dTryStop : T.dTryMic}</button><small>{T.dTrySub}</small></div>}
    {bad && <p className="bad" role="alert">{T.noMic}</p>}
  </>;
}
/** Two soft notes out of the chosen speakers. */
function tryOut(id: string) {
  const c = new AudioContext();
  const go = () => {
    [660, 880].forEach((f, i) => {
      const o = c.createOscillator(), g = c.createGain(), at = c.currentTime + i * 0.18;
      o.frequency.value = f;
      g.gain.setValueAtTime(0, at); g.gain.linearRampToValueAtTime(0.16, at + 0.02); g.gain.exponentialRampToValueAtTime(0.001, at + 0.5);
      o.connect(g).connect(c.destination);
      o.start(at); o.stop(at + 0.55);
    });
    setTimeout(() => c.close().catch(() => {}), 1000);
  };
  const to = (c as unknown as { setSinkId?: (id: string) => Promise<void> }).setSinkId?.(id);
  if (to) to.then(go, go); else go();
}

export function Setup({ onDress, first = 'me', snap, call, load, onClose, words, onWords, onSizes }: { onDress: () => void; /** The page it opens on. */ first?: Page; snap: Snap; call: Call | null; load: () => void; onClose: () => void; words: number; onWords: (n: number) => void; onSizes: () => void }) {
  const [page, setPage] = useState<Page>(first);
  const [bad, setBad] = useState('');
  const [v, setV] = useState(voice);
  const [dev] = useDevices(call);
  const all = useAll();
  const [points, setPoints] = useState(() => localStorage.getItem('call.marks') !== '0');
  const fail = (e: unknown) => setBad(say(e)), veiled = !!snap.veil;
  const tell = (what: { do: string } & Record<string, unknown>) => { setBad(''); ask(what).then(load, fail); };
  const share = (p: Partial<{ music: boolean; focus: boolean }>) => tell({ do: 'share', music: false, focus: false, ...snap.share, ...p });
  const sound = (k: keyof Voice, on: boolean) => { localStorage.setItem('call.' + k, on ? '1' : '0'); setV(voice()); call?.mic(); };
  const point = (on: boolean) => { setPoints(on); if (call) call.allow(on); else localStorage.setItem('call.marks', on ? '1' : '0'); };
  const [pets, setPets] = useState(() => localStorage.getItem('call.pets') === '1');
  const meet = (on: boolean) => { setPets(on); if (call) call.meeting(on); else localStorage.setItem('call.pets', on ? '1' : '0'); };
  const turn = (e: React.KeyboardEvent) => {
    const d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!d) return;
    e.preventDefault();
    const i = (PAGES.findIndex(p => p[0] === page) + d + PAGES.length) % PAGES.length;
    setPage(PAGES[i][0]);
    (e.currentTarget.children[i] as HTMLElement).focus();
  };
  return (
    <SheetBox title={T.settings} onClose={onClose} wide>
      <div className="setup">
        <nav role="tablist" aria-orientation="vertical" aria-label={T.settings} onKeyDown={turn}>{PAGES.map(([id, icon, t]) => <button key={id} role="tab" aria-selected={page === id} tabIndex={page === id ? 0 : -1} className={'row' + (page === id ? ' on' : '')} onClick={() => { setPage(id); setBad(''); }}><Ic n={icon} size={17} /><span>{t}</span></button>)}</nav>
        <div className="spage" role="tabpanel" key={page} aria-label={PAGES.find(p => p[0] === page)![2]}>
          {page === 'me' && <>
            <Profile snap={snap} load={load} onBad={setBad} />
            <Row title={T.mMusic} sub={T.mMusicSub}><Sw on={!!snap.share?.music} label={T.mMusic} onChange={on => share({ music: on })} /></Row>
            <Row title={T.mFocus} sub={T.mFocusSub}><Sw on={!!snap.share?.focus} label={T.mFocus} onChange={on => share({ focus: on })} /></Row>
          </>}
          {page === 'sound' && <>
            <div className="sdev"><DeviceRows call={call} /></div>
            <div className="sdev"><ShareRows call={call} /></div>
            <label className="vol2"><span>{T.dAll}</span><input type="range" min={0} max={1} step={0.05} value={all} onChange={e => allTo(Number(e.target.value))} /><output>{pct(Math.round(all * 100))}</output></label>
            <TryMic call={call} />
            <button className="act fit" onClick={() => tryOut(dev.out)}><Ic n="vol" size={15} />{T.dTryOut}</button>
            <Row title={T.dNoise} sub={T.dNoiseSub}><Sw on={v.noise} label={T.dNoise} onChange={on => sound('noise', on)} /></Row>
            <Row title={T.dEcho} sub={T.dEchoSub}><Sw on={v.echo} label={T.dEcho} onChange={on => sound('echo', on)} /></Row>
            <Row title={T.dLevel} sub={T.dLevelSub}><Sw on={v.level} label={T.dLevel} onChange={on => sound('level', on)} /></Row>
            <Row title={T.dCues} sub={T.dCuesSub}><Sw on={snap.cues !== false} label={T.dCues} onChange={on => tell({ do: 'cues', on })} /></Row>
            <Row title={T.pointMe} sub={T.pointMeSub}><Sw on={points} label={T.pointMe} onChange={point} /></Row>
            <Row title={T.petsMeet} sub={T.petsMeetSub}><Sw on={pets} label={T.petsMeet} onChange={on => (on ? withLuna('companion', () => meet(true)) : meet(false))} /></Row>
          </>}
          {page === 'chat' && <>
            <Row title={T.zWords}><span className="seg2" role="radiogroup" aria-label={T.zWords}>{WORDS.map(n => <button key={n} role="radio" aria-checked={words === n} className={words === n ? 'on' : ''} onClick={() => onWords(n)}>{pct(n)}</button>)}</span></Row>
            <Row title={M.links} sub={veiled ? M.veil : M.linksSub}><Sw on={!!snap.links} label={M.links} onChange={on => { if (!veiled) tell({ do: 'links', on }); }} /></Row>
            <Row title={M.post} sub={veiled ? M.veil : snap.postOn && !snap.post ? `${M.postSub} ${M.postAway}` : M.postSub}><Sw on={!veiled && !!snap.postOn} label={M.post} onChange={on => { if (!veiled) tell({ do: 'post', on }); }} /></Row>
            <Row title={T.aTitle}><button className="act" onClick={onDress}><Ic n="palette" size={15} />{T.aOpen}</button></Row>
            <Row title={T.zSizes} sub={T.zSizesSub}><button className="act" onClick={onSizes}>{T.zReset}</button></Row>
          </>}
          {page === 'files' && <>
            <Row title={T.sTake} sub={T.sTakeSub}><Sw on={!!snap.welcome} label={T.sTake} onChange={on => tell({ do: 'welcome', on })} /></Row>
            <Row title={T.sFolder} sub={snap.folder}><button className="act" onClick={() => api.open(snap.folder).catch(fail)}>{T.sFolderShow}</button></Row>
            <p>{T.sFilesHow}</p>
          </>}
          {page === 'keep' && <Backup snap={snap} load={load} onBad={setBad} />}
          {page === 'ways' && snap.ways && <><Ways snap={snap} load={load} onBad={setBad} Field={Row} Toggle={Sw} /><p>{T.sKept}</p></>}
          {bad && <p className="bad" role="alert">{bad}</p>}
        </div>
      </div>
    </SheetBox>
  );
}
