// The call: everybody in it as a tile, a shared screen in front of them, and the buttons.
import { Board } from './board';
import { Suspense, lazy, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { withLuna } from '../ui/luna';
import { DeviceRows, ShareRows, useAll, useDevices } from './devices';
import { Ping } from './ping';
import { type Call, LINE } from './rtc';
import { useCalm } from './calm';
import { Shared } from './shared';
import { useFloat } from './float';
import { Captions, useEars } from './captions';
const Gather = lazy(() => import('./gather').then(m => ({ default: m.Gather })));
import { type CallNow, Face, M, type People, span, T } from './parts';

/** A stream's picture; its sound is played on its own (`Sound`), so a tile that goes away takes nothing with it. */
function Video({ s, mirror = false, calm = false }: { s: MediaStream; mirror?: boolean; calm?: boolean }) {
  const ref = useRef<HTMLVideoElement>(null);
  useCalm(ref, s, calm);
  return <video ref={ref} className={mirror ? 'mir' : ''} muted autoPlay playsInline disablePictureInPicture />;
}
function Sound({ s, vol, out }: { s: MediaStream; vol: number; out: string }) {
  const ref = useRef<HTMLAudioElement>(null);
  useEffect(() => {
    const a = ref.current!;
    a.srcObject = s;
    const go = () => a.play().catch(() => {});
    go();
    // until something was clicked here the browser may hold sound back
    window.addEventListener('pointerdown', go);
    return () => { window.removeEventListener('pointerdown', go); a.srcObject = null; };
  }, [s]);
  useEffect(() => { if (ref.current) ref.current.volume = vol; }, [vol]);
  useEffect(() => { (ref.current as unknown as { setSinkId?: (id: string) => Promise<void> })?.setSinkId?.(out).catch(() => {}); }, [out]);
  return <audio ref={ref} autoPlay />;
}

const vols = () => { try { return JSON.parse(localStorage.getItem('call.vol') ?? '{}') as Record<string, number>; } catch { return {}; } };

/** What is large in the call: nobody chosen (whoever shares a screen), everybody alike, or `cam:` / `screen:` and who. */
type Pick = null | 'all' | `${'cam' | 'screen'}:${string}`;

/** How many tiles stand in a row, in a wide room and in a tall one. */
const columns = (n: number) => {
  const wide = n < 3 ? n : n < 5 ? 2 : n < 10 ? 3 : 4, rest = n % wide;
  // a last row that is not full stands in the middle
  return { 'data-rest': rest || undefined, style: { '--n': wide, '--tall': n < 4 ? 1 : n < 9 ? 2 : 3, '--push': (wide - rest) / 2 } as React.CSSProperties };
};

/** How loud everybody is together (settings), and how loud this one is. */
const heard = (all: number, one = 1) => Math.min(1, all * one);

export function Stage({ mini, tiny, canSide, onTiny, onBack, call, c, me, people, gone, big, full, chat, unread, deaf, mic, name, onMic, onBig, onFull, onChat, onLeave }: { /** Another conversation is open: it floats over that one. */ mini: boolean; /** The window itself is small, over everything else. */ tiny: boolean; /** The window has the room for the chat beside it. */ canSide: boolean; onTiny: () => void; onBack: () => void; full: boolean; /** The conversation stands beside it while it is large. */ chat: boolean; unread: number; onFull: () => void; onChat: () => void; call: Call; c: CallNow; me: { id: string; name: string; hue: number }; people: People; gone: string[]; big: boolean; deaf: boolean; mic: boolean; name: string; onMic: (on: boolean) => void; onBig: () => void; onLeave: () => void }) {
  const [t, setT] = useState(Date.now());
  const [menu, setMenu] = useState(false);
  const [dev] = useDevices(call);
  const all = useAll();
  // nobody draws on a friend's screen by accident: the pen is taken, and put down again
  const [pen, setPen] = useState(false);
  const [cap, setCap] = useState(() => localStorage.getItem('call.captions') === '1');
  const reads = cap && !mini && !tiny;
  useEars(call, reads || call.keep, { title: name, since: c.since ?? 0, me: me.name }, people);
  const [vol, setVol] = useState(vols);
  const [mine, setMine] = useState<{ cam: MediaStream | null; screen: MediaStream | null }>({ cam: null, screen: null });
  useEffect(() => { const id = setInterval(() => { if (!document.hidden) setT(Date.now()); }, 1000); return () => clearInterval(id); }, []);
  const cam = call.mine[LINE.CAM], filmed = !!cam && !call.figure, scr = call.mine[LINE.SCREEN];
  useEffect(() => setMine(m => ({ ...m, cam: cam ? new MediaStream([cam]) : null })), [cam]);
  useEffect(() => setMine(m => ({ ...m, screen: scr ? new MediaStream([scr]) : null })), [scr]);
  const loud = (id: string, v: number) => { const n = { ...vol, [id]: v }; setVol(n); localStorage.setItem('call.vol', JSON.stringify(n)); };

  const peers = [...call.peers.values()];
  const [pick, setPick] = useState<Pick>(null);
  const away = peers.filter(p => p.shows.screen && call.left.has(p.id)).map(p => p.id);
  const screens = [...peers.filter(p => p.shows.screen && !call.left.has(p.id)).map(p => p.id), ...(mine.screen ? [me.id] : [])], open = screens.join();
  // a choice holds for as long as what was chosen is there
  const there = pick?.startsWith('screen:') ? screens.includes(pick.slice(7)) : pick?.startsWith('cam:') ? pick.slice(4) === me.id || peers.some(p => p.id === pick.slice(4)) : !!pick;
  const front: Pick = there ? pick : screens.length ? `screen:${screens[0]}` : 'all';
  const was = useRef(open);
  // everybody alike was chosen: a screen shared after that comes to the front all the same
  useEffect(() => { const old = was.current.split(','); if (open && open.split(',').some(id => !old.includes(id))) setPick(p => (p === 'all' ? null : p)); was.current = open; }, [open]);
  useEffect(() => { if (pick && !there) setPick(null); }, [pick, there]);
  const large = front !== 'all', fScreen = front?.startsWith('screen:') ? front.slice(7) : '', fCam = front?.startsWith('cam:') ? front.slice(4) : '';
  const shown = peers.find(p => p.id === fScreen), canPen = !!shown?.shows.marks;
  const nameOf = (id: string) => (id === me.id ? T.you : people.get(id)?.name ?? '?');
  const took = useRef<{ k: Exclude<Pick, null>; at: number } | null>(null);
  const take = (k: Exclude<Pick, null>) => { took.current = { k, at: Date.now() }; setPick(front === k ? 'all' : k); };
  /** The second press of a double one: the first has moved the tiles, so it may land on anything. */
  const twice = (e: React.MouseEvent) => { const t = took.current; if (e.detail !== 2 || !t || Date.now() - t.at > 700) return; e.stopPropagation(); took.current = null; setPick(t.k); if (!full) onFull(); };
  /** The whole tile is the button that brings it to the front. */
  const picker = (k: Exclude<Pick, null>, id: string) => { const on = front === k, l = on ? T.frontOff : (k.startsWith('screen:') ? T.frontScreen : T.front)(nameOf(id)); return <button type="button" className="tpick" aria-pressed={on} aria-label={l} title={l} onClick={() => take(k)} />; };

  const spot = useFloat();
  useEffect(() => {
    if (!mini || tiny) return;
    spot.settle();
    addEventListener('resize', spot.settle);
    return () => removeEventListener('resize', spot.settle);
  }, [mini, tiny]);

  // the whole screen is one picture: what stands on it goes away while the hand rests
  const solo = full && large, [calm, setCalm] = useState(false), sec = spot.box;
  const rest = solo && !menu && !pen;
  useEffect(() => {
    setCalm(false);
    if (!rest) return;
    let id = 0, x = -1, y = -1;
    const later = () => { clearTimeout(id); id = window.setTimeout(() => { if (!sec.current?.querySelector('.ctl:hover,.sthead:hover,.tiles:hover,.shvol:hover')) setCalm(true); else later(); }, 2500); };
    // (a mouse that lies still reports itself when what is under it changes)
    const moved = (e: Event) => { if (e instanceof PointerEvent && e.type === 'pointermove') { if (Math.hypot(e.screenX - x, e.screenY - y) < 3) return; x = e.screenX; y = e.screenY; } setCalm(false); later(); };
    const on = ['pointermove', 'pointerdown', 'keydown'] as const;
    on.forEach(k => addEventListener(k, moved));
    later();
    return () => { clearTimeout(id); on.forEach(k => removeEventListener(k, moved)); };
  }, [rest]);
  useEffect(() => { if (!canPen) setPen(false); }, [shown?.id, canPen]);
  useEffect(() => {
    if (!pen) return;
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); setPen(false); } };
    addEventListener('keydown', key, true);
    return () => removeEventListener('keydown', key, true);
  }, [pen]);
  // the sound of a shared screen has a loudness of its own, apart from the voice of whoever shares it
  const show = (id: string) => vol['screen:' + id] ?? 1, before = useRef(1);
  const quiet = (id: string) => { if (show(id) > 0) { before.current = show(id); loud('screen:' + id, 0); } else loud('screen:' + id, before.current || 1); };
  const bigSay = full ? T.fullOff : T.full;
  const leaveScreen = (id: string) => { setPen(false); if (full && fScreen === id) onFull(); call.watching(id, false); };
  const trouble = { '': '', mic: T.noMic, cam: T.noCam, screen: T.noScreen }[call.trouble];
  const say = !peers.length ? T.calling : c.since ? span(Math.max(0, (t - c.since) / 1000)) : T.connecting;
  const writing = [...(call.keep ? [T.you] : []), ...peers.filter(p => p.shows.keep).map(p => people.get(p.id)?.name ?? '?')];
  return (
    <section ref={sec} onClickCapture={twice} className={'stage' + (large ? ' shows' : '') + (solo ? ' solo' : '') + (solo && calm ? ' calm' : '') + (mini || tiny ? ' mini' : '') + (tiny ? ' tiny' : '')} style={mini && !tiny ? spot.style : undefined} aria-label={name}>
      <div className="sthead" onPointerDown={mini && !tiny ? spot.move : undefined} title={mini && !tiny ? T.miniMove : undefined} {...(tiny ? { 'data-tauri-drag-region': true } : {})}>
        <b>{name}</b><small>{say}</small>{!mini && !tiny && <Ping call={call} people={people} down />}{writing.length > 0 && !tiny && <i className="wrt" role="status" title={M.writes(writing.join(', '))}><Ic n="pen" size={12} /><span>{M.writes(writing.join(', '))}</span></i>}<span className="grow" />
        {large && !mini && !tiny && <button className="ib" onClick={() => setPick('all')} title={T.frontOff} aria-label={T.frontOff}><Ic n="people" size={16} /></button>}
        {mini && !tiny && <button className="ib" onClick={onBack} title={T.showCall} aria-label={T.showCall}><Ic n="grow" size={14} /></button>}
        {big && !mini && !tiny && <button className={'ib' + (chat ? ' on' : '')} aria-pressed={chat} onClick={onChat} title={chat ? T.chatHide : T.chatShow} aria-label={chat ? T.chatHide : T.chatShow}><Ic n="chats" size={16} />{!chat && unread > 0 && <em>{unread > 99 ? '99+' : unread}</em>}</button>}
        {!full && !mini && !tiny && canSide && <button className="ib" onClick={onBig} title={big ? T.below : T.beside} aria-label={big ? T.below : T.beside}><Ic n={big ? 'below' : 'win'} size={16} /></button>}
        {!full && <button className="ib" onClick={onTiny} title={tiny ? T.tinyOff : T.tiny} aria-label={tiny ? T.tinyOff : T.tiny}><Ic n={tiny ? 'grow' : 'tiny'} size={tiny ? 14 : 16} /></button>}
        {!mini && !tiny && <button className="ib" onClick={onFull} title={(full ? T.fullOff : T.full) + ' (F11)'} aria-label={full ? T.fullOff : T.full}><Ic n="full" size={15} /></button>}
      </div>
      {shown ? <Shared key={shown.id} s={shown.streams[LINE.SCREEN]} of={shown.id} marks={call.marks} note={T.theirScreen(people.get(shown.id)?.name ?? '')} onBig={onFull} bigSay={bigSay} can={pen && canPen ? T.pointHere : undefined} say={m => { call.marks.add({ ...me, name: '' }, m); call.point(m); }} leave={{ say: T.shLeave, go: () => leaveScreen(shown.id) }}><button type="button" className="ib" aria-pressed={show(shown.id) === 0} title={show(shown.id) ? T.shMute : T.shUnmute} aria-label={show(shown.id) ? T.shMute : T.shUnmute} onClick={() => quiet(shown.id)}><Ic n={show(shown.id) ? 'vol' : 'mute'} size={16} /></button><input type="range" min={0} max={1} step={0.05} value={show(shown.id)} aria-label={T.shVol} title={T.shVol} onChange={e => loud('screen:' + shown.id, Number(e.target.value))} /><output>{Math.round(show(shown.id) * 100)}</output></Shared>
        : fScreen && mine.screen ? <Shared key="me" own s={mine.screen} of={me.id} marks={call.marks} note={T.myScreen} onBig={onFull} bigSay={bigSay} />
        : fCam && (() => {
          const p = peers.find(x => x.id === fCam), own = fCam === me.id, hue = own ? me.hue : people.get(fCam)?.hue ?? 0;
          const s = own ? mine.cam : p?.shows.cam && p.state === 'on' ? p.streams[LINE.CAM] : null;
          return <div key={front} className="scr one" data-talk={fCam} style={{ ['--hue' as string]: hue }} onDoubleClick={onFull}>{s ? <Video s={s} mirror={own} /> : <Face who={fCam} hue={hue} on={own || p?.state === 'on'} size={168} />}<button type="button" className="ib scrbig" title={bigSay} aria-label={bigSay} onDoubleClick={e => e.stopPropagation()} onClick={onFull}><Ic n="full" size={16} /></button><small>{nameOf(fCam)}</small></div>;
        })()}
      <div className="tiles" {...columns(peers.length + c.asked.length + 1 + screens.filter(id => id !== fScreen).length + away.length)}>
        {peers.map(p => {
          const w = people.get(p.id);
          return (
            <div key={p.id} className="tile" data-talk={p.id} style={{ ['--hue' as string]: w?.hue ?? 0 }}>
              {p.shows.cam && p.state === 'on' ? <Video s={p.streams[LINE.CAM]} /> : <Face who={p.id} hue={w?.hue ?? 0} on={p.state === 'on'} size={88} />}
              {picker(`cam:${p.id}`, p.id)}
              <span className="tn">{!p.shows.mic && <Ic n="micoff" size={12} />}<b>{w?.name ?? '?'}</b>{(p.state !== 'on' || gone.includes(p.id)) && <small>{gone.includes(p.id) ? T.wait : p.state === 'broken' ? T.broken : T.connecting}</small>}</span>
              {!p.shows.mic && <span className="vh">{T.theirMic}</span>}
              <input type="range" className="tvol" min={0} max={1} step={0.05} value={vol[p.id] ?? 1} onChange={e => loud(p.id, Number(e.target.value))} aria-label={`${T.vol}: ${w?.name ?? ''}`} title={T.vol} />
              <Sound s={p.streams[LINE.VOICE]} vol={deaf ? 0 : heard(all, vol[p.id])} out={dev.out} /><Sound s={p.streams[LINE.SOUND]} vol={deaf || call.left.has(p.id) ? 0 : heard(all, show(p.id))} out={dev.out} />
            </div>
          );
        })}
        {c.asked.map(id => <div key={id} className="tile asked" style={{ ['--hue' as string]: people.get(id)?.hue ?? 0 }}><Face who={id} hue={people.get(id)?.hue ?? 0} on={false} size={72} /><span className="tn"><b>{people.get(id)?.name ?? '?'}</b><small>{T.calling}</small></span></div>)}
        <div className="tile own" data-talk={me.id} style={{ ['--hue' as string]: me.hue }}>{mine.cam ? <Video s={mine.cam} mirror /> : <Face who={me.id} hue={me.hue} on size={88} />}{picker(`cam:${me.id}`, me.id)}<span className="tn">{!mic && <Ic n="micoff" size={12} />}<b>{T.you}</b></span></div>
        {screens.filter(id => id !== fScreen).map(id => { const s = id === me.id ? mine.screen : peers.find(p => p.id === id)?.streams[LINE.SCREEN]; return s && <div key={'screen:' + id} className="tile tscr"><Video s={s} calm={id === me.id} />{picker(`screen:${id}`, id)}{id !== me.id && <button type="button" className="ib tleave" title={T.shLeave} aria-label={`${T.shLeave}: ${nameOf(id)}`} onClick={() => leaveScreen(id)}><Ic n="x" size={14} /></button>}<span className="tn"><Ic n="screen" size={12} /><b>{nameOf(id)}</b></span></div>; })}
        {away.map(id => <button type="button" key={'left:' + id} className="tile tback" title={T.shBackSub} onClick={() => call.watching(id, true)}><Ic n="screen" size={22} /><b>{T.shBack}</b><small>{nameOf(id)}</small></button>)}
      </div>
      {call.hold && mic && <p className={'ptt' + (call.held ? ' on' : '')}><Ic n={call.held ? 'mic' : 'micoff'} size={14} /><span>{T.dPttNow}</span><kbd>{call.hold.name}</kbd></p>}
      {mini && !tiny && <div className="stgrow" role="separator" aria-orientation="vertical" tabIndex={0} aria-label={T.zStage} title={T.zGrip} onPointerDown={spot.size} onKeyDown={spot.key} />}
      {reads && peers.length > 0 && <Captions call={call} people={people} />}
      {trouble && <p className="bad" role="alert">{trouble}</p>}
      <div className="ctl">
        {call.meets && <Suspense fallback={null}><Gather call={call} name={nameOf} shown={!mini && !tiny && !solo} /></Suspense>}
        <button data-n={T.sMic} className={'cbtn' + (mic ? '' : ' off')} aria-pressed={mic} title={mic ? T.micOff : T.micOn} aria-label={mic ? T.micOff : T.micOn} onClick={() => onMic(!mic)}><Ic n={mic ? 'mic' : 'micoff'} size={18} /></button>
        <button data-n={T.sCam} className={'cbtn' + (filmed ? ' on' : '')} aria-pressed={filmed} title={filmed ? T.camOff : T.camOn} aria-label={filmed ? T.camOff : T.camOn} onClick={() => call.cam(!filmed)}><Ic n="cam" size={18} /></button>
        <button data-n={T.sScr} className={'cbtn' + (scr ? ' on' : '')} aria-pressed={!!scr} title={scr ? T.scrOff : T.scrOn} aria-label={scr ? T.scrOff : T.scrOn} onClick={() => call.screen(!scr)}><Ic n="screen" size={18} /></button>
        {canPen && <button data-n={T.sPen} className={'cbtn' + (pen ? ' on' : '')} aria-pressed={pen} title={pen ? T.penOff : T.penOn} aria-label={pen ? T.penOff : T.penOn} onClick={() => setPen(p => !p)}><Ic n="pen" size={18} /></button>}
        {shown && <button data-n={T.sOff} className="cbtn shoff" title={T.shLeaveSub} aria-label={T.shLeave} onClick={() => leaveScreen(shown.id)}><Ic n="screen" size={18} /></button>}
        {scr && <button data-n={T.sAim} className={'cbtn' + (call.pointing ? ' on' : ' nodraw')} aria-pressed={call.pointing} title={call.pointing ? T.drawYes : T.drawNo} aria-label={T.drawMay} onClick={() => call.allow(!call.pointing)}><Ic n="scribble" size={18} /></button>}
        {scr?.label.startsWith('screen:') && <button data-n={T.sPen} className="cbtn" title={T.drawOn} aria-label={T.drawOn} onClick={() => { const { width: w = 0, height: h = 0 } = scr.getSettings(); invoke('snap_draw', { on: { label: scr.label, w, h } }).catch(() => {}); }}><Ic n="pen" size={18} /></button>}
        <button data-n={T.sCap} className={'cbtn cap' + (cap ? ' on' : '')} aria-pressed={cap} title={cap ? M.capOff : `${M.capOn}. ${M.capSub}`} aria-label={cap ? M.capOff : M.capOn} onClick={() => { setCap(!cap); localStorage.setItem('call.captions', cap ? '0' : '1'); }}><Ic n="type" size={18} /></button>
        <button data-n={T.sPal} className={'cbtn pal' + (call.figure ? ' on' : '')} aria-pressed={call.figure} title={call.figure ? T.palOff : T.palOn} aria-label={call.figure ? T.palOff : T.palOn} onClick={() => (call.figure ? call.character(false, me.hue) : withLuna('companion', () => call.character(true, me.hue)))}><Ic n="smile" size={18} /></button>
        <Board call={call} />
        <span className="devw" onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setMenu(false); }} onKeyDown={e => { if (e.key === 'Escape') setMenu(false); }}>
          <button data-n={T.sMore} className="cbtn" aria-expanded={menu} title={T.devices} aria-label={T.devices} onClick={() => setMenu(m => !m)}><Ic n="tune" size={18} /></button>
          {menu && <span className="devs" role="group" aria-label={T.devices}>
            <DeviceRows call={call} focus />
            <ShareRows call={call} />
            <label className="devsw"><input type="checkbox" checked={call.pointing} onChange={e => call.allow(e.target.checked)} /><span>{T.pointMe}</span></label>
            <label className="devsw"><input type="checkbox" checked={call.meets} onChange={e => (e.target.checked ? withLuna('companion', () => call.meeting(true)) : call.meeting(false))} /><span>{T.petsMeet}</span></label>
          </span>}
        </span>
        <button data-n={T.sLeave} className="cbtn leave" title={T.leave} aria-label={T.leave} onClick={onLeave}><Ic n="hang" size={20} /></button>
      </div>
    </section>
  );
}
