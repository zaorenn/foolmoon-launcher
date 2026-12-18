// The app icons, drawn as relief: a tile of black stone, one white shape that says what the app does,
// and one red part in it. One light for all of them, from the upper left, as everywhere in FoolMoon.
//
// The numbers are in a box of 256. Each sign is a list of layers, bottom first: [material, svg shapes].
// A "+" marks a part that lies on another one: it throws a short shadow and no shine.
// `small` is the same sign for 16 to 24 pixels: fewer parts, thicker, nothing engraved.

/** A square with continuous corners (a superellipse), `m` from the edge of the box. */
export function squircle(m, n = 5, c = 128) {
  const r = c - m, pts = [];
  for (let i = 0; i < 96; i++) {
    const t = (i / 96) * Math.PI * 2, f = v => Math.sign(v) * Math.abs(v) ** (2 / n);
    pts.push(`${(c + r * f(Math.cos(t))).toFixed(2)} ${(c + r * f(Math.sin(t))).toFixed(2)}`);
  }
  return `M${pts.join('L')}Z`;
}

const line = (d, w) => `<path d="${d}" fill="none" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"/>`;
const fill = d => `<path d="${d}" stroke="none"/>`;
const disc = (x, y, r) => `<circle cx="${x}" cy="${y}" r="${r}" stroke="none"/>`;
const slab = (x, y, w, h, r) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" stroke="none"/>`;

/** A crescent: the disc at (x, y, r) with the disc at (x + dx, y + dy, q) taken out of it. */
function crescent(x, y, r, dx, dy, q) {
  const d = Math.hypot(dx, dy), a = (r * r - q * q + d * d) / (2 * d), h = Math.sqrt(r * r - a * a);
  const ux = dx / d, uy = dy / d, mx = x + ux * a, my = y + uy * a;
  const p1 = [mx - uy * h, my + ux * h], p2 = [mx + uy * h, my - ux * h], f = n => n.toFixed(2);
  return `M${f(p1[0])} ${f(p1[1])}A${r} ${r} 0 1 1 ${f(p2[0])} ${f(p2[1])}A${q} ${q} 0 0 0 ${f(p1[0])} ${f(p1[1])}Z`;
}
/** A four-pointed spark at (x, y), `r` to its points. */
const spark = (x, y, r) => `M${x} ${y - r}C${x + r * 0.12} ${y - r * 0.12} ${x + r * 0.12} ${y - r * 0.12} ${x + r} ${y}C${x + r * 0.12} ${y + r * 0.12} ${x + r * 0.12} ${y + r * 0.12} ${x} ${y + r}C${x - r * 0.12} ${y + r * 0.12} ${x - r * 0.12} ${y + r * 0.12} ${x - r} ${y}C${x - r * 0.12} ${y - r * 0.12} ${x - r * 0.12} ${y - r * 0.12} ${x} ${y - r}Z`;

export const SIGNS = {
  // the flagship wears the red: one bold crescent, and the spark of whatever it is asked for
  launcher: {
    tile: 'red',
    big: [['white', fill(crescent(118, 136, 82, 44, -40, 70))], ['white', fill(spark(184, 72, 30))]],
    small: [['white', fill(crescent(116, 138, 94, 52, -46, 78))], ['white', fill(spark(192, 64, 36))]],
  },
  // a folder with something in it
  moonfiles: {
    big: [['red', slab(72, 62, 112, 90, 16)], ['white', fill('M50 104a18 18 0 0 1 18-18h36a18 18 0 0 1 13 5.600l9 9.400a14 14 0 0 0 10 4h52a18 18 0 0 1 18 18v54a18 18 0 0 1-18 18H68a18 18 0 0 1-18-18z')]],
    small: [['red', slab(70, 46, 116, 90, 18)], ['white', fill('M36 102a22 22 0 0 1 22-22h44a18 18 0 0 1 13 5.600l12 12.400h71a22 22 0 0 1 22 22v62a22 22 0 0 1-22 22H58a22 22 0 0 1-22-22z')]],
  },
  // the globe: its middle sector in red
  moonbrowser: {
    big: [['white', disc(128, 128, 78)], ['red+', fill('M128 50C164 82 164 174 128 206C92 174 92 82 128 50Z')], ['cut', line('M52 128H204', 9)]],
    small: [['white', disc(128, 128, 92)], ['red+', fill('M128 36C176 78 176 178 128 220C80 178 80 78 128 36Z')], ['cut', line('M38 128H218', 16)]],
  },
  // a pulse, and where it is now
  moontask: {
    big: [['white', line('M44 138H80L106 72L142 190L164 126H172', 23)], ['red', disc(202, 126, 19)]],
    small: [['white', line('M36 140H74L104 70L142 192L164 128', 30)], ['red', disc(204, 124, 25)]],
  },
  // what comes down, and the tray it lands in
  moonget: {
    big: [['white', line('M58 146V170A24 24 0 0 0 82 194H174A24 24 0 0 0 198 170V146', 22)], ['red', line('M128 62V146M96 116L128 148L160 116', 24)]],
    small: [['white', line('M46 150V176A28 28 0 0 0 74 204H182A28 28 0 0 0 210 176V150', 30)], ['red', line('M128 48V144M90 110L128 148L166 110', 32)]],
  },
  moonterm: {
    big: [['white', line('M66 82L112 128L66 174', 25)], ['red', line('M138 174H190', 25)]],
    small: [['white', line('M54 74L108 128L54 182', 34)], ['red', line('M144 182H202', 34)]],
  },
  // a page with a ribbon
  moonnotes: {
    big: [['white', slab(66, 50, 124, 156, 22)], ['red+', fill('M138 42h30v62a4 4 0 0 1-6.500 3.100L153 100l-8.500 7.100A4 4 0 0 1 138 104z')], ['cut', line('M92 134H164', 10)], ['cut', line('M92 164H138', 10)]],
    small: [['white', slab(52, 34, 152, 188, 28)], ['red+', fill('M132 30h44v88a4 4 0 0 1-6.500 3.100L154 108l-15.500 13.100A4 4 0 0 1 132 118z')], ['cut', line('M86 168H170', 18)]],
  },
  moonplay: {
    big: [['white', line('M118 172V70L188 56V154', 20)], ['red', disc(95, 174, 28)], ['red', disc(165, 156, 28)]],
    small: [['white', line('M108 180V62L202 42V160', 28)], ['red', disc(80, 182, 36)], ['red', disc(174, 162, 36)]],
  },
  // a letter under a wax seal
  moonmail: {
    big: [['white', slab(44, 70, 168, 120, 24)], ['cut', line('M58 88L116 136A18 18 0 0 0 140 136L198 88', 9)], ['red+', disc(128, 142, 25)]],
    small: [['white', slab(30, 56, 196, 148, 28)], ['cut', line('M48 78L128 142L208 78', 15)], ['red+', disc(128, 144, 34)]],
  },
  // MoonFiles' preview window
  peek: {
    big: [['white', fill('M40 128C62 86 94 66 128 66S194 86 216 128C194 170 162 190 128 190S62 170 40 128Z')], ['dish', disc(128, 128, 44)], ['red+', disc(128, 128, 30)]],
    small: [['white', fill('M24 128C50 76 88 54 128 54S206 76 232 128C206 180 168 202 128 202S50 180 24 128Z')], ['dish', disc(128, 128, 54)], ['red+', disc(128, 128, 38)]],
  },
  // a parcel and its tape
  setup: {
    big: [['white', slab(54, 60, 148, 140, 24)], ['cut', line('M62 104H194', 9)], ['red+', slab(110, 52, 36, 78, 7)]],
    small: [['white', slab(38, 44, 180, 172, 28)], ['red+', slab(102, 36, 52, 98, 9)]],
  },
};

const STONE = {
  dark: {
    tile: ['#313135', '#101012'], rim: ['#FFFFFF', 0.3, '#000000', 0.5],
    white: ['#FFFFFF', '#CFCFD6'], dish: ['#0E0E10', '#2C2C30'], cut: ['#8F8F99', '#C9C9D0'],
    shade: ['#000000', 0.62], shine: ['#FFFFFF', 0.13],
  },
  light: {
    tile: ['#FFFFFF', '#D6D6DC'], rim: ['#FFFFFF', 1, '#8E8E99', 0.45],
    white: ['#37373B', '#0C0C0E'], dish: ['#C4C4CC', '#FFFFFF'], cut: ['#000000', '#4A4A50'],
    shade: ['#6E6E7C', 0.55], shine: ['#FFFFFF', 1],
  },
};
const RED = ['#FF5149', '#B80F1B'];

/** The whole icon as SVG. */
export function icon(id, { stone = 'dark', small = false } = {}) {
  const s = SIGNS[id].tile === 'red' ? { ...STONE[stone], tile: ['#FF4A42', '#A30B18'], rim: ['#FFFFFF', 0.45, '#3A0006', 0.6], white: ['#FFFFFF', '#F1E6E6'], shade: ['#4A0008', 0.55] } : STONE[stone];
  const k = small ? 0.75 : 1, tile = squircle(small ? 2 : 7);
  const grad = (name, [a, b]) => `<linearGradient id="${name}" gradientUnits="userSpaceOnUse" x1="52" y1="36" x2="204" y2="220"><stop stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient>`;
  // raised: a shadow away from the light, a shine towards it, and a thin lit edge on the part itself
  const raised = `<filter id="up" filterUnits="userSpaceOnUse" x="0" y="0" width="256" height="256" color-interpolation-filters="sRGB">
<feGaussianBlur in="SourceAlpha" stdDeviation="${7 * k}" result="b"/>
<feOffset in="b" dx="${6 * k}" dy="${9 * k}" result="o"/><feFlood flood-color="${s.shade[0]}" flood-opacity="${s.shade[1]}"/><feComposite in2="o" operator="in" result="shade"/>
<feOffset in="b" dx="${-5 * k}" dy="${-6 * k}" result="o2"/><feFlood flood-color="${s.shine[0]}" flood-opacity="${s.shine[1]}"/><feComposite in2="o2" operator="in" result="shine"/>
<feOffset in="SourceAlpha" dx="-2.500" dy="-3" result="e"/><feGaussianBlur in="e" stdDeviation="2.200" result="eb"/><feComposite in="SourceAlpha" in2="eb" operator="out" result="low"/><feFlood flood-color="#000" flood-opacity=".34"/><feComposite in2="low" operator="in" result="lowc"/>
<feOffset in="SourceAlpha" dx="2" dy="2.400" result="f"/><feGaussianBlur in="f" stdDeviation="1.400" result="fb"/><feComposite in="SourceAlpha" in2="fb" operator="out" result="top"/><feFlood flood-color="#fff" flood-opacity=".6"/><feComposite in2="top" operator="in" result="topc"/>
<feMerge><feMergeNode in="shine"/><feMergeNode in="shade"/><feMergeNode in="SourceGraphic"/><feMergeNode in="lowc"/><feMergeNode in="topc"/></feMerge></filter>`;
  const on = raised.replace('id="up"', 'id="on"').replace(/<feOffset in="b" dx="-.*\n/, '').replace('<feMergeNode in="shine"/>', '').replace(/stdDeviation="[\d.]+" result="b"/, `stdDeviation="${4 * k}" result="b"`).replace(/dx="[\d.]+" dy="[\d.]+" result="o"/, `dx="${3 * k}" dy="${5 * k}" result="o"`).replace(/flood-opacity="[\d.]+"/, 'flood-opacity=".42"');
  // sunk: the shadow falls inwards
  const sunk = `<filter id="in" filterUnits="userSpaceOnUse" x="0" y="0" width="256" height="256" color-interpolation-filters="sRGB">
<feOffset in="SourceAlpha" dx="${5 * k}" dy="${6 * k}" result="o"/><feGaussianBlur in="o" stdDeviation="${5 * k}" result="b"/><feComposite in="SourceAlpha" in2="b" operator="out" result="i"/><feFlood flood-color="#000" flood-opacity="${stone === 'dark' ? 0.7 : 0.4}"/><feComposite in2="i" operator="in" result="c"/>
<feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="c"/></feMerge></filter>`;
  const parts = SIGNS[id][small ? 'small' : 'big'].map(([name, d]) => {
    const m = name.replace('+', ''), by = m === 'cut' ? '' : ` filter="url(#${m === 'dish' ? 'in' : name === m ? 'up' : 'on'})"`;
    return `<g fill="url(#${m})" stroke="url(#${m})"${by}>${d}</g>`;
  }).join('\n');
  return `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256">
<defs>${grad('tile', s.tile)}${grad('white', s.white)}${grad('red', RED)}${grad('dish', s.dish)}${grad('cut', s.cut)}
<linearGradient id="rim" x1="0" y1="0" x2="1" y2="1"><stop stop-color="${s.rim[0]}" stop-opacity="${s.rim[1]}"/><stop offset=".45" stop-color="${s.rim[0]}" stop-opacity="0"/><stop offset=".6" stop-color="${s.rim[2]}" stop-opacity="0"/><stop offset="1" stop-color="${s.rim[2]}" stop-opacity="${s.rim[3]}"/></linearGradient>
<clipPath id="edge"><path d="${tile}"/></clipPath>
${raised}
${on}
${sunk}</defs>
<path d="${tile}" fill="url(#tile)"/>
<path d="${tile}" fill="none" stroke="url(#rim)" stroke-width="${small ? 10 : 5}" clip-path="url(#edge)"/>
${parts}
</svg>
`.replace(/(\d\.\d*?)0+(?=[^\d])/g, (m, a) => (a.endsWith('.') ? a.slice(0, -1) : a));
}

/** The picture beside an installer's first and last page: the full moon in its dish, high in the black stone. */
export function side(w, h) {
  const r = w * 0.27, x = w / 2, y = h * 0.34;
  const g = (id, a, b) => `<linearGradient id="${id}" x1=".15" y1="0" x2=".85" y2="1"><stop stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">
<defs>${g('tile', '#2C2C30', '#101012')}${g('dish', '#0B0B0D', '#2A2A2E')}${g('red', ...RED)}
<filter id="b" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="${r * 0.2}"/></filter><filter id="s" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="${r * 0.1}"/></filter>
<clipPath id="in"><circle cx="${x}" cy="${y}" r="${r * 1.24}"/></clipPath><clipPath id="m"><circle cx="${x}" cy="${y}" r="${r * 0.86}"/></clipPath></defs>
<rect width="${w}" height="${h}" fill="url(#tile)"/>
<circle cx="${x - r * 0.1}" cy="${y - r * 0.12}" r="${r * 1.26}" fill="#000" opacity=".5" filter="url(#b)"/><circle cx="${x + r * 0.12}" cy="${y + r * 0.14}" r="${r * 1.26}" fill="#fff" opacity=".12" filter="url(#b)"/>
<circle cx="${x}" cy="${y}" r="${r * 1.24}" fill="url(#dish)"/>
<g clip-path="url(#in)"><circle cx="${x + r * 0.16}" cy="${y + r * 0.2}" r="${r * 1.2}" fill="none" stroke="#000" stroke-width="${r * 0.3}" opacity=".45" filter="url(#s)"/><circle cx="${x + r * 0.14}" cy="${y + r * 0.2}" r="${r * 0.86}" fill="#000" opacity=".7" filter="url(#s)"/></g>
<circle cx="${x}" cy="${y}" r="${r * 0.86}" fill="url(#red)"/>
<g clip-path="url(#m)" fill="none"><circle cx="${x + r * 0.05}" cy="${y + r * 0.06}" r="${r * 0.9}" stroke="#fff" stroke-width="${r * 0.07}" opacity=".5" filter="url(#s)"/><circle cx="${x - r * 0.07}" cy="${y - r * 0.09}" r="${r * 0.92}" stroke="#3A0006" stroke-width="${r * 0.16}" opacity=".55" filter="url(#s)"/></g>
</svg>
`;
}
