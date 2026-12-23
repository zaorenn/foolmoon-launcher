// The call: everybody in it as a tile, a shared screen in front of them, and the buttons.
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { brief, deviceNames } from '../ui/text';
import { type Call, devices, LINE } from './rtc';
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

export function Stage({ call, c, me, people, gone, big, deaf, mic, name, onMic, onBig, onLeave }: { call: Call; c: CallNow; me: { id: string; name: string; hue: number }; people: People; gone: string[]; big: boolean; deaf: boolean; mic: boolean; name: string; onMic: (on: boolean) => void; onBig: () => void; onLeave: () => void }) {
  const [t, setT] = useState(Date.now());
  const [talks, setTalks] = useState<string>('');
  const [menu, setMenu] = useState(false);
  const [list, setList] = useState<MediaDeviceInfo[]>([]);
  const [dev, setDev] = useState(devices);
  const [vol, setVol] = useState(vols);
  const [mine, setMine] = useState<{ cam: MediaStream | null; screen: MediaStream | null }>({ cam: null, screen: null });
  useEffect(() => { const id = setInterval(() => { if (!document.hidden) setT(Date.now()); }, 1000); return () => clearInterval(id); }, []);
  // who is speaking, looked at a few times a second and only while it can be seen
  useEffect(() => {
    const id = setInterval(() => {
      if (document.hidden) return;
      const l = [...call.peers.values()].filter(p => p.loud() > 0.02).map(p => p.id).sort().join(' ');
      setTalks(x => (x === l ? x : l));
    }, 180);
    return () => clearInterval(id);
  }, [call]);
  const cam = call.mine[LINE.CAM], scr = call.mine[LINE.SCREEN];
  useEffect(() => setMine(m => ({ ...m, cam: cam ? new MediaStream([cam]) : null })), [cam]);
  useEffect(() => setMine(m => ({ ...m, screen: scr ? new MediaStream([scr]) : null })), [scr]);
  useEffect(() => {
    if (!menu) return;
    const get = () => navigator.mediaDevices.enumerateDevices().then(setList, () => {});
    get();
    navigator.mediaDevices.addEventListener('devicechange', get);
    return () => navigator.mediaDevices.removeEventListener('devicechange', get);
  }, [menu]);
  const pick = (k: 'mic' | 'cam' | 'out', id: string) => { localStorage.setItem('call.' + k, id); setDev(devices()); if (k === 'mic') call.mic(); if (k === 'cam' && cam) call.cam(true); };
  const loud = (id: string, v: number) => { const n = { ...vol, [id]: v }; setVol(n); localStorage.setItem('call.vol', JSON.stringify(n)); };

  const peers = [...call.peers.values()];
  const shown = peers.find(p => p.shows.screen);
  const trouble = { '': '', mic: T.noMic, cam: T.noCam, screen: T.noScreen }[call.trouble];
  const say = !peers.length ? T.calling : c.since ? span(Math.max(0, (t - c.since) / 1000)) : T.connecting;
  return (
    <section className={'stage' + (shown || mine.screen ? ' shows' : '')} aria-label={name}>
      <div className="sthead"><b>{name}</b><small>{say}</small><span className="grow" /><button className="ib" onClick={onBig} title={big ? T.small : T.big} aria-label={big ? T.small : T.big}><Ic n={big ? 'shrink' : 'grow'} size={14} /></button></div>
      {shown ? <Shared key={shown.id} s={shown.streams[LINE.SCREEN]} of={shown.id} marks={call.marks} note={T.theirScreen(people.get(shown.id)?.name ?? '')} can={shown.shows.marks ? T.pointHere : undefined} say={m => { call.marks.add({ ...me, name: '' }, m); call.point(m); }} />
        : mine.screen && <Shared key="me" s={mine.screen} of={me.id} marks={call.marks} note={T.myScreen} />}
      <div className="tiles" style={{ ['--n' as string]: Math.min(4, peers.length + c.asked.length + 1) }}>
        {peers.map(p => {
          const w = people.get(p.id), talk = talks.split(' ').includes(p.id);
          return (
            <div key={p.id} className={'tile' + (talk ? ' talk' : '')} style={{ ['--hue' as string]: w?.hue ?? 0 }}>
              {p.shows.cam && p.state === 'on' ? <Video s={p.streams[LINE.CAM]} /> : <Face hue={w?.hue ?? 0} on={p.state === 'on'} size={72} talk={talk} />}
              <span className="tn">{!p.shows.mic && <Ic n="micoff" size={12} />}<b>{w?.name ?? '?'}</b>{(p.state !== 'on' || gone.includes(p.id)) && <small>{gone.includes(p.id) ? T.wait : p.state === 'broken' ? T.broken : T.connecting}</small>}</span>
              {!p.shows.mic && <span className="vh">{T.theirMic}</span>}
              <input type="range" className="tvol" min={0} max={1} step={0.05} value={vol[p.id] ?? 1} onChange={e => loud(p.id, Number(e.target.value))} aria-label={`${T.vol}: ${w?.name ?? ''}`} title={T.vol} />
              <Sound s={p.streams[LINE.VOICE]} vol={deaf ? 0 : vol[p.id] ?? 1} out={dev.out} /><Sound s={p.streams[LINE.SOUND]} vol={deaf ? 0 : vol[p.id] ?? 1} out={dev.out} />
            </div>
          );
        })}
        {c.asked.map(id => <div key={id} className="tile asked" style={{ ['--hue' as string]: people.get(id)?.hue ?? 0 }}><Face hue={people.get(id)?.hue ?? 0} on={false} size={72} /><span className="tn"><b>{people.get(id)?.name ?? '?'}</b><small>{T.calling}</small></span></div>)}
        <div className="tile own" style={{ ['--hue' as string]: me.hue }}>{mine.cam ? <Video s={mine.cam} mirror /> : <Face hue={me.hue} on size={72} />}<span className="tn">{!mic && <Ic n="micoff" size={12} />}<b>{T.you}</b></span></div>
      </div>
      {trouble && <p className="bad" role="alert">{trouble}</p>}
      <div className="ctl">
        <button className={'cbtn' + (mic ? '' : ' off')} aria-pressed={mic} title={mic ? T.micOff : T.micOn} aria-label={mic ? T.micOff : T.micOn} onClick={() => onMic(!mic)}><Ic n={mic ? 'mic' : 'micoff'} size={18} /></button>
        <button className={'cbtn' + (cam ? ' on' : '')} aria-pressed={!!cam} title={cam ? T.camOff : T.camOn} aria-label={cam ? T.camOff : T.camOn} onClick={() => call.cam(!cam)}><Ic n="cam" size={18} /></button>
        <button className={'cbtn' + (scr ? ' on' : '')} aria-pressed={!!scr} title={scr ? T.scrOff : T.scrOn} aria-label={scr ? T.scrOff : T.scrOn} onClick={() => call.screen(!scr)}><Ic n="screen" size={18} /></button>
        {scr?.label.startsWith('screen:') && <button className="cbtn" title={T.drawOn} aria-label={T.drawOn} onClick={() => { const { width: w = 0, height: h = 0 } = scr.getSettings(); invoke('snap_draw', { on: { label: scr.label, w, h } }).catch(() => {}); }}><Ic n="pen" size={18} /></button>}
        <span className="devw" onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setMenu(false); }} onKeyDown={e => { if (e.key === 'Escape') setMenu(false); }}>
          <button className="cbtn" aria-expanded={menu} title={T.devices} aria-label={T.devices} onClick={() => setMenu(m => !m)}><Ic n="tune" size={18} /></button>
          {menu && <span className="devs" role="group" aria-label={T.devices}>
            {([['mic', T.dMic, 'audioinput'], ['cam', T.dCam, 'videoinput'], ['out', T.dOut, 'audiooutput']] as const).map(([k, label, kind], i) => (
              <label key={k}><span>{label}</span><select autoFocus={i === 0} value={dev[k]} onChange={e => pick(k, e.target.value)}><option value="">{T.dAuto}</option>{list.filter(d => d.kind === kind && d.deviceId && !['default', 'communications'].includes(d.deviceId)).map((d, i, all) => <option key={d.deviceId} value={d.deviceId} title={d.label}>{brief(d.label ? deviceNames(all.map(x => x.label))[i] : d.deviceId.slice(0, 8), 34)}</option>)}</select></label>
            ))}
            <label className="devsw"><input type="checkbox" checked={call.pointing} onChange={e => call.allow(e.target.checked)} /><span>{T.pointMe}</span></label>
          </span>}
        </span>
        <button className="cbtn leave" title={T.leave} aria-label={T.leave} onClick={onLeave}><Ic n="hang" size={20} /></button>
      </div>
    </section>
  );
}
