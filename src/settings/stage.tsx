import { memo, useEffect, useState, type CSSProperties } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { choice, notchChoice, readTheme, type Look } from '../ui/look';
import { cssVars, resolve } from '../ui/material';
import type { DockLook } from '../ui/bridge';
import { decoClass, dressVars, paleNotch } from '../ui/ndress';
import { dockFill, lightText } from './docklooks';
import './stage.css';

/** The colours of a theme: a built-in one by name, or a pack's. */
export type StageTheme = ReturnType<typeof readTheme>;

let wall: Promise<string | null> | undefined;
/** This desktop's own wallpaper, small; asked for once. A preview over another picture would promise something else. */
export function useWallpaper() {
  const [src, setSrc] = useState('');
  useEffect(() => {
    let on = true;
    (wall ??= invoke<string | null>('wallpaper_thumb').catch(() => null)).then(s => { if (on && s) setSrc(s); });
    return () => { on = false; };
  }, []);
  return src;
}

const APPS = [0, 1, 2, 3, 4];

/**
 * A desktop in small: a window, the notch and the dock, each drawn with the colours the real one is
 * given. It is sized in its own width, so the card in the list and the big one are the same drawing.
 */
export const DeskStage = memo(function DeskStage({ look, theme, dock, wallpaper }: { look: Look; theme: StageTheme; dock: DockLook; wallpaper: string }) {
  const w = cssVars(resolve(choice(look, theme))) as CSSProperties;
  const nx = resolve(notchChoice(look, theme)), n = cssVars(nx) as CSSProperties;
  const r = (px: number) => `${(px / 20).toFixed(2)}em`;
  const right = dock.position === 'right', bar = !!dock.backdropAlways;
  const light = !!dock.opaque && !!dock.adaptiveTone;
  const a = dock.opaque ? 0.96 : Math.max(0.2, (dock.opacity ?? 66) / 100);
  const surf: CSSProperties = { background: dock.tint ? dockFill({ tint: dock.tint, opaque: !!dock.opaque, opacity: dock.opacity ?? 60, adaptiveTone: true }).background : light ? 'rgb(238 233 226 / .97)' : `rgb(${dock.adaptiveTone ? '34 36 48' : '16 17 22'} / ${a.toFixed(2)})`, borderRadius: r(dock.cornerRadius ?? 16), color: (dock.tint ? !lightText(dock.tint) : light) ? '#221d1e' : '#f3f4f8' };
  const rad = Math.min(32, Math.max(10, look.notchRadius || 18));
  const scale = Math.min(1.2, Math.max(0.85, look.notchScale || 1));
  const start = <i className="ds-start" />;
  const search = dock.search === 'hidden' ? null : <i className={'ds-find' + (dock.search === 'field' && !right ? ' wide' : '')} />;
  const apps = <>{APPS.map(i => <span key={i} className={'ds-app a' + i + (dock.labels && !right ? ' lbl' : '')}>{i === 1 && <u />}</span>)}</>;
  const tray = <span className={'ds-tray' + (dock.trayCompact ? ' c' : '')}><i /><i /><b /></span>;
  return (
    <div className="dstage" aria-hidden="true">
      <div className="ds" style={wallpaper ? { backgroundImage: `url(${wallpaper})` } : undefined}>
        <div className="ds-win" style={{ ...w, borderRadius: r(resolve(choice(look, theme)).finish.radius) }}>
          <span className="ds-q"><i /></span>
          <span className="ds-row on"><i /><b /><em /></span>
          <span className="ds-row"><i /><b /></span>
          <span className="ds-row"><i /><b /></span>
        </div>
        <div className={'ds-notch p-' + look.place + ' n-' + look.notch + (right ? ' dr' : '')} style={{ ...n, ...dressVars(look, paleNotch(look)), borderRadius: look.place === 'top' ? `0 0 ${r(rad)} ${r(rad)}` : r(rad), scale: String(scale) }}>
          {look.notch !== 'minimal' && <s className={decoClass(look)} />}
          {look.notch !== 'minimal' && <><i />{look.idleShow === 'date' && <em />}{look.idleShow !== 'moon' && <b />}</>}
        </div>
        <div className={['ds-dock', right ? 'right' : 'bottom', bar ? 'bar' : 'isl', dock.appsLeft ? 'left' : '', dock.autohide ? 'hide' : '', 's-' + (dock.size || 'small')].join(' ')} style={bar ? surf : { color: surf.color }}>
          <span className="ds-g" style={bar ? undefined : surf}>{start}{search}</span>
          <span className="ds-g mid" style={bar ? undefined : surf}>{apps}</span>
          <span className="ds-g" style={bar ? undefined : surf}>{tray}</span>
        </div>
      </div>
    </div>
  );
});
