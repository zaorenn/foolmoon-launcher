// Turns a binary .fbx into the .glb that gltf.ts reads, once, when somebody brings it: its skeleton, skin, colours, pictures and the faces it can make.
// The figure is put into the pose it was bound in, set upright in metres, and turned to face us.
import { FACES, mat, readGltf } from './gltf';
import { smooth } from './model';
import { tgaPng } from './tga';

type Node = { name: string; props: unknown[]; kids: Node[] };
type M = number[];
const ONE: M = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1], MOST = 300e6;
const inflate = async (b: Uint8Array, size: number) => {
  const r = new Blob([b as BlobPart]).stream().pipeThrough(new DecompressionStream('deflate')).getReader(), o = new Uint8Array(size); let at = 0;
  for (;;) { const { done, value } = await r.read(); if (done) break; if (at + value.length > size) { void r.cancel(); throw new Error('bad array'); } o.set(value, at); at += value.length; }
  if (at !== size) throw new Error('bad array'); return o;
};

/** The file's tree. Lengths are checked against the file, packed lists against what they say they hold. */
async function parse(file: ArrayBuffer): Promise<Node[]> {
  const v = new DataView(file), u8 = new Uint8Array(file), td = new TextDecoder(), wide = v.byteLength > 27 && v.getUint32(23, true) >= 7500; let sum = 0;
  if (td.decode(u8.subarray(0, 18)) !== 'Kaydara FBX Binary') throw new Error('not a binary fbx');
  const num = (o: number) => (wide ? Number(v.getBigUint64(o, true)) : v.getUint32(o, true)), w = wide ? 8 : 4;
  const list = async (from: number, to: number, deep: number): Promise<Node[]> => {
    const out: Node[] = [];
    for (let o = from; o + w * 3 + 1 <= to;) {
      const end = num(o), n = num(o + w), size = u8[o + w * 3]; if (!end) break;
      let p = o + w * 3 + 1 + size; if (end > to || end <= o || p > end || deep > 60) throw new Error('cut short');
      const name = td.decode(u8.subarray(p - size, p)), props: unknown[] = [];
      for (let i = 0; i < n; i++) {
        const k = String.fromCharCode(u8[p++]);
        if (k === 'S' || k === 'R') { const l = v.getUint32(p, true); p += 4; if (p + l > end) throw new Error('cut short'); const b = u8.subarray(p, p + l); props.push(k === 'S' ? td.decode(b) : b); p += l; }
        else if (k === 'C' || k === 'B') props.push(u8[p++]);
        else if (k === 'Y') { props.push(v.getInt16(p, true)); p += 2; } else if (k === 'I') { props.push(v.getInt32(p, true)); p += 4; } else if (k === 'F') { props.push(v.getFloat32(p, true)); p += 4; }
        else if (k === 'D') { props.push(v.getFloat64(p, true)); p += 8; } else if (k === 'L') { props.push(Number(v.getBigInt64(p, true))); p += 8; }
        else {
          const by = ({ f: 4, d: 8, l: 8, i: 4, b: 1, c: 1 } as Record<string, number>)[k], count = v.getUint32(p, true), packed = v.getUint32(p + 4, true), l = v.getUint32(p + 8, true); p += 12;
          if (!by || p + l > end || (sum += count * by) > MOST) throw new Error('bad array');
          const b = packed ? await inflate(u8.subarray(p, p + l), count * by) : u8.slice(p, p + count * by); p += l;
          if (b.length !== count * by) throw new Error('bad array');
          props.push(k === 'f' ? new Float32Array(b.buffer) : k === 'd' ? new Float64Array(b.buffer) : k === 'i' ? new Int32Array(b.buffer) : k === 'l' ? Float64Array.from(new BigInt64Array(b.buffer), Number) : b);
        }
      }
      out.push({ name, props, kids: p < end ? await list(p, end, deep + 1) : [] }); o = end;
    }
    return out;
  };
  return list(27, v.byteLength, 0);
}

const kid = (n: Node | undefined, name: string) => n?.kids.find(k => k.name === name);
const nums = (n: Node | undefined, name: string) => (kid(n, name)?.props[0] ?? []) as ArrayLike<number>;
const prop = (n: Node | undefined, name: string) => kid(n, 'Properties70')?.kids.find(k => k.props[0] === name)?.props.slice(4) as number[] | undefined;
const title = (n: Node) => String(n.props[1] ?? '').split('\0')[0].replace(/^.*::/, '');
const move = (t: ArrayLike<number>, k = 1): M => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, t[0] * k, t[1] * k, t[2] * k, 1];
const size = (s: ArrayLike<number>): M => [s[0], 0, 0, 0, 0, s[1], 0, 0, 0, 0, s[2], 0, 0, 0, 0, 1];
const times = (...m: M[]) => m.reduce((a, b) => mat(a, b));
const turned = (d: ArrayLike<number>, order = 0): M => {
  const ax = (i: number): M => { const a = (d[i] * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a); return i === 0 ? [1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1] : i === 1 ? [c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1] : [c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]; };
  const [a, b, c] = [[0, 1, 2], [0, 2, 1], [1, 2, 0], [1, 0, 2], [2, 0, 1], [2, 1, 0]][order] ?? [0, 1, 2]; return times(ax(c), ax(b), ax(a));
};
/** The way back of a matrix without a slant (its last row is 0 0 0 1). */
const back = (m: ArrayLike<number>): M => {
  const [a, b, c, , d, e, f, , g, h, i, , x, y, z] = Array.from(m), A = e * i - f * h, B = f * g - d * i, C = d * h - e * g, det = a * A + b * B + c * C; if (!det) return ONE;
  const r = [A, c * h - b * i, b * f - c * e, 0, B, a * i - c * g, c * d - a * f, 0, C, b * g - a * h, a * e - b * d, 0].map(q => q / det);
  return [...r, -(r[0] * x + r[4] * y + r[8] * z), -(r[1] * x + r[5] * y + r[9] * z), -(r[2] * x + r[6] * y + r[10] * z), 1];
};
const local = (n: Node): M => {
  const p = (k: string, d = [0, 0, 0]) => prop(n, k) ?? d, rp = p('RotationPivot'), sp = p('ScalingPivot');
  return times(move(p('Lcl Translation')), move(p('RotationOffset')), move(rp), turned(p('PreRotation')), turned(p('Lcl Rotation'), prop(n, 'RotationOrder')?.[0]), back(turned(p('PostRotation'))), move(rp, -1), move(p('ScalingOffset')), move(sp), size(p('Lcl Scaling', [1, 1, 1])), move(sp, -1));
};
const stem = (s: string) => s.split(/[\\/]/).pop()!.replace(/\.\w+$/, '').toLowerCase();
const kind = (b: Uint8Array) => (b[0] === 0x89 && b[1] === 0x50 ? 'image/png' : b[0] === 0xff && b[1] === 0xd8 ? 'image/jpeg' : b[0] === 0x52 && b[8] === 0x57 ? 'image/webp' : '');
/** What a picture and its material share once the words a game puts around the name are gone: T_Rin_Face_D and MI_Rin_Face. */
const bare = (s: string) => stem(s + '.x').replace(/^(t|tex|mi|m|mat|material)_/, '').replace(/_(d|diffuse|basecolor|base_color|albedo|color|col|mat|inst)$/, '');

/** `picked`: pictures the person picked along with it, for a file that only names its own. */
export async function fbxGlb(file: ArrayBuffer, picked: { name: string; data: ArrayBuffer }[] = []): Promise<ArrayBuffer> {
  const top = await parse(file), objects = top.find(n => n.name === 'Objects')?.kids ?? [], set = top.find(n => n.name === 'GlobalSettings'), byId = new Map(objects.map(n => [n.props[0] as number, n]));
  const below = new Map<number, { n: Node; id: number; as: string }[]>(), above = new Map<number, number>();
  for (const c of top.find(n => n.name === 'Connections')?.kids ?? []) { const [, a, b, as] = c.props as [string, number, number, string?], n = byId.get(a); if (!n) continue; below.set(b, [...(below.get(b) ?? []), { n, id: a, as: as ?? '' }]); if (n.name === 'Model' && (b === 0 || byId.get(b)?.name === 'Model')) above.set(a, b); }
  const under = (id: number, name: string, sort?: string) => (below.get(id) ?? []).filter(c => c.n.name === name && (!sort || c.n.props[2] === sort));

  const beside = await Promise.all(picked.map(async p => { const b = new Uint8Array(p.data); return { name: p.name, data: (kind(b) ? null : await tgaPng(b)) ?? b }; }));
  for (const n of objects) if (n.name === 'Video') { const c = kid(n, 'Content'), raw = c?.props[0]; if (c && raw instanceof Uint8Array && raw.length && !kind(raw)) c.props[0] = (await tgaPng(raw)) ?? raw; }

  // where every bone stood when the skin was bound to it
  const bound = new Map<number, M>(), all = objects.filter(n => n.name === 'Model').map(n => n.props[0] as number), world = new Map<number, M>();
  for (const n of objects) if (n.name === 'Deformer' && n.props[2] === 'Cluster') { const l = nums(n, 'TransformLink'), b = under(n.props[0] as number, 'Model')[0]; if (b && l.length === 16) bound.set(b.id, Array.from(l)); }
  const stands = (id: number, deep = 0): M => { let m = world.get(id); if (!m) { if (deep > 500) throw new Error('goes round'); const up = above.get(id), n = byId.get(id)!; m = bound.get(id) ?? (up ? mat(stands(up, deep + 1), local(n)) : local(n)); world.set(id, m); } return m; };
  const nodes = [{ name: 'fbx', children: [] as number[], matrix: ONE }, ...all.map(id => { const up = above.get(id); return { name: title(byId.get(id)!), children: [] as number[], matrix: up ? mat(back(stands(up)), stands(id)) : stands(id) } as { name: string; children: number[]; matrix: M; mesh?: number; skin?: number }; })] as { name: string; children: number[]; matrix: M; mesh?: number; skin?: number }[];
  const at = new Map(all.map((id, i) => [id, i + 1])); all.forEach(id => nodes[at.get(above.get(id) ?? 0) ?? 0].children.push(at.get(id)!));

  const bin: Uint8Array[] = [], views: object[] = [], accessors: object[] = []; let long = 0;
  const store = (b: Uint8Array) => { views.push({ buffer: 0, byteOffset: long, byteLength: b.length }); const pad = (4 - (b.length % 4)) % 4; bin.push(b, new Uint8Array(pad)); long += b.length + pad; return views.length - 1; };
  const acc = (a: Float32Array | Uint16Array | Uint32Array, type: string, n: number) => { accessors.push({ bufferView: store(new Uint8Array(a.buffer, a.byteOffset, a.byteLength)), componentType: a instanceof Float32Array ? 5126 : a instanceof Uint16Array ? 5123 : 5125, count: a.length / n, type }); return accessors.length - 1; };

  // --- colours and pictures
  const images: object[] = [], textures: object[] = [], drawn = new Map<unknown, number>(), materials: object[] = [{ name: 'plain', doubleSided: true }], matAt = new Map<number, number>();
  const image = (b: Uint8Array, key: unknown) => { let i = drawn.get(key); if (i === undefined) { images.push({ bufferView: store(b), mimeType: kind(b) }); i = textures.push({ source: images.length - 1 }) - 1; drawn.set(key, i); } return i; };
  const near = (s: string) => beside.find(p => stem(p.name) === s && kind(p.data)) ?? beside.find(p => bare(stem(p.name)) === bare(s) && kind(p.data));
  const material = (id: number, n: Node) => {
    let i = matAt.get(id); if (i !== undefined) return i;
    const tx = under(id, 'Texture'), t = tx.find(c => /diffuse|base_?color/i.test(c.as)) ?? tx.find(c => !/normal|bump|spec|rough|metal|emis|transpar|opac|gloss|shin|reflect|ambient/i.test(c.as)); let tex: number | undefined;
    if (t) {
      const vid = under(t.id, 'Video')[0], raw = kid(vid?.n, 'Content')?.props[0]; if (raw instanceof Uint8Array && kind(raw)) tex = image(raw, vid!.id);
      if (tex === undefined) for (const from of [t.n, vid?.n]) for (const k of ['RelativeFilename', 'FileName', 'Filename']) { const s = kid(from, k)?.props[0], p = s ? near(stem(String(s))) : undefined; if (p && tex === undefined) tex = image(p.data, p); }
    }
    if (tex === undefined) { const p = near(stem(title(n))); if (p) tex = image(p.data, p); }
    const c = prop(n, 'DiffuseColor') ?? prop(n, 'Diffuse') ?? [0.8, 0.8, 0.8], cut = tx.some(c => /transpar|opac/i.test(c.as));
    i = materials.push({ name: title(n), doubleSided: true, ...(cut && { alphaMode: 'MASK', alphaCutoff: 0.5 }), pbrMetallicRoughness: { baseColorFactor: tex === undefined ? [c[0], c[1], c[2], 1] : [1, 1, 1, 1], ...(tex !== undefined && { baseColorTexture: { index: tex } }) } }) - 1;
    matAt.set(id, i); return i;
  };

  // --- the surface: corners that agree in everything become one point
  const meshes: object[] = [], skins: object[] = [];
  for (const id of all) for (const { n: g, id: gid } of under(id, 'Geometry', 'Mesh')) {
    const ps = nums(g, 'Vertices'), poly = nums(g, 'PolygonVertexIndex'), count = ps.length / 3; if (!count || !poly.length) continue;
    const layer = (name: string, data: string, index: string) => { const l = kid(g, name); return l && { d: nums(l, data), ix: kid(l, 'ReferenceInformationType')?.props[0] === 'Direct' ? null : nums(l, index), by: String(kid(l, 'MappingInformationType')?.props[0]) }; };
    const pick = (l: ReturnType<typeof layer>, corner: number, point: number, face: number) => { if (!l) return -1; const k = /^ByPolygonVertex$/.test(l.by) ? corner : /^ByVert/.test(l.by) ? point : l.by === 'ByPolygon' ? face : 0; return l.ix?.length ? l.ix[k] ?? -1 : k; };
    const ln = layer('LayerElementNormal', 'Normals', 'NormalsIndex'), lu = layer('LayerElementUV', 'UV', 'UVIndex'), lm = layer('LayerElementMaterial', 'Materials', '-');
    const own = under(id, 'Material').map(c => material(c.id, c.n)), model = nodes[at.get(id)!], n0 = byId.get(id)!, shift = times(move(prop(n0, 'GeometricTranslation') ?? [0, 0, 0]), turned(prop(n0, 'GeometricRotation') ?? [0, 0, 0]), size(prop(n0, 'GeometricScaling') ?? [1, 1, 1]));
    const point: number[] = [], P: number[] = [], N: number[] = [], U: number[] = [], seen = new Map<string, number>(), parts = new Map<number, number[]>(); let face = 0, first = 0;
    for (let c = 0; c < poly.length; c++) {
      if (poly[c] >= 0) continue;
      const m = own[lm ? lm.d[lm.by === 'AllSame' ? 0 : face] ?? 0 : 0] ?? 0, list = parts.get(m) ?? []; parts.set(m, list);
      const corners = Array.from({ length: c - first + 1 }, (_, i) => {
        const q = first + i, v = poly[q] < 0 ? ~poly[q] : poly[q], a = pick(ln, q, v, face), b = pick(lu, q, v, face); if (v >= count) throw new Error('bad index');
        const key = `${v}/${ln ? [0, 1, 2].map(k => Math.round((ln.d[a * 3 + k] ?? 0) * 500)) : ''}/${b}`; let o = seen.get(key);
        if (o === undefined) {
          o = point.push(v) - 1; seen.set(key, o); const [x, y, z] = [ps[v * 3], ps[v * 3 + 1], ps[v * 3 + 2]];
          for (let r = 0; r < 3; r++) P.push(shift[r] * x + shift[4 + r] * y + shift[8 + r] * z + shift[12 + r]);
          if (ln) { const [i, j, k] = [0, 1, 2].map(e => ln.d[a * 3 + e] ?? 0); for (let r = 0; r < 3; r++) N.push(shift[r] * i + shift[4 + r] * j + shift[8 + r] * k); }
          U.push(lu ? lu.d[b * 2] ?? 0 : 0, 1 - (lu ? lu.d[b * 2 + 1] ?? 0 : 0));
        }
        return o;
      });
      for (let i = 2; i < corners.length; i++) list.push(corners[0], corners[i - 1], corners[i]);
      face++; first = c + 1;
    }
    if (point.length > 1e6) throw new Error('too fine');
    const pos = Float32Array.from(P), attributes: Record<string, number> = { POSITION: acc(pos, 'VEC3', 3), NORMAL: acc(ln ? Float32Array.from(N) : smooth(pos, Uint32Array.from([...parts.values()].flat())), 'VEC3', 3), TEXCOORD_0: acc(Float32Array.from(U), 'VEC2', 2) };

    const skin = under(gid, 'Deformer', 'Skin')[0];
    if (skin) {
      // the mesh itself is the first joint: it keeps the points no bone holds
      const joints = [at.get(id)!], inv: number[] = [...ONE], holds: [number, number][][] = Array.from({ length: count }, () => []);
      for (const { n: c, id: cid } of under(skin.id, 'Deformer', 'Cluster')) {
        const bone = under(cid, 'Model')[0]; if (!bone) continue; const ix = nums(c, 'Indexes'), ws = nums(c, 'Weights'), t = nums(c, 'Transform');
        inv.push(...(t.length === 16 ? Array.from(t) : mat(back(stands(bone.id)), stands(id)))); const j = joints.push(at.get(bone.id)!) - 1;
        for (let i = 0; i < ix.length; i++) if (ws[i] > 0) holds[ix[i]]?.push([ws[i], j]);
      }
      for (const h of holds) { h.sort((a, b) => b[0] - a[0]); h.length = Math.min(4, h.length); if (!h.length) h.push([1, 0]); }
      const J = new Uint16Array(point.length * 4), W = new Float32Array(point.length * 4); point.forEach((v, i) => holds[v].forEach(([w, j], k) => { J[i * 4 + k] = j; W[i * 4 + k] = w; }));
      Object.assign(attributes, { JOINTS_0: acc(J, 'VEC4', 4), WEIGHTS_0: acc(W, 'VEC4', 4) }); model.skin = skins.push({ joints, inverseBindMatrices: acc(Float32Array.from(inv), 'MAT4', 16) }) - 1;
    }
    const names: string[] = [], targets: object[] = [];
    for (const s of under(gid, 'Deformer', 'BlendShape')) for (const ch of under(s.id, 'Deformer', 'BlendShapeChannel')) {
      const name = title(ch.n).replace(/^.*(\.|Fcl_)/, ''), shape = FACES[name.toLowerCase()] && under(ch.id, 'Geometry', 'Shape').pop(); if (!shape) continue;
      const ix = nums(shape.n, 'Indexes'), d = nums(shape.n, 'Vertices'), to = new Map(Array.from(ix, (v, i) => [v, i])), D = new Float32Array(point.length * 3);
      point.forEach((v, i) => { const k = to.get(v); if (k !== undefined) for (let r = 0; r < 3; r++) D[i * 3 + r] = shift[r] * d[k * 3] + shift[4 + r] * d[k * 3 + 1] + shift[8 + r] * d[k * 3 + 2]; });
      names.push(name); targets.push({ POSITION: acc(D, 'VEC3', 3) });
    }
    model.mesh = meshes.push({ extras: { targetNames: names }, primitives: [...parts].filter(p => p[1].length).map(([m, list]) => ({ attributes, material: m, indices: acc(Uint32Array.from(list), 'SCALAR', 1), targets })) }) - 1;
  }

  // --- upright, facing us, in metres
  const glb = () => {
    const js = new TextEncoder().encode(JSON.stringify({ asset: { version: '2.0' }, nodes: nodes.map(n => ({ ...n, children: n.children.length ? n.children : undefined })), meshes, skins, materials, textures, images, accessors, bufferViews: views, buffers: [{ byteLength: long }] })), a = Math.ceil(js.length / 4) * 4, o = new Uint8Array(28 + a + long).fill(32, 20, 20 + a), v = new DataView(o.buffer);
    [0x46546c67, 2, o.length, a, 0x4e4f534a].forEach((x, i) => v.setUint32(i * 4, x, true)); o.set(js, 20); v.setUint32(20 + a, long, true); v.setUint32(24 + a, 0x4e4942, true); let p = 28 + a; for (const b of bin) { o.set(b, p); p += b.length; } return o.buffer;
  };
  const s = (k: string, d: number) => prop(set, k)?.[0] ?? d, axes = [[s('CoordAxis', 0), s('CoordAxisSign', 1)], [s('UpAxis', 1), s('UpAxisSign', 1)], [s('FrontAxis', 2), s('FrontAxisSign', 1)]], root = [...ONE];
  for (let c = 0; c < 3; c++) for (let r = 0; r < 3; r++) root[c * 4 + r] = axes[r][0] === c ? axes[r][1] : 0;
  nodes[0].matrix = root;
  const seen = readGltf(glb()), by = (r: string) => seen.bones.find(b => b.role === r)?.at, l = by('armL'), r = by('armR'), quarter = l && r ? Math.round(Math.atan2(l[2] - r[2], l[0] - r[0]) / (Math.PI / 2)) * 90 : 0;
  const k = s('UnitScaleFactor', 1) / 100, tall = seen.tall * k; // files often lie about their unit: nobody is a giant or a doll
  nodes[0].matrix = times(size([1, 1, 1].map(() => (tall > 0.5 && tall < 3 ? k : 1.6 / (seen.tall || 1)))), turned([0, quarter, 0]), root);
  return glb();
}
