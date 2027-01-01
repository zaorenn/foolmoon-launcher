// Settings ▸ Luna: each thing Luna opens, shown alive before it is paid for. The looks, the notch, the voice and the companion are drawn by
// the very code the app uses, on this desktop's own wallpaper; the recordings are an example, and say so.
import { useEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react';
import { useAnim } from '../ui/anim';
import { paintMusic, paintVoice, songAt, speechAt, fxOf, FX, type Box, type Music, type Voice } from '../ui/fx';
import { Ic } from '../ui/icons';
import { LOOK, getLook, pref, readTheme } from '../ui/look';
import type { DockLook } from '../ui/bridge';
import { drawPet, started, type Trick } from '../pet/made';
import { TEXT } from '../i18n/settings/luna';
import { Pic } from './fxlab';
import { DeskStage, useWallpaper } from './stage';
import './lunastage.css';

type Words = (typeof TEXT)['tr'];
export type Page = 'look' | 'notch' | 'account' | 'keys' | 'call';
const SCENE_MS = 9000;
const still = fxOf({ fx: FX }, true);

/** Which of `n` it is now: one after the other, `ms` each, and the first for good where nothing moves. */
function useTurn(n: number, ms: number) {
  const [i, setI] = useState(0), full = useAnim() === 'full';
  useEffect(() => { if (!full) return; const t = window.setInterval(() => { if (!document.hidden) setI(i => (i + 1) % n); }, ms); return () => clearInterval(t); }, [n, ms, full]);
  return i;
}

const PETS: [string, Trick][] = [['luna', 'wave'], ['kit', 'dance'], ['neko', 'cheer'], ['ember', 'flip']];
function Pet({ T }: { T: Words }) {
  const i = useTurn(PETS.length, 2600), [name, trick] = PETS[i], full = useAnim() === 'full';
  const svg = useMemo(() => drawPet(started(name), { id: 'ls', trick: full ? trick : '', mood: 'happy' }), [name, trick, full]);
  return <div className="ls-pet"><span key={name} className="ls-kin" dangerouslySetInnerHTML={{ __html: svg }} /><p className="ls-bubble" key={i % 2}>{T.petSay[i % 2]}</p></div>;
}

/** The desktop as it is, and the same one in grain; the line between them is the viewer's to move. */
function Grain({ T }: { T: Words }) {
  const wall = useWallpaper(), full = useAnim() === 'full', [x, setX] = useState(full ? 100 : 46), held = useRef(false);
  const now = useMemo(() => { const l = getLook(); return l.material === 'grain' || l.notch === 'grain' ? { ...l, material: LOOK.material, notch: LOOK.notch } : l; }, []), theme = readTheme(pref.get('theme', 'blood')), dock = {} as DockLook;
  useEffect(() => { if (!full) return; const t = window.setTimeout(() => { if (!held.current) setX(46); }, 350); return () => clearTimeout(t); }, [full]);
  return (
    <div className={'ls-two' + (held.current ? '' : ' glide')} style={{ '--x': x + '%' } as CSSProperties}>
      <DeskStage look={now} theme={theme} dock={dock} wallpaper={wall} />
      <div className="ls-over"><DeskStage look={{ ...now, material: 'grain', notch: 'grain' }} theme={theme} dock={dock} wallpaper={wall} /></div>
      <i className="ls-line" /><b className="ls-tag a">{T.nowLook}</b><b className="ls-tag b">{T.grain}</b>
      <input type="range" min={0} max={100} value={x} aria-label={T.compare} onChange={e => { held.current = true; setX(+e.target.value); }} />
    </div>
  );
}

const SONGS: Music[] = ['tide', 'crown', 'orbit', 'echo', 'strings'];
function Notch({ T }: { T: Words }) {
  const kind = SONGS[useTurn(SONGS.length, 2400)];
  return (
    <div className="ls-notch">
      <Pic fx={still} sound={songAt} draw={(g, w, _h, _t, ear, c) => { const b: Box = { x: w / 2 - 190, y: 118, w: 380, h: 78, r: 34 }; paintMusic(g, kind, b, ear, c, 2.3); g.fillStyle = c.ground; g.beginPath(); g.roundRect(b.x, b.y, b.w, b.h, b.r); g.fill(); }} />
      <div className="ls-song"><i /><span><b>{T.song}</b><small>{T.artist}</small></span><Ic n="pause" sw={2} size={19} /></div>
    </div>
  );
}

const VOICES: Voice[] = ['silk', 'orbit', 'bars'];
function Say({ T }: { T: Words }) {
  const i = useTurn(VOICES.length, 3600), kind = VOICES[i], words = T.spoken.split(' ');
  return (
    <div className="ls-voice">
      <Pic fx={still} sound={speechAt} draw={(g, w, _h, _t, ear, c) => { const b: Box = { x: w / 2 - 200, y: 78, w: 400, h: 76, r: 38 }; paintMusic(g, 'echo', b, ear, c, 1.3); g.fillStyle = c.ground; g.beginPath(); g.roundRect(b.x, b.y, b.w, b.h, b.r); g.fill(); g.save(); g.translate(b.x + 34, b.y + 11); paintVoice(g, kind, b.w - 68, b.h - 22, ear, c, c.words, 1.1); g.restore(); }} />
      <p key={i}>{words.map((w, n) => <span key={n} style={{ '--n': n } as CSSProperties}>{w} </span>)}</p>
    </div>
  );
}

const Said = ({ children }: { children: ReactNode }) => <p className="ls-said"><Ic n="mic" sw={2} size={14} />{children}</p>;
function Replay({ T }: { T: Words }) {
  return (
    <div className="ls-replay">
      <Said>{T.replaySay}</Said>
      <div className="ls-film"><div>{Array.from({ length: 24 }, (_, i) => <i key={i} style={{ '--n': i } as CSSProperties} />)}</div><u /></div>
      <div className="ls-ends"><span>−5:00</span><span>{T.justNow}</span></div>
      <div className="ls-file"><Ic n="cam" sw={1.8} size={18} /><span><b>{T.clip}</b><small>0:30 · MP4</small></span><Ic n="check" sw={2.4} size={16} /></div>
    </div>
  );
}
function Meet({ T }: { T: Words }) {
  return (
    <div className="ls-meet">
      <div className="ls-track" aria-hidden="true">{Array.from({ length: 64 }, (_, i) => <i key={i} className={'w' + [0, 1, 0, 2, 1, 2][Math.floor(i / 11)]} style={{ '--h': 0.25 + 0.75 * speechAt(i * 0.37 + 2), '--n': i } as CSSProperties} />)}</div>
      {T.meetLines.map(([who, line], i) => <p key={i} style={{ '--n': i } as CSSProperties}><b className={'w' + i}>{who}</b><span>{line}</span></p>)}
    </div>
  );
}
function Calls({ T }: { T: Words }) {
  return (
    <div className="ls-calls">
      <p className="ls-ask"><Ic n="search" sw={2} size={16} /><span>{T.callAsk}</span></p>
      {T.callFound.map(([when, who, line], i) => <p key={i} className={i ? '' : 'hit'} style={{ '--n': i } as CSSProperties}><small>{when}</small><b>{who}</b><span>{line}</span></p>)}
    </div>
  );
}

/** `opened`: Luna has opened just now; for a moment the stage says so. */
export function LunaStage({ L, go, opened }: { L: 'tr' | 'en'; go: (page: Page) => void; opened: boolean }) {
  const T = TEXT[L], full = useAnim() === 'full', [at, setAt] = useState(0), [runs, setRuns] = useState(true), moves = full && runs, row = useRef<HTMLDivElement>(null);
  const parts: [string, string, string, string, Page, (p: { T: Words }) => ReactNode, boolean?][] = [
    ['pet', 'smile', T.pet, T.petSub, 'look', Pet], ['grain', 'palette', T.grain, T.grainSub, 'look', Grain], ['notch', 'notch', T.notch, T.notchSub, 'notch', Notch], ['voice', 'mic', T.voice, T.voiceSub, 'notch', Say],
    ['replay', 'cam', T.replay, T.replaySub, 'keys', Replay, true], ['meet', 'people', T.meet, T.meetSub, 'keys', Meet, true], ['calls', 'past', T.calls, T.callsSub, 'call', Calls, true]];
  // on to the next by itself until somebody takes over
  useEffect(() => { if (!moves) return; const t = window.setTimeout(() => setAt(i => (i + 1) % parts.length), SCENE_MS); return () => clearTimeout(t); }, [moves, at, parts.length]);
  const pick = (i: number) => { setRuns(false); setAt((i + parts.length) % parts.length); };
  const keys = (e: KeyboardEvent) => {
    const to = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: parts.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault(); pick(to); (row.current?.children[(to + parts.length) % parts.length] as HTMLElement | undefined)?.focus();
  };
  const [id, , name, sub, page, Scene, sample] = parts[at];
  return (
    <section className="ls">
      <div className="ls-view" id="ls-view" role="tabpanel" aria-labelledby={'ls-' + id} onPointerDown={() => setRuns(false)}>
        <div key={id} className="ls-scene"><Scene T={T} /></div>
        {sample && <small className="ls-sample">{T.sample}</small>}
        {opened && <div className="ls-opened" role="status"><Ic n="moon" sw={1.6} size={44} /><b>{T.on}</b></div>}
      </div>
      <div className="ls-cap"><div key={id}><h3>{name}</h3><p>{sub}</p></div>
        {full && <button type="button" className="ls-hold" aria-label={runs ? T.hold : T.goOn} title={runs ? T.hold : T.goOn} onClick={() => setRuns(r => !r)}><Ic n={runs ? 'pause' : 'play'} sw={2} size={14} /></button>}
        <button type="button" className="btn ghost sm" onClick={() => go(page)}>{T.see}</button></div>
      <div className="luna-parts" role="tablist" aria-label={T.inside} ref={row} onKeyDown={keys}>
        {parts.map(([k, icon, name], i) => <button key={k} id={'ls-' + k} type="button" role="tab" aria-selected={i === at} aria-controls="ls-view" tabIndex={i === at ? 0 : -1} onClick={() => pick(i)}>
          <Ic n={icon as never} sw={1.8} size={19} /><span>{name}</span><u key={`${at}${moves}`} className={i === at && moves ? 'run' : ''} /></button>)}
      </div>
    </section>
  );
}
