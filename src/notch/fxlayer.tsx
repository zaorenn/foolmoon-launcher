// The animations round the notch (ui/fx.ts): one canvas under it for music, a voice and beats, one over it for the light that sweeps
// across and for a charger that goes in. Both are only there while something is drawn; between songs and in silence nothing runs.
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useRef, useState, type RefObject } from 'react';
import { on } from '../ui/bridge';
import { useAnim } from '../ui/anim';
import { CHARGE_MS, Ear, mixed, paintBeat, paintCharge, paintMusic, paintVoice, paintWait, type Box, type Fx } from '../ui/fx';

/** Room round the notch for what stands out of it. */
const ROOM = 60, TICK = 33;
type Ink = { a: string; b: string };
/** The two colours: the ones that were set, else the song's, else the accent. */
function inks(el: Element, fx: Fx, song?: string | null): Ink {
  const s = getComputedStyle(el), own = (k: string) => s.getPropertyValue(k).trim();
  const a = fx.ink || song || own('--acc2') || own('--acc') || '#fff';
  return { a, b: fx.ink2 || (fx.ink ? fx.ink : own('--acc') || a) };
}
function size(c: HTMLCanvasElement, w: number, h: number) {
  const d = devicePixelRatio || 1, W = Math.round(w * d), H = Math.round(h * d), g = c.getContext('2d')!;
  if (c.width !== W || c.height !== H) { c.width = W; c.height = H; c.style.width = `${w}px`; c.style.height = `${h}px`; }
  g.setTransform(d, 0, 0, d, 0, 0);
  g.clearRect(0, 0, w, h);
  return g;
}

/** Is the charger being plugged in? 0…1 is how full the battery is at that moment; a PC without a battery never says so. */
function usePlugged(on: boolean): { n: number; full: number } {
  const [v, set] = useState({ n: 0, full: 0 });
  useEffect(() => {
    if (!on) return;
    type B = EventTarget & { charging: boolean; level: number };
    let b: B | null = null, gone = false;
    const tell = () => { if (b?.charging) set(o => ({ n: o.n + 1, full: b!.level })); };
    (navigator as unknown as { getBattery?: () => Promise<B> }).getBattery?.().then(x => { if (gone) return; b = x; x.addEventListener('chargingchange', tell); }).catch(() => {});
    return () => { gone = true; b?.removeEventListener('chargingchange', tell); };
  }, [on]);
  return v;
}

export function FxLayer({ fx, pill, song, playing, voice, listening, idle, away, place, tint }: {
  fx: Fx; pill: RefObject<HTMLDivElement | null>; /** What plays: another song may have another effect. */ song: string; playing: boolean;
  /** The microphone's level just now, while `listening`. */ voice: number; listening: boolean; idle: boolean; away: boolean; place: string; tint?: string | null;
}) {
  // room above it too, where it stands free
  const up = place === 'island' ? ROOM : 0;
  const under = useRef<HTMLCanvasElement>(null), over = useRef<HTMLCanvasElement>(null), loud = useRef(0), full = useAnim() === 'full';
  const kind = listening ? fx.around : fx.mix && fx.music !== 'off' ? mixed(song) : fx.music;
  const beat = listening ? 'off' : fx.beat, sound = playing && !listening && (fx.music !== 'off' || fx.beat !== 'off');
  const live = full && !away && (sound || (listening && fx.around !== 'off'));
  const plug = usePlugged(full && fx.charge !== 'off');
  if (listening) loud.current = voice;
  useEffect(() => {
    if (!sound || !live) return;
    loud.current = 0;
    invoke('sound_watch', { on: true }).catch(() => {});
    const off = on<number>('sound-level', v => { loud.current = v; });
    return () => { off.then(f => f()); invoke('sound_watch', { on: false }).catch(() => {}); };
  }, [sound, live]);

  useEffect(() => {
    const c = under.current, t = over.current, el = pill.current;
    if (!live || !c || !t || !el) return;
    const ear = new Ear();
    let was = performance.now(), hits = 0, hitAt = -1e9, ink = inks(el, fx, listening ? null : tint), inkAt = was, empty = true;
    const draw = () => {
      const now = performance.now(), dt = (now - was) / 1000;
      was = now;
      ear.hear(loud.current, dt * fx.speed);
      if (now - inkAt > 1000) { ink = inks(el, fx, listening ? null : tint); inkAt = now; }
      if (ear.hits !== hits) { hits = ear.hits; hitAt = now; }
      const k = (now - hitAt) / (620 / fx.speed), beats = beat !== 'off' && k < 1;
      if (!ear.live && !beats) { if (!empty) { size(c, 1, 1); size(t, 1, 1); empty = true; } return; }
      empty = false;
      const w = el.offsetWidth, h = el.offsetHeight, b: Box = { x: ROOM, y: up, w, h, r: parseFloat(getComputedStyle(el).borderBottomLeftRadius) || 12, flat: place === 'top' };
      const g = size(c, w + 2 * ROOM, h + ROOM + up);
      // hanging from the bottom of the screen it is the same drawing upside down
      if (place === 'bottom') { g.translate(0, h + ROOM); g.scale(1, -1); }
      paintMusic(g, kind, b, ear, ink, fx.power);
      if (beat === 'sweep') { const o = size(t, w + 2 * ROOM, h + ROOM + up); if (beats) paintBeat(o, beat, { ...b, y: place === 'bottom' ? ROOM : up }, k, hits, ink, fx.power); }
      else if (beats) paintBeat(g, beat, b, k, hits, ink, fx.power);
    };
    const id = window.setInterval(draw, TICK);
    return () => { clearInterval(id); size(c, 1, 1); size(t, 1, 1); };
  }, [live, kind, beat, fx, place, tint, listening, pill]);

  // the charger goes in: over the closed notch only, where it hides nothing that is being read
  const rest = useRef(idle);
  rest.current = idle;
  useEffect(() => {
    const t = over.current, el = pill.current;
    if (!plug.n || !t || !el || !full || away || !rest.current) return;
    const at = performance.now(), ink = inks(el, fx), s = getComputedStyle(el), ground = s.getPropertyValue('--stone').trim() || '#0b0809', words = s.color, font = s.fontFamily;
    const id = window.setInterval(() => {
      const k = ((performance.now() - at) / CHARGE_MS) * fx.speed, w = el.offsetWidth, h = el.offsetHeight;
      if (k >= 1 || !rest.current) { clearInterval(id); size(t, 1, 1); return; }
      const g = size(t, w + 2 * ROOM, h + ROOM + up);
      paintCharge(g, fx.charge, { x: ROOM, y: place === 'bottom' ? ROOM : up, w, h, r: parseFloat(s.borderBottomLeftRadius) || 12, flat: place === 'top' }, k, plug.full, ink, ground, words, font);
    }, TICK);
    return () => { clearInterval(id); size(t, 1, 1); };
  }, [plug]);

  if (!full || (fx.music === 'off' && fx.beat === 'off' && fx.around === 'off' && fx.charge === 'off')) return null;
  const at = { left: -ROOM, ...(place === 'bottom' ? { bottom: 0 } : { top: -up }) };
  return <><canvas ref={under} className="fxl" style={at} aria-hidden="true" /><canvas ref={over} className="fxl top" style={at} aria-hidden="true" /></>;
}

/** The voice's line while dictating, or what turns while the words are worked out. */
export function FxLine({ fx, level, wait }: { fx: Fx; level: number; wait: boolean }) {
  const cv = useRef<HTMLCanvasElement>(null), loud = useRef(level), full = useAnim() === 'full';
  loud.current = level;
  useEffect(() => {
    const c = cv.current;
    if (!c) return;
    const ear = new Ear(), ink = inks(c, fx), words = getComputedStyle(c).color;
    let was = performance.now(), t = 0;
    const draw = () => {
      const now = performance.now(), dt = ((now - was) / 1000) * fx.speed, w = c.parentElement!.clientWidth ? c.offsetWidth : 0, h = c.offsetHeight;
      was = now; t += dt;
      ear.hear(loud.current, dt);
      if (w < 4) return;
      const d = devicePixelRatio || 1, g = c.getContext('2d')!;
      if (c.width !== Math.round(w * d) || c.height !== Math.round(h * d)) { c.width = Math.round(w * d); c.height = Math.round(h * d); }
      g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, w, h);
      if (wait) paintWait(g, fx.wait, w, h, full ? t : 0.6, ink); else paintVoice(g, fx.voice, w, h, ear, ink, words, fx.power);
    };
    draw();
    // with less motion the line still says that one is heard, only seldom
    const id = window.setInterval(draw, full ? TICK : 200);
    return () => clearInterval(id);
  }, [fx, wait, full]);
  return <canvas ref={cv} className="wave" aria-hidden="true" />;
}
