// Paints every picture the FoolMoon apps wear from the family's drawings (crates/foolmoon-core/kit/icons/*.svg,
// where each has a "-small" for 16 to 24 pixels and a "-white" in one colour): the icons beside them, the
// launcher's own (src-tauri/icons), the picture on the pages of the installers and, for the repositories that
// lie next to this one, the files those apps are built with. The browser of the UI tests does the painting.
//
//   node scripts/kit.mjs [one app's id: only its icons, only in its repository]
import { cpSync, existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { deflateSync, crc32 } from 'node:zlib';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..'), KIT = join(ROOT, 'crates/foolmoon-core/kit'), OWN = join(ROOT, 'src-tauri/icons');
const drawn = (id, kind = '') => readFileSync(join(KIT, 'icons', id + kind + '.svg'), 'utf8');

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

const browser = await chromium.launch({ channel: 'msedge', args: ['--disable-features=msWindowTabManagerPublic'] }), page = await browser.newPage();
/** The drawing at w × h, as RGBA. */
const paint = async (svg, w, h = w) => Buffer.from(await page.evaluate(async ([src, w, h]) => {
  const i = new Image(w, h); i.src = src; await i.decode();
  const c = new OffscreenCanvas(w, h), g = c.getContext('2d'); g.drawImage(i, 0, 0, w, h);
  const d = g.getImageData(0, 0, w, h).data; let s = ''; for (let k = 0; k < d.length; k += 32768) s += String.fromCharCode(...d.subarray(k, k + 32768));
  return btoa(s);
}, ['data:image/svg+xml;base64,' + Buffer.from(svg.replace(/(<svg[^>]*?) width="\d+" height="\d+"/, `$1 width="${w}" height="${h}"`)).toString('base64'), w, h]), 'base64');
const SMALL = 24, SIZES = [16, 20, 24, 32, 40, 48, 64, 256];
const at = (id, s) => paint(drawn(id, s <= SMALL ? '-small' : ''), s);
const pics = async id => { const l = []; for (const s of SIZES) l.push([s, await at(id, s)]); return l; };
const mac = async id => { const l = []; for (const [n, s] of [['ic11', 32], ['ic12', 64], ['ic07', 128], ['ic08', 256], ['ic09', 512]]) l.push([n, s, await at(id, s)]); return icns(l); };
const putPng = async (id, file, s) => writeFileSync(file, png(await at(id, s), s, s));

const IDS = readdirSync(join(KIT, 'icons')).filter(f => /^[a-z]+\.svg$/.test(f)).map(f => f.slice(0, -4)).filter(id => !process.argv[2] || id === process.argv[2]);
for (const id of IDS) {
  const all = await pics(id);
  if (id === 'launcher') {
    writeFileSync(join(OWN, 'icon.ico'), ico(all));
    for (const [name, s] of [['32x32', 32], ['64x64', 64], ['128x128', 128], ['128x128@2x', 256], ['icon', 512]]) await putPng(id, join(OWN, name + '.png'), s);
    writeFileSync(join(OWN, 'icon.icns'), await mac(id));
    writeFileSync(join(ROOT, 'assets/icon.svg'), drawn(id));
    writeFileSync(join(KIT, 'setup.ico'), ico(all));
  } else {
    writeFileSync(join(KIT, 'icons', id + '.ico'), ico(all));
    writeFileSync(join(KIT, 'icons', id + '.png'), png(all.at(-1)[1], 256, 256));
  }
}

// the installers' pictures, in the site's look: the mark huge and cut by the edge on the red, the name in heavy tight letters.
// NSIS wants bitmaps without transparency; both are drawn at twice their size, for sharp screens
const nest = (x, y, box) => drawn('launcher').replace(/^<svg[^>]*>/, `<svg x="${x}" y="${y}" width="${box}" height="${box}" viewBox="0 0 128 128" fill="none">`);
const bitmap = async (file, W, H, inside) => {
  const lay = await paint(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}">${inside}</svg>`, W, H);
  const row = Math.ceil((W * 3) / 4) * 4, bmp = Buffer.alloc(54 + row * H);
  bmp.write('BM'); bmp.writeUInt32LE(bmp.length, 2); bmp.writeUInt32LE(54, 10); bmp.writeUInt32LE(40, 14); bmp.writeInt32LE(W, 18); bmp.writeInt32LE(H, 22); bmp.writeUInt16LE(1, 26); bmp.writeUInt16LE(24, 28); bmp.writeUInt32LE(row * H, 34);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { const o = (y * W + x) * 4, q = 54 + (H - 1 - y) * row + x * 3; bmp[q] = lay[o + 2]; bmp[q + 1] = lay[o + 1]; bmp[q + 2] = lay[o]; }
  writeFileSync(join(KIT, file), bmp);
};
const word = (x, y, size, fill) => `<text x="${x}" y="${y}" font-family="Segoe UI Variable Display,Segoe UI" font-weight="800" font-size="${size}" letter-spacing="${-size * 0.04}" fill="${fill}">FoolMoon</text>`;
await bitmap('side.bmp', 328, 628, `<defs><radialGradient id="page" cx=".78" cy=".3" r=".95"><stop stop-color="#3A1518"/><stop offset=".5" stop-color="#1E1213"/><stop offset="1" stop-color="#151110"/></radialGradient></defs><rect width="328" height="628" fill="url(#page)"/>
  <g fill="none" stroke="#DB3036"><ellipse cx="250" cy="236" rx="330" ry="104" transform="rotate(-24 250 236)" stroke-width="2" opacity=".28"/><ellipse cx="250" cy="236" rx="410" ry="140" transform="rotate(-24 250 236)" stroke-width="1.5" opacity=".14"/></g>
  ${nest(-46, 34, 420)}${word(28, 560, 52, '#F5EEEE')}<rect x="30" y="584" width="64" height="8" rx="4" fill="#DB3036"/>`);
await bitmap('head.bmp', 300, 114, `<rect width="300" height="114" fill="#151110"/>${nest(176, 0, 112)}`);

// what each app keeps of its own mark, in its repository
const OF = {
  moonbrowser: ['moon/engine/main-window.ico', 'moon/content/brand/moonbrowser.svg', ...[16, 32, 48, 64, 128, 256].map(s => `moon/content/brand/icon${s}.png`)],
  moonfiles: ['moonfiles.ico', 'moonfiles.svg', 'moonfiles-small.svg', 'moonfiles.png', 'moonfiles-wordmark.svg', 'peek.ico', 'peek.svg', 'peek-small.svg'].map(f => 'crates/rf-app/assets/' + f),
  moonget: ['assets/moonget.ico', 'assets/moonget.png', 'assets/moonget-256.png', 'assets/moonget.svg', 'crates/moonget/moonget.ico', ...[16, 32, 48, 128].map(s => `extension/icons/${s}.png`)],
  moonnotes: ['app-icon.ico', 'app-icon.png', 'app-icon-352.png', 'app-icon-dev.png'].map(f => 'assets/branding/' + f),
  moontask: ['resources/logo.svg', 'resources/icons/icon.ico', 'resources/icons/32x32.png', ...[16, 20, 24, 30, 32, 36, 40, 42, 48].map(s => `resources/icons/logo-${s}.svg`)],
  moonterm: ['assets/moonterm.ico', 'assets/moonterm.icns', 'assets/moonterm_icon.png', 'assets/moonterm_icon@1024px.png'],
};
for (const [app, files] of Object.entries(OF)) {
  if (process.argv[2] && app !== process.argv[2]) continue;
  const repo = join(ROOT, '..', app);
  if (!existsSync(join(repo, 'foolmoon.json'))) continue;
  cpSync(KIT, join(repo, 'crates/foolmoon-core/kit'), { recursive: true });
  for (const f of files) {
    const file = join(repo, f), id = f.includes('peek') ? 'peek' : app;
    if (!existsSync(file)) { console.error('not there: ' + file); continue; }
    if (f.endsWith('.ico')) writeFileSync(file, ico(await pics(id)));
    else if (f.endsWith('.icns')) writeFileSync(file, await mac(id));
    else if (f.endsWith('.png')) await putPng(id, file, readFileSync(file).readUInt32BE(16));
    else if (f.endsWith('-wordmark.svg')) {
      // the mark is the drawing nested first in it; its names must not meet others in one picture
      const mark = drawn(id).trim().replace(/^<svg[^>]*>/, '<svg x="0" y="0" width="1000" height="1000" viewBox="6 6 116 116" fill="none">').replace(/ id="([^"]+)"/g, ' id="wm-$1"').replace(/url\(#/g, 'url(#wm-');
      writeFileSync(file, readFileSync(file, 'utf8').replace(/<svg x="0" y="0"[\s\S]*?<\/svg>/, () => mark));
    } else { const s = +(f.match(/-(\d+)\.svg$/)?.[1] ?? 0); writeFileSync(file, drawn(id, f.includes('-small') || (s && s <= SMALL) ? '-small' : '').replace('width="512" height="512"', s ? `width="${s}" height="${s}"` : 'width="256" height="256"')); }
  }
}
await browser.close();
