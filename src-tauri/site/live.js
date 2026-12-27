/* Only in the preview, never in the finished file: MoonAgent's pointer goes where the page changes, and the words are typed there. */
(() => {
  const D = document, still = matchMedia('(prefers-reduced-motion:reduce)').matches, sleep = ms => new Promise(r => setTimeout(r, ms));
  let v = +D.body.dataset.v || 0, look = D.body.dataset.look, hands = -1e9;
  const parse = h => new DOMParser().parseFromString(`<body>${h}</body>`, 'text/html').body;
  // what the server sent last, part by part: the page itself also holds what the design draws
  let was = new Map();
  const parts = b => new Map([...b.querySelectorAll('[data-part]')].map(e => [e.dataset.part, e]));
  for (const [k, e] of parts(parse(D.getElementById('plain').textContent))) was.set(k, e.outerHTML);

  /* ---- the pointer ---- */
  const hand = D.createElement('div'); hand.id = 'moon-hand'; hand.setAttribute('aria-hidden', 'true');
  hand.innerHTML = '<svg width="26" height="28" viewBox="0 0 26 28"><path d="M3 2l19 10.5-8.3 2.3L9.3 23z" fill="#e5372f" stroke="#fff" stroke-width="2" stroke-linejoin="round"/></svg><b>MoonAgent</b>';
  const css = D.createElement('style'); css.textContent = '#moon-hand{position:fixed;left:0;top:0;z-index:2147483000;pointer-events:none;opacity:0;transition:opacity .35s;will-change:transform;filter:drop-shadow(0 3px 7px #0006)}#moon-hand b{position:absolute;left:19px;top:20px;background:#e5372f;color:#fff;font:600 13px/1 "Segoe UI",system-ui,sans-serif;letter-spacing:0;padding:6px 9px;border-radius:3px 11px 11px;white-space:nowrap}#moon-hand[data-on]{opacity:1}@media print{#moon-hand{display:none}}';
  D.head.append(css); D.body.append(hand);
  let x = innerWidth * .7, y = innerHeight * .8, vx = 0, vy = 0, tx = x, ty = y, run = 0, last = 0, el = null;
  const frame = now => {
    const dt = Math.min(.032, (now - last) / 1000 || .016); last = now;
    if (el) { const p = place(el); if (p) { tx = p[0]; ty = p[1]; } }
    vx += ((tx - x) * 170 - vx * 23) * dt; vy += ((ty - y) * 170 - vy * 23) * dt; x += vx * dt; y += vy * dt;
    hand.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px)`;
    if (Math.hypot(tx - x, ty - y) + Math.hypot(vx, vy) > .6 || typing) requestAnimationFrame(frame); else run = 0;
  };
  const go = e => { el = e; hand.dataset.on = ''; if (still) { const p = place(e); if (p) { x = p[0]; y = p[1]; hand.style.transform = `translate(${x}px,${y}px)`; } return; } if (!run) { run = 1; last = performance.now(); requestAnimationFrame(frame); } };
  /* the end of the last word in a node */
  const place = n => {
    if (!n.isConnected) return null;
    let r; if (n.nodeType === 3) { const g = D.createRange(); g.selectNodeContents(n); const all = g.getClientRects(); r = all[all.length - 1]; } else r = n.getBoundingClientRect();
    if (!r) return null;
    return [Math.min(innerWidth - 130, Math.max(8, n.nodeType === 3 ? r.right : r.left + r.width * .5)), Math.min(innerHeight - 60, Math.max(8, n.nodeType === 3 ? r.bottom - 6 : r.top + Math.min(r.height * .5, innerHeight * .5)))];
  };
  for (const t of ['wheel', 'touchmove', 'keydown', 'pointerdown']) addEventListener(t, () => { hands = performance.now(); }, { passive: true });
  /* the page follows the work, unless the person is moving it themselves */
  let to = -1;
  const follow = n => {
    if (performance.now() - hands < 5000) return;
    const e = n.nodeType === 3 ? n.parentElement : n; if (!e) return; const r = e.getBoundingClientRect();
    if (r.top < 70 || r.bottom > innerHeight * .86) { const y = Math.max(0, scrollY + r.top - Math.max(90, innerHeight * .4)); if (Math.abs(y - to) > 40) { to = y; scrollTo({ top: y, behavior: still ? 'auto' : 'smooth' }); setTimeout(() => { to = -1; }, 700); } }
  };

  /* ---- typing ---- */
  let line = [], typing = false, wake = null;
  const type = async () => {
    typing = true;
    while (line.length) {
      const n = line[0]; if (!n.isConnected) { line.shift(); continue; }
      go(n); follow(n);
      const goal = n.moon; let left = line.reduce((a, m) => a + Math.max(0, m.moon.length - m.data.length), 0);
      if (!goal.startsWith(n.data)) { let k = 0; while (k < goal.length && goal[k] === n.data[k]) k++; if (n.data.length - k > 3) { n.data = n.data.slice(0, Math.max(k, n.data.length - Math.ceil((n.data.length - k) / 5) - 1)); await sleep(16); continue; } n.data = goal.slice(0, k); }
      if (n.data.length >= goal.length) { line.shift(); continue; }
      n.data = goal.slice(0, n.data.length + Math.max(1, Math.ceil(left / 70))); await sleep(16);
    }
    typing = false; wake?.();
  };
  const write = (n, text) => { if (still || D.hidden) { n.data = text; n.moon = undefined; return; } n.moon = text; if (!line.includes(n)) line.push(n); if (!typing) type(); };
  const said = n => n.moon ?? n.data;
  const texts = e => { const w = D.createTreeWalker(e, 4), out = []; while (w.nextNode()) if (w.currentNode.data.trim()) out.push(w.currentNode); return out; };
  /* something new comes in empty and is written */
  const fresh = e => { if (e.nodeType === 3) { const t = e.data; if (t.trim()) { e.data = ''; write(e, t); } return e; } if (e.nodeType === 1) for (const n of texts(e)) { const t = n.data; n.data = ''; write(n, t); } return e; };
  const morph = (old, neu) => {
    for (const a of [...old.attributes]) if (!neu.hasAttribute(a.name) && !['style', 'open', 'data-fresh', 'data-open', 'aria-expanded'].includes(a.name)) old.removeAttribute(a.name);
    for (const a of neu.attributes) if (old.getAttribute(a.name) !== a.value && a.name !== 'style') old.setAttribute(a.name, a.value);
    if (old.classList.contains('art') && !neu.firstChild) return;
    if (old.dataset.cut) { if (old.textContent !== neu.textContent) { old.innerHTML = neu.innerHTML; delete old.dataset.cut; go(old); follow(old); } return; }
    const a = [...old.childNodes], b = [...neu.childNodes];
    b.forEach((n, i) => {
      const o = a[i];
      if (!o) { const c = D.importNode(n, true); old.append(c); fresh(c); if (c.nodeType === 1 && !texts(c).length) go(c); }
      else if (o.nodeType !== n.nodeType || o.nodeName !== n.nodeName) { const c = D.importNode(n, true); o.replaceWith(c); fresh(c); }
      else if (o.nodeType === 3) { if (said(o) !== n.data) write(o, n.data); }
      else if (o.nodeType === 1) morph(o, n);
    });
    a.slice(b.length).forEach(o => o.remove());
  };
  const apply = async html => {
    const now = parts(parse(html)), have = parts(D.body);
    for (const [k, e] of have) if (!now.has(k) && was.has(k)) { go(e); follow(e); if (!still) { await sleep(420); e.animate([{ opacity: 1 }, { opacity: 0, transform: 'scale(.96)' }], { duration: 260, easing: 'ease-in' }); await sleep(250); } e.remove(); was.delete(k); }
    let before = null;
    for (const [k, e] of now) {
      const here = have.get(k)?.isConnected ? have.get(k) : null;
      if (!here) { const c = D.importNode(e, true); c.dataset.fresh = ''; before ? before.after(c) : D.getElementById('main').prepend(c); go(c); follow(c); fresh(c); setTimeout(() => delete c.dataset.fresh, 1600); before = c; }
      else { if (before && e.closest('main') && before.closest?.('main') !== null && before.nextElementSibling !== here && here.closest('main')) before.after(here); if (was.get(k) !== e.outerHTML) morph(here, e); before = here; }
      was.set(k, e.outerHTML);
    }
    dressAgain();
    if (typing) await new Promise(r => { wake = r; setTimeout(r, 6000); });
    dressAgain();
  };
  const keep = () => sessionStorage.setItem('moon', JSON.stringify([scrollY, x, y]));
  const back = sessionStorage.getItem('moon'); if (back) { sessionStorage.removeItem('moon'); const [s, a, b] = JSON.parse(back); scrollTo({ top: s, behavior: 'instant' }); x = tx = a; y = ty = b; }
  /* the first look: what is there already is written before the eyes */
  if (D.body.dataset.show === '1' && !back) { go(D.querySelector('h1') || D.body); for (const e of parts(D.body).values()) if (!e.matches('.bar')) fresh(e); }
  (async () => {
    for (let bad = 0; ;) {
      let r; try { r = await (await fetch('live?v=' + v, { cache: 'no-store' })).json(); bad = 0; } catch { if (++bad > 40) return; await sleep(Math.min(3000, 250 * bad)); continue; }
      if (r.v === v) continue;
      v = r.v;
      if (r.look !== look) { go(D.querySelector('.bar') || D.body); await sleep(still ? 0 : 420); keep(); location.reload(); return; }
      D.title = r.title; await apply(r.html);
      if (r.done) { el = null; if (!still) { tx = innerWidth - 150; ty = innerHeight - 70; if (!run) { run = 1; requestAnimationFrame(frame); } await sleep(900); } delete hand.dataset.on; }
    }
  })();
})();
