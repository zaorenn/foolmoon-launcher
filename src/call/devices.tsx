// Which microphone, camera and speakers a call uses: the same choice in the call's own menu and in the settings.
import { useEffect, useState } from 'react';
import { sharing } from './share';
import { brief, deviceNames } from '../ui/text';
import { T } from './parts';
import { type Call, devices, type Devices, LINE } from './rtc';

const CHANGED = 'call-devices';
const ROWS = [['mic', T.dMic, 'audioinput'], ['cam', T.dCam, 'videoinput'], ['out', T.dOut, 'audiooutput']] as const;

export function useDevices(call: Call | null): [Devices, (k: keyof Devices, id: string) => void] {
  const [dev, set] = useState(devices);
  useEffect(() => { const f = () => set(devices()); addEventListener(CHANGED, f); return () => removeEventListener(CHANGED, f); }, []);
  const pick = (k: keyof Devices, id: string) => {
    localStorage.setItem('call.' + k, id);
    dispatchEvent(new Event(CHANGED));
    if (k === 'mic') call?.mic();
    if (k === 'cam' && call?.mine[LINE.CAM]) call.cam(true);
  };
  return [dev, pick];
}
/** What a shared screen is made for: moving without a hitch, or letters that stay sharp. */
export function ShareRows({ call }: { call: Call | null }) {
  const [s, set] = useState(sharing);
  useEffect(() => { const f = () => set(sharing()); addEventListener(CHANGED, f); return () => removeEventListener(CHANGED, f); }, []);
  const put = (k: string, v: string) => { localStorage.setItem('call.' + k, v); dispatchEvent(new Event(CHANGED)); call?.reshare(); };
  return <>
    <label><span>{T.shKind}</span><select value={s.smooth ? 'smooth' : 'sharp'} onChange={e => put('shkind', e.target.value)}><option value="smooth">{T.shSmooth}</option><option value="sharp">{T.shSharp}</option></select></label>
    <label><span>{T.shLines}</span><select value={s.lines} onChange={e => put('shlines', e.target.value)}><option value="720">720p</option><option value="1080">1080p</option><option value="0">{T.shWhole}</option></select></label>
    <label><span>{T.shFps}</span><select value={s.fps} onChange={e => put('shfps', e.target.value)}><option value="30">30</option><option value="60">60</option></select></label>
  </>;
}
/** How loud the others are altogether, 0 to 1. */
export const allNow = () => { const v = localStorage.getItem('call.all'), n = Number(v); return v === null || !Number.isFinite(n) ? 1 : Math.min(1, Math.max(0, n)); };
export const allTo = (n: number) => { localStorage.setItem('call.all', String(n)); dispatchEvent(new Event(CHANGED)); };
export function useAll() {
  const [n, set] = useState(allNow);
  useEffect(() => { const f = () => set(allNow()); addEventListener(CHANGED, f); return () => removeEventListener(CHANGED, f); }, []);
  return n;
}
export function DeviceRows({ call, focus = false }: { call: Call | null; focus?: boolean }) {
  const [dev, pick] = useDevices(call);
  const [list, setList] = useState<MediaDeviceInfo[]>([]);
  useEffect(() => {
    const get = () => navigator.mediaDevices.enumerateDevices().then(setList, () => {});
    get();
    navigator.mediaDevices.addEventListener('devicechange', get);
    return () => navigator.mediaDevices.removeEventListener('devicechange', get);
  }, []);
  return <>{ROWS.map(([k, label, kind], i) => (
    <label key={k}><span>{label}</span><select autoFocus={focus && i === 0} value={dev[k]} onChange={e => pick(k, e.target.value)}><option value="">{T.dAuto}</option>{list.filter(d => d.kind === kind && d.deviceId && !['default', 'communications'].includes(d.deviceId)).map((d, i, all) => <option key={d.deviceId} value={d.deviceId} title={d.label}>{brief(d.label ? deviceNames(all.map(x => x.label))[i] : d.deviceId.slice(0, 8), 34)}</option>)}</select></label>
  ))}</>;
}
