/* What moves: the menu, the words of a quote, the parts as they come by, and each design's own picture, drawn here. */
(() => {
  const D = document, R = D.documentElement, still = matchMedia('(prefers-reduced-motion:reduce)').matches;
  R.classList.add('js');
  const $ = (q, e = D) => [...e.querySelectorAll(q)], css = n => getComputedStyle(R).getPropertyValue(n).trim();
  /* a number out of the page's name, so that every site gets a picture of its own */
  let seed = [...(D.body.dataset.seed || 'x')].reduce((a, c) => (a * 31 + c.codePointAt(0)) >>> 0, 7);
  const rnd = () => (((seed = (Math.imul(seed ^ (seed >>> 15), 1 | seed) + 0x6d2b79f5) >>> 0) ^ (seed >>> 13)) >>> 0) % 1e6 / 1e6;
  const perm = Array.from({ length: 512 }, () => rnd()), fade = t => t * t * (3 - 2 * t);
  const at = (x, y) => perm[((x & 255) + perm[y & 255] * 255 | 0) & 511];
  const noise = (x, y) => { const a = Math.floor(x), b = Math.floor(y), u = fade(x - a), v = fade(y - b), l = (p, q, t) => p + (q - p) * t; return l(l(at(a, b), at(a + 1, b), u), l(at(a, b + 1), at(a + 1, b + 1), u), v); };
  const sheet = (box, draw) => {
    const c = D.createElement('canvas'), g = c.getContext('2d'); box.append(c);
    const fit = () => { const w = box.clientWidth, h = box.clientHeight, k = Math.min(devicePixelRatio || 1, 2); if (!w || !h) return; c.width = w * k; c.height = h * k; g.setTransform(k, 0, 0, k, 0, 0); draw(g, w, h); };
    new ResizeObserver(fit).observe(box); D.fonts?.ready.then(fit); fit(); return fit;
  };
  const rgb = c => { const t = D.createElement('canvas').getContext('2d', { willReadFrequently: true }); t.fillStyle = c; t.fillRect(0, 0, 1, 1); return [...t.getImageData(0, 0, 1, 1).data].slice(0, 3); };
  const mix = (a, b, t) => a.map((x, i) => x + (b[i] - x) * t), col = (c, o = 1) => `rgba(${c.map(Math.round)},${o})`;

  /* what the page is about, as one flat shape in a square of a hundred */
  const O = (x, y, r) => `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0z`, round = (n, f) => 'M' + Array.from({ length: n }, (_, i) => f(i, i / n * 6.2832 - 1.5708).map(v => v.toFixed(1)).join(' ')).join('L') + 'z';
  const SHAPE = {
    cup: 'M18 30h54v30a22 22 0 0 1-22 22H40a22 22 0 0 1-22-22zM76 36h5a13 13 0 0 1 0 26h-5v-8h4a5 5 0 0 0 0-10h-4zM12 86h66v6H12zM34 8h6v14h-6zM50 8h6v14h-6z',
    leaf: 'M50 4C86 26 90 68 50 96 10 68 14 26 50 4zM48 30h4v54h-4z',
    vinyl: O(50, 50, 45) + O(50, 50, 17) + O(50, 50, 5),
    paw: O(19, 46, 10) + O(39, 25, 12) + O(62, 25, 12) + O(82, 46, 10) + 'M50 48c17 0 29 17 27 31-2 12-14 11-27 11s-25 1-27-11c-2-14 10-31 27-31z',
    book: 'M6 22c17-6 31-4 41 4v60c-10-8-24-10-41-4zM94 22c-17-6-31-4-41 4v60c10-8 24-10 41-4z',
    weight: 'M4 38h11v24H4zM18 26h15v48H18zM36 45h28v10H36zM67 26h15v48H67zM85 38h11v24H85z',
    house: 'M50 8L94 46H82v44H60V62H40v28H18V46H6z',
    camera: 'M6 28h21l8-13h30l8 13h21v56H6z' + O(50, 55, 20) + O(50, 55, 11),
    flower: Array.from({ length: 5 }, (_, i) => O(50 + 29 * Math.sin(i * 1.2566), 50 - 29 * Math.cos(i * 1.2566), 16)).join('') + O(50, 50, 11),
    gear: round(48, (i, a) => { const r = i % 6 < 3 ? 47 : 35; return [50 + r * Math.cos(a), 50 + r * Math.sin(a)]; }) + O(50, 50, 15),
    wave: [22, 46, 70].map(y => `M2 ${y}c16-17 32-17 48 0s32 17 48 0v13c-16 17-32 17-48 0s-32-17-48 0z`).join(''),
    plane: 'M96 6L4 44l28 12 9 36 15-21 23 14zM36 55l44-36-34 44-3 14z',
    fork: 'M22 6h6v27h5V6h6v27h5V6h6v34c0 9-6 13-10 14v40h-8V54c-4-1-10-5-10-14zM64 6c14 5 18 24 16 44h-8v44h-8z',
    tooth: 'M26 9c10-4 16 2 24 2s14-6 24-2c17 6 15 29 9 43-4 10-4 40-14 40S62 64 50 64 41 92 31 92 21 62 17 52C11 38 9 15 26 9z',
    car: 'M4 58l12-6 13-22h38l17 22 12 4v20H86a11 11 0 0 0-22 0H37a11 11 0 0 0-22 0H4zM35 36l-8 15h20V36zM52 36v15h22L63 36z' + O(26, 77, 8) + O(75, 77, 8),
    star: round(10, (i, a) => { const r = i % 2 ? 20 : 48; return [50 + r * Math.cos(a), 52 + r * Math.sin(a)]; }),
    scissors: O(25, 77, 17) + O(25, 77, 8) + O(75, 77, 17) + O(75, 77, 8) + 'M31 62L68 6l8 5L44 68zM69 62L52 38l-6 9 10 21z',
    code: 'M33 20L5 50l28 30 9-9-19-21 19-21zM67 20l28 30-28 30-9-9 19-21-19-21z',
    pad: 'M28 26h44c17 0 26 46 15 50s-17-15-25-15H38c-8 0-14 19-25 15s-2-50 15-50zM29 36v7h-7v7h7v7h7v-7h7v-7h-7v-7z' + O(66, 50, 5) + O(76, 41, 5),
    pillars: 'M50 6l42 20v8H8v-8zM16 40h12v36H16zM44 40h12v36H44zM72 40h12v36H72zM8 82h84v10H8z',
    heart: 'M50 90C10 60 4 42 9 28 17 7 42 10 50 29 58 10 83 7 91 28c5 14-1 32-41 62z',
    hill: 'M2 86L36 20l17 30 11-16 34 52zM36 34l-8 16 8-4 7 5z',
    wheat: 'M48 40h4v56h-4z' + [20, 38, 56].map(y => `M48 ${y + 18}C30 ${y + 18} 26 ${y + 6} 26 ${y - 4}c14 0 22 8 22 22zM52 ${y + 18}c18 0 22-12 22-22-14 0-22 8-22 22z`).join('') + 'M50 2c9 8 9 20 0 28-9-8-9-20 0-28z',
  };
  /* the page's own shape: that of what it is about, or the first letter of its name */
  const shape = (g, x, y, s, c, turn = 0) => {
    const p = SHAPE[D.body.dataset.icon]; g.save(); g.translate(x, y); g.rotate(turn); g.fillStyle = c;
    if (p) { g.scale(s / 100, s / 100); g.translate(-50, -50); g.fill(new Path2D(p), 'evenodd'); }
    else { const f = getComputedStyle(D.querySelector('h1') || D.body); g.font = `${f.fontWeight} ${s}px ${f.fontFamily}`; g.textAlign = 'center'; g.textBaseline = 'alphabetic'; g.fillText([...(D.querySelector('.name')?.textContent || 'A')][0].toLocaleUpperCase(), 0, s * .35); }
    g.restore();
  };
  const ART = {
    /* the shape over and over, like the paper a shop wraps things in */
    tiles(box) {
      sheet(box, (g, w, h) => {
        const n = Math.max(2, Math.round(h / 170)), s = h / n, cols = Math.ceil(w / s), left = (w - cols * s) / 2, C = [['--acc', '--on'], ['--alt', '--alta'], ['--ink', '--bg'], ['--c3', '--ink3']];
        for (let y = 0; y < n; y++) for (let x = 0; x < cols; x++) { const k = perm[(x * 7 + y * 13) & 255], [b, f] = C[(x + y * (1 + (perm[2] * 2 | 0)) + (k > .8 ? 1 : 0)) % 4]; g.fillStyle = css(b); g.fillRect(left + x * s, y * s, s + 1, s + 1); shape(g, left + (x + .5) * s, (y + .5) * s, s * .58, css(f)); }
      });
    },
    /* one of it, larger than the picture */
    big(box) {
      sheet(box, (g, w, h) => {
        g.fillStyle = css('--acc'); g.fillRect(0, 0, w, h); const s = Math.min(w * 1.35, Math.max(w * .72, h * 1.16)), x = w * (.44 + perm[4] * .2), y = h * (.5 + perm[6] * .1), t = (perm[8] - .5) * .7;
        shape(g, x + s * .07, y + s * .05, s, css('--c3'), t); shape(g, x, y, s, css('--on'), t);
      });
    },
    /* it scattered, large and small, none on another */
    scatter(box) {
      sheet(box, (g, w, h) => {
        g.fillStyle = css('--alt'); g.fillRect(0, 0, w, h); const C = ['--acc', '--alti', '--c3', '--alta'], put = [], m = Math.min(w, h);
        for (let i = 0; i < 420 && put.length < 60; i++) { const r = m * (i < 30 ? .2 : i < 120 ? .1 : .05) * (.8 + perm[i & 511] * .5), x = perm[(i * 3 + 1) & 511] * w, y = perm[(i * 5 + 2) & 511] * h; if (put.some(p => Math.hypot(p[0] - x, p[1] - y) < p[2] + r * 1.08)) continue; put.push([x, y, r]); shape(g, x, y, r * 1.7, css(C[put.length % 4]), (perm[(i * 11) & 511] - .5) * 1.6); }
      });
    },
    /* bands that run beside each other and never meet */
    flow(box) {
      sheet(box, (g, w, h) => {
        g.fillStyle = css('--alt'); g.fillRect(0, 0, w, h); const n = 13, C = ['--acc', '--alti', '--acc', '--c3'], o = perm[3] * 60; g.lineCap = 'butt';
        for (let i = -4; i < n + 4; i++) { g.strokeStyle = css(C[(i + 40) % 4]); g.lineWidth = h / n * (.2 + .5 * perm[(i + 30) & 255]); g.beginPath(); for (let x = -20; x <= w + 20; x += 8) { const y = (i + .5) / n * h + (noise(x / Math.max(w, 700) * 2.6 + o, 4) - .5) * h * .85 + (noise(x / Math.max(w, 700) * 5 + o, 9 + i * .045) - .5) * h * .16; x < 0 ? g.moveTo(x, y) : g.lineTo(x, y); } g.stroke(); }
      });
    },
    /* a photograph out of dots: light falling on a round body */
    dots(box) {
      sheet(box, (g, w, h) => {
        g.fillStyle = css('--acc'); g.fillRect(0, 0, w, h); g.fillStyle = css('--on'); const s = Math.max(7, h / 58), R = Math.min(w, h) * .43, cx = w * (.4 + perm[1] * .2), cy = h * .5, lx = perm[2] > .5 ? -.5 : .5; g.beginPath();
        for (let j = 0, y = s / 2; y < h + s; y += s * .866, j++) for (let x = j % 2 ? 0 : s / 2; x < w + s; x += s) { const X = (x - cx) / R, Y = (y - cy) / R, d = X * X + Y * Y; let v; if (d < 1) { const z = Math.sqrt(1 - d); v = .08 + .92 * Math.max(0, X * lx - Y * .55 + z * .62); } else v = Math.max(0, .46 - (y / h) * .5 + noise(x / 190, y / 150) * .16) * .62; const r = Math.min(.56, Math.sqrt(v) * .56) * s; if (r > .5) { g.moveTo(x + r, y); g.arc(x, y, r, 0, 7); } }
        g.fill();
      });
    },
    /* rays out of one point */
    rays(box) {
      sheet(box, (g, w, h) => {
        const x = w * (.15 + perm[1] * .7), y = h * (1.02 - perm[2] * .25), R = Math.hypot(w, h) * 1.2, C = ['--acc', '--alt', '--c3', '--alt'], n = 28 + (perm[5] * 3 | 0) * 4; for (let i = 0; i < n; i++) { g.fillStyle = css(C[i % 4]); g.beginPath(); g.moveTo(x, y); g.arc(x, y, R, i / n * 6.2832, (i + 1.02) / n * 6.2832); g.fill(); }
        const r = Math.min(w, h) * .3; g.fillStyle = css('--ink'); g.beginPath(); g.arc(x, y, r, 0, 7); g.fill(); shape(g, x, y - r * .42, r * .8, css('--bg'));
      });
    },
    /* an engraving: hills under a sun, all of it lines that swell where it is dark */
    paper(box) {
      sheet(box, (g, w, h) => {
        const ink = css('--ink'), acc = rgb(css('--acc')), sx = w * (.34 + perm[3] * .32), sy = h * .27, r = Math.min(w, h) * .16;
        g.clearRect(0, 0, w, h); g.fillStyle = col(acc); g.beginPath(); g.arc(sx, sy, r, 0, 7); g.fill(); g.fillStyle = ink;
        const hills = [0, 1, 2, 3].map(i => x => h * (.56 + i * .125) - (noise(x / w * (3.2 + i * .9) + i * 40, i * 9) * .82 + noise(x / w * 15 + i * 7, i * 3) * .18) * h * (.27 - i * .035));
        const step = Math.max(4, h / 130);
        for (let y = step; y < h; y += step) for (let x = 0; x < w; x += 2.5) {
          let k = -1; for (let i = 0; i < 4; i++) if (y > hills[i](x)) k = i;
          let t; if (k < 0) { const d = Math.hypot(x - sx, y - sy); if (d < r + 3) continue; t = .1 + .34 * (y / h) * noise(x * .004, y * .03); }
          else { const top = hills[k](x), slope = hills[k](x + 6) - hills[k](x - 6); const d = (y - top) / h; t = .5 + k * .1 + slope * .055 - d * 1.5 + (noise(x * .012 + y * .02, k * 5 + y * .006) - .5) * .5; if (y - top < step) t = .95; }
          t = Math.max(.07, Math.min(1, t)) * step * .86; const wob = Math.sin(x * .02 + y * .05) * 1.2; g.fillRect(x, y + wob - t / 2, 2.7, t);
        }
      });
    },
    /* a wall of flat shapes; a few of them turn now and then */
    poster(box) {
      const wall = D.createElement('div'); wall.className = 'wall'; box.append(wall);
      const cols = 4, rows = Math.max(3, Math.ceil(cols * box.clientHeight / Math.max(1, box.clientWidth))) + 1, C = ['--acc', '--ink', '--c3', '--c4', '--bg'].map(n => `var(${n})`);
      const K = ['ellipse(100% 100% at 0 0)', 'polygon(0 0,100% 0,0 100%)', 'circle(closest-side)', 'inset(0 50% 0 0)', 'ellipse(50% 50% at 50% 0)', 'polygon(0 0,100% 0,100% 25%,0 25%,0 50%,100% 50%,100% 75%,0 75%)', 'ellipse(50% 50% at 100% 50%)'];
      let last = -1;
      for (let i = 0; i < cols * rows; i++) { const e = D.createElement('i'); let b = rnd() * 5 | 0; if (b === last) b = (b + 1) % 5; last = b; const f = (b + 1 + (rnd() * 4 | 0)) % 5; e.style.cssText = `--b:${C[b]};--f:${C[f]};--k:${K[rnd() * K.length | 0]};--r:${(rnd() * 4 | 0) * 90}deg;aspect-ratio:1`; wall.append(e); }
      wall.style.cssText = 'grid-template-rows:none;overflow:hidden'; const size = () => { wall.style.gridAutoRows = box.clientWidth / cols + 'px'; }; new ResizeObserver(size).observe(box); size();
      if (!still) setInterval(() => { if (D.hidden) return; const e = wall.children[Math.random() * wall.children.length | 0]; e.style.setProperty('--r', (parseInt(e.style.getPropertyValue('--r')) + 90) + 'deg'); }, 1100);
    },
    /* a view through an arched window: sun, hills, and a branch in front */
    atelier(box) {
      sheet(box, (g, w, h) => {
        const a = rgb(css('--acc')), cream = [250, 238, 216], dark = mix(a, [24, 14, 9], .62);
        g.fillStyle = col(mix(a, cream, .72)); g.fillRect(0, 0, w, h);
        g.fillStyle = col(mix(a, cream, .3)); g.beginPath(); g.arc(w * (.36 + perm[5] * .28), h * .36, w * .23, 0, 7); g.fill();
        for (let i = 0; i < 5; i++) { g.fillStyle = col(mix(mix(a, cream, .5 - i * .1), dark, i * .19)); g.beginPath(); g.moveTo(0, h); for (let x = 0; x <= w; x += 6) g.lineTo(x, h * (.5 + i * .105) - noise(x * .0055 + i * 17, i * 5) * h * .17); g.lineTo(w, h); g.fill(); }
        const leaf = (x, y, r, s) => { g.save(); g.translate(x, y); g.rotate(r); g.beginPath(); g.moveTo(0, 0); g.quadraticCurveTo(s * .5, -s * .34, s, 0); g.quadraticCurveTo(s * .5, s * .34, 0, 0); g.fill(); g.restore(); };
        for (const side of [0, 1]) { g.strokeStyle = g.fillStyle = col(mix(dark, side ? a : [30, 40, 24], .3)); g.lineWidth = 3; let x = side ? w * .94 : w * .1, y = h, r = -1.57 + (side ? -.2 : .24); g.beginPath(); g.moveTo(x, y); const P = []; for (let i = 0; i < (side ? 13 : 9); i++) { x += Math.cos(r) * h * .047; y += Math.sin(r) * h * .047; r += side ? -.035 : .05; g.lineTo(x, y); P.push([x, y, r]); } g.stroke(); P.forEach(([x, y, r], i) => { const s = h * .12 * (1 - i / P.length * .55); leaf(x, y, r - .95, s); leaf(x, y, r + .95, s); }); }
      });
    },
    /* heights of a hill, line by line */
    plan(box) {
      let t0 = 0, on = 0; const N = 15;
      const draw = (g, w, h, k = 1) => {
        const s = 11, W = Math.ceil(w / s) + 1, H = Math.ceil(h / s) + 1, F = new Float32Array(W * H), ox = perm[1] * 90, line = css('--line'), acc = css('--acci');
        for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { const X = x * s / w, Y = y * s / h, d = Math.hypot((X - .7) * 1.5, Y - .42); F[y * W + x] = noise(X * 4.2 * w / 1500 + ox, Y * 3.4 + 7) * .55 + Math.max(0, 1 - d * 1.25) * .75; }
        g.clearRect(0, 0, w, h); g.lineWidth = 1.2;
        for (let n = 0; n < N * k; n++) { const v = .22 + n * .068; g.strokeStyle = n % 5 === 2 ? acc : line; g.globalAlpha = n % 5 === 2 ? .95 : 1; g.beginPath();
          for (let y = 0; y < H - 1; y++) for (let x = 0; x < W - 1; x++) { const a = F[y * W + x], b = F[y * W + x + 1], c = F[(y + 1) * W + x + 1], d = F[(y + 1) * W + x], i = (a > v) | (b > v) << 1 | (c > v) << 2 | (d > v) << 3; if (!i || i === 15) continue;
            const T = [x + (v - a) / (b - a), y], Q = [x + 1, y + (v - b) / (c - b)], B = [x + (v - d) / (c - d), y + 1], L = [x, y + (v - a) / (d - a)], go = (p, q) => { g.moveTo(p[0] * s, p[1] * s); g.lineTo(q[0] * s, q[1] * s); };
            if (i === 1 || i === 14) go(L, T); else if (i === 2 || i === 13) go(T, Q); else if (i === 3 || i === 12) go(L, Q); else if (i === 4 || i === 11) go(Q, B); else if (i === 6 || i === 9) go(T, B); else if (i === 7 || i === 8) go(L, B); else { go(L, T); go(Q, B); } }
          g.stroke(); }
        g.globalAlpha = 1;
      };
      const again = sheet(box, (g, w, h) => draw(g, w, h, on ? Math.min(1, (performance.now() - t0) / 1500) : 1));
      if (!still) { t0 = performance.now(); on = 1; let shown = 0; const step = () => { const k = Math.min(N, Math.ceil((performance.now() - t0) / 100)); if (k !== shown) { shown = k; again(); } if (k < N) requestAnimationFrame(step); else on = 0; }; step(); }
    },
  };
  /* the day over the landscape: morning, noon, evening, night; the colour of the page is that of its evening */
  const SKY = () => {
    const box = D.createElement('div'); box.className = 'sky'; box.setAttribute('aria-hidden', 'true'); D.body.prepend(box);
    const a = rgb(css('--acc')), T = [[[46, 78, 122], [186, 126, 108], [44, 56, 76]], [[28, 82, 146], [86, 136, 172], [22, 56, 70]], [mix(a, [42, 24, 66], .66), mix(a, [255, 176, 110], .4), mix(a, [22, 14, 34], .8)], [[7, 11, 26], [30, 40, 78], [5, 8, 18]]];
    const stars = Array.from({ length: 170 }, () => [rnd(), rnd() * .62, rnd() * 1.3 + .3]); let t = 0;
    const fit = sheet(box, (g, w, h) => {
      const f = t * 3, i = Math.min(2, Math.floor(f)), k = fade(f - i), [top, low, land] = [0, 1, 2].map(n => mix(T[i][n], T[i + 1][n], k));
      const s = g.createLinearGradient(0, 0, 0, h * .86); s.addColorStop(0, col(top)); s.addColorStop(1, col(low)); g.fillStyle = s; g.fillRect(0, 0, w, h);
      const night = Math.max(0, t * 3 - 2); if (night > .05) { g.fillStyle = '#fff'; for (const [x, y, r] of stars) { g.globalAlpha = night * (.35 + r * .4); g.beginPath(); g.arc(x * w, y * h, r, 0, 7); g.fill(); } g.globalAlpha = 1; }
      const day = Math.min(1, t * 1.45), sx = w * (.6 + day * .3), sy = h * (.62 - Math.sin(day * Math.PI) * .42 + (t > .69 ? (t - .69) * 2.4 : 0)), sun = mix([255, 246, 224], [255, 150, 88], fade(Math.max(0, Math.min(1, t * 2.2 - .6))));
      const glow = g.createRadialGradient(sx, sy, 0, sx, sy, h * .62); glow.addColorStop(0, col(sun, .34)); glow.addColorStop(1, col(sun, 0)); g.fillStyle = glow; g.fillRect(0, 0, w, h); g.fillStyle = col(sun); g.beginPath(); g.arc(sx, sy, h * .052, 0, 7); g.fill();
      for (let n = 0; n < 6; n++) { const d = n / 5, y0 = h * (.6 + d * .3) - t * h * .05 * (n + 1) * .6, amp = h * (.3 - d * .14); g.fillStyle = col(mix(mix(low, land, .34 + d * .66), [0, 0, 0], d * .34)); g.beginPath(); g.moveTo(0, h); for (let x = 0; x <= w + 5; x += 5) { const u = x / Math.max(w, 900); g.lineTo(x, y0 - (noise(u * (4 + n * 1.7) + n * 31, n * 7) * .74 + noise(u * (15 + n * 6) + n * 11, 3) * .26 - .5) * amp); } g.lineTo(w, h); g.fill(); }
    });
    return p => { if (Math.abs(p - t) > .0025) { t = p; fit(); } };
  };

  /* ---- what the page does ---- */
  let sky = null;
  const words = e => { if (!e || e.dataset.cut) return; e.dataset.cut = 1; e.innerHTML = e.innerHTML.split(/(\s+)/).map(w => w.trim() ? `<span class="w">${w}</span>` : w).join(''); };
  const design = D.body.dataset.design, art = D.body.dataset.art || design;
  const dress = (root = D) => {
    for (const box of $('.top:not(.pic) .art', root)) if (!box.firstChild && ART[art]) ART[art](box);
    if (design === 'plan') $('.top h1', root).forEach(words);
    $('.s-quote blockquote', root).forEach(words);
    move();
  };
  const move = () => {
    const h = innerHeight, all = R.scrollHeight - h;
    for (const e of $('.top')) e.style.setProperty('--p', Math.max(0, Math.min(1, scrollY / Math.max(1, e.offsetHeight - h * (design === 'noir' ? 1 : 0)))).toFixed(4));
    if (design === 'noir') { let best = null, near = 1e9; for (const e of $('.items>li')) { const r = e.getBoundingClientRect(), d = Math.abs(r.top + r.height / 2 - h * .5); if (d < near && d < h * .5) { near = d; best = e; } } for (const e of $('.items>li')) e.classList.toggle('now', e === best); }
    if (design === 'scene') for (const e of $('.s-gallery')) { const r = e.getBoundingClientRect(); e.style.setProperty('--q', Math.max(0, Math.min(1, -r.top / Math.max(1, r.height - h))).toFixed(4)); }
    for (const q of $('.s-quote blockquote')) { const r = q.getBoundingClientRect(), k = (h * .86 - r.top) / (h * .5), w = $('.w', q); w.forEach((e, i) => e.classList.toggle('lit', still || i / w.length < k)); }
    if (sky) sky(all > 0 ? Math.min(1, scrollY / all) : 0);
  };
  let due = 0; const soon = () => { if (!due) due = requestAnimationFrame(() => { due = 0; move(); }); };
  addEventListener('scroll', soon, { passive: true }); addEventListener('resize', soon);
  D.addEventListener('click', e => { const bar = D.querySelector('.bar'), b = e.target.closest('.more'); if (b) bar.toggleAttribute('data-open'); else if (e.target.closest('.bar a')) bar.removeAttribute('data-open'); D.querySelector('.more')?.setAttribute('aria-expanded', bar.hasAttribute('data-open')); });
  addEventListener('keydown', e => { if (e.key === 'Escape') D.querySelector('.bar').removeAttribute('data-open'); });
  if (design === 'scene') sky = SKY();
  dress(); addEventListener('load', move);
  window.dressAgain = dress;
})();
