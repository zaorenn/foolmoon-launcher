// Reads a .glb or .vrm (VRM 0 and 1) into a figure (model.ts). Only what a figure needs; everything the file says is checked against its size.
import { type Bone, type Mat, type Model, type Morph, type Q, type Role, type V3, turn } from './model';

type J = Record<string, any>;
/** The names VRM gives a person's bones, and ours. */
const VRM: Record<string, Role> = { hips: 'hips', spine: 'spine', chest: 'chest', neck: 'neck', head: 'head', leftEye: 'eyeL', rightEye: 'eyeR', ...Object.fromEntries((['left', 'right'] as const).flatMap(s => { const k = s === 'left' ? 'L' : 'R'; return [['Shoulder', 'shoulder'], ['UpperArm', 'arm'], ['LowerArm', 'fore'], ['Hand', 'hand'], ['UpperLeg', 'thigh'], ['LowerLeg', 'shin'], ['Foot', 'foot']].map(([a, b]) => [s + a, (b + k) as Role]); })) };
/** What a face can do, by the names files use for it. */
export const FACES: Record<string, string> = { blink: 'blink', joy: 'smile', happy: 'smile', fun: 'fun', relaxed: 'fun', a: 'mouth', aa: 'mouth', angry: 'angry', sorrow: 'sad', sad: 'sad', surprised: 'wow', eyeblinkleft: 'blink', eyeblinkright: 'blink', jawopen: 'mouth', eye_close: 'blink', mth_a: 'mouth', all_joy: 'smile', all_fun: 'fun', all_angry: 'angry', all_sorrow: 'sad', all_surprised: 'wow' };
/** A bone's place by its name, for files that do not say: VRoid's, Mixamo's, Unity's and Blender's ways of naming. */
export function roleOf(name: string): Role | undefined {
  const n = name.replace(/^.*[:|]/, '').replace(/^J_Bip_|^mixamorig|^Bip\d*|^DEF-|^ValveBiped/i, ''), low = n.toLowerCase().replace(/[^a-z0-9]/g, '');
  if (/end$|twist|roll|index|middle|ring|little|pinky|thumb|toe|finger/.test(low)) return undefined;
  const one: Record<string, Role> = { hips: 'hips', chips: 'hips', pelvis: 'hips', spine: 'spine', cspine: 'spine', spine1: 'chest', spine01: 'spine', spine02: 'chest', chest: 'chest', cchest: 'chest', neck: 'neck', cneck: 'neck', head: 'head', chead: 'head', lampl: 'eyeL', lampr: 'eyeR', lefteye: 'eyeL', righteye: 'eyeR', eyel: 'eyeL', eyer: 'eyeR', halo: 'halo' };
  if (one[low]) return one[low];
  const side = /left/i.test(n) || /(^|[^a-z])l([^a-z]|$)/i.test(n) ? 'L' : /right/i.test(n) || /(^|[^a-z])r([^a-z]|$)/i.test(n) ? 'R' : ''; if (!side) return undefined;
  const bare = low.replace(/left|right/, '').replace(/^[lr](?=shoulder|clavicle|upper|lower|hand|foot|arm|fore|thigh|calf|shin|leg|up)/, '').replace(/[lr]$/, '');
  const part = ({ shoulder: 'shoulder', clavicle: 'shoulder', upperarm: 'arm', arm: 'arm', lowerarm: 'fore', forearm: 'fore', hand: 'hand', wrist: 'hand', upperleg: 'thigh', upleg: 'thigh', thigh: 'thigh', lowerleg: 'shin', leg: 'shin', shin: 'shin', calf: 'shin', foot: 'foot', ankle: 'foot' } as Record<string, string>)[bare];
  return part ? ((part + side) as Role) : undefined;
}
const SIZE: Record<string, number> = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };
type M4 = ArrayLike<number>;
export const mat = (a: M4, b: M4): number[] => { const o = new Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3]; return o; };
const put = (m: M4, v: V3, w = 1): V3 => [0, 1, 2].map(r => m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2] + m[12 + r] * w) as V3;
const local = (n: J): number[] => {
  if (n.matrix) return n.matrix;
  const q: Q = n.rotation ?? [0, 0, 0, 1], s: V3 = n.scale ?? [1, 1, 1], t: V3 = n.translation ?? [0, 0, 0], ax = ([[1, 0, 0], [0, 1, 0], [0, 0, 1]] as V3[]).map((v, i) => turn(q, v).map(x => x * s[i]));
  return [...ax[0], 0, ...ax[1], 0, ...ax[2], 0, ...t, 1];
};

/** What the file holds, its pictures still packed: `picture(i)` gives one. Runs without a page, so it can be tested. */
export function readGltf(file: ArrayBuffer): Omit<Model, 'tex'> & { pictures: (Blob | null)[] } {
  const v = new DataView(file); if (v.byteLength < 20 || v.getUint32(0, true) !== 0x46546c67) throw new Error('not a glb');
  let j: J = {}, bin = new Uint8Array(0);
  for (let o = 12; o + 8 <= v.byteLength;) { const n = v.getUint32(o, true), k = v.getUint32(o + 4, true); if (o + 8 + n > v.byteLength) throw new Error('cut short'); const part = new Uint8Array(file, o + 8, n); if (k === 0x4e4f534a) j = JSON.parse(new TextDecoder().decode(part)); else if (k === 0x4e4942) bin = part; o += 8 + n; }
  if (j.extensionsRequired?.some((e: string) => /draco|meshopt/i.test(e))) throw new Error('packed');
  const view = (i: number) => { const b = j.bufferViews[i], from = b.byteOffset ?? 0; if (b.buffer || from + b.byteLength > bin.length) throw new Error('bad view'); return bin.subarray(from, from + b.byteLength); };
  const raw = (vi: number, off: number, type: number, n: number, count: number, norm: boolean, stride?: number): Float64Array | Float32Array => {
    const d = view(vi), dv = new DataView(d.buffer, d.byteOffset, d.byteLength), by = ({ 5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4 } as J)[type], step = stride ?? by * n, o = new Float64Array(count * n);
    if (!by || off + step * (count - 1) + by * n > d.byteLength) throw new Error('bad accessor');
    const g = ({ 5120: (p: number) => dv.getInt8(p) / (norm ? 127 : 1), 5121: (p: number) => dv.getUint8(p) / (norm ? 255 : 1), 5122: (p: number) => dv.getInt16(p, true) / (norm ? 32767 : 1), 5123: (p: number) => dv.getUint16(p, true) / (norm ? 65535 : 1), 5125: (p: number) => dv.getUint32(p, true), 5126: (p: number) => dv.getFloat32(p, true) } as Record<number, (p: number) => number>)[type];
    for (let i = 0; i < count; i++) for (let k = 0; k < n; k++) o[i * n + k] = g(off + i * step + k * by);
    return o;
  };
  const kept = new Map<number, ArrayLike<number>>();
  const read = (i: number): ArrayLike<number> => {
    const had = kept.get(i); if (had) return had;
    const a = j.accessors[i], n = SIZE[a.type]; if (!n || a.count > 4e6) throw new Error('bad accessor');
    const o = a.bufferView == null ? new Float64Array(a.count * n) : raw(a.bufferView, a.byteOffset ?? 0, a.componentType, n, a.count, !!a.normalized, j.bufferViews[a.bufferView].byteStride);
    if (a.sparse) { const s = a.sparse, at = raw(s.indices.bufferView, s.indices.byteOffset ?? 0, s.indices.componentType, 1, s.count, false), x = raw(s.values.bufferView, s.values.byteOffset ?? 0, a.componentType, n, s.count, !!a.normalized); at.forEach((p, q) => { for (let k = 0; k < n; k++) o[p * n + k] = x[q * n + k]; }); }
    kept.set(i, o); return o;
  };

  // --- bones: every node, parents first
  const nodes: J[] = j.nodes ?? [], up = new Map<number, number>(); nodes.forEach((n, i) => (n.children ?? []).forEach((c: number) => up.set(c, i)));
  const world: number[][] = [], order: number[] = [];
  const walk = (i: number, m: number[]) => { if (world[i]) return; world[i] = mat(m, local(nodes[i])); order.push(i); for (const c of nodes[i].children ?? []) walk(c, world[i]); };
  nodes.forEach((_, i) => { if (!up.has(i)) walk(i, [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]); });
  const v0 = j.extensions?.VRM, v1 = j.extensions?.VRMC_vrm, roles = new Map<number, Role>();
  for (const b of v0?.humanoid?.humanBones ?? []) if (VRM[b.bone]) roles.set(b.node, VRM[b.bone]);
  for (const [k, b] of Object.entries<J>(v1?.humanoid?.humanBones ?? {})) if (VRM[k]) roles.set(b.node, VRM[k]);
  if (!roles.size) { const had = new Set<Role>(); order.forEach(i => { const r = roleOf(String(nodes[i].name ?? '')); if (r && !had.has(r)) { had.add(r); roles.set(i, r); } }); }
  // VRM 0 looks the other way
  const s = v0 ? -1 : 1, at = new Map(order.map((n, i) => [n, i]));
  const bones: Bone[] = order.map(i => ({ name: String(nodes[i].name ?? i), parent: up.has(i) ? at.get(up.get(i)!)! : -1, at: [world[i][12] * s, world[i][13], world[i][14] * s], role: roles.get(i) }));
  bones.forEach(b => { if (/index|middle|ring|little|pinky/i.test(b.name) && !/end$/i.test(b.name) && !/^(Tail|Halo)/.test(b.name)) for (let p = b.parent; p >= 0; p = bones[p].parent) { const r = bones[p].role; if (r === 'handL' || r === 'handR') { b.finger = r === 'handL' ? 1 : -1; break; } } });
  const swing = (n: number, firm: number) => { const go = (i: number, top: boolean) => { const b = bones[at.get(i)!]; if (b.role) return; b.soft = top ? 0 : firm; for (const c of nodes[i].children ?? []) go(c, false); }; if (nodes[n]) go(n, true); };
  for (const g of v0?.secondaryAnimation?.boneGroups ?? []) for (const n of g.bones ?? []) swing(n, Math.min(0.95, 0.12 + (g.stiffiness ?? 0.5) * 0.35));
  for (const g of j.extensions?.VRMC_springBone?.springs ?? []) if (g.joints?.length) swing(g.joints[0].node, Math.min(0.95, 0.12 + (g.joints[0].stiffness ?? 0.5) * 0.35));

  // what hangs, in a file without such words: chains named for it
  if (!bones.some(b => b.soft !== undefined)) order.forEach(i => { const n = String(nodes[i].name ?? ''), hangs = (x: string) => /^(HairJoint|Tail_|J_Sec)|hair|skirt|cloth|ribbon|cape|ponytail/i.test(x); if (hangs(n) && !(up.has(i) && hangs(String(nodes[up.get(i)!].name ?? '')))) swing(i, /^HairJoint|hair/i.test(n) ? 0.5 : 0.3); });

  // --- the surface: only the points something is drawn with, one list for each material
  const P: number[] = [], N: number[] = [], U: number[] = [], JO: number[] = [], W: number[] = [], by = new Map<number, number[]>(), put1 = new Map<string, Map<number, number>>(), moves = new Map<string, Map<number, V3>>();
  // which shape of which mesh makes which face
  const wants = new Map<string, [string, number][]>(), want = (mesh: number, i: number, name: string, w: number) => { const k = mesh + ':' + i; wants.set(k, [...(wants.get(k) ?? []), [name, w]]); };
  for (const g of v0?.blendShapeMaster?.blendShapeGroups ?? []) { const f = FACES[String(g.presetName).toLowerCase()] ?? FACES[String(g.name).toLowerCase()]; if (f) for (const b of g.binds ?? []) want(b.mesh, b.index, f, b.weight / 100); }
  for (const [k, g] of Object.entries<J>(v1?.expressions?.preset ?? {})) { const f = FACES[k.toLowerCase()]; if (f) for (const b of g.morphTargetBinds ?? []) want(nodes[b.node]?.mesh, b.index, f, b.weight); }
  if (!wants.size) (j.meshes ?? []).forEach((m: J, k: number) => (m.extras?.targetNames ?? []).forEach((t: string, i: number) => { const f = FACES[t.toLowerCase()] ?? (Object.values(FACES).includes(t) ? t : undefined); if (f) want(k, i, f, 1); }));
  order.forEach(ni => {
    const n = nodes[ni]; if (n.mesh == null) return;
    const skin = n.skin == null ? null : j.skins[n.skin], inv = skin?.inverseBindMatrices != null ? read(skin.inverseBindMatrices) : null;
    const rest: number[][] | null = skin && skin.joints.map((b: number, i: number) => (inv ? mat(world[b], Array.prototype.slice.call(inv, i * 16, i * 16 + 16)) : world[b]));
    for (const p of j.meshes[n.mesh].primitives) {
      if ((p.mode ?? 4) !== 4 || p.attributes.POSITION == null) continue;
      const a = p.attributes, ps = read(a.POSITION), ns = a.NORMAL == null ? null : read(a.NORMAL), us = a.TEXCOORD_0 == null ? null : read(a.TEXCOORD_0), js = a.JOINTS_0 == null ? null : read(a.JOINTS_0), ws = a.WEIGHTS_0 == null ? null : read(a.WEIGHTS_0);
      const key = ni + ':' + a.POSITION, had = put1.get(key) ?? new Map<number, number>(); put1.set(key, had);
      const list = by.get(p.material ?? 0) ?? []; by.set(p.material ?? 0, list);
      const ix = p.indices == null ? Float64Array.from({ length: ps.length / 3 }, (_, i) => i) : read(p.indices), fresh: [number, number][] = [];
      for (let q = 0; q < ix.length; q++) {
        const i = ix[q]; let o = had.get(i);
        if (o === undefined) {
          if (i * 3 + 2 >= ps.length) throw new Error('bad index');
          o = P.length / 3; had.set(i, o); fresh.push([i, o]);
          let x: V3 = [0, 0, 0], y: V3 = [0, 0, 0]; const p0: V3 = [ps[i * 3], ps[i * 3 + 1], ps[i * 3 + 2]], n0: V3 = ns ? [ns[i * 3], ns[i * 3 + 1], ns[i * 3 + 2]] : [0, 0, 1], jj = [0, 0, 0, 0], ww = [1, 0, 0, 0];
          if (rest && js && ws) { let sum = 0; for (let k = 0; k < 4; k++) sum += ws[i * 4 + k]; sum ||= 1; for (let k = 0; k < 4; k++) { const w = ws[i * 4 + k] / sum, b = js[i * 4 + k]; jj[k] = at.get(skin!.joints[b]) ?? 0; ww[k] = w; if (w) { const e = put(rest[b], p0), f = put(rest[b], n0, 0); x = [x[0] + e[0] * w, x[1] + e[1] * w, x[2] + e[2] * w]; y = [y[0] + f[0] * w, y[1] + f[1] * w, y[2] + f[2] * w]; } } }
          else { x = put(world[ni], p0); y = put(world[ni], n0, 0); jj[0] = at.get(ni)!; }
          const l = Math.hypot(...y) || 1; P.push(x[0] * s, x[1], x[2] * s); N.push((y[0] / l) * s, y[1] / l, (y[2] / l) * s); U.push(us ? us[i * 2] : 0, us ? us[i * 2 + 1] : 0); JO.push(...jj); W.push(...ww);
        }
        list.push(o);
      }
      (p.targets ?? []).forEach((t: J, i: number) => { const w = wants.get(n.mesh + ':' + i); if (!w || t.POSITION == null) return; const d = read(t.POSITION); for (const [name, k] of w) { const m = moves.get(name) ?? new Map<number, V3>(); moves.set(name, m); for (const [from, to] of fresh) { const e: V3 = [d[from * 3], d[from * 3 + 1], d[from * 3 + 2]]; if (Math.abs(e[0]) + Math.abs(e[1]) + Math.abs(e[2]) < 1e-6) continue; const was = m.get(to) ?? [0, 0, 0]; m.set(to, [was[0] + e[0] * k * s, was[1] + e[1] * k, was[2] + e[2] * k * s]); } } });
    }
  });
  if (!P.length) throw new Error('empty');
  const index: number[] = [], mats: (Mat & { q: number })[] = [];
  for (const [i, list] of by) {
    const m: J = j.materials?.[i] ?? {}, t: J = v0?.materialProperties?.[i] ?? {}, mt: J = m.extensions?.VRMC_materials_mtoon ?? {}, pbr = m.pbrMetallicRoughness ?? {}, c = t.vectorProperties?._Color ?? pbr.baseColorFactor ?? [1, 1, 1, 1], sh = t.vectorProperties?._ShadeColor ?? mt.shadeColorFactor;
    const tx = t.textureProperties?._MainTex ?? pbr.baseColorTexture?.index, wide = t.floatProperties?._OutlineWidthMode ? t.floatProperties._OutlineWidth ?? 0 : mt.outlineWidthMode && mt.outlineWidthMode !== 'none' ? 0.1 : 0, blend = m.alphaMode === 'BLEND';
    mats.push({ name: String(m.name ?? i), color: [c[0], c[1], c[2]], alpha: c[3] ?? 1, shade: sh ? [sh[0], sh[1], sh[2]] : undefined, tex: tx == null ? undefined : j.textures?.[tx]?.source, cut: m.alphaMode === 'MASK' ? m.alphaCutoff ?? 0.5 : undefined, both: !!m.doubleSided, line: wide > 0 && !blend ? 1 : 0, from: index.length, count: list.length, q: t.renderQueue ?? (blend ? 3000 : 2000) });
    for (const x of list) index.push(x);
  }
  mats.sort((a, b) => a.q - b.q);
  // stands on the ground, in metres
  let low = Infinity, top = -Infinity; for (let i = 1; i < P.length; i += 3) { low = Math.min(low, P[i]); top = Math.max(top, P[i]); }
  const pictures = (j.images ?? []).map((m: J) => (m.bufferView == null ? null : new Blob([view(m.bufferView).slice()], { type: m.mimeType ?? 'image/png' })));
  const used = new Set(mats.map(m => m.tex));
  const morphs: Morph[] = [...moves].map(([name, m]) => ({ name, index: Uint32Array.from(m.keys()), delta: Float32Array.from([...m.values()].flat()) }));
  return { pos: Float32Array.from(P), nor: Float32Array.from(N), uv: Float32Array.from(U), joint: Uint16Array.from(JO), weight: Float32Array.from(W), index: Uint32Array.from(index), mats, bones, morphs, tall: top - Math.min(0, low), pictures: pictures.map((p: Blob | null, i: number) => (used.has(i) ? p : null)) };
}
/** A figure from a file, its pictures no larger than `most`: a pet is small on the screen and the graphics card is the person's. */
export async function gltfModel(file: ArrayBuffer, most = 1024): Promise<Model> {
  const { pictures, ...m } = readGltf(file);
  return { ...m, tex: await Promise.all(pictures.map(p => (p ? picture(p, most) : null))) };
}
export async function picture(b: Blob, most: number): Promise<ImageBitmap | null> {
  try { const i = await createImageBitmap(b, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' }), k = most / Math.max(i.width, i.height); if (k >= 1) return i; const o = await createImageBitmap(i, { resizeWidth: Math.max(1, Math.round(i.width * k)), resizeHeight: Math.max(1, Math.round(i.height * k)), resizeQuality: 'high', premultiplyAlpha: 'none' }); i.close(); return o; } catch { return null; }
}
