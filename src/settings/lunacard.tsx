// The Luna card and the workshop it is made in: on the Luna page before and after it is paid for, and on one's own profile. What it is and
// how it is drawn: ui/lunacard.ts. The choices are kept like every other look of this PC, so the account's backup has them too.
import { useEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent, type ReactNode } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useAnim } from '../ui/anim';
import { lang, packs, settings } from '../ui/bridge';
import { silk } from '../ui/ember';
import { Ic } from '../ui/icons';
import { ACCENTS, pref, worn } from '../ui/look';
import { toLuna, type LunaState } from '../ui/luna';
import { CARD, DROPS_MOST, EDGES, H, HANDS, LINE_MOST, MARKINGS, METALS, NAME_MOST, SIGNS, SIGN_MOST, STONES, THINGS_MOST, W, isStone, number, painter, soundCard, thingPicture, wornCard, type Fall, type Kind, type LunaCard, type Metal, type Painter, type Spot, type Thing } from '../ui/lunacard';
import { markFor } from '../ui/mark';
import { SCENES, cssVars, resolve } from '../ui/material';
import { petPicture, sound } from '../pet/made';
import { figureOf } from '../pet/body/figure';
import { TEXT } from '../i18n/settings/lunacard';
import { CardBox } from './sharecard';
import './lunacard.css';

const L = lang(), T = TEXT[L];
const KEY = 'lunacard';
const read = () => { try { return soundCard(JSON.parse(pref.get(KEY, 'null'))); } catch { return CARD; } };
/** One's own card, the same one wherever it is shown in this window. */
export function useCard(): [LunaCard, (p: Partial<LunaCard>) => void] {
  const [c, setC] = useState(read);
  useEffect(() => { const f = () => setC(read()); window.addEventListener('luna-card', f); return () => window.removeEventListener('luna-card', f); }, []);
  return [c, p => { pref.set(KEY, JSON.stringify(soundCard({ ...read(), ...p }))); window.dispatchEvent(new Event('luna-card')); }];
}
/** What is known of whose card it is. */
export function useMine() {
  const [s, setS] = useState<LunaState | null>(null), [who, setWho] = useState('');
  useEffect(() => {
    invoke<LunaState>('luna_state').then(setS, () => {});
    invoke<{ name?: string; signedIn?: boolean } | null>('cloud_status').then(a => setWho(a?.signedIn && a.name ? a.name.split(' ')[0] : ''), () => {});
  }, []);
  return { s, who };
}

const load = (src: string) => new Promise<HTMLImageElement | null>(yes => { const i = new Image(); i.onload = () => yes(i); i.onerror = () => yes(null); i.src = src; });
const LOGO = () => markFor(worn(), 256);
/** The pictures on it: the logo, and the companion one has on. */
function usePictures(things: Thing[]) {
  const logo = things.some(t => t.kind === 'logo'), pet = things.some(t => t.kind === 'pet'), [pics, setPics] = useState<{ logo?: HTMLImageElement | null; pet?: HTMLImageElement | null }>({});
  useEffect(() => { let on = true; if (logo) load(LOGO()).then(p => { if (on) setPics(x => ({ ...x, logo: p })); }); return () => { on = false; }; }, [logo]);
  useEffect(() => {
    let on = true;
    if (pet) (async () => {
      const id = (await settings.get().catch(() => null))?.pet_pack, pet = id ? (await packs.get(id).catch(() => null))?.pet : null;
      const src = pet?.recipe && !figureOf(pet.recipe) ? petPicture(sound(pet.recipe), { mood: 'happy', layers: pet.layers as never }) : (pet?.moods.happy ?? pet?.moods.idle)?.frames[0];
      return src ? load(src) : null;
    })().then(p => { if (on) setPics(x => ({ ...x, pet: p })); }, () => {});
    return () => { on = false; };
  }, [pet]);
  return pics;
}

/** Something that falls onto the card now: the same one only once. */
type Fx = Omit<Fall, 'k'> & { n: number };
type Held = { card: LunaCard; who: string; seed: string; days: number; first?: boolean; /** Its time is over. */ over?: boolean; /** Instead of how long it has been: what it says before it is paid for. */ says?: string; /** How full its moon is, 0…1. */ moon?: number; back?: boolean; /** On the bench: it lies still under the hand, and only its light moves. */ flat?: boolean; fx?: Fx | null; quick?: boolean };
/** The card itself. It leans towards the pointer, wherever that is in `.lc-light` around it. */
export function Card({ card, who, seed, days, first, over, says, moon, back = false, flat, fx, quick }: Held) {
  const box = useRef<HTMLDivElement>(null), at = useRef<HTMLCanvasElement>(null), paint = useRef<Painter | null>(null), [bad, setBad] = useState(false);
  const full = useAnim() === 'full', moves = full && !over, pictures = usePictures(card.things), name = card.name || who;
  const side = { days, says: back ? T.unit(days) : says ?? T.for(days), total: T.total(days), first: first ? T.first : '', seed, pictures, moon: moon ?? days / 365 };
  const now = useRef({ lean: [-0.22, 0.18] as [number, number], to: [-0.22, 0.18] as [number, number], turn: back ? 1 : 0, id: 0, fall: null as Fall | null, show: () => {} });
  const n = now.current;
  n.show = () => {
    const t = n.turn, b = t >= 0.5, [x, y] = flat ? [0, 0] : n.lean;
    // turned over by half it is edge on, and the other side is on it
    if (box.current) box.current.style.transform = `rotateX(${-y * 10}deg) rotateY(${x * 14 + (b ? t - 1 : t) * 180}deg)`;
    paint.current?.draw({ card: { ...card, name }, side: { ...side, back: b, says: b ? T.unit(days) : says ?? T.for(days) }, tilt: n.lean, dim: over ? 1 : 0, fall: n.fall, quick });
  };
  useEffect(() => { const p = at.current && painter(at.current, Math.round(Math.min(2, Math.max(1.5, window.devicePixelRatio)) * (flat ? 560 : 430))); paint.current = p; setBad(!p); return () => { paint.current = null; p?.drop(); }; }, []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (!fx || !full) return;
    const t0 = performance.now(), { n: _, ...fall } = fx; let id = 0;
    const step = (t: number) => { const k = Math.min(1, Math.max(0, (t - t0) / (fx.dye ? 620 : 1150))); n.fall = k < 1 ? { ...fall, k: 1 - (1 - k) ** 2.2 } : null; n.show(); if (k < 1) id = requestAnimationFrame(step); };
    step(t0); id = requestAnimationFrame(step);
    return () => { cancelAnimationFrame(id); n.fall = null; };
  }, [fx?.n]); // eslint-disable-line react-hooks/exhaustive-deps
  const key = JSON.stringify([card, name, seed, days, first, over, says, moon, quick]);
  useEffect(() => { let on = true; n.show(); document.fonts.load('600 52px "Bricolage Grotesque"').then(() => { if (on) n.show(); }, () => {}); return () => { on = false; }; }, [key, pictures]); // eslint-disable-line react-hooks/exhaustive-deps
  // over to its other side
  useEffect(() => {
    const goal = back ? 1 : 0, from = n.turn, t0 = performance.now(); let id = 0;
    if (from === goal) return;
    if (!full) { n.turn = goal; return n.show(); }
    const step = (t: number) => { const k = Math.min(1, (t - t0) / 720), e = k < 0.5 ? 4 * k * k * k : 1 - (2 - 2 * k) ** 3 / 2; n.turn = from + (goal - from) * e; n.show(); if (k < 1) id = requestAnimationFrame(step); };
    id = requestAnimationFrame(step);
    return () => cancelAnimationFrame(id);
  }, [back, full, n]);
  useEffect(() => {
    const room = box.current?.closest<HTMLElement>('.lc-light');
    if (!room || !moves) return;
    // where drawing takes long (no graphics card), the card lies still: the lean is only an ornament
    let was = 0, took = 0, drawn = 0;
    const step = (t: number) => {
      if (was) { took += Math.min(150, t - was); drawn++; } was = t;
      if (drawn === 10) { if (took > 450) { n.id = 0; stop(); return; } took = drawn = 0; }
      n.lean = [0, 1].map(i => n.lean[i] + (n.to[i] - n.lean[i]) * 0.11) as [number, number]; n.show(); n.id = Math.abs(n.to[0] - n.lean[0]) + Math.abs(n.to[1] - n.lean[1]) > 0.003 ? requestAnimationFrame(step) : 0;
      if (!n.id) was = 0;
    };
    const go = (x: number, y: number) => { n.to = [x, y]; if (!n.id) n.id = requestAnimationFrame(step); };
    const over = (e: globalThis.PointerEvent) => { const r = room.getBoundingClientRect(); go(((e.clientX - r.left) / r.width) * 2 - 1, 1 - ((e.clientY - r.top) / r.height) * 2); }, out = () => go(-0.22, 0.18);
    room.addEventListener('pointermove', over); room.addEventListener('pointerleave', out);
    const stop = () => { room.removeEventListener('pointermove', over); room.removeEventListener('pointerleave', out); cancelAnimationFrame(n.id); n.id = 0; };
    return stop;
  }, [moves, n]);
  const told = [T.card, name, first && T.first, says ?? T.for(days), card.line].filter(Boolean).join(', ');
  return <div className={'lnc' + (over ? ' over' : '')}><div ref={box} className="lc-body" role="img" aria-label={told}><canvas ref={at} />{bad && <p className="lc-plain"><b>{name || 'Luna'}</b><span>{says ?? T.for(days)}</span></p>}</div></div>;
}

/** The light a card lies in: one of grain's own, in the colour chosen for it. */
export function Light({ card, over, className = '', children }: { card: Pick<LunaCard, 'scene' | 'glow'>; over?: boolean; className?: string; children: ReactNode }) {
  const style = useMemo(() => {
    const x = resolve({ base: 'blood', material: 'grain', accent: card.glow, finish: { scene: SCENES.indexOf(card.scene), clear: 0 } });
    return { '--lc-film': x.wash ? silk({ ...x.wash, clear: 0, at: [0.66, 0.04], reach: 1.15 }, '#120c0d', false) || '#120c0d' : '#120c0d', '--lc-specks': cssVars(x)['--specks'] } as CSSProperties;
  }, [card.glow, card.scene]);
  return <div className={`lc-light ${over ? 'over ' : ''}${className}`} style={style}>{children}</div>;
}

/* ── the bench: the card lies on it, and is made by hand ── */
const any = <X,>(of: readonly X[]) => of[Math.floor(Math.random() * of.length)];
const round = (v: number) => Math.round(Math.min(1, Math.max(0, v)) * 1000) / 1000;
const TOOLS = ['metal', 'dye', 'marking', 'rub', 'things', 'words', 'sign', 'light'] as const;
type Tool = (typeof TOOLS)[number];
const ICONS: Record<Tool, string> = { metal: 'cup', dye: 'drop', marking: 'hash', rub: 'sparkle', things: 'crown', words: 'type', sign: 'pen', light: 'bulb' };
const RUBS = { shine: ['gloss', 1], matte: ['gloss', -1], deep: ['depth', 1], fill: ['depth', -1] } as const;
const FONT = { round: '"Bricolage Grotesque"', plain: '"Segoe UI Variable Display","Segoe UI"', mono: '"Cascadia Mono",Consolas', serif: '"Sitka Display",Georgia', script: '"Segoe Script","Ink Free"', wide: 'Bahnschrift' };
/** What lies in the tray: it is pulled onto the card (or into the light), or pressed, which puts it in the middle. */
type Chip = { id: string; name: string; note?: string; look: ReactNode; /** Where it fell on the card; null: beside it. */ put: (at: Spot | null) => void; /** It may fall beside the card too. */ beside?: boolean };

/** How every metal and marking looks on a card of this colour, drawn the way the card is. */
function useSamples(ink: string, seed: string) {
  const [pics, setPics] = useState<Record<string, string>>({});
  useEffect(() => {
    const id = window.setTimeout(() => {
      const e = document.createElement('canvas'), p = painter(e, 190); if (!p) return;
      const side = { days: 0, says: '', total: '', first: '', seed, back: false, moon: 0, bare: true }, out: Record<string, string> = {}, take = (k: string, c: Partial<LunaCard>, plan = false) => { p.draw({ card: { ...CARD, ink, marking: 'none', things: [], ...c }, side, tilt: [-0.22, 0.18], dim: 0, plan }); out[k] = e.toDataURL(); };
      for (const m of Object.keys(METALS) as Metal[]) take(m, { metal: m });
      for (const m of MARKINGS) take('~' + m, { marking: m, spot: [0.5, 0.5], scale: 0.85 }, true);
      p.drop(); setPics(out);
    }, 60);
    return () => window.clearTimeout(id);
  }, [ink, seed]);
  return pics;
}

export function Bench({ held, set, has, back }: { held: Held; set: (p: Partial<LunaCard>) => void; has: boolean; back: boolean }) {
  const { card, days } = held, [tool, setTool] = useState<Tool>('metal'), [draft, setDraft] = useState<LunaCard | null>(null), [hold, setHold] = useState<{ chip: Chip; x: number; y: number; over: 'card' | 'light' | '' } | null>(null);
  const [at, setAt] = useState(-1), [fx, setFx] = useState<Fx | null>(null), [pulse, setPulse] = useState<{ n: number; x: number; y: number } | null>(null), [tried, setTried] = useState<ReadonlySet<Tool>>(new Set()), [rub, setRub] = useState<keyof typeof RUBS>('shine'), [said, setSaid] = useState(''), [pet, setPet] = useState(true);
  const root = useRef<HTMLElement>(null), field = useRef<HTMLDivElement>(null), past = useRef<LunaCard[]>([]), last = useRef<Partial<Record<Tool, Chip>>>({}), pulled = useRef(false), n = useRef(0);
  const shown = draft ?? card, samples = useSamples(card.ink, held.seed), thing = tool === 'things' ? shown.things[at] : undefined;
  useEffect(() => { settings.get().then(s => setPet(!!s?.pet_pack), () => {}); }, []);
  const films = useMemo(() => Object.fromEntries(SCENES.map((s, scene) => { const x = resolve({ base: 'blood', material: 'grain', accent: card.glow, finish: { scene, clear: 0 } }); return [s, x.wash ? silk({ ...x.wash, clear: 0 }, '#120c0d', false) : '#120c0d']; })), [card.glow]);

  const change = (p: Partial<LunaCard>, by: Tool | null = tool) => { past.current = [...past.current.slice(-60), card]; set(p); setSaid(''); if (by && !tried.has(by)) setTried(new Set([...tried, by])); };
  const undo = () => { const was = past.current.pop(); if (was) { set({ ...was, name: card.name, line: card.line }); setFx(null); setAt(-1); } };
  const fall = (to: Spot, dye = false) => { setFx({ n: ++n.current, from: { metal: card.metal, ink: card.ink }, at: to, dye }); setPulse({ n: n.current, x: to[0], y: to[1] }); };
  const near = (p: Spot, only?: (t: Thing) => boolean) => shown.things.reduce((had, t, i) => ((!only || only(t)) && Math.hypot((t.x - p[0]) * W, (t.y - p[1]) * H) < Math.max(14, t.size) + 5 ? i : had), -1);
  /** A colour that falls: on a stone it is the stone's, on the card it spreads from there, beside the card it is the light's. */
  const dye = (c: string) => (to: Spot | null) => {
    if (!to) return change({ glow: c });
    const i = near(to, t => isStone(t.kind));
    if (i >= 0) { setPulse({ n: ++n.current, x: to[0], y: to[1] }); return change({ things: card.things.map((t, k) => (k === i ? { ...t, ink: c } : t)) }); }
    if (!tried.has('dye') && !card.drops.length) { fall(to); return change({ ink: c }); }
    fall(to, true); change({ drops: [...card.drops, [...to, c] as [number, number, string]].slice(-DROPS_MOST) });
  };
  const add = (kind: Kind) => (to: Spot | null) => {
    if (!to) return;
    if (card.things.length >= THINGS_MOST) return setSaid(T.full(THINGS_MOST));
    setPulse({ n: ++n.current, x: to[0], y: to[1] }); setAt(card.things.length);
    change({ things: [...card.things, { kind, x: to[0], y: to[1], size: kind === 'pet' ? 46 : kind === 'logo' ? 34 : isStone(kind) ? 20 : 25, turn: 0, ink: '' }] });
    if (kind === 'pet' && !pet) setSaid(T.noPet);
  };
  const pic = (src?: string) => <i className="pic" style={src ? { backgroundImage: `url(${src})` } : undefined} />, blob = (c: string) => <i className="blob" style={{ '--k': c } as CSSProperties} />;
  const marks: Record<'moon' | Kind, ReactNode> = Object.fromEntries([...SIGNS, ...(Object.keys(STONES) as Kind[])].map(k => [k, k === 'pet' ? <Ic n="smile" sw={1.7} size={26} /> : <img src={k === 'logo' ? LOGO() : thingPicture(k)} alt="" draggable={false} />])) as never;
  const trays: Record<Exclude<Tool, 'sign'>, Chip[]> = {
    metal: (Object.keys(METALS) as Metal[]).sort((a, b) => METALS[a] - METALS[b]).map(m => ({ id: m, name: T.metals[m], note: METALS[m] > days ? T.at(METALS[m]) : undefined, look: pic(samples[m]), put: to => { if (to) { fall(to); change({ metal: m }); } } })),
    dye: [...ACCENTS.map(c => ({ id: c, name: T.dyes[ACCENTS.indexOf(c)], look: blob(c), beside: true, put: dye(c) })), { id: 'water', name: T.water, look: <i className="blob water" />, put: to => to && change({ drops: [] }) }],
    marking: MARKINGS.map(m => ({ id: m, name: T.markings[m], look: pic(samples['~' + m]), put: to => { if (to) { setPulse({ n: ++n.current, x: to[0], y: to[1] }); change({ marking: m, spot: to }); } } })),
    rub: (Object.keys(RUBS) as (keyof typeof RUBS)[]).map(k => ({ id: k, name: T.rubs[k], look: <i className={'rub ' + k} />, put: () => setRub(k) })),
    things: [...([...SIGNS, ...Object.keys(STONES)] as Kind[]).map(k => ({ id: k, name: T.signs[k], look: marks[k], put: add(k) })), ...EDGES.map(e => ({ id: 'edge-' + e, name: T.edges[e], look: <i className={'edge ' + e} />, put: (to: Spot | null) => to && change({ edge: e }) }))],
    words: HANDS.map(h => ({ id: h, name: T.hands[h], look: <i className="letters" style={{ fontFamily: FONT[h] }}>Aa</i>, put: to => to && change({ hand: h }) })),
    light: SCENES.map(s => ({ id: s, name: T.scenes[s], look: <i className="lamp" style={{ background: films[s] }} />, beside: true, put: () => change({ scene: s }) })),
  };
  const on: Record<string, boolean> = { [tool === 'metal' ? card.metal : tool === 'marking' ? card.marking : tool === 'rub' ? rub : tool === 'words' ? card.hand : tool === 'light' ? card.scene : 'edge-' + card.edge]: true };

  /* pulled out of the tray */
  const where = (e: PointerEvent): { spot: Spot; over: 'card' | 'light' | '' } => {
    const c = field.current!.getBoundingClientRect(), l = root.current!.closest('.lc-light')!.getBoundingClientRect(), tray = root.current!.querySelector('.lc-tray')!.getBoundingClientRect(), inside = (r: DOMRect) => e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom;
    return { spot: [round((e.clientX - c.left) / c.width), round((e.clientY - c.top) / c.height)], over: inside(c) ? 'card' : inside(l) && !inside(tray) ? 'light' : '' };
  };
  const grab = (chip: Chip) => ({
    onPointerDown: (e: PointerEvent) => { if (e.button) return; e.currentTarget.setPointerCapture(e.pointerId); pulled.current = false; const x = e.clientX, y = e.clientY, el = e.currentTarget as HTMLElement; el.dataset.from = `${x},${y}`; },
    onPointerMove: (e: PointerEvent) => {
      const el = e.currentTarget as HTMLElement, from = el.dataset.from?.split(',').map(Number); if (!from || back) return;
      if (!pulled.current && Math.hypot(e.clientX - from[0], e.clientY - from[1]) < 6) return;
      pulled.current = true; const r = root.current!.getBoundingClientRect(), w = where(e);
      setHold({ chip, x: e.clientX - r.left, y: e.clientY - r.top, over: w.over === 'light' && !chip.beside ? '' : w.over });
      // (a cloth is rubbed with while it is held)
      if (tool === 'rub' && w.over === 'card') { setRub(chip.id as keyof typeof RUBS); rubbed(chip.id as keyof typeof RUBS, Math.hypot(e.movementX, e.movementY)); }
    },
    onPointerUp: (e: PointerEvent) => { const el = e.currentTarget as HTMLElement, held = el.dataset.from; delete el.dataset.from; if (!held || !pulled.current) return; const w = where(e); setHold(null); last.current[tool] = chip; if (tool === 'rub') return settle(); if (w.over === 'card') chip.put(w.spot); else if (w.over === 'light' && chip.beside) chip.put(null); },
    onPointerCancel: (e: PointerEvent) => { delete (e.currentTarget as HTMLElement).dataset.from; setHold(null); setDraft(null); },
    onClick: () => { if (pulled.current) { pulled.current = false; return; } if (back) return; last.current[tool] = chip; chip.put(tool === 'things' ? [round(0.3 + Math.random() * 0.4), round(0.35 + Math.random() * 0.3)] : [0.5, 0.5]); },
  });

  /* done on the card itself */
  const live = useRef<LunaCard | null>(null), show = (c: LunaCard) => { live.current = c; setDraft(c); };
  const settle = () => { const c = live.current; live.current = null; setDraft(null); if (c) change(c); };
  const rubbed = (k: keyof typeof RUBS, px: number) => { const c = live.current ?? card, [what, way] = RUBS[k]; show({ ...c, [what]: round(c[what] + (way * px) / 1500) }); };
  const press = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button || back) return;
    const el = e.currentTarget, spot = (e: { clientX: number; clientY: number }): Spot => { const r = el.getBoundingClientRect(); return [(e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height]; }, a = spot(e), fix = (p: Spot): Spot => [round(p[0]), round(p[1])];
    el.setPointerCapture(e.pointerId);
    let move: (p: Spot, e: globalThis.PointerEvent) => void = () => {}, end = settle;
    if (tool === 'marking') { if (card.marking === 'none') show({ ...card, marking: 'rings', spot: fix(a) }); else show({ ...card, spot: fix(a) }); move = p => { const x = (p[0] - a[0]) * W, y = (a[1] - p[1]) * H, d = Math.hypot(x, y); if (d > 8) show({ ...live.current!, scale: round(0.1 + d / 260), turn: Math.round(Math.atan2(y, x) * 100) / 100 }); }; }
    else if (tool === 'rub') move = (_, e) => rubbed(rub, Math.hypot(e.movementX, e.movementY));
    else if (tool === 'words') { const o = card.nameAt; move = p => show({ ...card, nameAt: [round(Math.min(0.72, o[0] + p[0] - a[0])), round(Math.max(0.17, Math.min(0.9, o[1] + p[1] - a[1])))] }); }
    else if (tool === 'things') {
      const i = near(a), t = card.things[i]; setAt(i); if (!t) end = () => {};
      else { let out = false; move = p => { const x = t.x + p[0] - a[0], y = t.y + p[1] - a[1]; out = x < -0.03 || x > 1.03 || y < -0.05 || y > 1.05; root.current!.classList.toggle('out', out); show({ ...card, things: card.things.map((q, k) => (k === i ? { ...t, x: round(x), y: round(y) } : q)) }); };
        end = () => { root.current?.classList.remove('out'); if (out) { live.current = { ...card, things: card.things.filter((_, k) => k !== i) }; setAt(-1); } settle(); }; }
    } else if (tool === 'sign') {
      const u = (p: Spot) => `${Math.round(round(p[0]) * 999)},${Math.round(round(p[1]) * 999)}`; let stroke = u(a), was = a;
      move = p => { if (Math.hypot((p[0] - was[0]) * W, (p[1] - was[1]) * H) < 2.2) return; was = p; const all = `${card.sign ? card.sign + '|' : ''}${stroke} ${u(p)}`; if (all.length > SIGN_MOST) return setSaid(T.inkOut); stroke += ' ' + u(p); show({ ...card, sign: all }); };
    } else { const chip = last.current[tool]; end = () => chip?.put(fix(a)); }
    const go = (e: globalThis.PointerEvent) => move(spot(e), e), stop = () => { el.removeEventListener('pointermove', go); el.removeEventListener('lostpointercapture', stop); end(); };
    el.addEventListener('pointermove', go); el.addEventListener('lostpointercapture', stop);
  };
  /** The one in hand made larger and turned, by the knob at its ring. */
  const wring = (e: PointerEvent<HTMLButtonElement>) => {
    e.stopPropagation(); const el = e.currentTarget, t = card.things[at], r = field.current!.getBoundingClientRect(); if (!t) return;
    const pole = (e: { clientX: number; clientY: number }) => { const x = ((e.clientX - r.left) / r.width - t.x) * W, y = ((e.clientY - r.top) / r.height - t.y) * H; return [Math.hypot(x, y), Math.atan2(y, x)]; }, [d0, a0] = pole(e);
    el.setPointerCapture(e.pointerId);
    const go = (e: globalThis.PointerEvent) => { const [d, a] = pole(e), turn = t.turn + a - a0; show({ ...card, things: card.things.map((q, k) => (k === at ? { ...t, size: Math.round(Math.min(80, Math.max(8, (t.size * d) / d0))), turn: Math.round(Math.atan2(Math.sin(turn), Math.cos(turn)) * 100) / 100 } : q)) }); };
    const stop = () => { el.removeEventListener('pointermove', go); el.removeEventListener('lostpointercapture', stop); settle(); };
    el.addEventListener('pointermove', go); el.addEventListener('lostpointercapture', stop);
  };
  const keys = (e: KeyboardEvent) => {
    if (e.ctrlKey && e.key.toLowerCase() === 'z' && !(e.target instanceof HTMLInputElement)) { e.preventDefault(); return undo(); }
    if (e.target !== field.current || back) return;
    const way = { ArrowLeft: [-0.02, 0], ArrowRight: [0.02, 0], ArrowUp: [0, -0.03], ArrowDown: [0, 0.03] }[e.key], grow = { '+': 1, '-': -1 }[e.key] ?? 0, turn = { ',': -1, '.': 1 }[e.key] ?? 0, t = card.things[at];
    if (tool === 'things' && (e.key === 'PageDown' || e.key === 'PageUp')) { e.preventDefault(); const l = card.things.length; return setAt(l ? (at + (e.key === 'PageDown' ? 1 : -1) + l) % l : -1); }
    if (tool === 'things' && t && e.key === 'Delete') { setAt(-1); return change({ things: card.things.filter((_, k) => k !== at) }); }
    if (!way && !grow && !turn) return;
    e.preventDefault(); const go = (s: Spot): Spot => [round(s[0] + (way?.[0] ?? 0)), round(s[1] + (way?.[1] ?? 0))];
    if (tool === 'things' && t) { const [x, y] = go([t.x, t.y]); change({ things: card.things.map((q, k) => (k === at ? { ...t, x, y, size: Math.min(80, Math.max(8, t.size + 3 * grow)), turn: t.turn + turn * 0.15 > 6 || t.turn + turn * 0.15 < -6 ? 0 : t.turn + turn * 0.15 } : q)) }); }
    else if (tool === 'marking') change({ spot: go(card.spot ?? [0.5, 0.5]), scale: round(card.scale + grow * 0.05), turn: Math.abs(card.turn + turn * 0.15) > 6 ? 0 : card.turn + turn * 0.15 });
    else if (tool === 'words') change({ nameAt: go(card.nameAt) });
    else if (tool === 'rub' && grow) { const [what, side] = RUBS[rub]; change({ [what]: round(card[what] + side * grow * 0.1) }); }
  };
  const surprise = () => {
    const metal = any((Object.keys(METALS) as Metal[]).filter(m => METALS[m] <= days)), at_ = (): Spot => [round(Math.random()), round(Math.random())];
    fall(at_()); setAt(-1);
    change({ metal, ink: any(ACCENTS), drops: Math.random() < 0.5 ? [[...at_(), any(ACCENTS)]] : [], glow: any(ACCENTS), marking: any(MARKINGS), spot: at_(), scale: round(0.3 + Math.random() * 0.5), turn: Math.round(Math.random() * 600) / 100, scene: any(SCENES), edge: any(EDGES), depth: round(0.3 + Math.random() * 0.6), gloss: round(0.4 + Math.random() * 0.6) }, null);
  };
  const far = days < METALS[card.metal], k = tried.size / TOOLS.length, whole = tried.size === TOOLS.length;
  const chip = (c: Chip) => <button key={c.id} type="button" className="lc-chip" aria-pressed={on[c.id] ? true : undefined} title={c.name} aria-label={c.note ? `${c.name}, ${c.note}` : c.name} {...grab(c)}>{c.look}<span>{c.name}</span>{c.note && <small><Ic n="lock" sw={2.2} size={9} />{c.note}</small>}</button>;
  return (
    <section ref={root} className={`lc-bench ${tool}${hold ? ' held ' + (hold.over || 'off') : ''}`} aria-label={T.edit} onKeyDown={keys}>
      <div className="lc-field" ref={field} tabIndex={0} role="group" aria-label={T.onCard} onPointerDown={press}>
        <Card {...held} card={shown} back={back} flat fx={fx} quick={!!draft} />
        {pulse && <i key={pulse.n} className="lc-pulse" style={{ left: pulse.x * 100 + '%', top: pulse.y * 100 + '%' }} />}
        {thing && !back && <div className="lc-ring" style={{ left: thing.x * 100 + '%', top: thing.y * 100 + '%', width: ((thing.size * 2 + 14) / W) * 100 + '%', rotate: thing.turn + 'rad' }}><button type="button" tabIndex={-1} aria-hidden="true" onPointerDown={wring}><Ic n="refresh" sw={2.2} size={10} /></button></div>}
      </div>
      <p className="lc-hint" role="status">{said || (tool === 'metal' && has && far ? T.notYet(T.metals[card.metal], T.at(METALS[card.metal]), T.metals[wornCard(card, has, days).metal]) : whole ? T.whole : T.hints[tool])}</p>
      <div className="lc-tray" role="group" aria-label={T.tools[tool]} key={tool}>
        {tool === 'sign' ? <button type="button" className="lc-chip" disabled={!card.sign} onClick={() => change({ sign: card.sign.split('|').slice(0, -1).join('|') })}><Ic n="undo" sw={1.8} size={22} /><span>{T.wipe}</span></button> : trays[tool].map(chip)}
        {tool === 'dye' && <label className="lc-chip" title={T.mix}>{blob(card.ink)}<Ic n="plus" sw={2.4} size={12} /><span>{T.mix}</span><input type="color" aria-label={T.mix} value={card.ink} onChange={e => { const c = e.target.value, chip: Chip = { id: c, name: c, look: blob(c), beside: true, put: dye(c) }; last.current.dye = chip; set({ ink: c }); }} /></label>}
        {tool === 'words' && <div className="lc-write"><input className="inp" maxLength={NAME_MOST} value={card.name} placeholder={held.who || T.namePh} aria-label={T.name} onChange={e => set({ name: e.target.value })} /><input className="inp" maxLength={LINE_MOST} value={card.line} placeholder={T.linePh} aria-label={T.line} onChange={e => set({ line: e.target.value })} /></div>}
      </div>
      <div className="lc-tools">
        <svg className="lc-phase" viewBox="-12 -12 24 24" role="img" aria-label={T.tried(tried.size, TOOLS.length)}><circle r="10" /><path d={`M0-10A10 10 0 0 1 0 10A${Math.abs(1 - 2 * k) * 10} 10 0 0 ${k > 0.5 ? 1 : 0} 0-10`} style={{ opacity: k ? 1 : 0 }} /></svg>
        <div role="tablist" aria-label={T.edit}>{TOOLS.map(x => <button key={x} type="button" role="tab" title={T.tools[x]} aria-label={T.tools[x]} aria-selected={x === tool} className={tried.has(x) ? 'done' : ''} onClick={() => { setTool(x); setSaid(''); setAt(-1); }}><Ic n={ICONS[x]} sw={1.8} size={18} /><span>{T.tools[x]}</span></button>)}</div>
        <button type="button" title={T.undo} aria-label={T.undo} onClick={undo}><Ic n="undo" sw={1.9} size={16} /></button><button type="button" title={T.surprise} aria-label={T.surprise} onClick={surprise}><Ic n="star" sw={1.9} size={16} /></button>
      </div>
      {hold && <i className="lc-held" aria-hidden="true" style={{ left: hold.x, top: hold.y }}>{hold.chip.look}</i>}
    </section>
  );
}

/** What can be done with a card: turn it over, keep it as a picture, and design it. */
export function CardActs({ held, back, setBack, shop, setShop }: { held: Held; back: boolean; setBack: (b: boolean) => void; shop?: boolean; setShop?: (b: boolean) => void }) {
  const [pic, setPic] = useState(false), [said, setSaid] = useState('');
  return <div className="lc-acts">
    {setShop && <button type="button" aria-expanded={shop} onClick={() => setShop(!shop)}><Ic n="palette" sw={1.9} size={14} />{shop ? T.close : T.edit}</button>}
    <button type="button" aria-pressed={back} onClick={() => setBack(!back)}><Ic n="refresh" sw={1.9} size={14} />{back ? T.back : T.turn}</button>
    <button type="button" onClick={() => setPic(true)}><Ic n="image" sw={1.9} size={14} />{T.save}</button>
    {said && <span role="status">{said}</span>}
    {pic && <CardBox title={T.pic} sub={T.picSub} code="" name={`Luna ${number(held.seed)}`} onClose={() => setPic(false)} flash={t => { setSaid(t); window.setTimeout(() => setSaid(''), 3500); }} pic={<Light card={held.card} over={held.over} className="lc-pic"><Card {...held} back={back} /></Light>} />}
  </div>;
}

/** On one's own profile: the card one may wear, and how long it has been. */
export function ProfileCard({ who }: { who: string }) {
  const { s } = useMine(), [card, set] = useCard(), [back, setBack] = useState(false), [shop, setShop] = useState(false);
  if (!s) return null;
  const days = s.days ?? 0, over = !s.has && days > 0, held: Held = { card: shop && s.has ? card : wornCard(card, s.has, days), who, seed: s.card ?? '', days, first: s.first, over, says: s.has || over ? undefined : T.new };
  return (
    <section className="lc-mine" aria-label={T.yours}>
      <Light card={held.card} over={over}>{shop && s.has ? <Bench held={held} set={set} has back={back} /> : <Card {...held} back={back} />}<CardActs held={held} back={back} setBack={setBack} shop={shop} setShop={s.has ? setShop : undefined} /></Light>
      {!s.has && <p>{over ? T.ended : T.plain} <button type="button" className="link" onClick={toLuna}>{T.more}</button></p>}
    </section>
  );
}
