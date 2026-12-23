// How the notch changes its size: in real pixels, on a spring. Nothing in it is ever stretched. What it is changing to is laid
// out once, at its final size and place, and the notch's edge moves over it; the row of tabs rides on the edge. Turned round
// half way (the wheel, a quick pointer), it goes on from where it is and as fast as it was going.

export type Size = { w: number; h: number };
export type Spring = { stiffness: number; damping: number; mass: number };

/** Where something on a spring is after `t` seconds, let go `x` from its rest at the speed `v`: [place, speed]. Pure. */
export function springAt(s: Spring, x: number, v: number, t: number): [number, number] {
  const w = Math.sqrt(s.stiffness / s.mass), z = s.damping / (2 * Math.sqrt(s.stiffness * s.mass)), a = z * w;
  if (Math.abs(z - 1) < 1e-3) {
    const b = v + w * x, e = Math.exp(-w * t), p = x + b * t;
    return [e * p, e * (b - w * p)];
  }
  if (z < 1) {
    const d = w * Math.sqrt(1 - z * z), b = (v + a * x) / d, e = Math.exp(-a * t), c = Math.cos(d * t), n = Math.sin(d * t);
    return [e * (x * c + b * n), e * ((b * d - a * x) * c - (x * d + a * b) * n)];
  }
  const d = w * Math.sqrt(z * z - 1), r1 = d - a, r2 = -d - a, c2 = (v - r1 * x) / (r2 - r1), c1 = x - c2;
  const e1 = c1 * Math.exp(r1 * t), e2 = c2 * Math.exp(r2 * t);
  return [e1 + e2, r1 * e1 + r2 * e2];
}

const near = (a: Size, b: Size, by: number) => Math.abs(a.w - b.w) < by && Math.abs(a.h - b.h) < by;
/** It starts with a push, so the very first frame already shows that it heard the pointer. */
const PUSH = 9;

export type GrowSet = {
  spring: Spring;
  /** No movement: the setting that turns it off. */
  still: boolean;
  /** One pixel of the screen, in the page's own (the notch's size setting and the display's scale). */
  px: number;
  /** The notch is at the bottom of the screen and grows upwards. */
  low: boolean;
  /** The row of tabs is over the panel, not under it. */
  topTabs: boolean;
};

export class Grow {
  /** The size it is going to, at once: what takes clicks is worked out from this, not from what is drawn. */
  aim: Size | null = null;
  set: GrowSet = { spring: { stiffness: 520, damping: 42, mass: 0.9 }, still: false, px: 1, low: false, topTabs: false };
  /** Told whenever `aim` changes. */
  told = () => {};
  /** Told whenever it was drawn at another size. */
  drawn = () => {};
  private now: Size | null = null;
  private from: Size = { w: 0, h: 0 };
  private v: Size = { w: 0, h: 0 };
  private t0 = 0;
  private id = 0;
  private pinned = 0;
  private tabs: HTMLElement | null = null;
  private beside: HTMLElement | null = null;

  private pill: HTMLElement;
  private pin: HTMLElement;
  constructor(pill: HTMLElement, pin: HTMLElement) { this.pill = pill; this.pin = pin; }

  /** Its size as the style sheet and its content make it. */
  private own(el: HTMLElement): Size {
    const c = getComputedStyle(el);
    return { w: parseFloat(c.width) || 0, h: parseFloat(c.height) || 0 };
  }

  private free() {
    delete this.pill.dataset.growing;
    this.pill.style.width = this.pill.style.height = this.pin.style.width = this.pin.style.height = '';
    if (this.tabs) this.tabs.style.top = '';
    if (this.beside) this.beside.style.clipPath = '';
    this.tabs = this.beside = null;
  }

  private at(): { size: Size; v: Size } {
    const t = (performance.now() - this.t0) / 1000, to = this.aim!;
    const [w, vw] = springAt(this.set.spring, this.from.w - to.w, this.v.w, t), [h, vh] = springAt(this.set.spring, this.from.h - to.h, this.v.h, t);
    return { size: { w: to.w + w, h: to.h + h }, v: { w: vw, h: vh } };
  }

  /** The notch shows something else, or what it shows has changed its size. */
  go = () => {
    const running = this.id !== 0, was = running ? this.at() : null, from = was?.size ?? this.now, before = this.aim;
    this.free();
    const to = this.own(this.pill), inner = this.own(this.pin);
    if (!to.w || !to.h) return; // not on the page
    this.aim = to;
    if (!from || this.set.still || (!running && near(from, to, 1.5))) {
      cancelAnimationFrame(this.id);
      this.id = 0;
      this.now = to;
    } else {
      // (the same place as before: it is on its way already)
      if (!running || !before || !near(before, to, 0.5)) {
        this.from = from;
        this.v = was?.v ?? { w: (to.w - from.w) * PUSH, h: (to.h - from.h) * PUSH };
        this.t0 = performance.now();
      }
      this.pill.dataset.growing = '';
      this.pin.style.width = inner.w + 'px';
      // as tall as its content, so that more or less of it is noticed on the way (follow, below); a bar whose height the style
      // sheet gives, and a panel taller than the notch may be, keep that height
      const c = getComputedStyle(this.pill), room = to.h - parseFloat(c.paddingTop) - parseFloat(c.paddingBottom);
      this.pin.style.height = 'auto';
      if (Math.abs(this.own(this.pin).h - inner.h) > 0.5 || inner.h > room + 1) this.pin.style.height = Math.min(inner.h, room) + 'px';
      this.pinned = this.own(this.pin).h;
      // the tabs go with the edge that moves; the panel beside them is seen as far as they have come
      if (this.set.low === this.set.topTabs) {
        this.tabs = this.pin.querySelector<HTMLElement>(':scope>.pager');
        this.beside = (this.set.low ? this.tabs?.nextElementSibling : this.tabs?.previousElementSibling) as HTMLElement | null;
      }
      this.draw(this.at().size);
      if (!running) this.id = requestAnimationFrame(this.tick);
    }
    this.told();
  };

  private draw(s: Size) {
    // both edges on whole pixels of the screen: the letters inside never move by a fraction of one
    const to = this.aim!, px = this.set.px, w = Math.max(0, to.w + 2 * px * Math.round((s.w - to.w) / (2 * px))), h = Math.max(0, to.h + px * Math.round((s.h - to.h) / px));
    this.now = { w, h };
    this.pill.style.width = w + 'px';
    this.pill.style.height = h + 'px';
    const left = to.h - h;
    if (this.tabs) this.tabs.style.top = (this.set.low ? left : -left) + 'px';
    this.drawn();
    if (this.beside) this.beside.style.clipPath = left <= 0 ? '' : this.set.low ? `inset(${left}px -40px 0 -40px)` : `inset(0 -40px ${left}px -40px)`;
  }

  private tick = () => {
    const { size, v } = this.at(), to = this.aim!;
    if ((near(size, to, 0.4) && Math.abs(v.w) < 30 && Math.abs(v.h) < 30) || performance.now() - this.t0 > 2500) {
      this.id = 0;
      this.free();
      this.now = to;
      // it may have become something else meanwhile (an answer that is being written)
      const own = this.own(this.pill);
      if (own.w && !near(own, to, 0.5)) this.go();
      else this.told();
      return;
    }
    this.draw(size);
    this.id = requestAnimationFrame(this.tick);
  };

  /** Follows what it shows from now on; the returned function lets it go. */
  follow() {
    const ro = new ResizeObserver(() => {
      if (this.id ? Math.abs(this.own(this.pin).h - this.pinned) > 0.5 : this.now && !near(this.own(this.pill), this.now, 0.5)) this.go();
    });
    ro.observe(this.pin);
    return () => { ro.disconnect(); cancelAnimationFrame(this.id); this.id = 0; this.free(); };
  }
}
