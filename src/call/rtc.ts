// The sound and picture of a call. The browser part of this window makes and plays them; what it
// sends goes to MoonCall's engine on this PC (`call_media`), which carries it to the friend's over
// the connection the two PCs already have. No address of anybody ever reaches this page.
//
// There is one RTCPeerConnection for each person, with the same four lines from the start: voice,
// camera, screen and the screen's sound. Switching one on puts a track into its line, so nothing
// has to be agreed on again. Of two people, the one with the smaller id makes the offers.
import { invoke } from '@tauri-apps/api/core';
import { Through } from './gate';
import { type Held, heldKey, watchKey } from './ptt';
import { on } from '../ui/bridge';
import { type Mark, mark, Marks } from './marks';
import { codecRank, plan, sharing, startsAt } from './share';

/** `marks`: friends may point at something on the screen that is shared. `watch`: whether the one it is told to has their shared screen on. */
export type Shows = { mic: boolean; cam: boolean; screen: boolean; see: boolean; marks: boolean; watch: boolean; /** What everybody says is written down there; not told by a MoonCall that does not know of it. */ keep?: boolean; /** Their companion, where they let it come (gather.tsx): a recipe of parts and colours, empty for the moon. */ pet?: object };
/** Something said in the call, written down. */
export type Said = { n: number; who: string; text: string; from: number; to: number };
type Word = { n: string; hi?: boolean; again?: boolean; st?: Shows; type?: RTCSdpType; sdp?: string; pt?: Mark };
/** What came as a friend's companion, when it can be one; `sound` (pet/made.ts) reads only what it knows out of it. */
export const petOf = (x: unknown) => (x && typeof x === 'object' && !Array.isArray(x) && JSON.stringify(x).length < 2000 ? x : undefined);
const VOICE = 0, CAM = 1, SCREEN = 2, SOUND = 3;
const KINDS = ['audio', 'video', 'video', 'audio'] as const;

export type Devices = { mic: string; cam: string; out: string };
export const devices = (): Devices => ({ mic: localStorage.getItem('call.mic') ?? '', cam: localStorage.getItem('call.cam') ?? '', out: localStorage.getItem('call.out') ?? '' });

/** What is done to the voice before it is sent; all of it unless switched off. */
export type Voice = { noise: boolean; echo: boolean; level: boolean };
export const voice = (): Voice => ({ noise: localStorage.getItem('call.noise') !== '0', echo: localStorage.getItem('call.echo') !== '0', level: localStorage.getItem('call.level') !== '0' });
/** Opens the chosen microphone, or whichever there is when that one is unplugged. */
export function openMic() {
  const id = devices().mic, v = voice();
  const how = { echoCancellation: v.echo, noiseSuppression: v.noise, autoGainControl: v.level, channelCount: 1 };
  const get = (d?: string) => navigator.mediaDevices.getUserMedia({ audio: d ? { ...how, deviceId: { exact: d } } : how });
  return get(id || undefined).catch(e => { if (id) return get(); throw e; });
}

const token = () => Array.from(crypto.getRandomValues(new Uint8Array(8)), b => b.toString(16).padStart(2, '0')).join('');

class Peer {
  readonly first: boolean;
  readonly n = token();
  theirs = '';
  pc: RTCPeerConnection | null = null;
  tracks: (MediaStreamTrack | null)[] = [null, null, null, null];
  streams = KINDS.map(() => new MediaStream());
  shows: Shows = { mic: true, cam: false, screen: false, see: true, marks: false, watch: true };
  private marked = { at: 0, n: 0 };
  private counted = [0, 0];
  /** This PC did not get the screen ready in time for them. */
  slow = false;
  private last = { at: 0, was: null as Promise<{ ms: number | null; loss: number }> | null };
  state: 'connecting' | 'on' | 'broken' = 'connecting';
  helped = false;
  /** The screen as it really goes out to them, or comes in from them: pictures a second and how tall. */
  picture: { fps: number; tall: number } | null = null;
  private queue: Promise<unknown> = Promise.resolve();
  private timer = 0;
  private closed = false;

  constructor(readonly id: string, me: string, readonly call: Call) {
    this.first = me < id;
    this.say({ hi: true });
    // someone who does not come through is tried again until the engine lets go of them
    this.timer = window.setInterval(() => { if (this.state !== 'on') this.again(); }, 7000);
  }

  say(w: Omit<Word, 'n'>) {
    return invoke('call_do', { what: { do: 'rtc', peer: this.id, data: { n: this.n, ...w } } }).catch(() => {});
  }

  /** One word after the other, however they arrive. */
  heard(w: Word) {
    // a mark waits for nothing; more than a hand can make is left out
    if (w?.pt) {
      const m = mark(w.pt), s = Math.floor(performance.now() / 1000);
      if (s !== this.marked.at) this.marked = { at: s, n: 0 };
      if (m && this.marked.n++ < 40) this.call.marked(this.id, m);
      return;
    }
    this.queue = this.queue.then(() => (this.closed ? undefined : this.take(w))).catch(() => { this.state = 'broken'; this.call.changed(); });
  }

  private async take(w: Word) {
    if (typeof w?.n !== 'string') return;
    if (w.st) { this.shows = { mic: !!w.st.mic, cam: !!w.st.cam, screen: !!w.st.screen, see: w.st.see !== false, marks: w.st.marks === true, watch: w.st.watch !== false, keep: typeof w.st.keep === 'boolean' ? w.st.keep : undefined, pet: petOf(w.st.pet) }; if (!this.shows.screen) this.call.left.delete(this.id); this.tune(); this.call.changed(); }
    if (w.hi && w.n !== this.theirs) {
      this.theirs = w.n;
      // a new page of theirs knows nothing of what was agreed on
      this.pc?.close(); this.pc = null; this.state = 'connecting';
      if (this.first) { await this.build(); await this.offer(false); } else await this.say({ hi: true });
      this.tellShows();
    }
    if (w.again && this.first && this.pc) await this.offer(true);
    if (w.sdp && w.type === 'offer' && !this.first) {
      if (!this.pc || w.n !== this.theirs) { this.theirs = w.n; await this.build(); }
      const pc = this.pc!;
      await pc.setRemoteDescription({ type: 'offer', sdp: w.sdp });
      await this.way();
      const lines = pc.getTransceivers();
      lines.forEach(t => { t.direction = 'sendrecv'; });
      await this.fill();
      await pc.setLocalDescription();
      await this.say({ type: 'answer', sdp: spokenFast(pc, this.helped) });
      this.tune();
    }
    if (w.sdp && w.type === 'answer' && this.first && this.pc?.signalingState === 'have-local-offer') {
      await this.pc.setRemoteDescription({ type: 'answer', sdp: w.sdp });
      await this.way();
      this.tune();
    }
  }

  /** The engine is the only place the other side is said to be at. */
  private async way() {
    const [ip, port] = await invoke<[string, number]>('call_media', { peer: this.id });
    const pc = this.pc;
    if (!pc || this.closed) return;
    await pc.addIceCandidate({ candidate: `candidate:1 1 udp 2122260223 ${ip} ${port} typ host`, sdpMid: pc.getTransceivers()[0]?.mid ?? '0', sdpMLineIndex: 0 });
  }

  private async build() {
    this.pc?.close();
    this.set = '';
    const pc = this.pc = new RTCPeerConnection({ iceServers: [], bundlePolicy: 'max-bundle', rtcpMuxPolicy: 'require' });
    this.streams = KINDS.map(() => new MediaStream());
    pc.ontrack = e => {
      const i = pc.getTransceivers().indexOf(e.transceiver);
      if (i < 0 || i > SOUND) return;
      const s = new MediaStream([e.track]);
      this.streams[i] = s;
      this.call.changed();
    };
    pc.oniceconnectionstatechange = () => {
      if (pc !== this.pc) return;
      const s = pc.iceConnectionState;
      if (s === 'connected' || s === 'completed') this.state = 'on';
      else if (s === 'failed') { this.state = 'broken'; this.again(); }
      else if (s === 'disconnected') this.state = 'broken';
      this.call.changed();
    };
    if (this.first) {
      KINDS.forEach(k => pc.addTransceiver(k, { direction: 'sendrecv' }));
      await this.fill();
    }
  }

  private async offer(restart: boolean) {
    const pc = this.pc;
    if (!pc) return;
    if (pc.signalingState === 'have-local-offer') await pc.setLocalDescription({ type: 'rollback' });
    light(pc);
    await pc.setLocalDescription(await pc.createOffer({ iceRestart: restart }));
    await this.say({ type: 'offer', sdp: spokenFast(pc, this.helped) });
  }

  private again() {
    if (this.closed) return;
    if (!this.theirs) { this.say({ hi: true }); return; }
    if (this.first) this.queue = this.queue.then(() => (this.closed ? undefined : this.offer(true))).catch(() => {});
    else this.say({ again: true });
  }

  private async fill() {
    const lines = this.pc?.getTransceivers() ?? [];
    await Promise.all(lines.map((t, i) => t.sender.replaceTrack(this.call.mine[i] ?? null)));
  }

  put(i: number, track: MediaStreamTrack | null) {
    this.queue = this.queue.then(async () => { await this.pc?.getTransceivers()[i]?.sender.replaceTrack(track); this.tune(); }).catch(() => {});
  }

  private set = '';
  /** How much each line may take: less through a helper server, less with many people. */
  tune() {
    const lines = this.pc?.getTransceivers() ?? [], many = this.call.peers.size > 2;
    const tall = this.call.mine[SCREEN]?.getSettings().height ?? 0;
    const scr = plan(sharing(), tall, this.helped, this.call.peers.size + 1, this.call.weak);
    const most = [48_000, this.helped ? 300_000 : many ? 500_000 : 1_400_000, scr.rate, 96_000];
    lines.forEach((t, i) => {
      const p = t.sender.getParameters();
      if (!p.encodings?.length) return;
      const e = p.encodings[0];
      // a shared screen they left costs this PC and the line nothing
      const on = i === VOICE || (i === SOUND || this.shows.see) && (i === CAM || this.shows.watch);
      const down = i === CAM ? (this.helped || many ? 2 : 1) : i === SCREEN ? scr.down : 1;
      const key = i === SCREEN ? JSON.stringify(scr) : '';
      if (e.maxBitrate === most[i] && e.active === on && Math.abs((e.scaleResolutionDownBy ?? 1) - down) < 0.01 && (i !== SCREEN || key === this.set)) return;
      e.maxBitrate = most[i];
      e.active = on;
      if (KINDS[i] === 'video') e.scaleResolutionDownBy = down;
      if (i === SCREEN) {
        this.set = key;
        e.maxFramerate = scr.fps;
        (p as { degradationPreference?: string }).degradationPreference = scr.keep;
        // the call's sound comes first, then what is watched
        e.priority = 'medium';
      }
      t.sender.setParameters(p).catch(() => { if (i === SCREEN) this.set = ''; });
    });
  }

  tellShows() { this.say({ st: { ...this.call.shows(), watch: !this.call.left.has(this.id) } }); }

  /** How loud they are now, 0 to 1. */
  loud() {
    const s = this.pc?.getTransceivers()[VOICE]?.receiver.getSynchronizationSources()[0];
    return s && performance.timeOrigin + performance.now() - s.timestamp < 400 ? s.audioLevel ?? 0 : 0;
  }

  /** How long a packet takes there and back, in ms, and how much of their sound got lost since last asked, in percent. */
  measure(): Promise<{ ms: number | null; loss: number }> {
    // asked in two places of the window: it is one measurement
    const now = performance.now();
    if (!this.last.was || now - this.last.at > 1500) this.last = { at: now, was: this.weigh() };
    return this.last.was!;
  }
  private async weigh(): Promise<{ ms: number | null; loss: number }> {
    let ms: number | null = null, lost = 0, got = 0, picture: Peer['picture'] = null;
    const scr = this.pc?.getTransceivers()[SCREEN]?.mid;
    this.slow = false;
    const r = await this.pc?.getStats().catch(() => null);
    r?.forEach(x => {
      if (x.type === 'candidate-pair' && x.nominated && typeof x.currentRoundTripTime === 'number') ms = Math.max(1, Math.round(x.currentRoundTripTime * 1000));
      if (x.type === 'outbound-rtp' && x.mid === scr && this.call.mine[SCREEN]) {
        picture = { fps: Math.round(x.framesPerSecond ?? 0), tall: x.frameHeight ?? 0 };
        this.slow = x.qualityLimitationReason === 'cpu';
      }
      if (x.type === 'inbound-rtp' && x.mid === scr && this.shows.screen && !this.call.left.has(this.id)) picture = { fps: Math.round(x.framesPerSecond ?? 0), tall: x.frameHeight ?? 0 };
      if (x.type === 'inbound-rtp' && x.kind === 'audio') { lost += x.packetsLost ?? 0; got += x.packetsReceived ?? 0; }
    });
    this.picture = picture;
    const [l, g] = [lost - this.counted[0], got - this.counted[1]];
    this.counted = [lost, got];
    return { ms, loss: l > 0 && g > 0 ? (l / (l + g)) * 100 : 0 };
  }

  close() {
    this.closed = true;
    clearInterval(this.timer);
    this.pc?.close();
    this.pc = null;
  }
}

/** What is told to the other side: this PC's words without its addresses, silence not sent. */
const spoken = (pc: RTCPeerConnection) => (pc.localDescription?.sdp ?? '').split('\r\n').filter(l => !/^a=(candidate|end-of-candidates)/.test(l)).join('\r\n').replace('useinbandfec=1', 'useinbandfec=1;usedtx=1');
/** The same, with where to begin when nobody else pays for the way. */
const spokenFast = (pc: RTCPeerConnection, helped: boolean) => (helped ? spoken(pc) : startsAt(spoken(pc), 2500));

/** The codec the graphics card does by itself comes first, so a picture costs little. */
function light(pc: RTCPeerConnection) {
  const all = RTCRtpReceiver.getCapabilities('video')?.codecs;
  if (!all) return;
  const order = [...all].sort((a, b) => codecRank(a) - codecRank(b));
  pc.getTransceivers().forEach((t, i) => { if (KINDS[i] === 'video') try { t.setCodecPreferences(order); } catch { /* the browser's own order will do */ } });
}

/** The call this window is in. */
export class Call {
  peers = new Map<string, Peer>();
  mine: (MediaStreamTrack | null)[] = [null, null, null, null];
  muted = false;
  /** Push to talk: the key that has to be held, and whether it is. */
  hold: Held | null = null;
  held = false;
  /** The microphone on its way out: how loud it is, and whether it is let through. */
  line: Through | null = null;
  trouble: '' | 'mic' | 'cam' | 'screen' = '';
  /** Whose shared screen was left: neither its picture nor its sound comes, until it is gone back to or they share anew. */
  left = new Set<string>();
  marks = new Marks();
  /** Whether friends may point on this PC's screen. */
  pointing = localStorage.getItem('call.marks') !== '0';
  /** What was said so far, as far as it was listened to (captions.tsx). */
  said: Said[] = [];
  /** Whether Whisper is there to write it down; null while nobody asked. */
  reads: boolean | null = null;
  /** It is kept (src-tauri/src/meet.rs), and everybody here is told so. */
  keep = false;
  keeping(on: boolean) { if (on === this.keep) return; this.keep = on; this.tell(); }
  /** Whether the companions of the call may meet; off until it is turned on. */
  meets = localStorage.getItem('call.pets') === '1';
  meeting(on: boolean) { this.meets = on; localStorage.setItem('call.pets', on ? '1' : '0'); this.changed(); }
  /** One's own, as the others get it. */
  pet: object | undefined;
  bring(pet: object | undefined) { if (JSON.stringify(pet) === JSON.stringify(this.pet)) return; this.pet = pet; this.tell(); }
  /** A friend's mark came: the window knows their name and colour. */
  marked: (from: string, m: Mark) => void = () => {};
  private over = false;
  private asked = 0;
  private seen = !document.hidden;
  private look = () => { this.seen = !document.hidden; this.tell(); };

  constructor(readonly me: string, readonly changed: () => void) {
    document.addEventListener('visibilitychange', this.look);
    this.unheld = on<boolean>('call-held', down => this.press(down === true));
    this.ptt();
    this.mic();
  }

  shows(): Shows { return { mic: !!this.mine[VOICE] && !this.muted, cam: !!this.mine[CAM], screen: !!this.mine[SCREEN], see: this.seen, marks: this.pointing, watch: true, keep: this.keep, pet: this.pet }; }
  private tell() { this.peers.forEach(p => p.tellShows()); this.changed(); }
  private put(i: number, t: MediaStreamTrack | null) { this.mine[i] = t; this.peers.forEach(p => p.put(i, t)); }

  /** Leaves the screen a friend shares, or goes back to it; the call goes on either way. */
  watching(id: string, on: boolean) { if (on) this.left.delete(id); else this.left.add(id); this.peers.get(id)?.tellShows(); this.changed(); }

  /** Something pointed at here, for everybody in the call. */
  point(m: Mark) { this.peers.forEach(p => p.say({ pt: m })); }
  allow(on: boolean) { this.pointing = on; localStorage.setItem('call.marks', on ? '1' : '0'); this.tell(); }

  /** Follows who is in the call, and how the way to each of them is. */
  sync(peers: string[], helped: (id: string) => boolean) {
    for (const [id, p] of this.peers) if (!peers.includes(id)) { p.close(); this.peers.delete(id); this.left.delete(id); }
    for (const id of peers) if (!this.peers.has(id)) this.peers.set(id, new Peer(id, this.me, this));
    this.peers.forEach(p => { p.helped = helped(p.id); p.tune(); });
    this.changed();
  }

  heard(from: string, data: Word) { this.peers.get(from)?.heard(data); }

  private unheld: Promise<() => void>;
  private late = 0;
  /** Whether the microphone lets anything out: not muted, and its key held where it has one. */
  private goes() { return !this.muted && (!this.hold || this.held); }
  /** Takes over the key that was set, or that there is none. */
  ptt() {
    clearTimeout(this.late);
    this.hold = heldKey(); this.held = false;
    watchKey(this.hold);
    this.line?.set();
    this.let();
  }
  private let() { this.line?.let(this.goes()); this.changed(); }
  /** A sound of the board for everybody in the call; null stops the one that plays. */
  play(b: AudioBuffer | null, done = () => {}): boolean { return !!this.line?.play(b, () => this.goes(), devices().out, done); }
  private press(down: boolean) {
    if (this.over || !this.hold) return;
    clearTimeout(this.late);
    if (down) { this.held = true; this.let(); return; }
    // the end of the last word is still on its way when the finger is up already
    this.late = window.setTimeout(() => { this.held = false; this.let(); }, 200);
  }

  /** Whether this PC's own voice goes out now. */
  talks() { return this.goes() && !!this.line?.open; }

  async mic() {
    // asked for again before it was there: only the last one counts
    const turn = ++this.asked;
    try {
      const line = await Through.of((await openMic()).getAudioTracks()[0]);
      if (this.over || turn !== this.asked) { line.stop(); return; }
      this.line?.stop();
      this.line = line;
      line.let(this.goes());
      line.raw.onended = () => { if (this.line === line) { line.stop(); this.line = null; this.put(VOICE, null); this.mic(); } };
      this.put(VOICE, line.out);
      if (this.trouble === 'mic') this.trouble = '';
    } catch { this.trouble = 'mic'; }
    this.tell();
  }

  mute(on: boolean) {
    this.muted = on;
    const t = this.mine[VOICE];
    if (t) this.line?.let(this.goes()); else if (!on) this.mic();
    this.tell();
  }

  /** The companion stands where the camera's picture would (figure.ts). */
  figure = false;
  async character(on: boolean, hue: number) {
    this.mine[CAM]?.stop();
    this.figure = on;
    this.put(CAM, null); this.tell();
    if (!on) return;
    try {
      const t = await import('./figure').then(f => f.figureTrack(hue, () => (this.talks() ? Math.min(1, Math.max(0, (this.line!.db + 50) / 35)) : 0)));
      if (this.over || !this.figure || this.mine[CAM]) { t.stop(); return; }
      this.put(CAM, t);
      if (this.trouble === 'cam') this.trouble = '';
    } catch { this.figure = false; this.trouble = 'cam'; }
    this.tell();
  }

  async cam(on: boolean) {
    this.mine[CAM]?.stop(); this.figure = false;
    if (!on) { this.put(CAM, null); this.tell(); return; }
    const size = { width: { ideal: 1280 }, height: { ideal: 720 }, frameRate: { ideal: 30, max: 30 } }, id = devices().cam;
    const get = (d?: string) => navigator.mediaDevices.getUserMedia({ video: d ? { ...size, deviceId: { exact: d } } : size });
    try {
      const s = await get(id || undefined).catch(e => { if (id) return get(); throw e; });
      const t = s.getVideoTracks()[0];
      if (this.over) { t.stop(); return; }
      t.onended = () => { if (this.mine[CAM] === t) this.cam(false); };
      this.put(CAM, t);
      if (this.trouble === 'cam') this.trouble = '';
    } catch { this.put(CAM, null); this.trouble = 'cam'; }
    this.tell();
  }

  async screen(on: boolean) {
    this.mine[SCREEN]?.stop(); this.mine[SOUND]?.stop();
    if (!on) { this.put(SCREEN, null); this.put(SOUND, null); this.tell(); return; }
    // the PC's sound only where the browser can leave the call's own voices out of it
    const own = 'restrictOwnAudio' in navigator.mediaDevices.getSupportedConstraints();
    try {
      const s = await navigator.mediaDevices.getDisplayMedia({ video: { frameRate: { ideal: sharing().fps, max: sharing().fps } }, audio: own ? { restrictOwnAudio: true } as MediaTrackConstraints : false });
      const t = s.getVideoTracks()[0], a = s.getAudioTracks()[0] ?? null;
      if (this.over) { s.getTracks().forEach(t => t.stop()); return; }
      t.contentHint = sharing().smooth ? 'motion' : 'detail';
      this.weak = 0;
      t.onended = () => { if (this.mine[SCREEN] === t) this.screen(false); };
      this.put(SCREEN, t); this.put(SOUND, a);
      this.watch();
    } catch (e) {
      this.put(SCREEN, null); this.put(SOUND, null);
      // closing the picker is a choice, not a fault
      if (!(e instanceof DOMException && e.name === 'NotAllowedError')) this.trouble = 'screen';
    }
    this.tell();
  }

  /** How the shared screen is sent was changed: it holds at once, for the one that is shared now as well. */
  reshare() {
    const t = this.mine[SCREEN], s = sharing();
    this.weak = 0;
    if (t) { t.contentHint = s.smooth ? 'motion' : 'detail'; t.applyConstraints({ frameRate: { ideal: s.fps, max: s.fps } }).catch(() => {}); }
    this.peers.forEach(p => p.tune());
  }
  /** Whether this PC keeps up while it also runs a game; when it does not for a while, less is asked of it. */
  private watch() {
    clearInterval(this.eye);
    let slow = 0;
    this.eye = window.setInterval(async () => {
      if (!this.mine[SCREEN]) return clearInterval(this.eye);
      const l = [...this.peers.values()];
      await Promise.all(l.map(p => p.measure()));
      slow = l.some(p => p.slow) ? slow + 1 : 0;
      if (slow >= 3 && this.weak < 2) { this.weak++; slow = 0; l.forEach(p => p.tune()); }
    }, 2500);
  }
  private eye = 0;
  /** 0: it keeps up. */
  weak = 0;

  end() {
    this.over = true;
    clearTimeout(this.late);
    watchKey(null);
    this.unheld.then(f => f());
    clearInterval(this.eye);
    document.removeEventListener('visibilitychange', this.look);
    this.peers.forEach(p => p.close());
    this.peers.clear();
    this.line?.stop();
    this.line = null;
    this.mine.forEach(t => t?.stop());
    this.mine = [null, null, null, null];
  }
}
export const LINE = { VOICE, CAM, SCREEN, SOUND };
