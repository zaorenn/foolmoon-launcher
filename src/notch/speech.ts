import { api, on, type TtsStart, type Word } from '../ui/bridge';

/** Strips what should not be read aloud: code, links, markdown marks, tables, emoji. */
export function speakable(md: string) {
  return md
    .replace(/\p{Extended_Pictographic}|[\u{FE00}-\u{FE0F}\u{200D}\u{20E3}\u{1F3FB}-\u{1F3FF}\u{1F1E6}-\u{1F1FF}\u{E0020}-\u{E007F}]/gu, '')
    .replace(/```[\s\S]*?(```|$)/g, ' ')
    .replace(/`([^`]+)`/g, '$1')
    .replace(/!\[[^\]]*\]\((?:[^()]|\([^()]*\))*\)/g, ' ')
    .replace(/\[([^\]]+)\]\((?:[^()]|\([^()]*\))*\)/g, '$1')
    .replace(/https?:\/\/\S+/g, ' ')
    .replace(/^\s*\|.*\|\s*$/gm, ' ')
    .replace(/^\s{0,3}(#{1,6}|[-*+]|\d+[.)])\s+/gm, '')
    .replace(/[*_~>#]+/g, '')
    // List items and lines without their own punctuation are read (and shown) as a list.
    .replace(/([^\s.!?…,;:])[ \t]*\n+(?=\s*\S)/g, '$1, ')
    .replace(/\s+/g, ' ')
    .trim();
}

export type Line = { id: number; text: string; words: Word[]; t0: number };

/** Word timings at a calm reading pace, for text that is shown without a voice. */
export function readingPace(text: string): Word[] {
  const words: Word[] = [];
  let t = 0;
  for (const m of text.matchAll(/\S+/g)) {
    words.push({ start_ms: t, from: m.index!, to: m.index! + m[0].length });
    t += 120 + m[0].length * 38 + (/[.!?…]$/.test(m[0]) ? 260 : /[,;:]$/.test(m[0]) ? 120 : 0);
  }
  return words;
}

/**
 * The voice's word timings, one per piece of text. A number is read as several words ("760" is
 * "yedi yüz altmış") and each of them points at the same characters, which would print the
 * number three times; only the first word of a span is kept.
 */
export function spoken(words: Word[], len: number): Word[] {
  const out: Word[] = [];
  let end = 0;
  for (const w of words) {
    if (w.from < end || w.to <= w.from || w.from >= len) continue;
    out.push({ ...w, to: Math.min(w.to, len) });
    end = w.to;
  }
  return out;
}

/**
 * Takes the agent's streamed answer, cuts it into sentences as they complete, and speaks them one
 * after another. Each spoken sentence arrives back with word timings for the synced captions.
 */
export class Speaker {
  private buf = '';
  private consumed = 0;
  private queue: string[] = [];
  private busy = false;
  private current = -1;
  /** Bumped by reset(), so a sentence that was still being synthesised is dropped when it lands. */
  private gen = 0;
  /** Rust announces a sentence (tts-start) before the speak call returns its id, so starts and
   *  ends that arrive early wait here until the id is known. */
  private early = new Map<number, TtsStart>();
  private ended = new Set<number>();
  /** Moves on if a sentence's end never arrives (a player that failed quietly), so the notch
   *  cannot stay on "Speaking" for good. */
  private guard = 0;
  private since = { id: -1, t0: 0 };
  /** The user cut in: the rest of this answer is not read out. */
  private hushed = false;
  /** This answer has said already that the voice does not work. */
  private told = false;
  muted = false;
  lang: string;
  onLine: (l: Line | null) => void = () => {};
  onIdle: () => void = () => {};
  private un: Promise<() => void>[] = [];

  constructor(lang: string) {
    this.lang = lang;
    this.listen();
  }

  /** Listens for the voice's starts and ends; again after dispose(), if the view comes back. */
  private listen() {
    if (this.un.length) return;
    this.un.push(on<TtsStart>('tts-start', p => {
      if (p.id === this.current) this.show(p);
      else { this.early.set(p.id, p); if (this.early.size > 8) this.early.delete(this.early.keys().next().value!); }
    }));
    this.un.push(on<number>('tts-end', id => {
      if (id === this.current) { clearTimeout(this.guard); this.busy = false; this.next(); }
      else { this.ended.add(id); if (this.ended.size > 8) this.ended.delete(this.ended.values().next().value!); }
    }));
  }

  private show(p: TtsStart) {
    const words = p.words.length ? spoken(p.words, p.text.length) : readingPace(p.text);
    // told twice of one sentence: first with a guess of its length, then with how long it really is
    if (this.since.id !== p.id) this.since = { id: p.id, t0: performance.now() };
    this.onLine({ id: p.id, text: p.text, words, t0: this.since.t0 });
    clearTimeout(this.guard);
    const gen = this.gen;
    this.guard = window.setTimeout(() => {
      if (gen === this.gen && this.current === p.id && this.busy) { this.busy = false; this.next(); }
    }, (words.at(-1)?.start_ms ?? 0) + 6000);
  }

  /** Feed the full answer so far (not a delta). */
  feed(full: string, done = false) {
    this.buf = full;
    if (this.hushed) return;
    const rest = speakable(full.slice(this.consumed));
    // A sentence is ready when it ends in . ! ? … followed by space, or at a line break. A point
    // inside a number (9.4 GB) does not end it, and nothing before it is skipped.
    const re = done ? /[\s\S]+/g : /[\s\S]+?(?:[.!?…]+["')\]]?(?=\s)|\n)/g;
    let m: RegExpExecArray | null;
    let used = 0;
    const raw = full.slice(this.consumed);
    if (done) {
      if (rest) this.queue.push(rest);
      this.consumed = full.length;
    } else {
      // Work on the raw text so offsets stay right, then clean each finished sentence.
      while ((m = re.exec(raw))) {
        const end = m.index + m[0].length;
        // Never break inside an open code fence: the pieces in it wait until it closes, then go
        // as one (the code itself is left out by speakable).
        if ((raw.slice(0, end).match(/```/g) || []).length % 2) continue;
        const s = speakable(raw.slice(used, end));
        used = end;
        if (s.length > 1) this.queue.push(s);
      }
      this.consumed += used;
    }
    this.next();
  }

  private async next() {
    if (this.busy) return;
    const s = this.queue.shift();
    if (s === undefined) { this.onIdle(); return; }
    if (this.muted) { this.mute(s); return; }
    this.busy = true;
    const gen = this.gen;
    // Neural voices take a moment per sentence: start on the next one while this one plays.
    if (this.queue[0]) api.prepareSpeak(this.queue[0], this.lang).catch(() => {});
    try {
      const id = await api.speak(s, this.lang);
      if (gen !== this.gen) return;
      this.current = id;
      const start = this.early.get(id);
      this.early.delete(id);
      this.show(start ?? { id, text: s, words: [] });
      if (this.ended.delete(id)) { this.busy = false; this.next(); }
    } catch (e) {
      if (gen !== this.gen) return;
      this.busy = false;
      // why nothing is heard, once per answer; the rest is read by eye
      if (!this.told && typeof e === 'string' && e.length > 20) { this.told = true; this.queue.unshift(s); this.mute(e); return; }
      this.mute(s);
    }
  }

  /** Shows a sentence without a voice, word by word at reading pace, then moves on. */
  private mute(s: string) {
    const words = readingPace(s);
    this.onLine({ id: -1, text: s, words, t0: performance.now() });
    this.busy = true;
    const gen = this.gen;
    window.setTimeout(() => { if (gen === this.gen) { this.busy = false; this.next(); } }, (words.at(-1)?.start_ms ?? 0) + 700);
  }

  get speaking() { return this.busy || this.queue.length > 0; }

  /** Stops reading out this answer for good: what still streams in stays unspoken. */
  hush() {
    this.reset();
    this.hushed = true;
  }

  reset() {
    this.hushed = false; this.told = false;
    this.gen++;
    clearTimeout(this.guard);
    this.buf = ''; this.consumed = 0; this.queue = []; this.busy = false; this.current = -1;
    this.early.clear(); this.ended.clear();
    api.stopSpeak();
    this.onLine(null);
  }

  dispose() { this.un.forEach(u => u.then(f => f())); this.un = []; }

  /** After dispose(), when the view using it is shown again. */
  revive() { this.listen(); }
}
