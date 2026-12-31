// A .tga picture, which games keep their figures' colours in and no browser reads, as a .png.
const CRC = Uint32Array.from({ length: 256 }, (_, n) => { for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1; return n >>> 0; });
const chunk = (name: string, d: Uint8Array) => {
  const o = new Uint8Array(d.length + 12), v = new DataView(o.buffer); v.setUint32(0, d.length); for (let i = 0; i < 4; i++) o[4 + i] = name.charCodeAt(i); o.set(d, 8);
  let c = 0xffffffff; for (let i = 4; i < d.length + 8; i++) c = CRC[(c ^ o[i]) & 255] ^ (c >>> 8); v.setUint32(d.length + 8, (c ^ 0xffffffff) >>> 0); return o;
};

/** null when it is no picture of this kind: the format has no mark of its own, so everything it says is checked. */
export async function tgaPng(b: Uint8Array): Promise<Uint8Array | null> {
  if (b.length < 19) return null;
  const type = b[2], w = b[12] | (b[13] << 8), h = b[14] | (b[15] << 8), n = b[16] >> 3, packed = type >= 9, grey = type === 3 || type === 11; let p = 18 + b[0];
  if (b[1] !== 0 || ![2, 3, 10, 11].includes(type) || !w || !h || w > 8192 || h > 8192 || b[16] !== (grey ? 8 : n === 4 ? 32 : 24)) return null;
  const px = new Uint8Array(w * h * n);
  if (!packed) { if (p + px.length > b.length) return null; px.set(b.subarray(p, p + px.length)); }
  else for (let o = 0; o < px.length;) {
    if (p >= b.length) return null;
    const c = b[p++], len = ((c & 127) + 1) * n, take = c & 128 ? n : len; if (o + len > px.length || p + take > b.length) return null;
    for (let i = 0; i < len; i++) px[o + i] = b[p + (i % take)]; o += len; p += take;
  }
  // rows from the top, each with a leading 0 (no filter), blue and red changed over
  const rows = new Uint8Array((w * n + 1) * h), down = b[17] & 32, left = b[17] & 16;
  for (let y = 0; y < h; y++) for (let x = 0, from = (down ? y : h - 1 - y) * w, to = y * (w * n + 1) + 1; x < w; x++) {
    const s = (from + (left ? w - 1 - x : x)) * n, d = to + x * n;
    if (n === 1) rows[d] = px[s]; else { rows[d] = px[s + 2]; rows[d + 1] = px[s + 1]; rows[d + 2] = px[s]; if (n === 4) rows[d + 3] = px[s + 3]; }
  }
  const head = new Uint8Array(13), v = new DataView(head.buffer); v.setUint32(0, w); v.setUint32(4, h); head[8] = 8; head[9] = n === 1 ? 0 : n === 3 ? 2 : 6;
  const data = new Uint8Array(await new Response(new Blob([rows]).stream().pipeThrough(new CompressionStream('deflate'))).arrayBuffer());
  return new Uint8Array(await new Blob([new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', data), chunk('IEND', new Uint8Array(0))] as BlobPart[]).arrayBuffer());
}
