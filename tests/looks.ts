// Looks to check the two halves of Moonstone against each other: ui/material.ts for the pages and
// crates/foolmoon-core for the other apps. `npm run tokens` writes them to the crate.
import { MATERIALS, resolve, type Choice } from '../src/ui/material';

const OWN: Partial<Choice>[] = [
  {}, { stone: '#14201d', accent: '#3E8E9C' }, { stone: '#efe8da', accent: '#A8412E' }, { accent: '#ffe14d', finish: { angle: 45, depth: 1, gloss: 1 } },
  { stone: '#1f5bd8', finish: { tint: 1, clear: 0.95, refract: 1, fringe: 1, shadow: 1 } }, { stone: '#cfe3ff', finish: { tint: 0.1, clear: 0.9, blur: 4, shadow: 0 } },
  { stone: '#3b1f6b', accent: '#0a0a0a', finish: { clear: 0.6, soft: 0, radius: 22 } }, { ink: { t: '#ff0000', t2: '#777777', t3: '#222222', ok: '#00ff00', bad: '#330000' }, finish: { angle: 180, depth: 0 } },
];
export const looks = () => (['blood', 'new'] as const).flatMap(base => MATERIALS.flatMap(material => OWN.map(o => {
  const choice: Choice = { base, material, finish: {}, ...o }, x = resolve(choice);
  return { choice, look: { material: x.material, tokens: x.tokens, relief: x.relief, glass: x.glass, ...(x.wash && { wash: x.wash }) } };
})));
