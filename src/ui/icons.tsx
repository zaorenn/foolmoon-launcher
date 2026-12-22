/**
 * The interface's icons: one line weight, one idea each. The part that says what the icon does is in
 * `<g class="i2">`; it is ink like the rest, and the accent where a surface sets `--ic2` (rows, the
 * settings' list, empty pages). Small buttons stay in one colour, so that red keeps meaning something there.
 */
const P: Record<string, string> = {
  search: '<circle cx="11" cy="11" r="7"/><path d="M20.5 20.5l-4.5-4.5"/><g class="i2"><circle cx="11" cy="11" r="2.2" class="f"/></g>',
  calc: '<rect x="5" y="3" width="14" height="18" rx="2.5"/><path d="M8.5 7.5h7"/><g class="i2"><path d="M8.5 12.5h.01M12 12.5h.01M15.5 12.5h.01M8.5 16.5h.01M12 16.5h.01M15.5 16.5h.01" stroke-width="2.2"/></g>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><g class="i2"><path d="M12 3c4.2 4.6 4.2 13.4 0 18M12 3c-4.2 4.6-4.2 13.4 0 18"/></g>',
  link: '<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><g class="i2"><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/></g>',
  moon: '<path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"/><g class="i2"><path d="M17 4v4M15 6h4"/></g>',
  doc: '<path d="M7.5 3H14l4.5 4.5V19a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M14 3v4.5h4.5"/><g class="i2"><path d="M9 13h6M9 17h3.5"/></g>',
  pen: '<path d="M4 20l1-4L16.2 4.8a2.1 2.1 0 0 1 3 3L8 19z"/><g class="i2"><path d="M14 20h6"/></g>',
  x: '<path d="M6 6l12 12M18 6L6 18"/>',
  tune: '<path d="M4 8h8M18 8h2M4 16h2M12 16h8"/><g class="i2"><circle cx="15" cy="8" r="2.6"/><circle cx="9" cy="16" r="2.6"/></g>',
  dock: '<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><g class="i2"><path d="M8 16h8" stroke-width="2.6"/></g>',
  notch: '<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><g class="i2"><path d="M9 8h6" stroke-width="2.6"/></g>',
  shop: '<path d="M4.5 10v8a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-8"/><path d="M5 4h14l1.5 4.5a2.8 2.8 0 0 1-5.6 0 2.9 2.9 0 0 1-5.8 0 2.8 2.8 0 0 1-5.6 0z"/><g class="i2"><path d="M10 20v-5h4v5"/></g>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  chats: '<path d="M4.5 4H14a2.5 2.5 0 0 1 2.5 2.5V12a2.5 2.5 0 0 1-2.5 2.5H8.5L5 17.5v-3h-.5A2.5 2.5 0 0 1 2 12V6.5A2.5 2.5 0 0 1 4.5 4z"/><g class="i2"><path d="M20 9a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-.5v2.5L16 18h-4"/></g>',
  full: '<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>',
  send: '<path d="M5 12h13M13 6l6 6-6 6"/>',
  ask: '<path d="M12 19V6M6 11l6-6 6 6"/>',
  talk: '<path d="M4 10v4M8 7v10M12 4v16M16 7v10M20 10v4"/>',
  compose: '<path d="M12 4H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-6"/><g class="i2"><path d="M17.6 3.6a2 2 0 0 1 2.8 2.8L13 13.8l-3.6.8.8-3.6z"/></g>',
  move: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  term: '<path d="M5 7l5 5-5 5"/><g class="i2"><path d="M12.5 17H19"/></g>',
  bulb: '<path d="M12 3a6 6 0 0 0-3.5 10.9c.6.4 1 1.1 1 1.8V16h5v-.3c0-.7.4-1.4 1-1.8A6 6 0 0 0 12 3z"/><g class="i2"><path d="M9.5 19.5h5M11 22h2"/></g>',
  pulse: '<path d="M2.5 13h4L9.5 5.5 14 19l2.5-7h1"/><g class="i2"><circle cx="20.2" cy="12" r="1.7" class="f"/></g>',
  dot: '<circle cx="12" cy="12" r="3"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  vol: '<path d="M4 9h4l5-4v14l-5-4H4z"/><g class="i2"><path d="M16 9a4 4 0 0 1 0 6M18.5 6.5a8 8 0 0 1 0 11"/></g>',
  mute: '<path d="M4 9h4l5-4v14l-5-4H4z"/><g class="i2"><path d="M17 9.5l5 5M22 9.5l-5 5"/></g>',
  play: '<path d="M7 4.5v15l12-7.5z" fill="currentColor"/>',
  pause: '<path d="M8 5v14M16 5v14" stroke-width="3"/>',
  prev: '<path d="M18 6v12l-9-6z" fill="currentColor"/><path d="M6 6v12" stroke-width="2.4"/>',
  next: '<path d="M6 6v12l9-6z" fill="currentColor"/><path d="M18 6v12" stroke-width="2.4"/>',
  note: '<path d="M9 17.5V6l10-2v11.5"/><g class="i2"><circle cx="6.5" cy="17.5" r="2.5" class="f"/><circle cx="16.5" cy="15.5" r="2.5" class="f"/></g>',
  stop: '<rect x="6" y="6" width="12" height="12" rx="2"/>',
  enter: '<path d="M19 6v6H6M10 8l-4 4 4 4"/>',
  app: '<rect x="3.5" y="3.5" width="7" height="7" rx="2"/><rect x="3.5" y="13.5" width="7" height="7" rx="2"/><rect x="13.5" y="13.5" width="7" height="7" rx="2"/><g class="i2"><rect x="13.5" y="3.5" width="7" height="7" rx="2" class="f"/></g>',
  shield: '<path d="M12 3l8 3v6c0 4.5-3.4 8.2-8 9-4.6-.8-8-4.5-8-9V6z"/><g class="i2"><path d="M8.8 12l2.3 2.3 4.2-4.3"/></g>',
  list: '<path d="M9 6h11M9 12h11M9 18h11"/><g class="i2"><path d="M4.5 6h.01M4.5 12h.01M4.5 18h.01" stroke-width="2.6"/></g>',
  copy: '<rect x="8" y="8" width="12" height="12" rx="2.5"/><g class="i2"><path d="M16 8V6.5A2.5 2.5 0 0 0 13.5 4h-7A2.5 2.5 0 0 0 4 6.5v7A2.5 2.5 0 0 0 6.5 16H8"/></g>',
  star: '<path d="M12 3.5l2.6 5.3 5.9.9-4.3 4.1 1 5.8L12 16.8l-5.2 2.8 1-5.8-4.3-4.1 5.9-.9z"/>',
  trash: '<path d="M4 7h16M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3"/><g class="i2"><path d="M10 11.5v5M14 11.5v5"/></g>',
  refresh: '<path d="M20 11a8 8 0 0 0-14.6-4.5L4 8M4 4v4h4"/><g class="i2"><path d="M4 13a8 8 0 0 0 14.6 4.5L20 16M20 20v-4h-4"/></g>',
  power: '<path d="M6.3 6.3a8 8 0 1 0 11.4 0"/><g class="i2"><path d="M12 3v9"/></g>',
  palette: '<path d="M12 3a9 9 0 0 0 0 18c1.1 0 1.6-.8 1.6-1.6 0-1.4-1.2-1.6-1.2-2.8 0-.9.7-1.6 1.6-1.6H16a5 5 0 0 0 5-5C21 6.4 17 3 12 3z"/><g class="i2"><circle cx="7.5" cy="11.5" r="1.2" class="f"/><circle cx="10.5" cy="7.2" r="1.2" class="f"/><circle cx="15.5" cy="7.8" r="1.2" class="f"/></g>',
  keyb: '<rect x="2.5" y="5.5" width="19" height="13" rx="2.5"/><path d="M6.5 10h.01M10.2 10h.01M13.8 10h.01M17.5 10h.01" stroke-width="2"/><g class="i2"><path d="M8 14.5h8"/></g>',
  ext: '<path d="M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/><g class="i2"><path d="M14 4h6v6M20 4l-9 9"/></g>',
  sparkle: '<path d="M11 4l1.9 5.1L18 11l-5.1 1.9L11 18l-1.9-5.1L4 11l5.1-1.9z"/><g class="i2"><path d="M19 16v5M16.5 18.5h5"/></g>',
  back: '<path d="M15 5l-7 7 7 7"/>',
  crop: '<path d="M4 9V6a2 2 0 0 1 2-2h3M15 4h3a2 2 0 0 1 2 2v3M20 15v3a2 2 0 0 1-2 2h-3M9 20H6a2 2 0 0 1-2-2v-3"/><g class="i2"><circle cx="12" cy="12" r="2.2" class="f"/></g>',
  type: '<path d="M5 8V5h14v3M12 5v11.5"/><g class="i2"><path d="M8.5 20h7"/></g>',
  drop: '<path d="M12 3.2s6.3 6.6 6.3 11.2a6.3 6.3 0 0 1-12.6 0C5.7 9.8 12 3.2 12 3.2z"/><g class="i2"><path d="M12 17.2a2.9 2.9 0 0 0 2.9-2.9"/></g>',
  image: '<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><path d="M4 16.5l4.6-4.6 4.2 4.2 2.6-2.6 4.6 4.4"/><g class="i2"><circle cx="15.6" cy="9.2" r="1.5" class="f"/></g>',
  pin: '<path d="M9 3.5h6M10 3.5v6L7 13.5h10L14 9.5v-6"/><g class="i2"><path d="M12 13.5V21"/></g>',
  arrow: '<path d="M5 19L18 6"/><g class="i2"><path d="M9.5 5.5H18.5V14.5"/></g>',
  square: '<path d="M4.5 12V7A2.5 2.5 0 0 1 7 4.5h10A2.5 2.5 0 0 1 19.5 7v10a2.5 2.5 0 0 1-2.5 2.5h-5"/><g class="i2"><path d="M8 19.5H7A2.5 2.5 0 0 1 4.5 17v-1"/></g>',
  hide: '<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><g class="i2"><path d="M8 9.5h.01M12 9.5h.01M16 9.5h.01M8 14.5h.01M12 14.5h.01M16 14.5h.01" stroke-width="3"/></g>',
  undo: '<path d="M8.5 5L4 9.5 8.5 14"/><path d="M4 9.5h10a5.5 5.5 0 0 1 0 11h-3"/>',
  redo: '<path d="M15.5 5L20 9.5 15.5 14"/><path d="M20 9.5H10a5.5 5.5 0 0 0 0 11h3"/>',
  clip: '<rect x="5.5" y="4.5" width="13" height="16.5" rx="2.5"/><path d="M9 4.5V3h6v1.5"/><g class="i2"><path d="M9 11h6M9 15.5h3.5"/></g>',
  smile: '<circle cx="12" cy="12" r="9"/><path d="M9 9.5h.01M15 9.5h.01" stroke-width="2.2"/><g class="i2"><path d="M8 14a4.6 4.6 0 0 0 8 0"/></g>',
  folder: '<path d="M3 8a2.5 2.5 0 0 1 2.5-2.5H9l2.5 2.5h7A2.5 2.5 0 0 1 21 10.5v6a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 16.5z"/><g class="i2"><path d="M7 14.5h4"/></g>',
  win: '<rect x="3" y="4" width="18" height="16" rx="2.5"/><g class="i2"><path d="M12 4v16"/></g>',
  chip: '<rect x="6" y="6" width="12" height="12" rx="2.5"/><path d="M9.5 2.5V6M14.5 2.5V6M9.5 18v3.5M14.5 18v3.5M2.5 9.5H6M2.5 14.5H6M18 9.5h3.5M18 14.5h3.5"/><g class="i2"><rect x="10" y="10" width="4" height="4" rx="1" class="f"/></g>',
  mic: '<rect x="9" y="3" width="6" height="11" rx="3"/><g class="i2"><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/></g>',
  ear: '<path d="M6 9a6 6 0 1 1 12 0c0 4.5-4.5 5.5-4.5 9a3 3 0 0 1-6 0"/><g class="i2"><path d="M14.5 9a2.5 2.5 0 0 0-5 0v.8a1.7 1.7 0 0 1 0 3.4"/></g>',
  earoff: '<path d="M6 9a6 6 0 1 1 12 0c0 4.5-4.5 5.5-4.5 9a3 3 0 0 1-6 0"/><g class="i2"><path d="M4 4l16 16"/></g>',
  box: '<path d="M4.5 7.5h15V18a2 2 0 0 1-2 2h-11a2 2 0 0 1-2-2z"/><path d="M4.5 7.5L7 4h10l2.5 3.5"/><g class="i2"><path d="M12 4v8"/></g>',
  timer: '<circle cx="12" cy="13" r="8"/><path d="M9.5 2h5"/><g class="i2"><path d="M12 8.5V13l3 2.5"/></g>',
  lock: '<rect x="5" y="11" width="14" height="10" rx="2.5"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/><g class="i2"><path d="M12 15v2"/></g>',
  sun: '<path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/><g class="i2"><circle cx="12" cy="12" r="4" class="f"/></g>',
  down: '<path d="M4.5 16v2a2.5 2.5 0 0 0 2.5 2.5h10a2.5 2.5 0 0 0 2.5-2.5v-2"/><g class="i2"><path d="M12 4v11M7.5 10.5L12 15l4.5-4.5"/></g>',
  chevd: '<path d="M6 9l6 6 6-6"/>',
  up: '<path d="M6 15l6-6 6 6"/>',
  upload: '<path d="M4.5 16v2a2.5 2.5 0 0 0 2.5 2.5h10a2.5 2.5 0 0 0 2.5-2.5v-2"/><g class="i2"><path d="M12 15V4M7.5 8.5L12 4l4.5 4.5"/></g>',
  alert: '<path d="M10.4 4.4a1.9 1.9 0 0 1 3.2 0l7.6 12.9a1.8 1.8 0 0 1-1.6 2.7H4.4a1.8 1.8 0 0 1-1.6-2.7z"/><g class="i2"><path d="M12 9.5v4M12 16.7v.01"/></g>',
  grow: '<path d="M14 4h6v6M10 20H4v-6M20 4l-7 7M4 20l7-7"/>',
  shrink: '<path d="M4 14h6v6M20 10h-6V4M10 14l-7 7M14 10l7-7"/>',
  eye: '<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z"/><g class="i2"><circle cx="12" cy="12" r="2.8" class="f"/></g>',
};
export function Ic({ n, sw = 1.7, size }: { n: string; sw?: number; size?: number }) {
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" strokeWidth={sw} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" dangerouslySetInnerHTML={{ __html: Object.hasOwn(P, n) ? P[n] : P.dot }} />
  );
}

const APPS = import.meta.glob<string>('../../crates/foolmoon-core/kit/icons/*.svg', { eager: true, query: '?url', import: 'default' });
/** The icon a FoolMoon app wears on the taskbar; below 28 pixels the drawing made for small sizes. */
export function AppIcon({ id, size }: { id: string; size: number }) {
  const at = (k: string) => APPS[`../../crates/foolmoon-core/kit/icons/${k}.svg`];
  const src = at(size < 28 ? id + '-small' : id) ?? at(size < 28 ? 'launcher-small' : 'launcher');
  return <img className="appicon" src={src} width={size} height={size} alt="" draggable={false} />;
}
