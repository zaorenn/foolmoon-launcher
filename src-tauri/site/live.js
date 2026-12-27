/* Only in the preview, never in the finished file. MoonAgent's pointer stands where the page is changing and says what is being done there; the
   user clicks a place and says what should become of it, and that is where the pointer goes. */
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

  /* what is being done, in a few words beside the pointer */
  const tr = D.documentElement.lang === 'tr', say = (a, b) => tr ? a : b, tag = hand.querySelector('b');
  const doing = (what, n) => { const p = n && (n.nodeType === 3 ? n.parentElement : n)?.closest?.('[data-part]'), name = p?.matches('.s') ? p.querySelector('h2')?.textContent.trim() : ''; const t = name && name.length < 30 ? `${name}: ${what}` : what; if (tag.textContent !== t) tag.textContent = t; };

  /* ---- typing ---- */
  let line = [], typing = false, wake = null;
  const type = async () => {
    typing = true;
    while (line.length) {
      const n = line[0]; if (!n.isConnected) { line.shift(); continue; }
      go(n); follow(n); doing(say('yazıyor', 'writing'), n);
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
    for (const [k, e] of have) if (!now.has(k) && was.has(k)) { go(e); follow(e); doing(say('siliyor', 'removing'), e); if (!still) { await sleep(420); e.animate([{ opacity: 1 }, { opacity: 0, transform: 'scale(.96)' }], { duration: 260, easing: 'ease-in' }); await sleep(250); } e.remove(); was.delete(k); }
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
  const keep = w => sessionStorage.setItem('moon', JSON.stringify([scrollY, x, y, w]));
  const back = sessionStorage.getItem('moon'); if (back) { sessionStorage.removeItem('moon'); const [s, a, b, w] = JSON.parse(back); if (w) { doing(w); go(D.querySelector('.bar') || D.body); setTimeout(() => { el = null; delete hand.dataset.on; }, 1400); } scrollTo({ top: s, behavior: 'instant' }); x = tx = a; y = ty = b; }
  /* the first look: what is there already is written before the eyes */
  if (D.body.dataset.show === '1' && !back) { go(D.querySelector('h1') || D.body); for (const e of parts(D.body).values()) if (!e.matches('.bar')) fresh(e); }
  /* ---- the user points ---- */
  let whole = D.body.dataset.done === '1', busy = false, quiet = 0, at = null, words = '';
  const host = D.createElement('div'), S = host.attachShadow({ mode: 'open' }); host.id = 'moon-say'; host.style.cssText = 'all:initial;position:absolute;left:0;top:0;z-index:2147482000'; D.body.append(host);
  S.innerHTML = `<style>*{box-sizing:border-box;margin:0;font:400 15px/1.45 "Segoe UI",system-ui,sans-serif;letter-spacing:0}
.on,.over{position:absolute;pointer-events:none;border:2px solid #e5372f;border-radius:4px}.over{border:1px dashed #e5372f}
form{position:absolute;width:min(360px,calc(100vw - 24px));background:#fff;color:#1b1a19;border-radius:12px;padding:12px;box-shadow:0 12px 38px #0005,0 0 0 1px #0002;display:grid;gap:9px}
label{font-weight:600;font-size:14px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}textarea{width:100%;resize:none;height:62px;border:1px solid #8a8580;border-radius:7px;padding:8px 10px;color:#1b1a19;background:#fff}textarea:focus{outline:2px solid #e5372f;outline-offset:-1px;border-color:transparent}
div.r{display:flex;justify-content:flex-end;gap:8px;align-items:center}p:empty{display:none}p{font-size:14px;color:#5a544f;max-height:130px;overflow:auto;white-space:pre-line}button{height:34px;padding:0 15px;border:0;border-radius:7px;background:#c92a22;color:#fff;font-weight:600;cursor:pointer}button[type=button]{background:none;color:#5a544f;padding:0 8px}button:focus-visible{outline:2px solid #1b1a19;outline-offset:2px}button:disabled{opacity:.55;cursor:default}
.set{display:grid;grid-template-columns:auto 1fr auto;gap:7px 12px;align-items:center;font-size:14px;border-top:1px solid #0002;padding-top:10px}.set[hidden],.set span[hidden],.set i[hidden]{display:none}.set output{font-size:13px;color:#5a544f;min-width:42px;text-align:right;font-variant-numeric:tabular-nums}
input[type=range]{width:100%;accent-color:#c92a22;height:22px;cursor:pointer}input:focus-visible{outline:2px solid #1b1a19;outline-offset:2px}.pick{grid-column:2/4;display:flex;gap:4px;justify-content:flex-end}.pick button{height:30px;padding:0 11px;background:#f0eeec;color:#1b1a19;font-weight:400;font-size:13px}.pick button[aria-pressed=true]{background:#1b1a19;color:#fff}
.hint{position:fixed;left:50%;bottom:22px;translate:-50% 0;background:#1b1a19;color:#fff;padding:9px 16px;border-radius:9px;font-size:15px;white-space:nowrap;box-shadow:0 6px 22px #0005;pointer-events:none}[hidden]{display:none!important}</style>
<div class="over" hidden></div><div class="on" hidden></div><form hidden><label for="t"></label><textarea id="t" maxlength="1000"></textarea><p role="status"></p><div class="r"><button type="button"></button><button type="submit"></button></div><div class="set"></div></form><div class="hint" hidden></div>`;
  const [over, on, form, hint] = ['.over', '.on', 'form', '.hint'].map(q => S.querySelector(q)), area = S.querySelector('textarea'), told = S.querySelector('p'), [shut, send] = S.querySelectorAll('button');
  shut.textContent = say('Kapat', 'Close'); send.textContent = say('Değiştir', 'Change'); area.placeholder = say('Örneğin: daha kısa yaz, yazıyı büyüt', 'For example: make it shorter, larger letters'); hint.textContent = say('Bir yere tıkla, ne değişsin söyle', 'Click a place and say what should change');
  /* what can be set by hand: written at once, without a model */
  let sets = {}; try { sets = JSON.parse(D.body.dataset.sets || '{}'); } catch { /* a page without any */ }
  const box = S.querySelector('.set'), sheetOf = D.getElementById('sets');
  const later = {}; let sent = Promise.resolve();
  const put = (part, k, val, wait = 70) => { (sets[part] ||= {})[k] = val === null ? undefined : String(val); clearTimeout(later[k]); later[k] = setTimeout(() => { sent = sent.then(async () => { const r = await post('set', { part, [k]: val }); if (!r.ok) told.textContent = (await r.json()).said; }).catch(() => { told.textContent = say('FoolMoon yanıt vermedi.', 'FoolMoon did not answer.'); }); }, wait); };
  const controls = (part, t) => {
    box.textContent = ''; const id = part.dataset.part, now = () => sets[id] || {}, head = t.matches('h1,h2,.name');
    const range = (k, name, lo, hi, own, unit) => {
      const l = D.createElement('span'), i = D.createElement('input'), o = D.createElement('output'); l.textContent = name; i.type = 'range'; i.min = lo; i.max = hi; i.step = unit === '%' ? 5 : 1; i.value = now()[k] ?? own; i.setAttribute('aria-label', name);
      const tell = () => { o.textContent = now()[k] === undefined ? say('kendi', 'own') : (unit === '%' ? say('%' + i.value, i.value + '%') : i.value + unit); }; tell();
      i.addEventListener('input', () => { put(id, k, +i.value); tell(); }); box.append(l, i, o);
    };
    const pick = (k, name, all) => {
      const l = D.createElement('span'), g = D.createElement('div'); l.textContent = name; g.className = 'pick'; g.setAttribute('role', 'group'); g.setAttribute('aria-label', name);
      for (const [val, word] of all) { const b = D.createElement('button'); b.type = 'button'; b.textContent = word; b.setAttribute('aria-pressed', now()[k] === val); b.addEventListener('click', () => { const off = now()[k] === val; put(id, k, off ? null : val, 0); for (const x of g.children) x.setAttribute('aria-pressed', x === b && !off); }); g.append(b); }
      box.append(l, g);
    };
    range(head ? 'head' : 'text', head ? say('Başlık boyutu', 'Heading size') : say('Yazı boyutu', 'Text size'), head ? 50 : 70, 180, 100, '%');
    const cut = (t.matches('.go>*') && t) || part.querySelector('.btn,.art,figure img') || part.querySelector('.items>li');
    if (cut && !part.matches('.bar,.foot')) range('round', say('Köşe yuvarlaklığı', 'Corner radius'), 0, 60, Math.min(60, parseInt(getComputedStyle(cut).borderTopLeftRadius) || 0), ' px');
    if (part.matches('.s,.top')) { range('space', say('Üst ve alt boşluk', 'Space above and below'), 20, 250, 100, '%'); const three = [['left', say('Sol', 'Left')], ['center', say('Orta', 'Centre')], ['right', say('Sağ', 'Right')]]; pick('align', say('Hizalama', 'Alignment'), three);
      if (part.querySelector('.go')) { pick('go', say('Düğmenin yeri', 'Button position'), three); if (part.querySelectorAll('.go>*').length > 1) pick('stack', say('Düğme düzeni', 'Button layout'), [['row', say('Yan yana', 'Side by side')], ['column', say('Alt alta', 'Stacked')]]); } }
    const b = D.createElement('button'); b.type = 'button'; b.textContent = say('Tasarımın kendisine dön', 'Back to the design'); b.style.cssText = 'grid-column:1/4;justify-self:start;padding:0;height:26px;font-weight:400;font-size:13px;text-decoration:underline'; b.addEventListener('click', () => { sets[id] = {}; for (const k in later) clearTimeout(later[k]); sent = sent.then(() => post('set', { part: id, reset: true })).catch(() => {}); controls(part, t); }); box.append(b);
  };
  const post = (what, body) => fetch(what, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) });
  const frameOf = (box, e, m = 4) => { const r = e.getBoundingClientRect(); box.style.cssText = `left:${r.left + scrollX - m}px;top:${r.top + scrollY - m}px;width:${r.width + 2 * m}px;height:${r.height + 2 * m}px`; box.hidden = !r.width; };
  /* the smallest thing under the pointer that means something by itself */
  const thing = t => t.closest?.('.go>*,.items>li,h1,h2,.lead,.go,blockquote,cite,figure,.say p,.ways>div,.s header p,.name') || t.closest?.('[data-part]');
  const plain = t => !t.closest || !((t.closest('a,button,summary') && !t.closest('.go')) || host.contains(t) || t === host);
  const close = () => { form.hidden = on.hidden = true; at = null; told.textContent = ''; if (!busy) post('point', { part: '' }).catch(() => {}); };
  D.addEventListener('mousemove', e => { const t = whole && !busy && form.hidden && plain(e.target) ? thing(e.target) : null; if (t) frameOf(over, t); else over.hidden = true; }, { passive: true });
  D.addEventListener('mouseleave', () => { over.hidden = true; });
  D.addEventListener('click', e => {
    if (!whole || busy || e.target === host || !plain(e.target) || String(getSelection())) return;
    const t = thing(e.target); if (!t) return; e.preventDefault();
    at = t; hint.hidden = over.hidden = true; frameOf(on, t); words = t.matches('.top') ? '' : t.textContent.trim().replace(/\s+/g, ' ').slice(0, 160);
    const part = t.closest('[data-part]'), name = t.matches('.go>*') ? say('Düğme', 'Button') + ': ' + words : part.matches('.s') ? part.querySelector('h2')?.textContent.trim() : say(part.matches('.top') ? 'Sayfanın başı' : part.matches('.bar') ? 'Üst çubuk' : 'Sayfanın altı', part.matches('.top') ? 'Top of the page' : part.matches('.bar') ? 'The bar' : 'Foot of the page');
    S.querySelector('label').textContent = name; told.textContent = ''; area.value = ''; controls(part, t); form.hidden = false; const w = form.offsetWidth, h = form.offsetHeight;
    form.style.left = Math.max(12, Math.min(innerWidth - w - 12, e.clientX - 30)) + scrollX + 'px'; form.style.top = scrollY + (e.clientY + 18 + h > innerHeight ? Math.max(12, e.clientY - h - 18) : e.clientY + 18) + 'px'; area.focus({ preventScroll: true });
    post('point', { part: part.dataset.part, words }).catch(() => {});
  });
  addEventListener('keydown', e => { if (e.key === 'Escape' && !form.hidden && !busy) close(); });
  shut.addEventListener('click', close);
  area.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); form.requestSubmit(); } });
  form.addEventListener('submit', async e => {
    e.preventDefault(); const said = area.value.trim(); if (!said || busy || !at) return;
    const part = at.closest('[data-part]')?.dataset.part || '', was = v; busy = send.disabled = area.disabled = true; told.textContent = say('Bakıyorum…', 'Looking at it…'); go(at); doing(say('düşünüyor', 'thinking'));
    const watch = setInterval(async () => { try { if ((await (await fetch('asks', { cache: 'no-store' })).json()).asks && busy) { const w = say('onayını bekliyor', 'waits for your yes'); told.textContent = say('Bu sayfa FoolMoon dışında değiştirilmiş. Üstüne yazmak için FoolMoon ekranda onayını bekliyor.', 'This page was changed outside FoolMoon. FoolMoon asks on your screen whether to write over it.'); doing(w); } } catch {} }, 1500);
    let r = {}; try { r = await (await post('say', { part, words, said })).json(); } catch { r.said = say('FoolMoon yanıt vermedi.', 'FoolMoon did not answer.'); }
    clearInterval(watch); busy = send.disabled = area.disabled = false; if (!typing) { el = null; delete hand.dataset.on; }
    // changed: the page itself is the answer. Not changed: why
    await sleep(300); if (v !== was) close(); else { told.textContent = r.said || say('Bir şey değişmedi.', 'Nothing changed.'); on.hidden = !at?.isConnected; area.focus({ preventScroll: true }); }
  });
  addEventListener('resize', () => { if (at?.isConnected && !on.hidden) frameOf(on, at); });
  const invite = () => { if (sessionStorage.getItem('moon-hint')) return; sessionStorage.setItem('moon-hint', '1'); hint.hidden = false; setTimeout(() => { hint.hidden = true; }, 7000); };
  if (whole) invite();

  (async () => {
    for (let bad = 0; ;) {
      let r; try { r = await (await fetch('live?v=' + v, { cache: 'no-store' })).json(); bad = 0; } catch { if (++bad > 40) return; await sleep(Math.min(3000, 250 * bad)); continue; }
      if (r.v === v) continue;
      v = r.v;
      if (r.look !== look) { const w = say('görünümü değiştiriyor', 'changing the look'); doing(w, null); go(D.querySelector('.bar') || D.body); await sleep(still ? 0 : 300); keep(w); location.reload(); return; }
      clearTimeout(quiet); whole = r.done; D.title = r.title; if (r.css !== undefined && sheetOf.textContent !== r.css) { sheetOf.textContent = r.css; if (!on.hidden && at?.isConnected) requestAnimationFrame(() => frameOf(on, at)); } await apply(r.html);
      if (r.done) { await sleep(500); if (!busy) { el = null; delete hand.dataset.on; } invite(); }
      else quiet = setTimeout(() => { if (!typing) doing(say('düşünüyor', 'thinking')); }, 1500);
    }
  })();
})();
