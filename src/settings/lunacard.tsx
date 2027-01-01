// The Luna card and the workshop it is made in: on the Luna page before and after it is paid for, and on one's own profile. What it is and
// how it is drawn: ui/lunacard.ts. The choices are kept like every other look of this PC, so the account's backup has them too.
import { useEffect, useMemo, useRef, useState, type CSSProperties, type PointerEvent, type ReactNode } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useAnim } from '../ui/anim';
import { lang, packs, settings } from '../ui/bridge';
import { silk } from '../ui/ember';
import { Ic } from '../ui/icons';
import { ACCENTS, pref, worn } from '../ui/look';
import { toLuna, type LunaState } from '../ui/luna';
import { CARD, FIGURES, HANDS, LINE_MOST, MARKINGS, METALS, NAME_MOST, SIGN_MOST, number, painter, soundCard, wornCard, type LunaCard, type Metal, type Painter } from '../ui/lunacard';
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
/** The picture on it: the logo, or the companion one has on. */
function useFigure(kind: LunaCard['figure']) {
  const [pic, setPic] = useState<HTMLImageElement | null>(null);
  useEffect(() => {
    let on = true;
    (async () => {
      if (kind === 'moon') return null;
      if (kind === 'logo') return load(markFor(worn(), 256));
      const id = (await settings.get().catch(() => null))?.pet_pack, pet = id ? (await packs.get(id).catch(() => null))?.pet : null;
      const src = pet?.recipe && !figureOf(pet.recipe) ? petPicture(sound(pet.recipe), { mood: 'happy', layers: pet.layers as never }) : (pet?.moods.happy ?? pet?.moods.idle)?.frames[0];
      return src ? load(src) : null;
    })().then(p => { if (on) setPic(p); }, () => { if (on) setPic(null); });
    return () => { on = false; };
  }, [kind]);
  return pic;
}

type Held = { card: LunaCard; who: string; seed: string; days: number; first?: boolean; /** Its time is over. */ over?: boolean; /** Instead of how long it has been: what it says before it is paid for. */ says?: string; /** How full its moon is, 0…1. */ moon?: number; back?: boolean };
/** The card itself. It leans towards the pointer, wherever that is in `.lc-light` around it. */
export function Card({ card, who, seed, days, first, over, says, moon, back = false }: Held) {
  const box = useRef<HTMLDivElement>(null), at = useRef<HTMLCanvasElement>(null), paint = useRef<Painter | null>(null), [bad, setBad] = useState(false);
  const full = useAnim() === 'full', moves = full && !over, picture = useFigure(card.figure), name = card.name || who;
  const side = { days, says: back ? T.unit(days) : says ?? T.for(days), total: T.total(days), first: first ? T.first : '', seed, picture, moon: moon ?? days / 365 };
  const now = useRef({ lean: [-0.22, 0.18] as [number, number], to: [-0.22, 0.18] as [number, number], turn: back ? 1 : 0, id: 0, show: () => {} });
  const n = now.current;
  n.show = () => {
    const t = n.turn, b = t >= 0.5, [x, y] = n.lean;
    // turned over by half it is edge on, and the other side is on it
    if (box.current) box.current.style.transform = `rotateX(${-y * 10}deg) rotateY(${x * 14 + (b ? t - 1 : t) * 180}deg)`;
    paint.current?.draw({ card: { ...card, name }, side: { ...side, back: b, says: b ? T.unit(days) : says ?? T.for(days) }, tilt: n.lean, dim: over ? 1 : 0 });
  };
  useEffect(() => { const p = at.current && painter(at.current, Math.round(Math.min(2, Math.max(1.5, window.devicePixelRatio)) * 430)); paint.current = p; setBad(!p); return () => { paint.current = null; p?.drop(); }; }, []);
  const key = JSON.stringify([card, name, seed, days, first, over, says, moon]);
  useEffect(() => { let on = true; n.show(); document.fonts.load('600 52px "Bricolage Grotesque"').then(() => { if (on) n.show(); }, () => {}); return () => { on = false; }; }, [key, picture]); // eslint-disable-line react-hooks/exhaustive-deps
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
    const step = () => { n.lean = [0, 1].map(i => n.lean[i] + (n.to[i] - n.lean[i]) * 0.11) as [number, number]; n.show(); n.id = Math.abs(n.to[0] - n.lean[0]) + Math.abs(n.to[1] - n.lean[1]) > 0.003 ? requestAnimationFrame(step) : 0; };
    const go = (x: number, y: number) => { n.to = [x, y]; if (!n.id) n.id = requestAnimationFrame(step); };
    const over = (e: globalThis.PointerEvent) => { const r = room.getBoundingClientRect(); go(((e.clientX - r.left) / r.width) * 2 - 1, 1 - ((e.clientY - r.top) / r.height) * 2); }, out = () => go(-0.22, 0.18);
    room.addEventListener('pointermove', over); room.addEventListener('pointerleave', out);
    return () => { room.removeEventListener('pointermove', over); room.removeEventListener('pointerleave', out); cancelAnimationFrame(n.id); n.id = 0; };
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

/** Written by hand: what the pen leaves, thinned to what is seen. */
function Sign({ sign, onSign }: { sign: string; onSign: (s: string) => void }) {
  const at = useRef<SVGSVGElement>(null), [now, setNow] = useState('');
  const spot = (e: PointerEvent) => { const r = at.current!.getBoundingClientRect(), f = (v: number) => Math.min(99, Math.max(0, Math.round(v * 99))); return `${f((e.clientX - r.left) / r.width)},${f((e.clientY - r.top) / r.height)}`; };
  const end = () => { if (!now) return; const all = sign ? `${sign}|${now}` : now; setNow(''); if (now.includes(' ') && all.length <= SIGN_MOST) onSign(all); };
  return (
    <div className="lc-sign"><svg ref={at} viewBox="0 0 99 99" preserveAspectRatio="none" role="img" aria-label={T.sign}
      onPointerDown={e => { e.currentTarget.setPointerCapture(e.pointerId); setNow(spot(e)); }} onPointerMove={e => { if (!now) return; const p = spot(e); if (!now.endsWith(p)) setNow(`${now} ${p}`); }} onPointerUp={end} onPointerCancel={() => setNow('')}>
      {[...sign.split('|'), now].filter(s => s.includes(' ')).map((s, i) => <polyline key={i} points={s} />)}</svg>
      {!sign && !now && <small>{T.signSub}</small>}{sign && <button type="button" className="btn ghost sm" onClick={() => onSign('')}>{T.wipe}</button>}</div>
  );
}

const any = <X,>(of: readonly X[]) => of[Math.floor(Math.random() * of.length)];
/** The workshop. What is not reached yet can be tried on; the profile goes on showing what one may wear. */
export function Workshop({ card, set, days, has, who }: { card: LunaCard; set: (p: Partial<LunaCard>) => void; days: number; has: boolean; who: string }) {
  const metals = Object.keys(METALS) as Metal[], far = days < METALS[card.metal], [pet, setPet] = useState(true);
  useEffect(() => { settings.get().then(s => setPet(!!s?.pet_pack), () => {}); }, []);
  const pick = <K extends 'metal' | 'marking' | 'figure' | 'hand' | 'scene'>(k: K, of: readonly LunaCard[K][], names: Record<LunaCard[K], string>, more?: (v: LunaCard[K]) => ReactNode, first?: (v: LunaCard[K]) => ReactNode) => (
    <div className={'lc-of ' + k} role="radiogroup" aria-label={({ metal: T.metal, marking: T.marking, figure: T.figure, hand: T.hand, scene: T.light })[k]}>
      {of.map(v => <button key={v} type="button" role="radio" aria-checked={card[k] === v} onClick={() => set({ [k]: v })}>{first?.(v)}<span>{names[v]}</span>{more?.(v)}</button>)}
    </div>
  );
  const colour = (k: 'ink' | 'glow', label: string) => (
    <div className="lc-inks" role="group" aria-label={label}>{ACCENTS.map(c => <button key={c} type="button" aria-label={c} aria-pressed={card[k].toLowerCase() === c.toLowerCase()} style={{ background: c }} onClick={() => set({ [k]: c })} />)}
      <label title={label}><Ic n="plus" sw={2.2} size={11} /><input type="color" aria-label={label} value={card[k]} onChange={e => set({ [k]: e.target.value })} /></label></div>
  );
  const slide = (k: 'depth' | 'gloss', label: string) => <label className="lc-slide"><span>{label}</span><input type="range" min={0} max={100} value={Math.round(card[k] * 100)} onChange={e => set({ [k]: +e.target.value / 100 })} /></label>;
  const films = useMemo(() => Object.fromEntries(SCENES.map((s, scene) => { const x = resolve({ base: 'blood', material: 'grain', accent: card.glow, finish: { scene, clear: 0 } }); return [s, x.wash ? silk({ ...x.wash, clear: 0 }, '#120c0d', false) : '#120c0d']; })), [card.glow]);
  const row = (title: string, body: ReactNode, under?: string) => <div className="lc-row"><h4>{title}</h4><div>{body}{under && <p>{under}</p>}</div></div>;
  return (
    <section className="lc-shop" aria-label={T.edit}>
      {row(T.metal, pick('metal', metals, T.metals, v => (METALS[v] > days ? <small><Ic n="lock" sw={2.2} size={9} />{T.at(METALS[v])}</small> : null), v => <i className={'lc-m-' + v} style={{ '--k': card.ink } as CSSProperties} />), has && far ? T.notYet(T.metals[card.metal], T.at(METALS[card.metal]), T.metals[wornCard(card, has, days).metal]) : undefined)}
      {row(T.colour, colour('ink', T.colour))}
      {row(T.marking, <>{pick('marking', MARKINGS, T.markings)}<div className="lc-two">{slide('depth', T.depth)}{slide('gloss', T.gloss)}</div></>, T.own)}
      {row(T.name, <div className="lc-two"><input className="inp" maxLength={NAME_MOST} value={card.name} placeholder={who || T.namePh} aria-label={T.name} onChange={e => set({ name: e.target.value })} /><input className="inp" maxLength={LINE_MOST} value={card.line} placeholder={T.linePh} aria-label={T.line} onChange={e => set({ line: e.target.value })} /></div>)}
      {row(T.hand, pick('hand', HANDS, T.hands))}
      {row(T.figure, pick('figure', FIGURES, T.figures), card.figure === 'pet' && !pet ? T.noPet : undefined)}
      {row(T.sign, <Sign sign={card.sign} onSign={sign => set({ sign })} />)}
      {row(T.light, <>{pick('scene', SCENES, T.scenes, undefined, v => <i style={{ background: films[v] }} />)}{colour('glow', T.lightColour)}</>)}
      <button type="button" className="btn ghost sm lc-any" onClick={() => set({ metal: any(metals.filter(m => METALS[m] <= days)), ink: any(ACCENTS), glow: any(ACCENTS), marking: any(MARKINGS), scene: any(SCENES), depth: 0.3 + Math.random() * 0.6, gloss: 0.3 + Math.random() * 0.6 })}><Ic n="star" sw={1.8} size={14} />{T.surprise}</button>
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
      <Light card={held.card} over={over}><Card {...held} back={back} /><CardActs held={held} back={back} setBack={setBack} shop={shop} setShop={s.has ? setShop : undefined} /></Light>
      {!s.has && <p>{over ? T.ended : T.plain} <button type="button" className="link" onClick={toLuna}>{T.more}</button></p>}
      {shop && s.has && <Workshop card={card} set={set} days={days} has who={who} />}
    </section>
  );
}
