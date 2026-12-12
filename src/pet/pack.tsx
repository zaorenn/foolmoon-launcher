// A pet from a pack, drawn in place of the Moon Pet on the taskbar and in the notch.

import { useEffect, useState } from 'react';
import { on, packs, settings, type PetPack } from '../ui/bridge';
import type { Mood } from './face';
import { useAnim } from '../ui/anim';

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
export function PackPet({ pet, mood, dir = 1, className, style }: { pet: PetPack; mood: Mood; dir?: number; className?: string; style?: React.CSSProperties }) {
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

/** The pack pet chosen in Settings, or null for the Moon Pet; follows changes from Settings. */
export function usePetPack() {
  const [pet, setPet] = useState<PetPack | null>(null);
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
  return pet;
}
