// How a figure moves. Every movement is written once, in degrees about the body's own axes from standing with the arms down, and fits
// any model that has the bones (model.ts): x bends forward and back (an arm forward is minus), y turns (plus is its left), z tilts
// sideways (its left arm out is plus). Hair and cloth follow by themselves.
import type { Mood } from '../face';
import type { Trick } from '../made';
import { type Model, ONE, type Q, type Role, type V3, add, between, dot, euler, len, mix3, mul, qmul, sub, turn, unit } from './model';

type Pose = Partial<Record<Exclude<Role, 'eyeL' | 'eyeR'>, V3>> & { /** off the ground */ up?: number; /** the whole of it, about the hips */ all?: V3; /** how closed the left and the right hand are, 0 to 1 */ grip?: V3; side?: number; face?: string; mouth?: number };
type Clip = (t: number) => Pose;
const TAU = Math.PI * 2, sin = (x: number) => Math.sin(x), pos = (x: number) => Math.max(0, x);
/** From key to key: `[second, value]`, slow at each. */
const keys = (t: number, l: [number, number][]) => { if (t <= l[0][0]) return l[0][1]; for (let i = 1; i < l.length; i++) if (t < l[i][0]) { const u = (t - l[i - 1][0]) / (l[i][0] - l[i - 1][0]); return l[i - 1][1] + (l[i][1] - l[i - 1][1]) * u * u * (3 - 2 * u); } return l[l.length - 1][1]; };
/** Comes, stays and goes; `over` a little too far first, as anything with weight. */
const hold = (t: number, a: number, b: number, long: number, over = 0.12) => (t < a ? keys(t, [[0, 0], [a * 0.72, 1 + over], [a, 1]]) : keys(t, [[b, 1], [Math.min(long, b + (long - b) * 0.85), 0]]));
const both = (arm: V3, fore: V3, hand: V3 = [0, 0, 0]): Pose => ({ armL: arm, armR: [arm[0], -arm[1], -arm[2]], foreL: fore, foreR: [fore[0], -fore[1], -fore[2]], handL: hand, handR: [hand[0], -hand[1], -hand[2]] });
const blend = (a: Pose, b: Pose, k: number): Pose => { const o: Pose = { ...a, face: k > 0.5 ? b.face ?? a.face : a.face, up: (a.up ?? 0) + ((b.up ?? 0) - (a.up ?? 0)) * k, side: (a.side ?? 0) * (1 - k) + (b.side ?? 0) * k, mouth: k > 0.5 ? b.mouth : a.mouth }; for (const n of new Set([...Object.keys(a), ...Object.keys(b)])) { const x = (a as Record<string, unknown>)[n], y = (b as Record<string, unknown>)[n]; if (Array.isArray(x) || Array.isArray(y)) (o as Record<string, unknown>)[n] = mix3((x ?? [0, 0, 0]) as V3, (y ?? [0, 0, 0]) as V3, k); } return o; };

/** Standing: the weight on one leg, then on the other, breathing. */
const stand: Clip = t => {
  const br = sin(t * 1.5), w = Math.tanh(2.4 * sin(t * 0.42)), l = sin(t * 0.7 + 1) * 0.6;
  return {
    side: w * 0.016, pelvis: [0, w * 5, w * 3.2], hips: [0, 0, 0], spine: [1 + br * 0.5, -w * 3, -w * 3.6], chest: [-2 + br * 1.1, -w * 3, -w * 1.8], neck: [2 - br * 0.6, 0, w * 1], head: [3 + l * 1.4, w * 3 + l * 3, w * 2],
    shoulderL: [0, 0, 1.4 * br], shoulderR: [0, 0, -1.4 * br], armL: [4 + w * 3, 0, 11 + br * 0.8], armR: [6 - w * 3, 0, -11 - br * 0.8], foreL: [-17 - w * 3, 0, -3], foreR: [-22 + w * 3, 0, 3], handL: [-4, 0, -4], handR: [-6, 0, 4],
    thighL: [-1 - pos(-w) * 7, pos(-w) * 9 + 4, 3 + pos(-w) * 3 - w * 3], shinL: [2 + pos(-w) * 12, 0, 0], footL: [-1 - pos(-w) * 5, 4, 0], thighR: [-1 - pos(w) * 7, -pos(w) * 9 - 4, -3 - pos(w) * 3 - w * 3], shinR: [2 + pos(w) * 12, 0, 0], footR: [-1 - pos(w) * 5, -4, 0],
  };
};
const stride = (t: number, long: number, wide: number, lift: number): Pose => {
  const p = (t / long) * TAU, leg = (q: number): [V3, V3, V3] => [[-3 - sin(q) * wide, 0, 0], [5 + lift * pos(Math.cos(q + 0.42)) ** 1.5 + 9 * pos(sin(q - 0.9)), 0, 0], [-15 * pos(sin(q)) + 24 * pos(-sin(q - 0.35)) - 4, 0, 0]], [a, b, c] = leg(p), [d, e, f] = leg(p + Math.PI), s = sin(p), bob = Math.cos(2 * p);
  return { thighL: a, shinL: b, footL: c, thighR: d, shinR: e, footR: f, pelvis: [2, s * -7, Math.cos(p) * 3.4], spine: [3, s * 5, Math.cos(p) * -2.4], chest: [2 + bob, s * 8, Math.cos(p) * -1.6], neck: [-2, s * -3, 0], head: [-2 - bob * 1.2, s * -3, 0], armL: [6 + s * wide * 0.92, 0, 9], armR: [6 - s * wide * 0.92, 0, -9], foreL: [-26 + pos(-s) * -20, 0, -6], foreR: [-26 + pos(s) * -20, 0, 6], handL: [-6 + s * 6, 0, 0], handR: [-6 - s * 6, 0, 0], shoulderL: [0, s * -4, 0], shoulderR: [0, s * -4, 0] };
};
const crouch = (k: number): Pose => ({ thighL: [-52 * k, 6, 4], thighR: [-52 * k, -6, -4], shinL: [92 * k, 0, 0], shinR: [92 * k, 0, 0], footL: [-40 * k, 0, 0], footR: [-40 * k, 0, 0], spine: [16 * k, 0, 0], chest: [10 * k, 0, 0], head: [-18 * k, 0, 0] });
/** Down, up, and down again with the knees taking it. */
const jump = (t: number, high: number, a = 0.24, air = 0.5): Pose & { up: number } => { const u = (t - a) / air, fly = u > 0 && u < 1 ? 4 * u * (1 - u) : 0, k = keys(t, [[0, 0], [a * 0.75, 0.62], [a, 0], [a + air, 0.05], [a + air + 0.1, 0.56], [a + air + 0.42, 0]]); return { ...crouch(k), up: fly * high }; };

const CLIPS: Record<string, Clip> = {
  idle: stand,
  walk: t => stride(t, 1.02, 25, 54),
  sit: t => { const b = sin(t * 1.5); return { thighL: [-82, 14, 5], thighR: [-96, -10, -5], shinL: [64, 0, 0], shinR: [104, 0, 0], footL: [16, 0, 0], footR: [-6, 0, 0], pelvis: [-13, 0, 0], spine: [11 + b * 0.7, 0, 0], chest: [9 + b, 0, 0], head: [2, 8 * sin(t * 0.5), 3], armL: [32, 0, 17], foreL: [-6, 0, 0], handL: [-38, 0, 0], armR: [-44, 0, -10], foreR: [-46, 18, 0], handR: [10, 0, 0] }; },
  sleep: t => { const b = sin(t * 1.05); return { ...CLIPS.sit(0), spine: [20 + b * 1.4, 0, 3], chest: [15 + b * 1.6, 0, 3], neck: [14, 0, 4], head: [24 + b * 1.2, 0, 9], armL: [-46, 0, 7], foreL: [-52, -30, 0], handL: [4, 0, 0], thighL: [-94, 10, 5], shinL: [106, 0, 0], footL: [-8, 0, 0], face: 'shut' }; },
  look: t => { const y = keys(t % 5, [[0, 0], [0.5, 42], [1.7, 38], [2.3, -44], [3.8, -40], [4.4, 0]]); return blend(stand(t), { spine: [2, y * 0.16, 0], chest: [2, y * 0.2, 0], neck: [0, y * 0.24, 0], head: [-3, y * 0.52, -y * 0.08], armR: [-112, 0, -30], foreR: [-112, 6, 38], handR: [-6, 0, 14] }, 1); },
  yawn: t => { const k = hold(t, 0.55, 1.05, 1.5, 0.05); return blend(stand(t), { ...both([-158, 0, -20], [-48, 0, 26], [-20, 0, 0]), spine: [-9, 0, 5], chest: [-13, 0, 4], neck: [-8, 0, 0], head: [-16, 0, 4], face: 'shut' }, k); },
  hop: t => blend(stand(t), { ...jump(t, 0.2, 0.16, 0.36), ...both([-20, 0, 58 * hold(t, 0.3, 0.42, 0.72)], [-34, 0, -10]), face: 'happy' }, 1),
  happy: t => { const s = sin(t * 5.2); return { ...stand(t), pelvis: [0, s * 7, s * 5], spine: [0, 0, s * -5], chest: [-4, s * -5, s * -3], head: [-3, 0, s * 9], ...both([-26, 0, 20 + 6 * Math.abs(s)], [-92, 24, -26]), shinL: [6 + 14 * pos(s), 0, 0], shinR: [6 + 14 * pos(-s), 0, 0], thighL: [-3 - 7 * pos(s), 4, 0], thighR: [-3 - 7 * pos(-s), -4, 0], footL: [-3 - 7 * pos(s), 0, 0], footR: [-3 - 7 * pos(-s), 0, 0], face: 'happy' }; },
  think: t => { const b = sin(t * 1.3); return { ...stand(t * 0.6), spine: [4, -5, -3], chest: [4, -4, -2], neck: [4, 0, 0], head: [6 + b * 1.6, 11 + 5 * sin(t * 0.7), 9], armR: [-50, -14, -4], foreR: [-122 + b * 2, 24, 10], handR: [-14, 0, 8 + 10 * pos(sin(t * 4)) ** 3], armL: [-40, 32, 0], foreL: [-88, 62, 0], handL: [0, 0, 0] }; },
  talk: t => { const a = sin(t * 2.1), b = sin(t * 3.3 + 1); return { ...stand(t), chest: [-1, a * 3, 0], head: [2 + b * 3, a * 5, a * 3], armR: [-30 - 8 * a, 0, -16], foreR: [-78 - 14 * b, -22, 14], handR: [12 + b * 12, 0, -14], armL: [-20 + 8 * b, 0, 15], foreL: [-62 + 14 * a, 18, -12], handL: [8 + a * 12, 0, 12], mouth: 0.35 + 0.35 * sin(t * 13) * sin(t * 5.1) }; },
  listen: t => { const s = sin(t * 1.2); return { ...stand(t), spine: [9, 8, 4], chest: [6, 6, 3], neck: [4, 6, 6], head: [4 + s, 14, 15], armL: [-62, 0, 62], foreL: [-128, 16, -40], handL: [-8, 0, -16], armR: [10, 0, -15], foreR: [-34, 0, 8] }; },
  alarm: t => { const s = sin(t * 17), j = Math.abs(sin(t * 6)); return { ...stand(t), ...crouch(0.16 * (1 - j)), up: 0.05 * j, ...both([-128 + s * 9, 0, -34 - s * 8], [-30, 0, -6 + s * 16], [0, 0, s * 18]), chest: [-6, 0, s * 2], head: [-6, s * 5, 0], face: 'sharp', mouth: 0.8 }; },
  drag: t => { const s = sin(t * 5), c = sin(t * 5 + 1.2); return { up: 0.1, chest: [-4, 0, 0], head: [12, 0, s * 4], ...both([-158, 0, -16], [-14, 0, 6]), thighL: [-16 + s * 15, 0, 7], thighR: [-16 - s * 15, 0, -7], shinL: [36 + c * 16, 0, 0], shinR: [36 - c * 16, 0, 0], footL: [26, 0, 0], footR: [26, 0, 0], face: 'sharp' }; },
  dizzy: t => { const a = t * 4.4, k = Math.exp(-t * 0.4); return { ...stand(t), all: [sin(a) * 6 * k, 0, Math.cos(a) * 7 * k], spine: [sin(a + 1) * 6, 0, Math.cos(a + 1) * 6], head: [sin(a + 2) * 13, 0, Math.cos(a + 2) * 13], armL: [-24, 0, 42 + sin(a) * 14], armR: [-24, 0, -42 + sin(a) * 14], foreL: [-34, 0, 0], foreR: [-34, 0, 0], thighL: [-10, 6, 9], thighR: [-10, -6, -9], shinL: [20, 0, 0], shinR: [20, 0, 0], footL: [-10, 0, 0], footR: [-10, 0, 0], face: 'dizzy' }; },
  // --- tricks, a little over two seconds each
  wave: t => { const k = hold(t, 0.4, 1.7, 2.3), w = sin((t - 0.35) * 11) * k; return blend(stand(t), { pelvis: [0, 6, -4], spine: [0, -3, 4], chest: [-3, -7, 5], head: [-2, 5, -9 + w * 2], shoulderR: [0, 0, -9], armR: [-24, 0, -138 + w * 3], foreR: [-20, 0, -20 + w * 24], handR: [0, 0, w * 18], armL: [2, 0, 26], foreL: [-82, 52, 0], face: 'happy' }, k); },
  dance: t => { const b = t * TAU * 1.02, s = sin(b), h = sin(b * 2), k = Math.abs(s); return { side: s * 0.045, up: 0, all: [0, 0, 0], pelvis: [-3, s * 16, s * 9], spine: [4, s * -6, s * -9], chest: [-3 + h * 4, s * -14, s * -5], neck: [0, s * 5, s * 3], head: [2 + h * 5, s * 9, s * 6], armL: [-40 - 44 * pos(s), 0, 34 + 34 * pos(-s)], foreL: [-92 + 34 * s, 22, 0], handL: [h * 16, 0, 0], armR: [-40 - 44 * pos(-s), 0, -34 - 34 * pos(s)], foreR: [-92 - 34 * s, -22, 0], handR: [h * -16, 0, 0], shoulderL: [0, 0, 7 * pos(s)], shoulderR: [0, 0, -7 * pos(-s)], thighL: [-13 - 20 * pos(-s), 6, 9 - s * 6], shinL: [25 + 34 * pos(-s), 0, 0], footL: [-12 - 8 * pos(-s), 0, 0], thighR: [-13 - 20 * pos(s), -6, -9 - s * 6], shinR: [25 + 34 * pos(s), 0, 0], footR: [-12 - 8 * pos(s), 0, 0], face: k > 0.3 ? 'happy' : 'open' }; },
  spin: t => { const y = keys(t, [[0, 0], [0.3, -34], [1.25, 734], [1.6, 720]]), k = hold(t, 0.4, 1.25, 1.9, 0); return blend(stand(t), { all: [0, y, 0], ...both([-14, 0, 24], [-86, 46, 0]), thighL: [-4, 0, 2], thighR: [-46, -20, -8], shinR: [82, 0, 0], footL: [22, 0, 0], footR: [28, 0, 0], shinL: [2, 0, 0], head: [-3, 0, 0], face: 'happy' }, k); },
  flip: t => {
    const j = jump(t, 0.62, 0.3, 0.62), u = Math.min(1, pos((t - 0.32) / 0.58)), tuck = sin(u * Math.PI) ** 0.7, arms = keys(t, [[0, 0], [0.22, 46], [0.36, -165], [0.5, -80], [0.95, -40], [1.3, 0]]);
    const ball: Pose = { thighL: [-112, 0, 5], thighR: [-112, 0, -5], shinL: [122, 0, 0], shinR: [122, 0, 0], footL: [22, 0, 0], footR: [22, 0, 0], spine: [18, 0, 0], chest: [16, 0, 0], head: [14, 0, 0], ...both([-62, 0, 12], [-84, 20, 0]), up: j.up };
    return { ...blend(blend({ ...j, ...both([arms, 0, 16], [-24, 0, 0]) }, ball, tuck), stand(t), keys(t, [[1.1, 0], [1.6, 1]])), all: [-360 * u * u * (3 - 2 * u), 0, 0], face: 'sharp' };
  },
  roll: t => { const k = hold(t, 0.35, 1.3, 2.1, 0.06), s = sin(pos(t - 0.3) * 6.5) * k; return blend(stand(t), { ...both([-34 - 20 * s, 0, 30 + 34 * k], [-52, 20 * s, 0]), pelvis: [0, s * 22, s * 12], spine: [5, s * -10, s * -13], chest: [0, s * -20, 0], head: [0, s * 14, s * 10], thighL: [-20, 9, 10], thighR: [-20, -9, -10], shinL: [38, 0, 0], shinR: [38, 0, 0], footL: [-18, 0, 0], footR: [-18, 0, 0], face: 'happy' }, k); },
  stretch: t => { const k = hold(t, 0.7, 1.6, 2.3, 0.05), s = sin((t - 0.7) * 2.4) * 9 * k; return blend(stand(t), { ...both([-168, 0, -8], [-12, 0, 10], [-46, 0, 0]), spine: [-6, 0, s], chest: [-11, 0, s * 0.8], head: [-15, 0, s * -0.6], footL: [18, 0, 0], footR: [18, 0, 0], face: 'shut' }, k); },
  eat: t => { const c = pos(sin(t * 4.2)); return { ...stand(t), armR: [-46, 0, -5], foreR: [-104 - 26 * c, 26, 0], handR: [-14, 0, 0], armL: [-34, 0, 5], foreL: [-84, -24, 0], head: [7 + 6 * c, 0, 0], face: 'happy', mouth: c * 0.6 }; },
  read: t => ({ ...stand(t * 0.7), ...both([-30, 0, 9], [-84, 26, 0], [10, 0, 0]), neck: [9, 0, 0], head: [15 + sin(t * 1.3) * 1.5, sin(t * 1.7) * 7, 2] }),
  work: t => { const a = sin(t * 17), b = sin(t * 13 + 1); return { ...stand(t * 0.7), armL: [-32, 0, 10], armR: [-32, 0, -10], foreL: [-72 + a * 3, 22, 0], foreR: [-72 + b * 3, -22, 0], handL: [6 + a * 9, 0, 0], handR: [6 + b * 9, 0, 0], neck: [6, 0, 0], head: [8, sin(t * 1.1) * 9, 0], face: 'sharp' }; },
  peek: t => { const k = hold(t, 0.4, 1.6, 2.3); return blend(stand(t), { ...crouch(0.42), pelvis: [0, 0, -11], spine: [13, 0, -13], chest: [8, 8, -8], head: [-12, 0, 17], armR: [-108, 0, -24], foreR: [-116, 0, 30], armL: [18, 0, 20], foreL: [-32, 0, 0] }, k); },
  sneeze: t => { const a = keys(t, [[0, 0], [0.75, 1], [0.86, -1.35], [1.1, -0.8], [1.8, 0]]); return blend(stand(t), { spine: [-9 * a, 0, 0], chest: [-14 * a, 0, 0], neck: [-6 * a, 0, 0], head: [-18 * a, 0, 0], armR: [-58, 0, -4], foreR: [-122, 30, 0], armL: [0, 0, 18 + 14 * pos(-a)], foreL: [-34, 0, 0], thighL: [-8 * pos(-a), 0, 3], shinL: [22 * pos(-a), 0, 0], thighR: [-8 * pos(-a), 0, -3], shinR: [22 * pos(-a), 0, 0], face: 'shut' }, hold(t, 0.5, 1.3, 1.9, 0)); },
  love: t => { const k = hold(t, 0.5, 1.7, 2.3), b = sin(t * 7) * 2 * k; return blend(stand(t), { ...both([-64, 14, 6], [-116 + b, 46, 0], [-20, 0, -26]), pelvis: [0, 0, 5], spine: [-3, 0, -5], chest: [-5, 0, -4], head: [2, 0, 13], thighR: [10, 0, -2], shinR: [42, 0, 0], footR: [26, 0, 0], face: 'love' }, k); },
  sing: t => { const s = sin(t * 3.4); return { ...stand(t), pelvis: [0, 0, s * 5], spine: [-3, 0, s * -4], chest: [-6, 0, s * -3], head: [-8, s * 8, s * 7], armR: [-62, 0, -10], foreR: [-116, 24, 0], armL: [-46 - 20 * s, 0, 48 + 18 * s], foreL: [-28, 0, 0], handL: [-16, 0, 16], face: 'happy', mouth: 0.45 + 0.4 * sin(t * 6.1) }; },
  cheer: t => { const u = t % 0.8, j = jump(u, 0.17, 0.2, 0.36), k = hold(t, 0.3, 1.8, 2.3); return blend(stand(t), { ...j, ...both([-150, 0, -30 - 8 * sin(t * 9)], [-26, 0, 8]), chest: [-8, 0, 0], head: [-12, 0, 0], face: 'happy', mouth: 0.7 }, k); },
  shy: t => { const k = hold(t, 0.5, 1.7, 2.3, 0.04); return blend(stand(t), { ...both([-38, -10, 2], [-92, 44, 0], [16, 0, 0]), pelvis: [0, -14, 3], spine: [8, -8, 4], chest: [7, -7, 3], neck: [6, 0, 0], head: [15, -16, 9], thighL: [-6, -10, -1], thighR: [2, 12, 1], footR: [16, 0, 0], shinR: [16, 0, 0], face: 'happy' }, k); },
  wiggle: t => { const s = sin(t * 9), k = hold(t, 0.25, 1.8, 2.3); return blend(stand(t), { side: s * 0.02, pelvis: [-4, s * 10, s * 11], spine: [4, 0, s * -10], chest: [0, s * -8, s * -4], head: [0, 0, s * 5], ...both([14, 0, 20], [-62, -14, 0], [36, 0, 0]), thighL: [-13, 0, 4 - s * 9], thighR: [-13, 0, -4 - s * 9], shinL: [25, 0, 0], shinR: [25, 0, 0], footL: [-12, 0, 0], footR: [-12, 0, 0], face: 'happy' }, k); },
};
export const MOVES = Object.keys(CLIPS);

/** Hands at rest are half open. */
const EASY: V3 = [0.24, 0.24, 0];
const GRIP: Record<string, V3> = { walk: [0.42, 0.42, 0], sit: [0.3, 0.3, 0], sleep: [0.3, 0.3, 0], happy: [0.75, 0.75, 0], think: [0.4, 0.5, 0], talk: [0.12, 0.12, 0], listen: [0.08, 0.3, 0], alarm: [0.02, 0.02, 0], hop: [0.1, 0.1, 0], drag: [0.6, 0.6, 0], wave: [0.35, 0.02, 0], dance: [0.5, 0.5, 0], flip: [0.7, 0.7, 0], eat: [0.4, 0.7, 0], read: [0.35, 0.35, 0], work: [0.45, 0.45, 0], love: [0.35, 0.35, 0], sing: [0.1, 0.85, 0], cheer: [0.95, 0.95, 0], shy: [0.5, 0.5, 0], stretch: [0.1, 0.1, 0] };

const DOWN: V3 = [0, -1, 0];
const PARENT_ROLE = new Set<Role>(['armL', 'armR', 'foreL', 'foreR', 'handL', 'handR']);
type Now = { mood: Mood; trick: Trick | ''; look: [number, number]; blink: boolean; /** 1 right, -1 left, 0 towards us */ dir: number; swing?: number; wind?: number };

export class Body {
  readonly bones: Float32Array; /** how large the lamps on the glass are: drawn small, they must still be seen */ big = 1; face = 'open'; morphs: Record<string, number> = {}; turn = 0;
  private fix: Q[]; private off: V3[]; private role: Partial<Record<Role, number>> = {}; private kids: number[]; private at: V3[]; private g: Q[]; private c: Q[]; private x: (V3 | null)[]; private old: (V3 | null)[]; private t = 0; private since = 0; private clip = ''; private last: Pose = {}; private from: Pose | null = null; private look: [number, number] = [0, 0]; private lid = 1; private foot: number; private seat: number;
  private topG: Q[] = []; private topC: Q[] = []; private m: Model; /** eyes that are lamps on a glass: they slide and close, they do not roll */ private lamps: boolean;
  constructor(m: Model) {
    this.m = m; this.lamps = m.mats.some(x => x.face);
    const B = m.bones, n = B.length; this.bones = new Float32Array(n * 16);
    B.forEach((b, i) => { if (b.role) this.role[b.role] = i; });
    this.off = B.map(b => (b.parent < 0 ? b.at : sub(b.at, B[b.parent].at)));
    this.kids = B.map((_, i) => B.findIndex(b => b.parent === i && b.soft));
    // what turns a model's own stance into arms that hang down
    const r = this.role, end: Partial<Record<Role, Role>> = { armL: 'foreL', armR: 'foreR', foreL: 'handL', foreR: 'handR' };
    this.fix = B.map(() => ONE);
    B.forEach((b, i) => { const e = b.role && end[b.role], k = e && r[e]; this.fix[i] = k ? between(sub(B[k].at, b.at), DOWN) : b.parent < 0 || b.role && !PARENT_ROLE.has(b.role) ? ONE : this.fix[b.parent]; });
    this.at = B.map(b => b.at); this.g = B.map(() => ONE); this.c = B.map(() => ONE); this.x = B.map(() => null); this.old = B.map(() => null);
    const f = r.footL ?? r.footR; this.foot = f == null ? 0 : B[f].at[1]; this.seat = m.tall * 0.075;
  }
  /** Stands at once where it should, its hair at rest: for a still picture. */
  still(now: Now, at: number) { this.clip = ''; this.from = null; this.t = this.since = 0; for (let i = 0; i < 40; i++) this.step(at / 40 || 0.016, now); for (let i = 0; i < 30; i++) this.solve(this.last, 1 / 30, now); }
  step(dt: number, now: Now) {
    this.t += dt;
    const name = now.trick && CLIPS[now.trick] ? now.trick : CLIPS[now.mood] ? now.mood : 'idle';
    if (name !== this.clip) { this.from = this.clip ? this.last : null; this.clip = name; this.since = 0; if (this.from?.all) this.from = { ...this.from, all: this.from.all.map(v => ((v + 180) % 360 + 360) % 360 - 180) as V3 }; }
    this.since += dt;
    const free = name === 'idle' || name === 'walk', long = 0.34;
    let p: Pose = { grip: GRIP[name] ?? EASY, ...CLIPS[name](name === 'idle' ? this.t : this.since) };
    if (this.from && this.since < long) { const k = this.since / long; p = blend(this.from, p, 1 - (1 - k) ** 3); } else this.from = null;
    this.last = p;
    const e = 1 - Math.exp(-dt * 7); this.look = [this.look[0] + (now.look[0] - this.look[0]) * e, this.look[1] + (now.look[1] - this.look[1]) * e];
    const want = name === 'walk' ? now.dir * 1.18 : free ? this.look[0] * 0.16 : 0; this.turn += (want - this.turn) * (1 - Math.exp(-dt * 6));
    this.lid += ((now.blink ? 0.06 : 1) - this.lid) * (1 - Math.exp(-dt * 38));
    this.face = p.face ?? 'open'; this.morphs = { blink: this.face === 'shut' || this.face === 'happy' ? 0 : 1 - this.lid, smile: this.face === 'happy' || this.face === 'love' ? 1 : 0, shut: this.face === 'shut' ? 1 : 0, mouth: pos(p.mouth ?? 0) };
    this.solve(p, dt, now);
  }
  private solve(p: Pose, dt: number, now: Now) {
    const B = this.m.bones, r = this.role, size = this.m.tall / 1.82, [lx, ly] = this.look, head = p.head ?? [0, 0, 0], neck = p.neck ?? [0, 0, 0], calm = this.clip === 'sleep' ? 0 : 1;
    const of: Partial<Record<Role, V3>> = { ...p, head: [head[0] + ly * 14 * calm, head[1] + lx * 26 * calm, head[2] - lx * 3], neck: [neck[0] + ly * 5 * calm, neck[1] + lx * 10 * calm, neck[2]] } as never;
    if (now.swing) of.pelvis = [0, 0, now.swing * -24];
    // about the hips: everything hangs on the first bone
    const root = r.hips ?? 0, all = p.all ? euler(...p.all) : ONE, hipAt: V3 = [B[root].at[0] + (p.side ?? 0) * size, B[root].at[1], B[root].at[2]];
    const halo: V3 = [sin(this.t * 0.9) * 3, sin(this.t * 0.5) * 9, sin(this.t * 0.7) * 3];
    const pass = (lift: number, soft: boolean) => {
      for (let i = 0; i < B.length; i++) {
        const b = B[i], q = b.parent, base: V3 = [hipAt[0], hipAt[1] + lift, hipAt[2]];
        const at = i === root ? base : q < 0 ? add(base, turn(all, sub(b.at, B[root].at))) : add(this.at[q], turn(this.g[q], this.off[i]));
        const cq = i === root || q < 0 ? all : this.c[q], shut = p.grip ?? EASY, e = b.finger ? ([0, 0, -b.finger * (6 + 74 * (b.finger > 0 ? shut[0] : shut[1]))] as V3) : b.role === 'halo' ? halo : b.role === 'eyeL' || b.role === 'eyeR' ? (this.lamps ? null : ([ly * 7, lx * 9, 0] as V3)) : b.role ? of[b.role === 'hips' && of.pelvis && r.pelvis == null ? 'pelvis' : b.role] : null;
        this.c[i] = b.like != null && b.like < i ? this.c[b.like] : e ? qmul(cq, euler(e[0], e[1], e[2])) : cq;
        this.at[i] = at; this.g[i] = qmul(this.c[i], this.fix[i]);
        if (b.soft === undefined || !soft) continue;
        // cloth and hair: the bone looks at where its child hangs
        // each piece springs back to where it hangs from the top of its chain, not from the piece above: a long chain would whip itself round
        if (q >= 0 && B[q].soft !== undefined) { this.g[i] = this.topG[i] = this.topG[q]; this.c[i] = this.topC[i] = this.topC[q]; } else { this.topG[i] = this.g[i]; this.topC[i] = this.c[i]; }
        const k = this.kids[i]; if (k < 0) continue;
        const arm = turn(this.g[i], this.off[k]), aim = add(at, arm), L = len(arm) || 1e-4, s = B[k].soft!, h = Math.min(0.034, dt) * 60;
        let X = this.x[k] ?? aim, O = this.old[k] ?? X; if (len(sub(X, aim)) > 1.2 * size) X = O = aim;
        const wind = (sin(this.t * 1.3 + aim[1] * 3 + aim[0] * 5) + 0.7) * 0.00028 * size, v = mul(sub(X, O), 0.93 ** h);
        let N: V3 = add(add(X, v), add(mul(sub(aim, X), Math.min(1, (0.012 + s * 0.13) * h)), [wind * h, -0.0009 * size * (1 - s) * h * h, -wind * 1.6 * h]));
        for (const [a, c, rad] of this.solid) { const A = this.at[a], C = this.at[c], ac = sub(C, A), u = Math.min(1, Math.max(0, dot(sub(N, A), ac) / (dot(ac, ac) || 1))), near = add(A, mul(ac, u)), d = sub(N, near), l = len(d); if (l < rad * size) N = add(near, mul(d[2] > 0 && l < 1e-3 ? ([0, 0, -1] as V3) : unit(d), rad * size)); }
        N = add(at, mul(unit(sub(N, at)), L)); this.old[k] = X; this.x[k] = N;
        const a = between(arm, sub(N, at)); this.g[i] = qmul(a, this.g[i]); this.c[i] = qmul(a, this.c[i]);
      }
    };
    // first where the feet come to, then all of it that much higher or lower
    pass(0, false);
    const low = Math.min(...(['footL', 'footR'] as Role[]).map(k => (r[k] == null ? 0 : this.at[r[k]!][1] - this.foot + pos((of[k as 'footL']?.[0] ?? 0)) * -0.0012 * size)), this.at[root][1] - this.seat);
    pass((p.up ?? 0) * size - (p.all && Math.abs(p.all[0]) % 360 > 1 ? 0 : low), true);
    const M = this.bones;
    for (let i = 0; i < B.length; i++) {
      const [x, y, z, w] = this.g[i], a = B[i].at, eye = (B[i].role === 'eyeL' || B[i].role === 'eyeR') && this.lamps, sy = eye && (this.face === 'open' || this.face === 'sharp') ? Math.max(0.05, this.lid) : 1, o = i * 16;
      const c: V3[] = [[1 - 2 * (y * y + z * z), 2 * (x * y + w * z), 2 * (x * z - w * y)], [2 * (x * y - w * z), 1 - 2 * (x * x + z * z), 2 * (y * z + w * x)], [2 * (x * z + w * y), 2 * (y * z - w * x), 1 - 2 * (x * x + y * y)]];
      c[1] = mul(c[1], eye ? sy * this.big : sy); if (eye) c[0] = mul(c[0], this.big); let at = this.at[i]; if (eye) at = add(at, turn(this.g[i], [lx * 0.007, -ly * 0.008, 0]));
      for (let k = 0; k < 3; k++) { M[o + k] = c[0][k]; M[o + 4 + k] = c[1][k]; M[o + 8 + k] = c[2][k]; M[o + 12 + k] = at[k] - (c[0][k] * a[0] + c[1][k] * a[1] + c[2][k] * a[2]); }
      M[o + 3] = M[o + 7] = M[o + 11] = 0; M[o + 15] = 1;
    }
  }
  /** What cloth and hair do not go through: from bone to bone, and how thick. */
  private get solid(): [number, number, number][] {
    const r = this.role; return (this.solids ??= ([['thighL', 'shinL', 0.1], ['thighR', 'shinR', 0.1], ['shinL', 'footL', 0.075], ['shinR', 'footR', 0.075], ['hips', 'neck', 0.115]] as [Role, Role, number][]).filter(([a, b]) => r[a] != null && r[b] != null).map(([a, b, x]) => [r[a]!, r[b]!, x]));
  }
  private solids?: [number, number, number][];
}
