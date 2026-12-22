// What was changed in Settings, to be taken back with Ctrl+Z and done again with Ctrl+Y: the look, the
// theme, everything saved to disk and the dock. A slider pulled along is one step, and so is all that
// one press changes. Kept while the window is open.

export type Put = (v: unknown) => unknown;
type Item = { before: unknown; after: unknown; put: Put };
export type Step = { at: number; page: string; items: Map<string, Item> };

/** Changes of the same thing this close together are one step. */
const SAME = 900;
/** Changes of different things this close together came from one press. */
const PRESS = 80;
const KEEP = 60;
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

export class Past {
  private done: Step[] = [];
  private undone: Step[] = [];
  private quiet = 0;
  /** The page changes are made on; undoing goes back to it. */
  page = '';
  onChange: () => void = () => {};

  get canUndo() { return this.done.length > 0; }
  get canRedo() { return this.undone.length > 0; }

  record(key: string, before: unknown, after: unknown, put: Put, now = Date.now()) {
    if (this.quiet || same(before, after)) return;
    const last = this.done.at(-1), gap = last ? now - last.at : Infinity;
    if (last && last.page === this.page && ((gap < SAME && last.items.size === 1 && last.items.has(key)) || gap < PRESS)) {
      const it = last.items.get(key);
      if (it) it.after = after; else last.items.set(key, { before, after, put });
      last.at = now;
      // put back by hand at once: nothing to undo
      if (it && same(it.before, it.after)) { last.items.delete(key); if (!last.items.size) this.done.pop(); }
    } else {
      this.done.push({ at: now, page: this.page, items: new Map([[key, { before, after, put }]]) });
      if (this.done.length > KEEP) this.done.shift();
    }
    this.undone = [];
    this.onChange();
  }

  /** Takes the last step back, or does the last one taken back again. Gives the step, or null. */
  async go(back: boolean): Promise<Step | null> {
    const from = back ? this.done : this.undone, to = back ? this.undone : this.done;
    const step = from.pop();
    if (!step) return null;
    this.quiet++;
    try {
      for (const it of step.items.values()) await it.put(back ? it.before : it.after);
      // done again, it is not joined by what is changed next
      step.at = 0;
      to.push(step);
    } finally { this.quiet--; this.onChange(); }
    return step;
  }
}

export const past = new Past();
