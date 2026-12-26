import { AnimatePresence, motion } from 'motion/react';
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { fold } from '../ui/text';

/** The track Windows' media controls report; `pos` is as of `at` (Unix ms) and moves on while playing. */
export type Track = { app: string; title: string; artist: string; album: string; playing: boolean; pos: number; dur: number; at: number; ours?: boolean };
type LyricLine = { t: number; text: string };
type Lyrics = { synced: LyricLine[]; plain: string; instrumental: boolean; found: boolean; duration?: number };

const keyOf = (t: Track) => `${fold(t.artist)}\u001f${fold(t.title)}`;
const posOf = (t: Track, now: number) => Math.min(t.dur || Infinity, t.playing ? t.pos + Math.max(0, now - t.at) : t.pos);
const mmss = (ms: number) => {
  const s = Math.max(0, Math.round(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = String(s % 60).padStart(2, '0');
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${sec}` : `${m}:${sec}`;
};

/** A friendly name for the player ("Spotify.exe" → Spotify, browsers by name). */
export function appName(id: string) {
  const l = id.toLowerCase();
  const known: [string, string][] = [['moonbrowser', 'MoonBrowser'], ['spotify', 'Spotify'], ['msedge', 'Edge'], ['chrome', 'Chrome'], ['firefox', 'Firefox'], ['zen', 'Zen'], ['brave', 'Brave'], ['opera', 'Opera'], ['applemusic', 'Apple Music'], ['itunes', 'iTunes'], ['vlc', 'VLC'], ['zunemusic', 'Media Player'], ['tidal', 'TIDAL'], ['deezer', 'Deezer'], ['youtube', 'YouTube Music']];
  const hit = known.find(([k]) => l.includes(k))?.[1];
  if (hit) return hit;
  // Some apps register under a hashed id ("C8A7FE9AC4B8F560"): better no name than that.
  const name = id.replace(/\.exe$/i, '').split(/[\\!.]/).filter(Boolean).pop() ?? '';
  return /^[0-9a-f]{12,}$/i.test(name) || name.length > 24 ? '' : name;
}

/**
 * Now playing: the track, its cover and (when `wantLyrics`) synced lyrics. The position is not
 * ticked here: that would draw the whole notch again several times a second while music plays.
 * The progress bar ticks on its own (usePos) and the lyrics move on when a line is due (useLine).
 */
export function useMusic(wantLyrics: boolean) {
  const [track, setTrack] = useState<Track | null>(null);
  const [cover, setCover] = useState<string | null>(null);
  const [lyrics, setLyrics] = useState<{ key: string; lyrics: Lyrics } | null>(null);
  // the subtitle FoolMoon's own player shows now, for a song with no synced lyrics
  const [cap, setCap] = useState('');
  const asked = useRef('');
  const resync = useRef(0);

  useEffect(() => {
    const load = () => invoke<{ track: Track | null; cover: string | null }>('media_now').then(s => { setTrack(s.track); setCover(s.cover); }, () => {});
    load();
    // A press shows at once; the player's own word follows. If it never comes (the player said
    // no), what Windows reports wins again after a moment.
    const local = (e: Event) => {
      const { action, ms } = (e as CustomEvent<{ action: string; ms?: number }>).detail;
      const at = Date.now();
      setTrack(t => {
        if (!t) return t;
        if (action === 'play-pause') return { ...t, playing: !t.playing, pos: posOf(t, at), at };
        if (action === 'seek' && ms != null) return { ...t, pos: ms, at };
        return t;
      });
      clearTimeout(resync.current);
      resync.current = window.setTimeout(load, 2500);
    };
    window.addEventListener(LOCAL, local);
    const un = [
      on<Track | null>('media', t => { clearTimeout(resync.current); setTrack(t); if (!t) setCover(null); }),
      on<{ key: string; url: string | null }>('media-cover', c => setCover(c.url)),
      on<string>('media-caption', setCap),
    ];
    return () => { window.removeEventListener(LOCAL, local); clearTimeout(resync.current); un.forEach(u => u.then(f => f())); };
  }, []);

  // Look the lyrics up once per song (and re-check once if the real duration arrives after 0),
  // and only while they are wanted.
  const key = track ? keyOf(track) : '';
  const hasDur = !!track && track.dur > 0;
  useEffect(() => {
    const askKey = `${key}|${hasDur ? 1 : 0}`;
    if (!key || !wantLyrics || asked.current === askKey) return;
    asked.current = askKey;
    invoke<{ key: string; lyrics: Lyrics } | null>('media_lyrics').then(l => { if (l) setLyrics(l); }, () => { asked.current = ''; });
  }, [key, hasDur, wantLyrics]);

  const lyr = lyrics && lyrics.key === key ? lyrics.lyrics : null;
  // No synced lyrics for a song in FoolMoon's own player: its video's subtitles stand in.
  const subs = !!track?.ours && wantLyrics && !!lyr && !lyr.synced.length;
  useEffect(() => { invoke('player_captions', { on: subs }).catch(() => {}); }, [subs, key]);
  useEffect(() => setCap(''), [key]);
  // A player that reports no length (a browser replaying a video) still gets a progress bar.
  const shown = useMemo(() => (track && !track.dur && lyr?.duration ? { ...track, dur: lyr.duration } : track), [track, lyr]);
  const lines = useMemo(() => lyr?.synced ?? [], [lyr]);
  return { track: shown, cover, lyr, lines, cap: subs ? cap : '' };
}

/** The position now, moving on four times a second while it plays, for whatever draws it. */
export function usePos(track: Track | null) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    setNow(Date.now());
    if (!track?.playing) return;
    const id = setInterval(() => setNow(Date.now()), 250);
    return () => clearInterval(id);
  }, [track?.playing, track?.at, track?.pos]);
  return track ? posOf(track, now) : 0;
}

/** The lyrics as a window of their own (src-tauri/src/lyricbox.rs): whether they were taken out of the notch, and how they stand. */
export type LyricBox = { on: boolean; still: boolean; through: boolean; under: boolean };
export function useLyricBox() {
  const [box, setBox] = useState<LyricBox>({ on: false, still: false, through: false, under: false });
  useEffect(() => {
    const got = (b: LyricBox | null) => { if (b) setBox(b); };
    invoke<LyricBox | null>('lyricbox_state').then(got, () => {});
    const un = on<LyricBox>('lyricbox', got);
    return () => { un.then(f => f()); };
  }, []);
  return box;
}
const takeOut = (held: boolean) => { invoke('lyricbox_show', { on: true, held }).catch(() => {}); };

/**
 * The lyric line being sung, shown a moment early (the eye is slower to read than the ear is to
 * hear). It wakes up when the next line is due rather than several times a second, so the notch
 * around it stays still between lines.
 */
export function useLine(lines: LyricLine[], track: Track | null, on = true) {
  const [tick, bump] = useState(0);
  const pos = track ? posOf(track, Date.now()) : 0;
  let i = -1;
  for (let k = 0; k < lines.length; k++) if (lines[k].t <= pos + 250) i = k; else break;
  useEffect(() => {
    if (!on || !track?.playing || i + 1 >= lines.length) return;
    const id = setTimeout(() => bump(n => n + 1), Math.max(40, lines[i + 1].t - 250 - pos));
    return () => clearTimeout(id);
  }, [i, tick, lines, track?.playing, track?.at, track?.pos, on]); // eslint-disable-line react-hooks/exhaustive-deps
  return i;
}

/**
 * The progress bar and the times beside it. It ticks on its own, so only this row is drawn again
 * while the song plays. Click anywhere to jump there, or drag along it and let go.
 */
export function Progress({ track }: { track: Track }) {
  const pos = usePos(track);
  const bar = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<number | null>(null);
  const known = track.dur > 0;
  const at = (e: React.PointerEvent) => {
    const r = bar.current?.getBoundingClientRect();
    return known && r && r.width ? Math.round(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * track.dur) : 0;
  };
  const shown = drag ?? pos;
  const pct = known ? Math.min(100, Math.max(0, (shown / track.dur) * 100)) : 0;
  return (
    <div className="mprog">
      <small>{mmss(shown)}</small>
      <div
        className={'mtrack' + (drag != null ? ' drag' : '')}
        ref={bar}
        onPointerDown={e => { if (!known) return; e.stopPropagation(); e.currentTarget.setPointerCapture(e.pointerId); setDrag(at(e)); }}
        onPointerMove={e => { if (known && e.currentTarget.hasPointerCapture(e.pointerId)) setDrag(at(e)); }}
        onPointerUp={e => { if (known && drag != null) control('seek', at(e)); setDrag(null); }}
        onPointerCancel={() => setDrag(null)}
        onClick={e => e.stopPropagation()}
      >
        <i style={{ width: `${pct}%` }} />
      </div>
      <small>{known ? mmss(track.dur) : '–:––'}</small>
    </div>
  );
}

/** A hairline of progress along the bottom of the slim player. */
function MiniProgress({ track }: { track: Track }) {
  const pos = usePos(track);
  const pct = track.dur > 0 ? Math.min(100, Math.max(0, (pos / track.dur) * 100)) : 0;
  return <span className="mini-p" style={{ width: `${pct}%` }} />;
}

/**
 * A colour from the cover that glows well on the black notch: the most common vivid hue of the
 * picture, lifted to a readable lightness. Grey or black covers keep the theme colour (null).
 */
export function useCoverTint(cover: string | null, on: boolean) {
  const [tint, setTint] = useState<string | null>(null);
  useEffect(() => {
    if (!cover || !on) { setTint(null); return; }
    let live = true;
    const img = new Image();
    img.onload = () => {
      const N = 24, c = document.createElement('canvas');
      c.width = c.height = N;
      const g = c.getContext('2d', { willReadFrequently: true });
      if (!g || !live) return;
      g.drawImage(img, 0, 0, N, N);
      const d = g.getImageData(0, 0, N, N).data;
      const bins = Array.from({ length: 12 }, () => ({ w: 0, r: 0, g: 0, b: 0 }));
      for (let i = 0; i < d.length; i += 4) {
        const r = d[i] / 255, gr = d[i + 1] / 255, b = d[i + 2] / 255;
        const max = Math.max(r, gr, b), min = Math.min(r, gr, b), span = max - min, s = max ? span / max : 0;
        if (max < 0.18 || s < 0.22) continue; // near black, white or grey: no say in the colour
        const h = max === r ? ((gr - b) / span + 6) % 6 : max === gr ? (b - r) / span + 2 : (r - gr) / span + 4;
        const bin = bins[Math.floor(h * 2) % 12], w = s * s * max;
        bin.w += w; bin.r += d[i] * w; bin.g += d[i + 1] * w; bin.b += d[i + 2] * w;
      }
      const best = bins.reduce((a, b) => (b.w > a.w ? b : a));
      if (best.w < 2) { setTint(null); return; }
      const [h, s] = hsl(best.r / best.w, best.g / best.w, best.b / best.w);
      setTint(`hsl(${Math.round(h)} ${Math.round(Math.max(55, Math.min(90, s)))}% 62%)`);
    };
    img.src = cover;
    return () => { live = false; };
  }, [cover, on]);
  return tint;
}

function hsl(r: number, g: number, b: number): [number, number] {
  r /= 255; g /= 255; b /= 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min, l = (max + min) / 2;
  if (!d) return [0, 0];
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, s * 100];
}

export type Vol = { v: number; muted: boolean };
/** Sets the volume while the bar is dragged, and keeps it on screen while the pointer is over it. */
export type VolCtl = { set: (v: number) => void; hold: (on: boolean) => void };

/** The system volume while the wheel turns it over the notch; dragging along the bar sets it. */
export function VolRow({ v, muted, ctl }: Vol & { ctl?: VolCtl }) {
  const shown = muted ? 0 : v;
  const track = useRef<HTMLDivElement>(null);
  const at = (e: React.PointerEvent) => {
    const r = track.current?.getBoundingClientRect();
    if (r && r.width) ctl?.set(Math.round(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * 100));
  };
  // Leaving without a pointerleave (the row closed under the pointer) must not keep it held.
  useEffect(() => () => ctl?.hold(false), []); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <div className="vrow" onPointerEnter={() => ctl?.hold(true)} onPointerLeave={() => ctl?.hold(false)}>
      <Ic n={shown === 0 ? 'mute' : 'vol'} sw={2} size={14} />
      <div
        ref={track}
        className={'mtrack vtrack' + (ctl ? '' : ' still')}
        onPointerDown={e => { if (!ctl) return; e.stopPropagation(); e.currentTarget.setPointerCapture(e.pointerId); at(e); }}
        onPointerMove={e => { if (e.currentTarget.hasPointerCapture(e.pointerId)) at(e); }}
        onClick={e => e.stopPropagation()}
      >
        <i style={{ width: `${shown}%` }} />
      </div>
      <small>{shown}</small>
    </div>
  );
}

/** The last skip, so the next song comes in from the side it was skipped to. */
const skip = { dir: 1, at: 0 };
/** A press on the notch's own controls, for useMusic to show before the player answers. */
const LOCAL = 'fm-media-press';
export const control = (action: string, ms?: number) => {
  if (action === 'next' || action === 'previous') { skip.dir = action === 'next' ? 1 : -1; skip.at = Date.now(); }
  window.dispatchEvent(new CustomEvent(LOCAL, { detail: { action, ms } }));
  return invoke<void>('media_control', { action, ms: ms ?? null }).catch(() => {});
};
/** Which way songs move: back after Previous; forward after Next or when one simply follows the last. */
const way = () => (Date.now() - skip.at < 5000 ? skip.dir : 1);
const SONG = {
  in: (d: number) => ({ opacity: 0, x: 18 * d, scale: 0.94 }),
  at: { opacity: 1, x: 0, scale: 1 },
  out: (d: number) => ({ opacity: 0, x: -18 * d, scale: 0.94 }),
};
const SONG_T = { type: 'spring', stiffness: 420, damping: 36 } as const;

/** The idle pill while music plays: the cover and the line being sung (or the song's name). */
export function MusicBar({ track, cover, line }: { track: Track; cover: string | null; line: string | null }) {
  const text = line ?? (track.artist ? `${track.title} · ${track.artist}` : track.title);
  return (
    <span className={'mbar' + (track.playing ? ' on' : '')}>
      {cover ? <img className="mart" src={cover} alt="" /> : <span className="mart none"><Ic n="note" sw={2} size={10} /></span>}
      <AnimatePresence mode="popLayout" initial={false}>
        <motion.span key={text} className={'mline' + (line === null ? ' title' : '')} initial={{ opacity: 0, y: 7, filter: 'blur(3px)' }} animate={{ opacity: 1, y: 0, filter: 'blur(0px)' }} exit={{ opacity: 0, y: -7, filter: 'blur(3px)' }} transition={{ duration: 0.28, ease: [0.2, 0.7, 0.2, 1] }}>{text || '♪'}</motion.span>
      </AnimatePresence>
      {track.playing && <span className="eq" aria-hidden="true"><i /><i /><i /></span>}
    </span>
  );
}

/** A slim player under the assistant, so the song stays in reach while it works. */
export function MiniPlayer({ track, cover, T }: { track: Track; cover: string | null; T: { play: string; pause: string; next: string; prev: string } }) {
  return (
    <div className={'mini' + (track.playing ? ' on' : '')} onClick={e => e.stopPropagation()}>
      {cover ? <img className="mart" src={cover} alt="" /> : <span className="mart none"><Ic n="note" sw={2} size={10} /></span>}
      <span className="mini-t" title={track.artist ? `${track.title} · ${track.artist}` : track.title}>
        <b>{track.title}</b>{track.artist && <small> · {track.artist}</small>}
      </span>
      {track.playing && <span className="eq" aria-hidden="true"><i /><i /><i /></span>}
      <button className="ib" onClick={() => control('previous')} title={T.prev}><Ic n="prev" sw={2} /></button>
      <button className="ib" onClick={() => control('play-pause')} title={track.playing ? T.pause : T.play}>
        <motion.span key={track.playing ? 'pause' : 'play'} className="pp" initial={{ opacity: 0, scale: 0.5 }} animate={{ opacity: 1, scale: 1 }} transition={SONG_T}><Ic n={track.playing ? 'pause' : 'play'} sw={2} /></motion.span>
      </button>
      <button className="ib" onClick={() => control('next')} title={T.next}><Ic n="next" sw={2} /></button>
      {track.dur > 0 && <MiniProgress track={track} />}
    </div>
  );
}

/**
 * Every line of the song at once and larger, the one being sung kept in the middle as the song
 * goes on. Scrolling by hand holds the place for a few seconds before it follows the song again;
 * a line is clicked to go there. Lyrics without timing are shown whole, to scroll through.
 */
export function AllLyrics({ lines, idx, plain }: { lines: LyricLine[]; idx: number; plain: string }) {
  const box = useRef<HTMLDivElement>(null);
  const held = useRef(0);
  const first = useRef(true);
  const centre = (still: boolean) => {
    const b = box.current, p = b?.querySelector<HTMLElement>('.ml.now');
    if (!b || !p || Date.now() < held.current) return;
    b.scrollTo({ top: p.offsetTop - (b.clientHeight - p.offsetHeight) / 2, behavior: still ? 'auto' : 'smooth' });
  };
  useLayoutEffect(() => {
    centre(first.current || matchMedia('(prefers-reduced-motion: reduce)').matches);
    if (box.current?.querySelector('.ml.now')) first.current = false;
  }, [idx]); // eslint-disable-line react-hooks/exhaustive-deps
  // made larger or smaller, the line stays in the middle
  useEffect(() => {
    const b = box.current;
    if (!b) return;
    const o = new ResizeObserver(() => centre(true));
    o.observe(b);
    return () => o.disconnect();
  }, [lines]); // eslint-disable-line react-hooks/exhaustive-deps
  const hold = () => { held.current = Date.now() + 4000; };
  if (!lines.length) return <div className="mlyr all plain" ref={box} tabIndex={0}>{plain}</div>;
  return (
    <div className="mlyr all" ref={box} onWheel={hold} onPointerDown={hold}>
      {lines.map((l, i) => (
        <p key={i} className={'ml tap' + (i === idx ? ' now' : i < idx ? ' past' : '')} onClick={() => { held.current = 0; control('seek', l.t); }}>{l.text || '♪'}</p>
      ))}
    </div>
  );
}

/** The player the notch opens into on hover: cover, title, progress, controls and lyrics. */
export function MusicCard({ track, cover, lines, plain, cap, lyricsOn: wanted, box, big, onBig, vol, volCtl, T, pet, foot }: {
  track: Track; cover: string | null; lines: LyricLine[]; plain: string; cap?: string; lyricsOn: boolean; vol: Vol | null; volCtl: VolCtl;
  /** Taken out, the lyrics are in their own window and not here as well. */
  box: LyricBox;
  /** All the lyrics, larger, instead of the line being sung and the two around it. */
  big: boolean; onBig: (big: boolean) => void;
  T: { play: string; pause: string; next: string; prev: string; noLyrics: string; showPlayer: string; closePlayer: string; lyrAll: string; lyrLess: string; lyrOut: string; lyrBack: string; lyrBackS: string; lyrFree: string; lyrFreeS: string };
  /** The docked pet, sitting on the cover and bobbing to the music. */
  pet?: ReactNode;
  /** Who listens along. */
  foot?: ReactNode;
}) {
  const lyricsOn = wanted && !box.on;
  // the words are pulled out of the notch like the pet: a short drag, and the window hangs from the cursor
  const from = useRef<{ x: number; y: number } | null>(null);
  const pull = {
    // (the notch itself is carried and flung by its other parts)
    onPointerDown: (e: React.PointerEvent) => { e.stopPropagation(); if (e.button === 0) from.current = { x: e.clientX, y: e.clientY }; },
    onPointerMove: (e: React.PointerEvent) => { const s = from.current; if (!s || Math.hypot(e.clientX - s.x, e.clientY - s.y) < 12) return; from.current = null; takeOut(true); },
    onPointerUp: () => { from.current = null; },
    onPointerLeave: () => { from.current = null; },
  };
  const full = lyricsOn && (lines.length > 0 || !!plain);
  const wide = big && full;
  const show = lyricsOn && lines.length > 0 && !wide;
  const idx = useLine(lines, track, lyricsOn && lines.length > 0);
  const view = show ? [-1, 0, 1].map(d => ({ d, l: lines[idx + d] })) : [];
  const song = keyOf(track);
  const d = way();
  return (
    <motion.div className={'music' + (track.playing ? '' : ' paused')} key="music" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.18, delay: 0.05 }} onClick={e => e.stopPropagation()}>
      <div className="mtop">
        <span className="mcovw">
          <AnimatePresence mode="popLayout" initial={false} custom={d}>
            {cover
              ? <motion.img key={'c' + song} className="mcov" src={cover} alt="" custom={d} variants={SONG} initial="in" animate="at" exit="out" transition={SONG_T} />
              : <motion.span key={'n' + song} className="mcov none" custom={d} variants={SONG} initial="in" animate="at" exit="out" transition={SONG_T}><Ic n="note" sw={1.8} size={18} /></motion.span>}
          </AnimatePresence>
          {pet && <span className={'mpet' + (track.playing ? ' bob' : '')}>{pet}</span>}
        </span>
        <AnimatePresence mode="popLayout" initial={false} custom={d}>
          <motion.div key={song} className="mwho" custom={d} variants={SONG} initial="in" animate="at" exit="out" transition={{ ...SONG_T, delay: 0.03 }}>
            <b title={track.title}>{track.title}</b>
            <small>{[track.artist, appName(track.app)].filter(Boolean).join(' · ')}</small>
          </motion.div>
        </AnimatePresence>
        <span className="sp" />
        <div className="mctl">
          <button className="ib" onClick={() => control('previous')} title={T.prev}><Ic n="prev" sw={2} /></button>
          <button className="ib big" onClick={() => control('play-pause')} title={track.playing ? T.pause : T.play}>
            <motion.span key={track.playing ? 'pause' : 'play'} className="pp" initial={{ opacity: 0, scale: 0.5, rotate: track.playing ? -45 : 45 }} animate={{ opacity: 1, scale: 1, rotate: 0 }} transition={SONG_T}><Ic n={track.playing ? 'pause' : 'play'} sw={2} /></motion.span>
          </button>
          <button className="ib" onClick={() => control('next')} title={T.next}><Ic n="next" sw={2} /></button>
        </div>
        {/* FoolMoon's own player: look at it (pick another song there) or close it for good */}
        {track.ours && (
          <div className="mown">
            <button className="ib" onClick={() => invoke('player_show').catch(() => {})} title={T.showPlayer}><Ic n="eye" sw={2} /></button>
            <button className="ib" onClick={() => invoke('player_close').catch(() => {})} title={T.closePlayer}><Ic n="x" sw={2} /></button>
          </div>
        )}
      </div>
      {/* The volume floats over the progress row for a moment instead of pushing it aside. */}
      {(track.dur > 0 || vol) && (
        <div className="mslot">
          {track.dur > 0 ? <Progress track={track} /> : <div className="mprog ghost" />}
          <AnimatePresence>
            {vol && (
              <motion.div className="vhud" key="vhud" initial={{ opacity: 0, y: 7, scale: 0.96 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: -5, scale: 0.98 }} transition={{ duration: 0.22, ease: [0.2, 0.7, 0.2, 1] }}>
                <VolRow v={vol.v} muted={vol.muted} ctl={volCtl} />
              </motion.div>
            )}
          </AnimatePresence>
        </div>
      )}
      {show && (
        <div className="mlyr" {...pull}>
          {/* A line is clicked: the song goes to where it is sung. */}
          {view.map(({ d, l }) => (
            <motion.p key={(l?.t ?? 'x' + d) + ':' + d} layout className={'ml' + (d === 0 ? ' now' : '') + (l ? ' tap' : '')} initial={{ opacity: 0, y: 10 }} animate={{ opacity: d === 0 ? 1 : 0.42, y: 0, filter: d === 0 ? 'blur(0px)' : 'blur(0.45px)' }} whileHover={l && d !== 0 ? { opacity: 0.8 } : undefined} transition={{ duration: 0.3, ease: [0.2, 0.7, 0.2, 1] }} onClick={l ? () => control('seek', l.t) : undefined}>
              {l ? l.text || '♪' : d === 0 ? '♪' : ' '}
            </motion.p>
          ))}
        </div>
      )}
      {/* the video's subtitle, live, when there are no synced lyrics */}
      {lyricsOn && !show && !wide && cap && (
        <div className="mlyr">
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.p key={cap} className="ml now" initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} transition={{ duration: 0.25, ease: [0.2, 0.7, 0.2, 1] }}>{cap}</motion.p>
          </AnimatePresence>
        </div>
      )}
      {lyricsOn && !show && !wide && !cap && plain && <p className="mplain">{plain.split('\n').slice(0, 2).join(' / ')}</p>}
      {wide && <div {...pull}><AllLyrics lines={lines} idx={idx} plain={plain} /></div>}
      {foot}
      {wanted && (full || box.on) && (
        <span className={'lyrout' + (box.on ? ' on' : '')}>
          {box.on && box.through && <button className="ib" onClick={() => { invoke('lyricbox_set', { still: false, through: false }).catch(() => {}); }} title={T.lyrFree} aria-label={T.lyrFree}><Ic n="hand" sw={2} />{T.lyrFreeS}</button>}
          <button className="ib" onClick={() => { if (box.on) invoke('lyricbox_show', { on: false, held: false }).catch(() => {}); else takeOut(false); }} title={box.on ? T.lyrBack : T.lyrOut} aria-label={box.on ? T.lyrBack : T.lyrOut} aria-pressed={box.on}><Ic n={box.on ? 'notch' : 'ext'} sw={2} />{box.on && T.lyrBackS}</button>
        </span>
      )}
      {full && <button className="ib lyrbtn" onClick={() => onBig(!wide)} title={wide ? T.lyrLess : T.lyrAll} aria-pressed={wide}><Ic n={wide ? 'shrink' : 'grow'} sw={2} /></button>}
    </motion.div>
  );
}
