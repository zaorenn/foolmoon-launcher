// Writes every picture the FoolMoon apps wear, from the drawings in icons.mjs: the launcher's own
// icon (src-tauri/icons, assets), the other apps' (crates/foolmoon-core/kit/icons) and the picture
// beside the first and last page of their installer. The browser of the UI tests does the painting.
//
//   node scripts/kit.mjs [sheet.png]
import { mkdirSync, writeFileSync } from 'node:fs';
import { deflateSync, crc32 } from 'node:zlib';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';
import { icon, side, SIGNS } from './icons.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..'), KIT = join(ROOT, 'crates/foolmoon-core/kit'), OWN = join(ROOT, 'src-tauri/icons');

function png(px, w, h) {
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) px.copy(raw, y * (w * 4 + 1) + 1, y * w * 4, (y + 1) * w * 4);
  const part = (t, d) => { const x = Buffer.concat([Buffer.from(t), d]), l = Buffer.alloc(4), c = Buffer.alloc(4); l.writeUInt32BE(d.length); c.writeUInt32BE(crc32(x)); return Buffer.concat([l, x, c]); };
  const head = Buffer.alloc(13); head.writeUInt32BE(w, 0); head.writeUInt32BE(h, 4); head[8] = 8; head[9] = 6;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), part('IHDR', head), part('IDAT', deflateSync(raw, { level: 9 })), part('IEND', Buffer.alloc(0))]);
}
/** Plain pixels for the small sizes (the resource compiler and old parts of Windows want them), PNG for 256. */
function ico(pics) {
  const head = Buffer.alloc(6 + pics.length * 16); head.writeUInt16LE(1, 2); head.writeUInt16LE(pics.length, 4);
  let at = head.length; const body = [];
  pics.forEach(([s, px], i) => {
    let d;
    if (s >= 256) d = png(px, s, s);
    else {
      const mask = Math.ceil(s / 32) * 4 * s;
      d = Buffer.alloc(40 + s * s * 4 + mask);
      d.writeUInt32LE(40, 0); d.writeInt32LE(s, 4); d.writeInt32LE(s * 2, 8); d.writeUInt16LE(1, 12); d.writeUInt16LE(32, 14); d.writeUInt32LE(s * s * 4 + mask, 20);
      for (let y = 0; y < s; y++) for (let x = 0; x < s; x++) { const o = (y * s + x) * 4, q = 40 + ((s - 1 - y) * s + x) * 4; d[q] = px[o + 2]; d[q + 1] = px[o + 1]; d[q + 2] = px[o]; d[q + 3] = px[o + 3]; }
    }
    const e = 6 + i * 16; head[e] = s % 256; head[e + 1] = s % 256; head.writeUInt16LE(1, e + 4); head.writeUInt16LE(32, e + 6); head.writeUInt32LE(d.length, e + 8); head.writeUInt32LE(at, e + 12);
    at += d.length; body.push(d);
  });
  return Buffer.concat([head, ...body]);
}
/** macOS' container: PNGs with a name for their size. */
function icns(pics) {
  const body = pics.map(([name, s, px]) => { const p = png(px, s, s), h = Buffer.alloc(8); h.write(name); h.writeUInt32BE(p.length + 8, 4); return Buffer.concat([h, p]); });
  const head = Buffer.alloc(8); head.write('icns'); head.writeUInt32BE(8 + body.reduce((n, b) => n + b.length, 0), 4);
  return Buffer.concat([head, ...body]);
}

const browser = await chromium.launch(), page = await browser.newPage();
/** The drawing at w × h, as RGBA. */
const paint = async (svg, w, h = w) => Buffer.from(await page.evaluate(async ([src, w, h]) => {
  const i = new Image(w, h); i.src = src; await i.decode();
  const c = new OffscreenCanvas(w, h), g = c.getContext('2d'); g.drawImage(i, 0, 0, w, h);
  const d = g.getImageData(0, 0, w, h).data; let s = ''; for (let k = 0; k < d.length; k += 32768) s += String.fromCharCode(...d.subarray(k, k + 32768));
  return btoa(s);
}, ['data:image/svg+xml;base64,' + Buffer.from(svg.replace('width="256" height="256"', `width="${w}" height="${h}"`)).toString('base64'), w, h]), 'base64');
const SMALL = 24, SIZES = [16, 20, 24, 32, 40, 48, 64, 256];

mkdirSync(join(KIT, 'icons'), { recursive: true });
for (const id of Object.keys(SIGNS)) {
  const big = icon(id), small = icon(id, { small: true }), at = s => paint(s <= SMALL ? small : big, s);
  const pics = []; for (const s of SIZES) pics.push([s, await at(s)]);
  if (id === 'setup') { writeFileSync(join(KIT, 'setup.ico'), ico(pics)); continue; }
  if (id === 'launcher') {
    writeFileSync(join(OWN, 'icon.ico'), ico(pics));
    for (const [name, s] of [['32x32', 32], ['64x64', 64], ['128x128', 128], ['128x128@2x', 256], ['icon', 512]]) writeFileSync(join(OWN, name + '.png'), png(await at(s), s, s));
    const mac = []; for (const [n, s] of [['ic11', 32], ['ic12', 64], ['ic07', 128], ['ic08', 256], ['ic09', 512]]) mac.push([n, s, await at(s)]);
    writeFileSync(join(OWN, 'icon.icns'), icns(mac));
    writeFileSync(join(ROOT, 'assets/icon.svg'), big);
  } else {
    writeFileSync(join(KIT, 'icons', id + '.ico'), ico(pics));
    writeFileSync(join(KIT, 'icons', id + '.png'), png(pics.at(-1)[1], 256, 256));
  }
  writeFileSync(join(KIT, 'icons', id + '.svg'), big);
  writeFileSync(join(KIT, 'icons', id + '-small.svg'), small);
  writeFileSync(join(KIT, 'icons', id + '-white.svg'), icon(id, { stone: 'light' }));
}

// the installer's page: NSIS wants a bitmap without transparency
const W = 328, H = 628, lay = await paint(side(W, H), W, H);
const row = Math.ceil((W * 3) / 4) * 4, bmp = Buffer.alloc(54 + row * H);
bmp.write('BM'); bmp.writeUInt32LE(bmp.length, 2); bmp.writeUInt32LE(54, 10); bmp.writeUInt32LE(40, 14); bmp.writeInt32LE(W, 18); bmp.writeInt32LE(H, 22); bmp.writeUInt16LE(1, 26); bmp.writeUInt16LE(24, 28); bmp.writeUInt32LE(row * H, 34);
for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { const o = (y * W + x) * 4, q = 54 + (H - 1 - y) * row + x * 3; bmp[q] = lay[o + 2]; bmp[q + 1] = lay[o + 1]; bmp[q + 2] = lay[o]; }
writeFileSync(join(KIT, 'side.bmp'), bmp);

// a sheet to look at, when asked for
if (process.argv[2]) {
  const ids = Object.keys(SIGNS), url = s => 'data:image/svg+xml;base64,' + Buffer.from(s).toString('base64');
  const rows = (stone, bg) => `<div style="background:${bg};padding:14px;display:grid;grid-template-columns:repeat(${ids.length},1fr);gap:8px;justify-items:center;align-items:end">${[104, 48, 32, 24, 16].map(s => ids.map(i => `<img src="${url(icon(i, { stone, small: s <= SMALL }))}" width="${s}" height="${s}">`).join('')).join('')}</div>`;
  await page.setViewportSize({ width: 1300, height: 600 });
  await page.setContent(`<body style="margin:0">${rows('dark', '#202020')}${rows('dark', '#EDEDF0')}${rows('light', '#202020')}${rows('light', '#EDEDF0')}<img src="${url(side(W, H))}">`);
  await page.waitForFunction(() => [...document.images].every(i => i.complete));
  await page.screenshot({ path: process.argv[2], fullPage: true });
}
await browser.close();
