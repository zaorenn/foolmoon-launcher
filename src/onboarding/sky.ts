/**
 * The night behind setup, on two canvases: the sky behind the moon and the sea in front of it.
 * The stars drift a little with the pointer and twinkle; now and then one falls, and a click in
 * the sky sends one from there. On the sea the moon lays a path of yakamoz, glints that come and
 * go. The pointer leaves rings and sparks on the water, a click splashes, a drop from the moon
 * lands with a ring, and a voice makes the water tremble under the moon.
 * It draws thirty frames a second while the window shows and stops while it is hidden; with
 * reduced motion it draws one still frame and the water does not answer.
 */

type Star = { x: number; y: number; z: number; r: number; tw: number; ph: number };
type Fall = { x: number; y: number; vx: number; vy: number; life: number };
type Ring = { x: number; y: number; t0: number; k: number };
type Spark = { x: number; y: number; vx: number; vy: number; life: number; r: number };
type Drop = { x: number; y: number; vy: number; r: number; land: number; done?: () => void };
type Glint = { u: number; v: number; len: number; sp: number; ph: number };

export type Scene = {
  /** where the sea begins, as a share of the height; it eases there */
  horizon: (share: number) => void;
  /** the moon's box (the mark's 32-unit square): its path on the water follows it */
  follow: (el: HTMLElement | null) => void;
  /** how bright the moon's path on the water is, 0 … 1; it eases there */
  path: (k: number) => void;
  ripple: (x: number, y: number, k?: number) => void;
  splash: (x: number, y: number, k?: number) => void;
  /** a drop falls from x, y onto the water; `done` runs when it lands */
  drop: (x: number, y: number, r?: number, done?: () => void) => void;
  shoot: (x: number, y: number) => void;
  /** sparks rise all along the moon's path */
  cheer: () => void;
  voice: (level: number) => void;
  pointer: (x: number, y: number) => void;
  /** where the sea begins now, in pixels */
  sea: () => number;
  /** reads the accent colour again, after the theme changed */
  accent: () => void;
  stop: () => void;
};

const rand = (a: number, b: number) => a + Math.random() * (b - a);

export function startScene(sky: HTMLCanvasElement, sea: HTMLCanvasElement, still: boolean): Scene {
  const a = sky.getContext('2d')!, b = sea.getContext('2d')!;
  let w = 0, h = 0, dpr = 1;
  let px = 0, py = 0, tx = 0, ty = 0;
  let hz = 0.84, hzTo = 0.84;
  let mx = 0, mr = 90;
  let moonEl: HTMLElement | null = null;
  let lit = still ? 1 : 0, litTo = 1;
  let fall: Fall | null = null;
  let nextFall = 5000;
  let light = [255, 214, 206], acc = [229, 56, 59];
  let lastRing = 0, lastVoice = 0, lastInput = 0;
  const stars: Star[] = [], glints: Glint[] = [];
  const rings: Ring[] = [], sparks: Spark[] = [], drops: Drop[] = [];
  let water: { key: string; air: CanvasGradient | string; wg: CanvasGradient | string } = { key: '', air: '', wg: '' };
  // a long burst of typing or talking must not pile up effects without end
  const cap = <T,>(list: T[], n: number) => { if (list.length > n) list.splice(0, list.length - n); };
  let mxTo = 0, lastTrack = -1e9;

  const readAccent = () => {
    const v = getComputedStyle(sea).getPropertyValue('--acc').trim();
    const m = /^#([0-9a-f]{6})$/i.exec(v);
    if (m) acc = [0, 2, 4].map(i => parseInt(m[1].slice(i, i + 2), 16));
    // the glints are the accent mixed most of the way to white
    light = acc.map(c => Math.round(c + (255 - c) * 0.72));
  };
  const rgba = (c: number[], al: number) => `rgba(${c[0]},${c[1]},${c[2]},${Math.max(0, Math.min(1, al)).toFixed(3)})`;

  const size = () => {
    dpr = Math.min(window.devicePixelRatio || 1, 1.5);
    // a hidden or not yet laid out window is 0 wide: divided by, that would make every point NaN
    w = Math.max(1, sky.clientWidth); h = Math.max(1, sky.clientHeight);
    for (const c of [sky, sea]) { c.width = Math.round(w * dpr); c.height = Math.round(h * dpr); }
    a.setTransform(dpr, 0, 0, dpr, 0, 0);
    b.setTransform(dpr, 0, 0, dpr, 0, 0);
    stars.length = 0;
    // sparse: a few bright ones and a fine dust
    const n = Math.round((w * h) / 6800);
    for (let i = 0; i < n; i++) {
      const z = Math.random() < 0.72 ? 0.25 : Math.random() < 0.75 ? 0.6 : 1;
      stars.push({ x: Math.random() * w, y: Math.random() * h * 0.9, z, r: 0.3 + z * 0.75 * Math.random() + (z === 1 ? 0.3 : 0), tw: 0.5 + Math.random() * 1.6, ph: Math.random() * 6.28 });
    }
    if (!glints.length) {
      for (let i = 0; i < 150; i++) {
        const s = Math.random() < 0.5 ? -1 : 1;
        glints.push({ u: s * Math.random() ** 1.6, v: Math.random() ** 1.3, len: rand(0.45, 1), sp: rand(1.2, 3.6), ph: Math.random() * 6.28 });
      }
    }
  };

  const drawSky = (t: number, dt: number) => {
    a.clearRect(0, 0, w, h);
    const H = hz * h;
    for (const s of stars) {
      const x = s.x + px * 16 * s.z, y = s.y + py * 10 * s.z;
      if (y > H - 3) continue;
      const al = still ? 0.38 * s.z + 0.14 : (0.3 + 0.7 * (0.5 + 0.5 * Math.sin(t * s.tw + s.ph))) * (0.22 + 0.6 * s.z);
      a.globalAlpha = al * Math.min(1, (H - y) / 40);
      a.fillStyle = s.z === 1 && s.ph > 5 ? '#ffd9d2' : '#fff';
      a.beginPath(); a.arc(x, y, s.r, 0, 6.283); a.fill();
      if (s.z === 1 && s.r > 1.05) {
        a.globalAlpha *= 0.3;
        a.fillRect(x - s.r * 3, y - 0.3, s.r * 6, 0.6);
        a.fillRect(x - 0.3, y - s.r * 3, 0.6, s.r * 6);
      }
    }
    if (!still) {
      nextFall -= 16.7 * dt;
      if (!fall && nextFall <= 0) {
        fall = { x: w * rand(0.2, 0.8), y: H * rand(0, 0.35), vx: -rand(2.6, 4.4), vy: rand(1.1, 1.8), life: 1 };
        nextFall = rand(6000, 13000);
      }
      if (fall) {
        const { x, y, vx, vy } = fall;
        const grad = a.createLinearGradient(x, y, x - vx * 26, y - vy * 26);
        grad.addColorStop(0, `rgba(255,236,230,${0.85 * fall.life})`);
        grad.addColorStop(1, 'rgba(255,236,230,0)');
        a.globalAlpha = 1; a.strokeStyle = grad; a.lineWidth = 1.1; a.lineCap = 'round';
        a.beginPath(); a.moveTo(x, y); a.lineTo(x - vx * 26, y - vy * 26); a.stroke();
        fall.x += vx * dt; fall.y += vy * dt; fall.life -= 0.012 * dt;
        if (fall.life <= 0 || fall.y > H) fall = null;
      }
    }
    a.globalAlpha = 1;
  };

  const drawSea = (t: number, dt: number, now: number) => {
    b.clearRect(0, 0, w, h);
    const H = hz * h;
    // the air and the water only change with the horizon: made again then, not every frame
    const key = Math.round(H) + '|' + h + '|' + acc.join();
    if (water.key !== key) {
      const air = b.createLinearGradient(0, H - 70, 0, H);
      air.addColorStop(0, rgba(acc, 0));
      air.addColorStop(1, rgba(acc, 0.05));
      const wg = b.createLinearGradient(0, H, 0, h);
      wg.addColorStop(0, '#0c090a'); wg.addColorStop(1, '#050304');
      water = { key, air, wg };
    }
    // the sky is a shade lighter just above the water
    b.fillStyle = water.air; b.fillRect(0, H - 70, w, 70);
    // the water
    b.fillStyle = water.wg; b.fillRect(0, H, w, h - H);
    // the horizon: a hairline, brightest under the moon
    const c = Math.min(0.96, Math.max(0.04, mx / w));
    const line = b.createLinearGradient(0, 0, w, 0);
    line.addColorStop(0, rgba(light, 0)); line.addColorStop(Math.max(0, c - 0.38), rgba(light, 0.05));
    line.addColorStop(c, rgba(light, 0.2 + 0.25 * lit)); line.addColorStop(Math.min(1, c + 0.38), rgba(light, 0.05)); line.addColorStop(1, rgba(light, 0));
    b.fillStyle = line; b.fillRect(0, H - 0.5, w, 1);

    b.save();
    b.beginPath(); b.rect(0, H, w, h - H); b.clip();
    // the moon's light on the water: a soft glow fanning out under it
    const gr = mr * 1.5;
    b.save();
    b.translate(mx, H); b.scale(1, (h - H) / gr);
    const glow = b.createRadialGradient(0, 0, 0, 0, 0, gr);
    glow.addColorStop(0, rgba(acc, 0.15 * lit)); glow.addColorStop(0.45, rgba(acc, 0.05 * lit)); glow.addColorStop(1, rgba(acc, 0));
    b.fillStyle = glow; b.fillRect(-gr, 0, gr * 2, gr);
    b.restore();
    // yakamoz: glints along the moon's path that come and go, narrow at the horizon, wider and
    // longer towards the viewer; where they cross they add up
    b.globalCompositeOperation = 'lighter';
    for (const g of glints) {
      const depth = g.v;
      const y = H + 2 + depth ** 1.35 * (h - H - 5);
      const spread = mr * 0.3 + depth * (mr * 0.95 + 26);
      const x = mx + g.u * spread + Math.sin(t * 0.55 + g.ph) * 3 * (0.3 + depth);
      const f = still ? 0.5 + 0.5 * Math.sin(g.ph * 7) : Math.sin(t * g.sp + g.ph);
      const al = (f > 0 ? f ** 3 : 0) * (1 - Math.abs(g.u) ** 1.2) * lit * (1 - depth * 0.45);
      if (al < 0.02) continue;
      const len = (1.5 + depth * 13) * g.len, th = 0.55 + depth * 0.9;
      b.fillStyle = rgba(acc, al * 0.22);
      b.fillRect(x - len * 0.8, y - th * 1.8, len * 1.6, th * 3.6);
      b.fillStyle = rgba(light, al);
      b.fillRect(x - len / 2, y - th / 2, len, th);
    }
    b.globalCompositeOperation = 'source-over';
    // rings on the water, flattened by the distance
    for (let i = rings.length - 1; i >= 0; i--) {
      const r = rings[i];
      const age = (now - r.t0) / 1000;
      const life = 1 - age / (1.4 + 0.5 * r.k);
      if (life <= 0) { rings.splice(i, 1); continue; }
      const persp = 0.16 + 0.22 * Math.min(1, (r.y - H) / Math.max(1, h - H));
      const rad = 3 + age * 62 * Math.sqrt(r.k);
      for (let n = 0; n < 2; n++) {
        const rr = rad - n * 10;
        if (rr <= 0) continue;
        b.strokeStyle = rgba(light, 0.34 * life * (n ? 0.5 : 1) * Math.min(1, r.k + 0.3));
        b.lineWidth = 1;
        b.beginPath(); b.ellipse(r.x, r.y, rr, rr * persp, 0, 0, 6.283); b.stroke();
      }
    }
    b.restore();
    // sparks: glowing specks stirred up from the water, like plankton lit by a touch
    for (let i = sparks.length - 1; i >= 0; i--) {
      const s = sparks[i];
      s.x += s.vx * dt; s.y += s.vy * dt; s.vx *= 0.95 ** dt; s.vy *= 0.95 ** dt; s.life -= 0.014 * dt;
      if (s.life <= 0) { sparks.splice(i, 1); continue; }
      b.fillStyle = rgba(light, s.life * 0.22);
      b.beginPath(); b.arc(s.x, s.y, s.r * 3, 0, 6.283); b.fill();
      b.fillStyle = rgba([255, 240, 236], s.life * 0.95);
      b.beginPath(); b.arc(s.x, s.y, s.r, 0, 6.283); b.fill();
    }
    // drops from the moon: glossy beads that stretch as they fall
    for (let i = drops.length - 1; i >= 0; i--) {
      const d = drops[i];
      d.vy += 0.5 * dt; d.y += d.vy * dt;
      if (d.y >= d.land) {
        drops.splice(i, 1);
        ripple(d.x, d.land, 0.6 + d.r / 5);
        burst(d.x, d.land, 5 + Math.round(d.r));
        d.done?.();
        continue;
      }
      const st = Math.min(2.1, 1 + d.vy / 10);
      b.save();
      b.translate(d.x, d.y);
      b.scale(1 / Math.sqrt(st), st);
      const gr = b.createRadialGradient(-d.r * 0.35, -d.r * 0.35, 0, 0, 0, d.r);
      gr.addColorStop(0, 'rgba(255,226,220,.95)');
      gr.addColorStop(0.35, rgba(acc, 0.95));
      gr.addColorStop(1, rgba(acc.map(v => Math.round(v * 0.35)), 0.9));
      b.fillStyle = gr;
      b.beginPath(); b.arc(0, 0, d.r, 0, 6.283); b.fill();
      b.restore();
    }
  };

  const ripple = (x: number, y: number, k = 1) => { if (!still) { rings.push({ x, y, t0: performance.now(), k }); cap(rings, 40); } };
  const burst = (x: number, y: number, n: number) => {
    if (still) return;
    for (let i = 0; i < n; i++) {
      const ang = Math.random() * 6.283, sp = rand(0.4, 2.2);
      sparks.push({ x, y, vx: Math.cos(ang) * sp, vy: Math.sin(ang) * sp * 0.35 - rand(0, 0.6), life: rand(0.6, 1), r: rand(0.5, 1.2) });
    }
    cap(sparks, 240);
  };

  // the moon's box is moved by the page, so the path reads where it is now; measured a few times
  // a second (reading layout every frame forced it to be worked out again), and eased between
  const track = (now = performance.now(), force = false) => {
    if (!moonEl || (!force && now - lastTrack < 180)) return;
    lastTrack = now;
    const r = moonEl.getBoundingClientRect(), o = sky.getBoundingClientRect();
    mxTo = r.x - o.x + r.width / 2;
    mr = (r.width * 13.5) / 32;
    if (force) mx = mxTo;
  };
  let raf = 0, last = 0;
  const step = (now: number) => {
    const dt = Math.min(4, last ? (now - last) / 16.7 : 1);
    last = now;
    const e = (k: number) => 1 - (1 - k) ** dt;
    px += (tx - px) * e(0.06); py += (ty - py) * e(0.06);
    hz += (hzTo - hz) * e(0.05);
    lit += (litTo - lit) * e(0.03);
    track(now);
    mx += (mxTo - mx) * e(0.3);
    drawSky(now / 1000, dt);
    drawSea(now / 1000, dt, now);
  };
  const loop = (now: number) => {
    raf = requestAnimationFrame(loop);
    // thirty frames a second while something moves on the water, half that while it only shimmers
    const busy = rings.length || sparks.length || drops.length || fall || now - lastInput < 3000 || Math.abs(hzTo - hz) > 0.001;
    if (now - last < (busy ? 31 : 64)) return;
    step(now);
  };
  const still1 = () => { hz = hzTo; lit = 1; track(0, true); drawSky(0, 1); drawSea(0, 1, 0); };
  const start = () => { if (!raf && !still && !document.hidden) { last = 0; raf = requestAnimationFrame(loop); } };
  const halt = () => { cancelAnimationFrame(raf); raf = 0; };
  const vis = () => (document.hidden ? halt() : start());
  const resize = () => { size(); if (still) still1(); };

  readAccent();
  size();
  mx = mxTo = w / 2;
  if (still) still1(); else start();
  window.addEventListener('resize', resize);
  document.addEventListener('visibilitychange', vis);

  return {
    horizon: f => { hzTo = f; if (still) still1(); },
    follow: el => { moonEl = el; track(0, true); if (still) still1(); },
    path: k => { litTo = k; if (still) still1(); },
    ripple,
    splash: (x, y, k = 1) => { ripple(x, y, 1.4 * k); setTimeout(() => ripple(x, y, 0.7 * k), 140); burst(x, y, Math.round(12 * k)); },
    drop: (x, y, r = 4, done) => {
      if (still) { done?.(); return; }
      drops.push({ x, y, vy: 0.4, r, land: hz * h + rand(4, 14), done });
      if (drops.length > 30) drops.shift()?.done?.();
    },
    shoot: (x, y) => { if (!still && y < hz * h - 20) fall = { x, y, vx: (x > w / 2 ? -1 : 1) * rand(3, 4.4), vy: rand(1.1, 1.7), life: 1 }; },
    cheer: () => { const H = hz * h; for (let i = 0; i < 6; i++) setTimeout(() => burst(mx + rand(-1, 1) * mr * 0.8, H + rand(6, 30), 6), i * 90); },
    voice: level => {
      const now = performance.now();
      if (still || level < 0.12 || now - lastVoice < 130) return;
      lastVoice = now;
      const H = hz * h;
      ripple(mx + rand(-0.3, 0.3) * mr, H + rand(8, 22), 0.35 + level * 1.3);
      if (level > 0.45) burst(mx + rand(-0.4, 0.4) * mr, H + rand(6, 18), 2);
    },
    pointer: (x, y) => {
      tx = x / w - 0.5; ty = y / h - 0.5;
      const now = performance.now();
      lastInput = now;
      if (y > hz * h + 3 && now - lastRing > 110) { lastRing = now; ripple(x, y, 0.45); burst(x, y, 1); }
    },
    sea: () => hz * h,
    accent: () => { readAccent(); if (still) still1(); },
    stop: () => { halt(); window.removeEventListener('resize', resize); document.removeEventListener('visibilitychange', vis); },
  };
}
