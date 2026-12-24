// A voice said into a conversation: recorded here, sent like a gift (side.rs) and drawn as its own loudness. It is played through
// Web Audio, so the window needs no right to load sounds from anywhere.
import { useEffect, useRef, useState } from 'react';
import { Ic } from '../ui/icons';
import { ask, type Gift, say, span, T } from './parts';
import { bars, heard, LONGEST } from './given';
import { devices, openMic } from './rtc';
import './voice.css';

const b64 = (b: Blob) => new Promise<string>((ok, no) => { const r = new FileReader(); r.onload = () => ok(String(r.result).split(',')[1] ?? ''); r.onerror = no; r.readAsDataURL(b); });

/** The microphone beside the composer, and while it records the whole composer. */
export function Speak({ conv, off, rec, onRec, onBad }: { conv: string; off: boolean; rec: boolean; onRec: (on: boolean) => void; onBad: (t: string) => void }) {
  const [now, setNow] = useState(0);
  const [live, setLive] = useState<number[]>([]);
  const end = useRef<(send: boolean) => void>(() => {});
  const stop = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!rec) return;
    let gone = false, tick = 0, stream: MediaStream | null = null, ctx: AudioContext | null = null, r: MediaRecorder | null = null;
    const levels: number[] = [], parts: Blob[] = [];
    let at = 0;
    const away = () => { clearInterval(tick); stream?.getTracks().forEach(t => t.stop()); ctx?.close().catch(() => {}); stream = null; ctx = null; };
    const over = (send: boolean) => {
      if (gone) return;
      gone = true;
      const secs = Math.max(1, Math.round((performance.now() - at) / 1000));
      if (r && r.state !== 'inactive' && send && levels.length > 4) {
        r.onstop = async () => {
          away();
          try { await ask({ do: 'give', conv, kind: 'voice', name: T.vName(span(secs)), code: `${secs}.${bars(levels)}.${await b64(new Blob(parts))}` }); } catch (e) { onBad(say(e)); }
        };
        r.stop();
      } else { if (r && r.state !== 'inactive') r.stop(); away(); }
      onRec(false);
    };
    end.current = over;
    setNow(0); setLive([]);
    openMic().then(s => {
      if (gone) { s.getTracks().forEach(t => t.stop()); return; }
      stream = s; ctx = new AudioContext();
      const a = ctx.createAnalyser(), buf = new Float32Array(a.fftSize = 1024);
      ctx.createMediaStreamSource(s).connect(a);
      r = new MediaRecorder(s, { mimeType: 'audio/webm;codecs=opus', audioBitsPerSecond: 16_000 });
      r.ondataavailable = e => { if (e.data.size) parts.push(e.data); };
      r.start(); at = performance.now();
      tick = window.setInterval(() => {
        a.getFloatTimeDomainData(buf);
        levels.push(Math.sqrt(buf.reduce((t, v) => t + v * v, 0) / buf.length));
        const t = (performance.now() - at) / 1000;
        setNow(t); setLive(levels.slice(-48));
        if (t >= LONGEST) over(true);
      }, 80);
    }, () => { if (!gone) { gone = true; onBad(T.vNoMic); onRec(false); } });
    stop.current?.focus();
    return () => over(false);
  }, [rec, conv]);
  if (!rec) return <button type="button" className="rb" title={T.vRec} aria-label={T.vRec} disabled={off} onClick={() => onRec(true)}><Ic n="mic" size={20} /></button>;
  return (
    <div className="vrec" role="group" aria-label={T.vRecs} onKeyDown={e => { if (e.key === 'Escape') { e.stopPropagation(); end.current(false); } }}>
      <button type="button" className="rb" title={T.vDrop} aria-label={T.vDrop} onClick={() => end.current(false)}><Ic n="trash" size={18} /></button>
      <i className="vdot" /><time>{span(now)}</time>
      <span className="vlive" aria-hidden="true">{live.map((v, i) => <i key={i} style={{ transform: `scaleY(${Math.min(1, 0.06 + v * 6)})` }} />)}</span>
      {now > LONGEST - 11 && <small>{T.vLeft(Math.max(0, Math.ceil(LONGEST - now)))}</small>}
      <button type="button" ref={stop} className="rb go" title={T.send} aria-label={T.send} onClick={() => end.current(true)}><Ic n="send" sw={2} size={18} /></button>
    </div>
  );
}

/** One voice plays at a time. */
let quiet: (() => void) | null = null;
export function VoiceCard({ g }: { g: Gift }) {
  const v = heard(g.code);
  const [on, setOn] = useState(false);
  const [at, setAt] = useState(0);
  const [bad, setBad] = useState(false);
  const halt = useRef<(() => void) | null>(null);
  const turn = useRef(0);
  useEffect(() => () => { turn.current++; halt.current?.(); }, []);
  if (!v) return <span className="gf-bad"><Ic n="alert" size={18} />{T.gBad}</span>;
  const play = async (from: number) => {
    halt.current?.();
    quiet?.();
    const mine = ++turn.current;
    try {
      const ctx = new AudioContext(), out = devices().out;
      if (out) await (ctx as AudioContext & { setSinkId?: (id: string) => Promise<void> }).setSinkId?.(out).catch(() => {});
      const sound = await ctx.decodeAudioData(Uint8Array.from(atob(v.sound), c => c.charCodeAt(0)).buffer);
      if (mine !== turn.current) { ctx.close(); return; }
      const src = ctx.createBufferSource(), start = Math.min(from, 0.98) * sound.duration;
      src.buffer = sound; src.connect(ctx.destination);
      const began = ctx.currentTime;
      let frame = 0;
      const step = () => { setAt(Math.min(1, (start + ctx.currentTime - began) / sound.duration)); frame = requestAnimationFrame(step); };
      const end = () => { cancelAnimationFrame(frame); src.onended = null; try { src.stop(); } catch { /* it ended */ } ctx.close().catch(() => {}); halt.current = null; if (quiet === end) quiet = null; setOn(false); };
      src.onended = () => { end(); setAt(0); };
      src.start(0, start); step();
      halt.current = quiet = end;
      setOn(true); setBad(false);
    } catch { setBad(true); setOn(false); }
  };
  const step = (d: number) => { const to = Math.min(0.98, Math.max(0, at + d / v.secs)); setAt(to); if (on) play(to); };
  return (
    <div className={'gift g-voice' + (on ? ' on' : '')}>
      <button type="button" className="vp" title={on ? T.vStop : T.gPlay} aria-label={`${on ? T.vStop : T.gPlay}: ${g.name}`} onClick={() => { if (on) { turn.current++; halt.current?.(); } else play(at); }}><Ic n={on ? 'pause' : 'play'} size={17} /></button>
      <span className="vbars" role="slider" tabIndex={0} aria-label={T.vWhere} aria-valuemin={0} aria-valuemax={v.secs} aria-valuenow={Math.round(at * v.secs)} aria-valuetext={span(at * v.secs)}
        onKeyDown={e => { const d = { ArrowLeft: -2, ArrowRight: 2 }[e.key]; if (d) { e.preventDefault(); step(d); } }}
        onClick={e => { const b = e.currentTarget.getBoundingClientRect(), to = (e.clientX - b.left) / b.width; setAt(to); play(to); }}>
        {v.bars.map((h, i) => <i key={i} className={(i + 0.5) / v.bars.length <= at ? 'past' : ''} style={{ height: `${12 + h * 88}%` }} />)}
      </span>
      <time>{bad ? T.vBad : span(on || at ? at * v.secs : v.secs)}</time>
    </div>
  );
}
