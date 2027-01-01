// What is said in a call, written down as it is said. Whisper on this PC reads it and nothing is sent anywhere. It stands on the picture for a
// moment; with Luna it can be kept as well (spoken.tsx), and then everybody in the call is told.
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { meet, settings } from '../ui/bridge';
import code from './ears.worklet.js?url&no-inline';
import { Face, M, type People } from './parts';
import { type Call, LINE } from './rtc';
import './extra.css';

const STAY = 9000, MOST = 400;

const pcm = (f: Float32Array) => {
  const b = new Uint8Array(f.length * 2), v = new DataView(b.buffer);
  f.forEach((x, i) => v.setInt16(i * 2, Math.max(-1, Math.min(1, x)) * 32767, true));
  let s = '';
  for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192));
  return btoa(s);
};

/** Listens while `on`, and writes what it hears into `call.said`. */
export function useEars(call: Call, on: boolean, at: { title: string; since: number; me: string }, people: People) {
  const can = call.reads, want = useRef({ at, people });
  want.current = { at, people };
  const ctx = useRef<Promise<AudioContext> | null>(null), ears = useRef(new Map<string, { s: MediaStream; stop: () => void }>()), own = useRef<MediaStream | null>(null), n = useRef(0), busy = useRef(0);
  useEffect(() => {
    if (!on) return;
    // (asked anew each time: it may have been installed meanwhile)
    const is = (v: unknown) => { call.reads = v === true; call.changed(); };
    invoke<boolean>('call_caption_can').then(is, is);
    return () => { ears.current.forEach(e => e.stop()); ears.current.clear(); ctx.current?.then(c => c.close()).catch(() => {}); ctx.current = null; };
  }, [on]);
  useEffect(() => {
    if (!can || !on) return;
    const now = new Map([...call.peers.values()].filter(p => p.state === 'on').map(p => [p.id, p.streams[LINE.VOICE]]));
    // one's own words only when they are kept: nobody reads what they say themselves
    const mic = call.keep ? call.mine[LINE.VOICE] : null;
    if (own.current?.getAudioTracks()[0] !== (mic ?? undefined)) own.current = mic && new MediaStream([mic]);
    if (own.current) now.set(call.me, own.current);
    ears.current.forEach((e, id) => { if (now.get(id) !== e.s) { e.stop(); ears.current.delete(id); } });
    now.forEach((s, id) => {
      if (ears.current.has(id) || !s.getAudioTracks().length) return;
      let over = false, end = () => {};
      ears.current.set(id, { s, stop: () => { over = true; end(); } });
      ctx.current ??= (async () => { const c = new AudioContext({ sampleRate: 16000 }); await c.audioWorklet.addModule(code); c.resume().catch(() => {}); return c; })();
      ctx.current.then(c => {
        if (over) return;
        const src = c.createMediaStreamSource(s), node = new AudioWorkletNode(c, 'moon-ears', { numberOfInputs: 1, numberOfOutputs: 0, channelCount: 1, channelCountMode: 'explicit' });
        node.port.onmessage = async e => {
          const sound = e.data as Float32Array, to = Date.now(), from = to - sound.length / 16;
          // a PC that does not keep up leaves pieces out, so what stands there is about now; what is kept may wait a little
          if ((id === call.me && call.muted) || busy.current > (call.keep ? 12 : 3)) return;
          busy.current++;
          const text = await invoke<string | null>('call_caption', { sound: pcm(sound) }).catch(() => null);
          busy.current--;
          if (!text || over) return;
          call.said = [...call.said, { n: n.current++, who: id, text, from, to }].sort((a, b) => a.from - b.from).slice(-MOST);
          call.changed();
          const { at, people } = want.current;
          // whoever cannot be told that it is kept is not kept
          if (call.keep && at.since && (id === call.me || call.peers.get(id)?.shows.keep !== undefined))
            meet.said({ at: at.since, title: at.title, who: id === call.me ? at.me : people.get(id)?.name ?? '?', text, from: Math.round(from), to }).catch(() => call.keeping(false));
        };
        src.connect(node);
        end = () => { node.port.postMessage(0); src.disconnect(); };
      }).catch(() => {});
    });
  });
}

export const Needs = () => <><p>{M.capNeeds}</p><button type="button" className="act" onClick={() => settings.open('voice')}>{M.capGo}</button></>;

export function Captions({ call, people }: { call: Call; people: People }) {
  const [, tick] = useState(0);
  useEffect(() => { const id = setInterval(() => tick(n => n + 1), 1000); return () => clearInterval(id); }, []);
  if (call.reads === null) return null;
  if (!call.reads) return <div className="caps needs" role="status"><Needs /></div>;
  const said = call.said.filter(x => x.who !== call.me && Date.now() - x.to <= STAY).slice(-3);
  return <div className="caps" role="log" aria-live="polite" aria-label={M.cap}>{said.map(x => <p key={x.n} style={{ ['--hue' as string]: people.get(x.who)?.hue ?? 0 }}><Face who={x.who} hue={people.get(x.who)?.hue ?? 0} on size={26} /><span><b>{people.get(x.who)?.name ?? '?'}</b>{x.text}</span></p>)}{!said.length && <small>{M.capWait}</small>}</div>;
}
