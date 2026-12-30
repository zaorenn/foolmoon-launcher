// A figure in three dimensions: its surface, its bones and which of them a person has. Every format is read into this
// (pmx.ts, gltf.ts, fbx.ts), our own character is built as it (hero.ts), and draw.ts and moves.ts know nothing else.

export type V3 = [number, number, number];
export type Q = [number, number, number, number];
/** The bones a movement speaks of. A model without one of them simply does not move there. */
export const ROLES = ['hips', 'pelvis', 'spine', 'chest', 'neck', 'head', 'shoulderL', 'armL', 'foreL', 'handL', 'shoulderR', 'armR', 'foreR', 'handR', 'thighL', 'shinL', 'footL', 'thighR', 'shinR', 'footR', 'eyeL', 'eyeR', 'halo'] as const;
export type Role = (typeof ROLES)[number];
export type Bone = { name: string; parent: number; at: V3; role?: Role; /** a joint of a finger: 1 on its left hand, -1 on its right */ finger?: number; /** hangs and swings by itself: how firmly it keeps its shape; 0 is where such a chain is fastened */ soft?: number; /** turns with this bone instead of its parent */ like?: number };
export type Mat = { name?: string; color: V3; /** its own colour in shadow */ shade?: V3; /** see-through below this */ cut?: number; /** its picture is no colour but where things are: red light and shadow, green this second colour, blue `light` */ second?: V3; light?: V3; /** 1: the second colour is metal, 2: all of it is */ metal?: number; /** seen through what hangs this many metres before it, as eyes are through a fringe */ near?: number; /** the other side of cloth */ inner?: V3; gloss?: number; glow?: number; alpha?: number; both?: boolean; line?: number; tex?: number; from: number; count: number; /** shown only while the face says so */ face?: string };
export type Morph = { name: string; index: Uint32Array; delta: Float32Array };
export type Model = { pos: Float32Array; nor: Float32Array; uv: Float32Array; joint: Uint16Array; weight: Float32Array; index: Uint32Array; mats: Mat[]; bones: Bone[]; morphs: Morph[]; tex: (ImageBitmap | null)[]; /** metres from the ground to the top */ tall: number };

export const add = (a: V3, b: V3): V3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const sub = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const mul = (a: V3, k: number): V3 => [a[0] * k, a[1] * k, a[2] * k];
export const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const len = (a: V3) => Math.hypot(a[0], a[1], a[2]);
export const unit = (a: V3): V3 => { const l = len(a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
export const mix3 = (a: V3, b: V3, t: number): V3 => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

export const ONE: Q = [0, 0, 0, 1];
export const qmul = (a: Q, b: Q): Q => [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0], a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]];
export const turn = (q: Q, v: V3): V3 => { const u: V3 = [q[0], q[1], q[2]], t = mul(cross(u, v), 2); return add(add(v, mul(t, q[3])), cross(u, t)); };
/** Turned about x, then y, then z, in degrees. */
export const euler = (x: number, y: number, z: number): Q => {
  const h = Math.PI / 360, [cx, sx, cy, sy, cz, sz] = [Math.cos(x * h), Math.sin(x * h), Math.cos(y * h), Math.sin(y * h), Math.cos(z * h), Math.sin(z * h)];
  return qmul(qmul([0, 0, sz, cz], [0, sy, 0, cy]), [sx, 0, 0, cx]);
};
/** The shortest turn from one direction to another. */
export const between = (a: V3, b: V3): Q => {
  const u = unit(a), v = unit(b), d = dot(u, v);
  if (d < -0.9999) { const o = unit(Math.abs(u[0]) < 0.9 ? cross(u, [1, 0, 0]) : cross(u, [0, 1, 0])); return [o[0], o[1], o[2], 0]; }
  const c = cross(u, v), w = 1 + d, l = Math.hypot(c[0], c[1], c[2], w);
  return [c[0] / l, c[1] / l, c[2] / l, w / l];
};
export const slerp = (a: Q, b: Q, t: number): Q => {
  const s = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3] < 0 ? -1 : 1, r = a.map((v, i) => v + (b[i] * s - v) * t) as Q, l = Math.hypot(...r);
  return [r[0] / l, r[1] / l, r[2] / l, r[3] / l];
};

/** Normals from the surface itself, joined where points lie on one another. */
export function smooth(pos: Float32Array, index: Uint32Array): Float32Array {
  const n = new Float32Array(pos.length);
  for (let i = 0; i < index.length; i += 3) {
    const [a, b, c] = [index[i] * 3, index[i + 1] * 3, index[i + 2] * 3], p = (k: number): V3 => [pos[k], pos[k + 1], pos[k + 2]], f = cross(sub(p(b), p(a)), sub(p(c), p(a)));
    for (const k of [a, b, c]) { n[k] += f[0]; n[k + 1] += f[1]; n[k + 2] += f[2]; }
  }
  for (let i = 0; i < n.length; i += 3) { const l = Math.hypot(n[i], n[i + 1], n[i + 2]) || 1; n[i] /= l; n[i + 1] /= l; n[i + 2] /= l; }
  return n;
}
