// What the others say, written down as they say it. Whisper on this PC reads it; nothing is sent anywhere and nothing is kept.
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { settings } from '../ui/bridge';
import code from './ears.worklet.js?url&no-inline';
import { M, type People } from './parts';
import { type Call, LINE } from './rtc';
import './extra.css';

type Said = { n: number; who: string; text: string; at: number };
const STAY = 9000;

const pcm = (f: Float32Array) => {
  const b = new Uint8Array(f.length * 2), v = new DataView(b.buffer);
  f.forEach((x, i) => v.setInt16(i * 2, Math.max(-1, Math.min(1, x)) * 32767, true));
  let s = '';
  for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192));
  return btoa(s);
};

export function Captions({ call, people }: { call: Call; people: People }) {
  const [said, setSaid] = useState<Said[]>([]), [can, setCan] = useState<boolean | null>(null);
  const ctx = useRef<Promise<AudioContext> | null>(null), ears = useRef(new Map<string, { s: MediaStream; stop: () => void }>()), n = useRef(0), busy = useRef(0);
  useEffect(() => {
    invoke<boolean>('call_caption_can').then(v => setCan(v === true), () => setCan(false));
    const id = setInterval(() => setSaid(l => (l.some(x => Date.now() - x.at > STAY) ? l.filter(x => Date.now() - x.at <= STAY) : l)), 1000);
    return () => { clearInterval(id); ears.current.forEach(e => e.stop()); ears.current.clear(); ctx.current?.then(c => c.close()).catch(() => {}); ctx.current = null; };
  }, []);
  useEffect(() => {
    if (!can) return;
    const now = new Map([...call.peers.values()].filter(p => p.state === 'on').map(p => [p.id, p.streams[LINE.VOICE]]));
    ears.current.forEach((e, id) => { if (now.get(id) !== e.s) { e.stop(); ears.current.delete(id); } });
    now.forEach((s, id) => {
      if (ears.current.has(id) || !s.getAudioTracks().length) return;
      let over = false, end = () => {};
      ears.current.set(id, { s, stop: () => { over = true; end(); } });
      ctx.current ??= (async () => { const c = new AudioContext({ sampleRate: 16000 }); await c.audioWorklet.addModule(code); c.resume().catch(() => {}); return c; })();
      ctx.current.then(c => {
        if (over) return;
        const from = c.createMediaStreamSource(s), node = new AudioWorkletNode(c, 'moon-ears', { numberOfInputs: 1, numberOfOutputs: 0, channelCount: 1, channelCountMode: 'explicit' });
        node.port.onmessage = async e => {
          // a PC that does not keep up leaves pieces out, so what stands there is about now
          if (busy.current > 3) return;
          busy.current++;
          const text = await invoke<string | null>('call_caption', { sound: pcm(e.data as Float32Array) }).catch(() => null);
          busy.current--;
          if (text && !over) setSaid(l => [...l, { n: n.current++, who: id, text, at: Date.now() }].slice(-3));
        };
        from.connect(node);
        end = () => { node.port.postMessage(0); from.disconnect(); };
      }).catch(() => {});
    });
  });
  if (can === null) return null;
  if (!can) return <div className="caps needs" role="status"><p>{M.capNeeds}</p><button type="button" className="act" onClick={() => settings.open('voice')}>{M.capGo}</button></div>;
  return <div className="caps" role="log" aria-live="polite" aria-label={M.cap}>{said.map(x => <p key={x.n} style={{ ['--hue' as string]: people.get(x.who)?.hue ?? 0 }}><b>{people.get(x.who)?.name ?? '?'}</b>{x.text}</p>)}{!said.length && <small>{M.capWait}</small>}</div>;
}
