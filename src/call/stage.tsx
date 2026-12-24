// The call: everybody in it as a tile, a shared screen in front of them, and the buttons.
import { Board } from './board';
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { DeviceRows, ShareRows, useAll, useDevices } from './devices';
import { Ping } from './ping';
import { type Call, LINE } from './rtc';
import { Shared } from './shared';
import { type CallNow, Face, type People, span, T } from './parts';

/** A stream's picture; its sound is played on its own (`Sound`), so a tile that goes away takes nothing with it. */
function Video({ s, mirror = false }: { s: MediaStream; mirror?: boolean }) {
  const ref = useRef<HTMLVideoElement>(null);
  useEffect(() => { const v = ref.current; if (v) { v.srcObject = s; v.play().catch(() => {}); } return () => { if (v) v.srcObject = null; }; }, [s]);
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

/** How loud everybody is together (settings), and how loud this one is. */
const heard = (all: number, one = 1) => Math.min(1, all * one);

export function Stage({ call, c, me, people, gone, big, full, chat, unread, deaf, mic, name, onMic, onBig, onFull, onChat, onLeave }: { full: boolean; /** The conversation stands beside it while it is large. */ chat: boolean; unread: number; onFull: () => void; onChat: () => void; call: Call; c: CallNow; me: { id: string; name: string; hue: number }; people: People; gone: string[]; big: boolean; deaf: boolean; mic: boolean; name: string; onMic: (on: boolean) => void; onBig: () => void; onLeave: () => void }) {
  const [t, setT] = useState(Date.now());
  const [menu, setMenu] = useState(false);
  const [dev] = useDevices(call);
  const all = useAll();
  // nobody draws on a friend's screen by accident: the pen is taken, and put down again
  const [pen, setPen] = useState(false);
  const [vol, setVol] = useState(vols);
  const [mine, setMine] = useState<{ cam: MediaStream | null; screen: MediaStream | null }>({ cam: null, screen: null });
  useEffect(() => { const id = setInterval(() => { if (!document.hidden) setT(Date.now()); }, 1000); return () => clearInterval(id); }, []);
  const cam = call.mine[LINE.CAM], scr = call.mine[LINE.SCREEN];
  useEffect(() => setMine(m => ({ ...m, cam: cam ? new MediaStream([cam]) : null })), [cam]);
  useEffect(() => setMine(m => ({ ...m, screen: scr ? new MediaStream([scr]) : null })), [scr]);
  const loud = (id: string, v: number) => { const n = { ...vol, [id]: v }; setVol(n); localStorage.setItem('call.vol', JSON.stringify(n)); };

  const peers = [...call.peers.values()];
  const shown = peers.find(p => p.shows.screen), canPen = !!shown?.shows.marks;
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
  const trouble = { '': '', mic: T.noMic, cam: T.noCam, screen: T.noScreen }[call.trouble];
  const say = !peers.length ? T.calling : c.since ? span(Math.max(0, (t - c.since) / 1000)) : T.connecting;
  return (
    <section className={'stage' + (shown || mine.screen ? ' shows' : '')} aria-label={name}>
      <div className="sthead"><b>{name}</b><small>{say}</small><Ping call={call} people={people} down /><span className="grow" />{big && <button className={'ib' + (chat ? ' on' : '')} aria-pressed={chat} onClick={onChat} title={chat ? T.chatHide : T.chatShow} aria-label={chat ? T.chatHide : T.chatShow}><Ic n="chats" size={16} />{!chat && unread > 0 && <em>{unread > 99 ? '99+' : unread}</em>}</button>}<button className="ib" onClick={onFull} title={(full ? T.fullOff : T.full) + ' (F11)'} aria-label={full ? T.fullOff : T.full}><Ic n="full" size={15} /></button><button className="ib" onClick={onBig} title={big ? T.small : T.big} aria-label={big ? T.small : T.big}><Ic n={big ? 'shrink' : 'grow'} size={14} /></button></div>
      {shown ? <Shared key={shown.id} s={shown.streams[LINE.SCREEN]} of={shown.id} marks={call.marks} note={T.theirScreen(people.get(shown.id)?.name ?? '')} onBig={onBig} can={pen && canPen ? T.pointHere : undefined} say={m => { call.marks.add({ ...me, name: '' }, m); call.point(m); }}><button type="button" className="ib" aria-pressed={show(shown.id) === 0} title={show(shown.id) ? T.shMute : T.shUnmute} aria-label={show(shown.id) ? T.shMute : T.shUnmute} onClick={() => quiet(shown.id)}><Ic n={show(shown.id) ? 'vol' : 'mute'} size={16} /></button><input type="range" min={0} max={1} step={0.05} value={show(shown.id)} aria-label={T.shVol} title={T.shVol} onChange={e => loud('screen:' + shown.id, Number(e.target.value))} /><output>{Math.round(show(shown.id) * 100)}</output></Shared>
        : mine.screen && <Shared key="me" s={mine.screen} of={me.id} marks={call.marks} note={T.myScreen} onBig={onBig} />}
      <div className="tiles" style={{ ['--n' as string]: Math.min(4, peers.length + c.asked.length + 1) }}>
        {peers.map(p => {
          const w = people.get(p.id);
          return (
            <div key={p.id} className="tile" data-talk={p.id} style={{ ['--hue' as string]: w?.hue ?? 0 }}>
              {p.shows.cam && p.state === 'on' ? <Video s={p.streams[LINE.CAM]} /> : <Face who={p.id} hue={w?.hue ?? 0} on={p.state === 'on'} size={72} />}
              <span className="tn">{!p.shows.mic && <Ic n="micoff" size={12} />}<b>{w?.name ?? '?'}</b>{(p.state !== 'on' || gone.includes(p.id)) && <small>{gone.includes(p.id) ? T.wait : p.state === 'broken' ? T.broken : T.connecting}</small>}</span>
              {!p.shows.mic && <span className="vh">{T.theirMic}</span>}
              <input type="range" className="tvol" min={0} max={1} step={0.05} value={vol[p.id] ?? 1} onChange={e => loud(p.id, Number(e.target.value))} aria-label={`${T.vol}: ${w?.name ?? ''}`} title={T.vol} />
              <Sound s={p.streams[LINE.VOICE]} vol={deaf ? 0 : heard(all, vol[p.id])} out={dev.out} /><Sound s={p.streams[LINE.SOUND]} vol={deaf ? 0 : heard(all, show(p.id))} out={dev.out} />
            </div>
          );
        })}
        {c.asked.map(id => <div key={id} className="tile asked" style={{ ['--hue' as string]: people.get(id)?.hue ?? 0 }}><Face who={id} hue={people.get(id)?.hue ?? 0} on={false} size={72} /><span className="tn"><b>{people.get(id)?.name ?? '?'}</b><small>{T.calling}</small></span></div>)}
        <div className="tile own" data-talk={me.id} style={{ ['--hue' as string]: me.hue }}>{mine.cam ? <Video s={mine.cam} mirror /> : <Face who={me.id} hue={me.hue} on size={72} />}<span className="tn">{!mic && <Ic n="micoff" size={12} />}<b>{T.you}</b></span></div>
      </div>
      {call.hold && mic && <p className={'ptt' + (call.held ? ' on' : '')}><Ic n={call.held ? 'mic' : 'micoff'} size={14} /><span>{T.dPttNow}</span><kbd>{call.hold.name}</kbd></p>}
      {trouble && <p className="bad" role="alert">{trouble}</p>}
      <div className="ctl">
        <button className={'cbtn' + (mic ? '' : ' off')} aria-pressed={mic} title={mic ? T.micOff : T.micOn} aria-label={mic ? T.micOff : T.micOn} onClick={() => onMic(!mic)}><Ic n={mic ? 'mic' : 'micoff'} size={18} /></button>
        <button className={'cbtn' + (cam ? ' on' : '')} aria-pressed={!!cam} title={cam ? T.camOff : T.camOn} aria-label={cam ? T.camOff : T.camOn} onClick={() => call.cam(!cam)}><Ic n="cam" size={18} /></button>
        <button className={'cbtn' + (scr ? ' on' : '')} aria-pressed={!!scr} title={scr ? T.scrOff : T.scrOn} aria-label={scr ? T.scrOff : T.scrOn} onClick={() => call.screen(!scr)}><Ic n="screen" size={18} /></button>
        {canPen && <button className={'cbtn' + (pen ? ' on' : '')} aria-pressed={pen} title={pen ? T.penOff : T.penOn} aria-label={pen ? T.penOff : T.penOn} onClick={() => setPen(p => !p)}><Ic n="pen" size={18} /></button>}
        {scr && <button className={'cbtn' + (call.pointing ? ' on' : ' nodraw')} aria-pressed={call.pointing} title={call.pointing ? T.drawYes : T.drawNo} aria-label={T.drawMay} onClick={() => call.allow(!call.pointing)}><Ic n="scribble" size={18} /></button>}
        {scr?.label.startsWith('screen:') && <button className="cbtn" title={T.drawOn} aria-label={T.drawOn} onClick={() => { const { width: w = 0, height: h = 0 } = scr.getSettings(); invoke('snap_draw', { on: { label: scr.label, w, h } }).catch(() => {}); }}><Ic n="pen" size={18} /></button>}
        <Board call={call} />
        <span className="devw" onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setMenu(false); }} onKeyDown={e => { if (e.key === 'Escape') setMenu(false); }}>
          <button className="cbtn" aria-expanded={menu} title={T.devices} aria-label={T.devices} onClick={() => setMenu(m => !m)}><Ic n="tune" size={18} /></button>
          {menu && <span className="devs" role="group" aria-label={T.devices}>
            <DeviceRows call={call} focus />
            <ShareRows call={call} />
            <label className="devsw"><input type="checkbox" checked={call.pointing} onChange={e => call.allow(e.target.checked)} /><span>{T.pointMe}</span></label>
          </span>}
        </span>
        <button className="cbtn leave" title={T.leave} aria-label={T.leave} onClick={onLeave}><Ic n="hang" size={20} /></button>
      </div>
    </section>
  );
}
