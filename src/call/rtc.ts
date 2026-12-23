// The sound and picture of a call. The browser part of this window makes and plays them; what it
// sends goes to MoonCall's engine on this PC (`call_media`), which carries it to the friend's over
// the connection the two PCs already have. No address of anybody ever reaches this page.
//
// There is one RTCPeerConnection for each person, with the same four lines from the start: voice,
// camera, screen and the screen's sound. Switching one on puts a track into its line, so nothing
// has to be agreed on again. Of two people, the one with the smaller id makes the offers.
import { invoke } from '@tauri-apps/api/core';
import { type Mark, mark, Marks } from './marks';

/** `marks`: friends may point at something on the screen that is shared. */
export type Shows = { mic: boolean; cam: boolean; screen: boolean; see: boolean; marks: boolean };
type Word = { n: string; hi?: boolean; again?: boolean; st?: Shows; type?: RTCSdpType; sdp?: string; pt?: Mark };
const VOICE = 0, CAM = 1, SCREEN = 2, SOUND = 3;
const KINDS = ['audio', 'video', 'video', 'audio'] as const;

export type Devices = { mic: string; cam: string; out: string };
export const devices = (): Devices => ({ mic: localStorage.getItem('call.mic') ?? '', cam: localStorage.getItem('call.cam') ?? '', out: localStorage.getItem('call.out') ?? '' });

const token = () => Array.from(crypto.getRandomValues(new Uint8Array(8)), b => b.toString(16).padStart(2, '0')).join('');

class Peer {
  readonly first: boolean;
  readonly n = token();
  theirs = '';
  pc: RTCPeerConnection | null = null;
  tracks: (MediaStreamTrack | null)[] = [null, null, null, null];
  streams = KINDS.map(() => new MediaStream());
  shows: Shows = { mic: true, cam: false, screen: false, see: true, marks: false };
  private marked = { at: 0, n: 0 };
  state: 'connecting' | 'on' | 'broken' = 'connecting';
  helped = false;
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
    if (w.st) { this.shows = { mic: !!w.st.mic, cam: !!w.st.cam, screen: !!w.st.screen, see: w.st.see !== false, marks: w.st.marks === true }; this.tune(); this.call.changed(); }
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
      await this.say({ type: 'answer', sdp: spoken(pc) });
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
    await this.say({ type: 'offer', sdp: spoken(pc) });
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

  /** How much each line may take: less through a helper server, less with many people. */
  tune() {
    const lines = this.pc?.getTransceivers() ?? [], many = this.call.peers.size > 2;
    const most = [48_000, this.helped ? 300_000 : many ? 500_000 : 1_400_000, this.helped ? 500_000 : 2_800_000, 96_000];
    lines.forEach((t, i) => {
      const p = t.sender.getParameters();
      if (!p.encodings?.length) return;
      const e = p.encodings[0];
      const on = i === VOICE || i === SOUND || this.shows.see;
      const down = i === CAM ? (this.helped || many ? 2 : 1) : 1;
      if (e.maxBitrate === most[i] && e.active === on && (e.scaleResolutionDownBy ?? 1) === down) return;
      e.maxBitrate = most[i];
      e.active = on;
      if (KINDS[i] === 'video') e.scaleResolutionDownBy = down;
      t.sender.setParameters(p).catch(() => {});
    });
  }

  tellShows() { this.say({ st: this.call.shows() }); }

  /** How loud they are now, 0 to 1. */
  loud() {
    const s = this.pc?.getTransceivers()[VOICE]?.receiver.getSynchronizationSources()[0];
    return s && performance.timeOrigin + performance.now() - s.timestamp < 400 ? s.audioLevel ?? 0 : 0;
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

/** The codec the graphics card does by itself comes first, so a picture costs little. */
function light(pc: RTCPeerConnection) {
  const all = RTCRtpReceiver.getCapabilities('video')?.codecs;
  if (!all) return;
  const h = (c: { mimeType: string }) => (c.mimeType.toLowerCase() === 'video/h264' ? 0 : 1);
  const order = [...all].sort((a, b) => h(a) - h(b));
  pc.getTransceivers().forEach((t, i) => { if (KINDS[i] === 'video') try { t.setCodecPreferences(order); } catch { /* the browser's own order will do */ } });
}

/** The call this window is in. */
export class Call {
  peers = new Map<string, Peer>();
  mine: (MediaStreamTrack | null)[] = [null, null, null, null];
  muted = false;
  trouble: '' | 'mic' | 'cam' | 'screen' = '';
  marks = new Marks();
  /** Whether friends may point on this PC's screen. */
  pointing = localStorage.getItem('call.marks') !== '0';
  /** A friend's mark came: the window knows their name and colour. */
  marked: (from: string, m: Mark) => void = () => {};
  private over = false;
  private seen = !document.hidden;
  private look = () => { this.seen = !document.hidden; this.tell(); };

  constructor(readonly me: string, readonly changed: () => void) {
    document.addEventListener('visibilitychange', this.look);
    this.mic();
  }

  shows(): Shows { return { mic: !!this.mine[VOICE] && !this.muted, cam: !!this.mine[CAM], screen: !!this.mine[SCREEN], see: this.seen, marks: this.pointing }; }
  private tell() { this.peers.forEach(p => p.tellShows()); this.changed(); }
  private put(i: number, t: MediaStreamTrack | null) { this.mine[i] = t; this.peers.forEach(p => p.put(i, t)); }

  /** Something pointed at here, for everybody in the call. */
  point(m: Mark) { this.peers.forEach(p => p.say({ pt: m })); }
  allow(on: boolean) { this.pointing = on; localStorage.setItem('call.marks', on ? '1' : '0'); this.tell(); }

  /** Follows who is in the call, and how the way to each of them is. */
  sync(peers: string[], helped: (id: string) => boolean) {
    for (const [id, p] of this.peers) if (!peers.includes(id)) { p.close(); this.peers.delete(id); }
    for (const id of peers) if (!this.peers.has(id)) this.peers.set(id, new Peer(id, this.me, this));
    this.peers.forEach(p => { p.helped = helped(p.id); p.tune(); });
    this.changed();
  }

  heard(from: string, data: Word) { this.peers.get(from)?.heard(data); }

  async mic() {
    const id = devices().mic;
    const how = { echoCancellation: true, noiseSuppression: true, autoGainControl: true, channelCount: 1 };
    const get = (d?: string) => navigator.mediaDevices.getUserMedia({ audio: d ? { ...how, deviceId: { exact: d } } : how });
    try {
      // the chosen one may be unplugged
      const s = await get(id || undefined).catch(e => { if (id) return get(); throw e; });
      const t = s.getAudioTracks()[0];
      if (this.over) { t.stop(); return; }
      this.mine[VOICE]?.stop();
      t.enabled = !this.muted;
      t.onended = () => { if (this.mine[VOICE] === t) { this.put(VOICE, null); this.mic(); } };
      this.put(VOICE, t);
      if (this.trouble === 'mic') this.trouble = '';
    } catch { this.trouble = 'mic'; }
    this.tell();
  }

  mute(on: boolean) {
    this.muted = on;
    const t = this.mine[VOICE];
    if (t) t.enabled = !on; else if (!on) this.mic();
    this.tell();
  }

  async cam(on: boolean) {
    this.mine[CAM]?.stop();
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
      const s = await navigator.mediaDevices.getDisplayMedia({ video: { frameRate: { ideal: 30, max: 30 } }, audio: own ? { restrictOwnAudio: true } as MediaTrackConstraints : false });
      const t = s.getVideoTracks()[0], a = s.getAudioTracks()[0] ?? null;
      if (this.over) { s.getTracks().forEach(t => t.stop()); return; }
      // letters stay sharp when there is not room for everything
      t.contentHint = 'detail';
      t.onended = () => { if (this.mine[SCREEN] === t) this.screen(false); };
      this.put(SCREEN, t); this.put(SOUND, a);
    } catch (e) {
      this.put(SCREEN, null); this.put(SOUND, null);
      // closing the picker is a choice, not a fault
      if (!(e instanceof DOMException && e.name === 'NotAllowedError')) this.trouble = 'screen';
    }
    this.tell();
  }

  end() {
    this.over = true;
    document.removeEventListener('visibilitychange', this.look);
    this.peers.forEach(p => p.close());
    this.peers.clear();
    this.mine.forEach(t => t?.stop());
    this.mine = [null, null, null, null];
  }
}
export const LINE = { VOICE, CAM, SCREEN, SOUND };
