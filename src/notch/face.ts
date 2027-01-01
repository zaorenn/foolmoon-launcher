// What a resting notch leaves behind so that its page can go while it is still seen (src-tauri/src/face.rs): what its clock will say,
// minute by minute, and for a moment, under its own picture, the ten digits for each place of it.

const DAY = 24 * 60;
const digits = (s: string) => s.replace(/\D/g, '');

/** What the clock says from now on, digits only, for as long as nothing but digits changes; and how many seconds that is. */
export function clockAhead(now: Date, say: (d: Date) => string, most: number): { from: number; minutes: string[]; secs: number } {
  const from = Math.floor(now.getTime() / 60_000), first = say(now).replace(/\d/g, '0'), minutes: string[] = [];
  for (let i = 0; i < Math.min(DAY, most); i++) {
    const d = new Date((from + i) * 60_000), s = say(d);
    // (another day has another moon, and the date beside the clock)
    if (s.replace(/\d/g, '0') !== first || d.getDate() !== now.getDate()) break;
    minutes.push(digits(s));
  }
  return { from, minutes, secs: Math.max(1, (from + minutes.length) * 60 - now.getTime() / 1000) };
}

export type Slot = { x: number; y: number; w: number; h: number; cells: [number, number][] };
type Marks = { highlights?: { set(n: string, h: unknown): void; delete(n: string): void } };

/** Hides the clock's digits where they are and draws all ten for each place of it beside the notch, on the same part of a pixel. */
export function layDigits(clock: HTMLElement | null, top: number): { slots: Slot[]; undo: () => void } {
  const node = clock?.lastChild, slots: Slot[] = [];
  if (!clock || node?.nodeType !== Node.TEXT_NODE) return { slots, undo: () => {} };
  const text = (node as Text).data, dpr = devicePixelRatio || 1, z = (clock as unknown as { currentCSSZoom?: number }).currentCSSZoom || 1;
  const box = document.createElement('div'), cs = getComputedStyle(clock), hidden: Range[] = [];
  box.style.cssText = 'position:fixed;left:0;top:0;pointer-events:none;z-index:99';
  // (the shorthand `font` says nothing once the numbers have a width of their own)
  for (const p of ['font-family', 'font-size', 'font-weight', 'font-style', 'font-stretch', 'line-height', 'letter-spacing', 'font-variant-numeric', 'font-feature-settings', 'color', 'text-shadow']) box.style.setProperty(p, cs.getPropertyValue(p));
  document.body.append(box);
  for (let i = 0; i < text.length; i++) {
    if (!/\d/.test(text[i])) continue;
    const r = document.createRange();
    r.setStart(node, i);
    r.setEnd(node, i + 1);
    hidden.push(r);
    const at = r.getBoundingClientRect(), cells: [number, number][] = [];
    const ten = Array.from({ length: 10 }, (_, n) => {
      const s = document.createElement('span'), own = document.createRange();
      s.textContent = String(n);
      s.style.cssText = 'position:absolute;white-space:pre';
      box.append(s);
      own.selectNodeContents(s);
      return { s, b: own.getBoundingClientRect() };
    });
    // (in some letters a 1 is narrower than an 8: each digit stands in the middle of its place, which has room for the widest)
    const mid = (at.left + at.right) / 2, half = Math.max(at.width, ...ten.map(t => t.b.width)) / 2;
    const x = Math.floor((mid - half) * dpr) - 1, y = Math.floor(at.top * dpr) - 1, w = Math.ceil((mid + half) * dpr) + 1 - x, h = Math.ceil(at.bottom * dpr) + 1 - y;
    ten.forEach(({ s, b }, n) => {
      const cx = 8 + n * (w + 6), cy = Math.round(top * dpr) + slots.length * (h + 6);
      s.style.left = `${(mid - b.width / 2 + (cx - x) / dpr - b.left) / z}px`;
      s.style.top = `${(at.top + (cy - y) / dpr - b.top) / z}px`;
      cells.push([cx, cy]);
    });
    slots.push({ x, y, w, h, cells });
  }
  const css = CSS as unknown as Marks, mark = (window as unknown as { Highlight?: new (...r: Range[]) => unknown }).Highlight;
  if (mark && hidden.length) css.highlights?.set('fm-digits', new mark(...hidden));
  return { slots, undo: () => { box.remove(); css.highlights?.delete('fm-digits'); } };
}

/** The next picture of the page is drawn; a covered page draws no frames, so it is not waited for for long. */
export const drawnNow = () => new Promise<void>(done => {
  const t = setTimeout(done, 200);
  requestAnimationFrame(() => requestAnimationFrame(() => { clearTimeout(t); setTimeout(done, 20); }));
});

/** A notch just made has come to its size (the weather beside its clock comes a moment later, and it grows for that), or has something to
 *  show already; not waited for for long. `glass`: it lies on live glass, which
 *  takes a moment too. */
export async function settled(pill: () => HTMLElement | null, glass: boolean, still = 120, most = 900) {
  const t0 = Date.now();
  let was = '', since = t0;
  await drawnNow();
  while (Date.now() - t0 < most) {
    const el = pill();
    if (el && !el.classList.contains('idle')) return;
    const now = el ? `${el.offsetWidth},${el.offsetHeight},${'growing' in el.dataset}` : '';
    if (now !== was) { was = now; since = Date.now(); }
    if (el && !('growing' in el.dataset) && (!glass || 'live' in el.dataset) && Date.now() - since >= still) return;
    await new Promise(r => setTimeout(r, 16));
  }
}

/** Nothing in it is on its way: no animation that runs, and `since` nothing was changed but the clock. */
export function watchStill(el: HTMLElement): { since: () => number; end: () => void } {
  let at = Date.now();
  const seen = new MutationObserver(all => { if (all.some(m => !(m.target instanceof Element ? m.target : m.target.parentElement)?.closest('.clock'))) at = Date.now(); });
  seen.observe(el, { subtree: true, childList: true, characterData: true, attributes: true });
  return {
    since: () => (el.getAnimations({ subtree: true }).some(a => a.playState === 'running') ? Date.now() : at),
    end: () => seen.disconnect(),
  };
}
