// A pet from a pack, drawn in place of the Moon Pet on the taskbar and in the notch.

import { Suspense, lazy, useEffect, useMemo, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on, packs, settings, type PetPack } from '../ui/bridge';
import type { Mood } from './face';
import { drawPet, petPicture, sound, type Trick } from './made';
import type { Layers } from './sketch';
import { figureOf, type Figure } from './body/figure';

const LiveFigure = lazy(() => import('./body/live').then(m => ({ default: m.LiveFigure })));
import { useAnim } from '../ui/anim';
import { useLuna } from '../ui/luna';

/** Where a pack without a drawing for a mood borrows one; everything ends at idle. */
const NEAR: Record<Mood, Mood[]> = {
  idle: [], walk: [], look: [], sleep: [], happy: [],
  sit: ['idle'], hop: ['happy'], yawn: ['sleep'], drag: ['dizzy', 'happy'], dizzy: ['drag'],
  think: ['look'], talk: ['happy'], listen: ['look'], alarm: ['happy', 'hop'],
};

/**
 * The pet's drawing for `mood`, its frames played in a loop, mirrored when it walks the way its
 * drawings don't face. The pictures are plain images: nothing inside them can run.
 */
/** Where a 3D figure has room to move; without it (the notch, the other apps) its pictures are shown. */
export type Room = { still: boolean; tall: number; foot: number; width: number; height: number };
export function PackPet({ pet, live, ...p }: { pet: PetPack; live?: Room; mood: Mood; trick?: Trick | ''; eye?: [number, number]; blink?: boolean; dir?: number; className?: string; style?: React.CSSProperties }) {
  const figure = figureOf(pet.recipe);
  if (figure) return live ? <Standing figure={figure} pet={pet} live={live} {...p} /> : <Frames pet={pet} {...p} />;
  return pet.recipe ? <MadePet recipe={pet.recipe} layers={pet.layers} {...p} /> : <Frames pet={pet} {...p} />;
}
/** Its pictures stand in while the figure is read, and stay if this PC cannot draw it. */
function Standing({ figure, pet, live, ...p }: { figure: Figure; pet: PetPack; live: Room; mood: Mood; trick?: Trick | ''; eye?: [number, number]; blink?: boolean; dir?: number; className?: string; style?: React.CSSProperties }) {
  const [bad, setBad] = useState(false), id = JSON.stringify(figure);
  useEffect(() => setBad(false), [id]);
  const flat = <Frames pet={pet} {...p} />;
  return bad ? flat : <Suspense fallback={flat}><LiveFigure figure={figure} {...live} {...p} onFail={() => setBad(true)} /></Suspense>;
}
function Frames({ pet, mood, dir = 1, className, style }: { pet: PetPack; mood: Mood; dir?: number; className?: string; style?: React.CSSProperties }) {
  // a pack without an idle drawing still shows whatever it has
  const a = pet.moods[mood] ?? NEAR[mood].map(m => pet.moods[m]).find(Boolean) ?? pet.moods.idle ?? Object.values(pet.moods).find(m => m && m.frames.length);
  const [i, setI] = useState(0);
  const anim = useAnim();
  useEffect(() => {
    setI(0);
    if (!a || a.frames.length < 2 || anim === 'off') return;
    const fps = Math.min(30, Math.max(1, Number(a.fps) || 8));
    const id = window.setInterval(() => setI(x => (x + 1) % a.frames.length), 1000 / fps);
    return () => clearInterval(id);
  }, [a, anim]);
  if (!a || !a.frames.length) return null;
  const flip = (pet.faces === 'left') === (dir > 0);
  return (
    <div className={'packpet ' + (className ?? '')} style={style}>
      <img src={a.frames[i % a.frames.length]} alt="" draggable={false} style={flip ? { transform: 'scaleX(-1)' } : undefined} />
    </div>
  );
}

/** A pet made in the studio, drawn live: it looks where the pointer is and does its tricks. */
export function MadePet({ recipe, layers, mood, trick = '', eye, blink, dir = 1, id = 'kin', className, style }: { recipe: unknown; layers?: Layers; mood: Mood; trick?: Trick | ''; eye?: [number, number]; blink?: boolean; dir?: number; id?: string; className?: string; style?: React.CSSProperties }) {
  const r = useMemo(() => sound(recipe), [recipe]), [ex, ey] = (eye ?? [0, 0]).map(v => Math.round(v * 6) / 6);
  const svg = useMemo(() => drawPet(r, { mood, trick, eye: [ex * dir, ey], blink, id, layers, bare: !!(recipe as { bare?: number }).bare }), [r, layers, recipe, mood, trick, ex, ey, dir, blink, id]);
  return <div className={'packpet madepet ' + (className ?? '')} style={style}><div style={{ width: '100%', height: '100%', transform: dir < 0 ? 'scaleX(-1)' : undefined }} dangerouslySetInnerHTML={{ __html: svg }} /></div>;
}

/** The pictures the other FoolMoon apps show: one for each thing that can happen there. The Moon Pet itself stays home. */
export const ELSEWHERE: Mood[] = ['idle', 'happy', 'sleep', 'think', 'look', 'dizzy', 'alarm'];
export function sharePet(pet: PetPack | null) {
  const pic = (m: Mood) => (pet!.recipe && !figureOf(pet!.recipe) ? petPicture(sound(pet!.recipe), { mood: m, layers: pet!.layers, bare: !!(pet!.recipe as { bare?: number }).bare }) : pet!.moods[m]?.frames[0]);
  invoke('pet_share', { name: pet?.name ?? '', moods: pet ? Object.fromEntries(ELSEWHERE.map(m => [m, pic(m)]).filter(([, v]) => v)) : {} }).catch(() => {});
}

/**
 * The pack pet chosen in Settings, or null for the Moon Pet; follows changes from Settings. One made in the studio belongs to Luna:
 * without it the Moon Pet stands in, and what was made is back when Luna is.
 */
export function usePetPack() {
  const [pet, setPet] = useState<PetPack | null>(null), luna = useLuna('companion');
  useEffect(() => {
    let id: string | null = null;
    const load = () => settings.get().then(s => {
      if (s.pet_pack === id) return;
      id = s.pet_pack;
      if (!id) { setPet(null); return; }
      packs.get(id).then(p => setPet(p?.pet ?? null), () => setPet(null));
    }, () => {});
    load();
    // a pack imported again may have new drawings under the same name
    const un = [on('settings-changed', load), on('packs-changed', () => { id = null; load(); })];
    return () => un.forEach(u => u.then(f => f()));
  }, []);
  return pet?.recipe && !luna ? null : pet;
}
