// The companions of everybody in the call who lets theirs come, on top of the call's buttons (gathering.ts: what they do there). One
// whose owner speaks hops along. What a friend's looks like is only a recipe of parts and colours; a picture or a model never comes.
import { useEffect, useState } from 'react';
import { PetFace } from '../pet/face';
import { MadePet, usePetPack } from '../pet/pack';
import { figureOf } from '../pet/body/figure';
import { useLuna } from '../ui/luna';
import type { Call } from './rtc';
import { useAnim } from '../ui/anim';
import { type Spots, gathered, met, next } from './gathering';
import './gather.css';

/** `shown`: there is room for them; where there is none one's own still comes to the others. */
export function Gather({ call, name, shown }: { call: Call; name: (id: string) => string; shown: boolean }) {
  const pack = usePetPack(), luna = useLuna('companion');
  // shortcut: one drawn by hand, a 3D character and a pack's pictures are too much for a word of the call, so the moon goes for them;
  // when they are to come too, give them a way of their own beside the pictures
  const own = luna ? (pack?.recipe && !pack.layers && !figureOf(pack.recipe) ? pack.recipe as object : {}) : undefined, key = JSON.stringify(own);
  useEffect(() => { call.bring(own); }, [call, key]);
  useEffect(() => () => call.bring(undefined), [call]);
  if (!own || !shown) return null;
  return <Bar pets={[{ id: call.me, name: name(call.me), pet: own }, ...[...call.peers.values()].filter(p => p.shows.pet && p.state === 'on').map(p => ({ id: p.id, name: name(p.id), pet: p.shows.pet! }))]} />;
}

function Bar({ pets }: { pets: { id: string; name: string; pet: object }[] }) {
  const ids = pets.map(p => p.id).join(), anim = useAnim() === 'full', [s, setS] = useState<Spots>({});
  useEffect(() => { setS(was => gathered(was, ids ? ids.split(',') : [])); }, [ids]);
  useEffect(() => {
    if (!anim || !ids) return;
    let t = 0;
    const set = () => { if (!document.hidden) setS(was => next(was)); t = window.setTimeout(come, 1700); };
    const come = () => { setS(was => met(was)); t = window.setTimeout(set, 3200 + Math.random() * 3500); };
    t = window.setTimeout(set, 1800);
    return () => clearTimeout(t);
  }, [ids, anim]);
  return (
    <div className="gather" aria-hidden="true">
      {pets.map(p => {
        const at = s[p.id];
        if (!at) return null;
        const mood = at.walks ? 'walk' : at.trick === 'love' || at.trick === 'cheer' ? 'happy' : 'idle', made = Object.keys(p.pet).length > 0;
        return (
          <span key={p.id} className={'gpet' + (at.trick === 'love' ? ' dear' : '')} data-talk={p.id} title={p.name} style={{ left: `${at.x * 100}%` }}>
            <span className="ghop">{made ? <MadePet recipe={p.pet} mood={mood} trick={at.trick} dir={at.dir} id={'g' + p.id.slice(0, 8)} /> : <PetFace mood={mood} dir={at.dir} id={'g' + p.id.slice(0, 8)} />}</span>
          </span>
        );
      })}
    </div>
  );
}
