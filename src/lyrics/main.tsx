import { mount } from '../ui/safe';
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import '../ui/native';
import '../ui/tokens.css';
import './lyrics.css';
import { lang } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { getLook, watchLook, type Look } from '../ui/look';
import { AllLyrics, Progress, control, useCoverTint, useLine, useLyricBox, useMusic } from '../notch/music';
import { TEXT } from '../i18n/lyrics/main';

/*
 * The lyrics taken out of the notch (src-tauri/src/lyricbox.rs owns the window). The words grow with
 * the window, so making it larger is all there is to choose; what does not fit any more goes, the
 * song's name first and the progress bar after it, until only the line being sung is left.
 */
const T = TEXT[lang()];
const win = getCurrentWindow();

function LyricBox() {
  const [look, setLook] = useState<Look>(getLook);
  useEffect(() => { const un = watchLook(setLook); invoke('lyricbox_ready').catch(() => {}); return () => { un.then(f => f()); }; }, []);
  const box = useLyricBox();
  const { track, cover, lyr, lines, cap } = useMusic(true);
  const idx = useLine(lines, track);
  const tint = useCoverTint(cover, look.musicTint);
  const from = useRef<{ x: number; y: number } | null>(null);
  if (!track) return null;

  // a press that stays where it is belongs to the line or the button under it; one that moves carries the window
  const down = (e: React.PointerEvent) => { if (e.button === 0 && !box.still && !(e.target as HTMLElement).closest('button,.mtrack,.lb-size')) from.current = { x: e.clientX, y: e.clientY }; };
  const move = (e: React.PointerEvent) => {
    const s = from.current;
    if (!s || Math.hypot(e.clientX - s.x, e.clientY - s.y) < 5) return;
    from.current = null;
    win.startDragging().catch(() => {});
  };
  const up = () => { from.current = null; };
  const set = (p: { still?: boolean; through?: boolean; under?: boolean }) => { invoke('lyricbox_set', p).catch(() => {}); };
  const plain = lyr?.plain ?? '';
  const said = lyr?.instrumental ? T.music : lyr ? T.none : T.looking;
  return (
    <div className={'lb' + (box.still ? ' still' : '') + (track.playing ? '' : ' paused')} style={tint ? { '--mc': tint } as CSSProperties : undefined} onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up}>
      {cover && <span className="lb-back" style={{ backgroundImage: `url("${cover}")` }} />}
      <header className="lb-top">
        {cover ? <img className="lb-art" src={cover} alt="" /> : <span className="lb-art none"><Ic n="note" sw={1.8} size={16} /></span>}
        <span className="lb-who"><b title={track.title}>{track.title}</b>{track.artist && <small>{track.artist}</small>}</span>
      </header>
      <div className="lb-words">
        {lines.length || plain ? <AllLyrics lines={lines} idx={idx} plain={plain} /> : <p className={'lb-said' + (cap ? ' sung' : '')}>{cap || said}</p>}
      </div>
      <footer className="lb-foot"><Progress track={track} /></footer>
      <div className="lb-keys">
        <button className="ib" onClick={() => control('previous')} title={T.prev} aria-label={T.prev}><Ic n="prev" sw={2} /></button>
        <button className="ib" onClick={() => control('play-pause')} title={track.playing ? T.pause : T.play} aria-label={track.playing ? T.pause : T.play}><Ic n={track.playing ? 'pause' : 'play'} sw={2} /></button>
        <button className="ib" onClick={() => control('next')} title={T.next} aria-label={T.next}><Ic n="next" sw={2} /></button>
        <i />
        <button className="ib" onClick={() => set({ under: !box.under })} title={box.under ? T.over : T.under} aria-label={box.under ? T.over : T.under}><Ic n={box.under ? 'up' : 'desk'} sw={2} /></button>
        <button className="ib" onClick={() => set({ still: true, through: true })} title={T.through} aria-label={T.through}><Ic n="hand" sw={2} /></button>
        <button className={'ib' + (box.still ? ' on' : '')} onClick={() => set({ still: !box.still })} title={box.still ? T.unpin : T.pin} aria-label={box.still ? T.unpin : T.pin} aria-pressed={box.still}><Ic n="pin" sw={2} /></button>
        <button className="ib" onClick={() => { invoke('lyricbox_show', { on: false, held: false }).catch(() => {}); }} title={T.back} aria-label={T.back}><Ic n="notch" sw={2} /></button>
      </div>
      {!box.still && <span className="lb-size" title={T.size} onPointerDown={e => { if (e.button !== 0) return; e.stopPropagation(); win.startResizeDragging('SouthEast').catch(() => {}); }} />}
    </div>
  );
}

mount(<LyricBox />);
