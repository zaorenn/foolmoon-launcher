import { useEffect, useRef, useState, type PointerEvent as Pt, type RefObject } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on, store, type Settings } from '../ui/bridge';
import { pref } from '../ui/look';
import { Ic } from '../ui/icons';
import { TEXT } from '../i18n/settings/widgets';
import { TEXT as WORDS } from '../i18n/widgets/main';
import { GROUPS, PRESETS, SETS, layout, named, type Group } from '../widgets/presets';
import { known, moved, type Skin } from '../widgets/movein';
import { CARDS, CONTROLS, EDGE, FONTS, KINDS, MAX_ITEMS, MAX_LAYERS, SIZES, SKINS, SLOT, SOURCES, TOKENS, clean, decode, encode, isControl, readDesk, readOwn, rest, settle, sized, spot, type Desk, type Kind, type Layer, type Placed, type Size, type SkinId, type Spec } from '../widgets/spec';
import { useOwn } from '../widgets/glass';
import { SKIN, dress, radiusOf } from '../widgets/skins';
import { WidgetView } from '../widgets/view';
import { useWallpaper } from './stage';
import { onTry } from './try';
import { ShareCard } from './sharecard';
import './widgets.css';

type L10n = 'tr' | 'en';
const fresh = () => Date.now().toString(36) + Math.random().toString(36).slice(2, 5);
/** What a new part starts as, on a card of any size. */
const START: Record<Kind, Partial<Layer>> = {
  text: { w: 128, h: 24, t: '{time}', size: 18, weight: 600 }, ring: { w: 80, h: 80, v: 'day', size: 9, tone: 'acc' }, bar: { w: 128, h: 6, v: 'day', tone: 'acc' }, dial: { w: 100, h: 100 }, moon: { w: 80, h: 80 }, sky: { w: 40, h: 40 },
  cover: { w: 90, h: 90 }, keys: { w: 128, h: 40 }, month: { w: 136, h: 136 }, todos: { w: 128, h: 100 }, days: { w: 136, h: 68 }, year: { w: 136, h: 80 }, box: { w: 128, h: 30, tone: 'acc', o: 0.3 }, ctl: { w: 48, h: 48, c: 'volume' },
};

const SLOTS = { c: '1×1', b: '2×1', s: '2×2' };
const GROUP_ICON: Record<Group, string> = { controls: 'tune', time: 'timer', date: 'square', weather: 'sun', pc: 'chip', music: 'note', tasks: 'check', moon: 'moon', words: 'type' };
function Swatches({ value, own, label, onPick }: { value: string; own?: string; label: string; onPick: (v: string) => void }) {
  return <label className={'swc pick' + (value ? ' on' : '')} title={label} style={value ? { background: value } : undefined}><input type="color" aria-label={label} value={value || own || '#d3322c'} onChange={e => onPick(e.target.value)} /></label>;
}
function Slide({ label, min, max, step = 1, value, show = String, onChange }: { label: string; min: number; max: number; step?: number; value: number; show?: (v: number) => string; onChange: (v: number) => void }) {
  return <label className="wp-row"><span>{label}</span><span className="range"><input type="range" aria-label={label} min={min} max={max} step={step} value={value} style={{ '--v': (value - min) / (max - min) } as React.CSSProperties} onChange={e => onChange(Number(e.target.value))} /><span>{show(value)}</span></span></label>;
}
const Skins = ({ T, value, any, onPick }: { T: (typeof TEXT)['tr']; value: SkinId | ''; any?: boolean; onPick: (s: SkinId | '') => void }) => {
  // under liquid glass every widget is of it; only one without a card can be without it
  const glass = useOwn().on, offered = glass ? (['liquid', 'bare'] as const) : SKINS;
  return (
  <div className="wp-skins" role="group" aria-label={T.skin}>
    {any && <button type="button" aria-pressed={!value} className={!value ? 'on' : ''} title={T.skinAny} onClick={() => onPick('')}><i className="any" />{T.skinAny}</button>}
    {offered.map(s => { const k = dress({ skin: s }, glass), name = s === 'liquid' && !glass ? T.skinTheme : T.skins[s], on = value === s || (glass && !!value && s === 'liquid' && value !== 'bare'); return <button key={s} type="button" aria-pressed={on} className={on ? 'on' : ''} title={name} onClick={() => onPick(s)}><i className={k.liquid ? 'k-liquid' : 'k-' + (s === 'liquid' ? 'theme' : s)} style={{ background: k.bare ? undefined : k.bg, color: k.ink }}>{k.bare || k.liquid ? '' : 'A'}</i>{name}</button>; })}
  </div>
  );
};

/** Settings ▸ Widgets: the desktop in small on top, what to put on it below, and the workshop. */
export function WidgetsTab({ L, s, onShown, flash }: { L: L10n; s: Settings; onShown: (v: boolean) => void; flash: (t: string, bad?: boolean) => void }) {
  const T = TEXT[L], W10 = WORDS[L], wall = useWallpaper();
  const [desk, setDeskState] = useState<Desk>(() => readDesk(localStorage.getItem('fm.widgets')));
  const [own, setOwnState] = useState<Spec[]>(() => readOwn(localStorage.getItem('fm.widgets.own')));
  const [skins, setSkins] = useState<Skin[]>([]);
  useEffect(() => { invoke<Skin[] | null>('movein_widgets').then(l => setSkins((l ?? []).some(known) ? l! : []), () => {}); }, []);
  const [was, setWas] = useState<Desk | null>(null);
  const [sel, setSel] = useState('');
  const [group, setGroup] = useState<Group | '' | 'mine' | 'people'>('');
  const [people, setPeople] = useState<{ list: { spec: Spec; by: string; about: string }[]; state: string } | null>(null);
  const loadPeople = () => { setPeople(null); invoke<{ widgets?: { id: string; by: string; about: string; code: string }[]; state: string } | null>('market_list').then(m => setPeople({ list: (m?.widgets ?? []).flatMap(w => { const x = decode(w.code); return x ? [{ spec: { ...x, id: 'shelf-' + w.id }, by: w.by, about: w.about }] : []; }), state: m ? m.state : 'closed' }), () => setPeople({ list: [], state: 'offline' })); };
  useEffect(() => { if (group === 'people' && !people) loadPeople(); }, [group]);
  const [skin, setSkin] = useState<SkinId | ''>('');
  const [draft, setDraft] = useState<{ spec: Spec; from: string } | null>(null);
  const [code, setCode] = useState(''), [err, setErr] = useState(''), [ask, setAsk] = useState('');
  const page = useRef<HTMLDivElement>(null), stage = useRef<HTMLDivElement>(null);
  const [find, setFind] = useState(''), [slots, setSlots] = useState<Size | ''>('');
  // arranging: the desktop stays in sight while the gallery goes by under it, and every widget has its minus, there too
  const [edit, setEditState] = useState(false);
  const setEdit = (v: boolean) => { setEditState(v); pref.set('widgets.edit', v ? '1' : ''); };
  useEffect(() => { const off = () => { if (pref.get('widgets.edit', '')) pref.set('widgets.edit', ''); }; off(); addEventListener('pagehide', off); return () => { off(); removeEventListener('pagehide', off); }; }, []);
  const head = useRef<HTMLDivElement>(null);
  // the gallery's own list stays just under it
  useEffect(() => { const el = head.current; if (!el || !edit) return; const ro = new ResizeObserver(() => page.current?.style.setProperty('--top-h', el.offsetHeight + 'px')); ro.observe(el); return () => ro.disconnect(); }, [edit]);
  const [carry, setCarry] = useState<{ spec: Spec; x: number; y: number; k: number } | null>(null);
  const hold = useRef<{ x: number; y: number; far: boolean } | null>(null);
  const area: [number, number] = [screen.availWidth || 1920, screen.availHeight || 1032];

  // dragged on the desktop itself while this page is open
  useEffect(() => { const un = on<{ k: string; v: string }>('fm-pref', p => { if (p.k === 'widgets') setDeskState(readDesk(p.v)); }); return () => { un.then(f => f()); }; }, []);
  const setDesk = (d: Desk) => { setDeskState(d); pref.set('widgets', JSON.stringify(d)); };
  const setOwn = (o: Spec[]) => { setOwnState(o); pref.set('widgets.own', JSON.stringify(o)); };
  const show = (v: boolean) => { onShown(v); invoke('widgets_show', { on: v }).catch(() => {}); };
  const top = () => page.current?.closest('main')?.scrollTo({ top: 0 });

  const one = desk.items.find(p => p.key === sel);
  const change = (key: string, fn: (p: Placed) => Placed) => setDesk({ ...desk, items: desk.items.map(p => (p.key === key ? settle(fn(p), ...area) : p)) });
  const add = (spec: Spec) => {
    if (desk.items.length >= MAX_ITEMS) return flash(T.full, true);
    const key = fresh();
    setDesk({ ...desk, items: [...desk.items, { key, spec, z: 1, ...spot(desk.items, spec.size, ...area) }] });
    setSel(key);
    if (!s.widgets) show(true);
    flash(T.added(spec.name));
  };
  /** Over the small desktop: where the widget's corner is on the real one, and how small things are drawn there. */
  const over = (cx: number, cy: number) => { const r = stage.current?.getBoundingClientRect(); return r && cx >= r.left && cx <= r.right && cy >= r.top && cy <= r.bottom ? { x: (cx - r.left) * area[0] / r.width, y: (cy - r.top) * area[0] / r.width, k: r.width / area[0] } : null; };
  const lift = (v: Spec, z: number) => ({
    onPointerDown: (e: Pt) => { if (e.button) return; e.currentTarget.setPointerCapture(e.pointerId); hold.current = { x: e.clientX, y: e.clientY, far: false }; },
    onPointerMove: (e: Pt) => {
      const h = hold.current;
      if (!h || (!h.far && Math.hypot(e.clientX - h.x, e.clientY - h.y) < 6)) return;
      if (!h.far) { h.far = true; if (!edit) setEdit(true); }
      setCarry({ spec: v, x: e.clientX, y: e.clientY, k: over(e.clientX, e.clientY)?.k ?? z });
    },
    onPointerUp: (e: Pt) => {
      const h = hold.current, at = h?.far ? over(e.clientX, e.clientY) : null;
      setCarry(null);
      if (!at) return;
      if (desk.items.length >= MAX_ITEMS) return flash(T.full, true);
      const [w, hh] = SIZES[v.size], key = fresh();
      setDesk({ ...desk, items: [...desk.items, rest({ key, spec: v, z: 1, x: at.x - w / 2, y: at.y - hh / 2 }, desk.items, ...area)] });
      setSel(key);
      if (!s.widgets) show(true);
    },
    onPointerCancel: () => { hold.current = null; setCarry(null); },
    // a drag ends with a click too, and that one adds nothing
    onClick: () => { if (hold.current?.far) { hold.current = null; return; } hold.current = null; add(v); },
  });
  const useSet = (x: (typeof SETS)[number]) => { setWas(desk); setDesk({ ...desk, items: layout(x, ...area, W10) }); setSel(''); if (!s.widgets) show(true); flash(T.cleared); };
  const moveIn = () => { setWas(desk); setDesk({ ...desk, items: [...desk.items, ...moved(skins, devicePixelRatio || 1, ...area, W10, fresh())].slice(0, MAX_ITEMS) }); setSkins([]); setSel(''); if (!s.widgets) show(true); flash(T.moved); };
  const openCode = (c = code) => { const x = decode(c); if (!x) return setErr(T.bad); setErr(''); setCode(''); setDraft({ spec: { ...x, id: 'own-' + fresh() }, from: '' }); top(); };
  useEffect(() => onTry('widget', c => openCode(c)), []);
  const save = (x: Spec) => {
    if (draft?.from) change(draft.from, p => ({ ...p, spec: x }));
    else { setOwn([x, ...own.filter(o => o.id !== x.id)]); setGroup('mine'); }
    setDraft(null);
    flash(T.saved(x.name));
  };

  const [card, setCard] = useState<Spec | null>(null);
  const shown = group === 'mine' ? own : group === 'people' ? (people?.list ?? []).map(w => w.spec) : PRESETS.filter(p => !group || p.group === group).map(p => named(p.spec, W10));
  const wear = (x: Spec): Spec => { const y = skin && group !== 'mine' ? { ...x, skin, accent: undefined } : x; return slots && isControl(y) ? sized(y, slots) : y; };
  const lang = L === 'tr' ? 'tr-TR' : 'en', q = find.trim().toLocaleLowerCase(lang);
  // looked for by its name, its group's and what it shows; a search goes through every group
  const hit = (x: Spec, g: string) => [x.name, g, ...x.layers.map(l => (l.k === 'text' ? '' : T.kinds[l.k]))].join(' ').toLocaleLowerCase(lang).includes(q);
  const parts: { id: string; name: string; list: Spec[] }[] = group === 'mine' || group === 'people'
    ? [{ id: group, name: '', list: shown.filter(x => !q || hit(x, '')) }]
    : GROUPS.filter(g => q || !group || g === group).map(g => ({ id: g, name: T.groups[g], list: PRESETS.filter(p => p.group === g).map(p => named(p.spec, W10)).filter(x => !q || hit(x, T.groups[g])) })).filter(p => p.list.length);
  const cat = (id: typeof group, name: string, icon: string) => <button key={id || 'all'} type="button" className={'mk-tag' + (group === id ? ' on' : '')} aria-pressed={group === id} onClick={() => { setGroup(id); setFind(''); }}><Ic n={icon} size={15} />{name}</button>;

  if (draft) return <Workshop key={draft.spec.id + draft.from} T={T} start={draft.spec} wall={wall} onSave={save} onClose={() => setDraft(null)} />;
  return (
    <div className="wpage" ref={page}>
      <p className="lead">{T.lead}</p>
      <div className="field"><div className="ft"><b id="wp-show">{T.show}</b><small>{T.showSub}</small></div><div className="fc"><button className={'sw' + (s.widgets ? ' on' : '')} role="switch" aria-checked={!!s.widgets} aria-labelledby="wp-show" onClick={() => show(!s.widgets)} /></div></div>

      <div ref={head} className={'wp-top' + (edit ? ' edit' : '')}>
        <Stage edit={edit} box={stage} T={T} desk={desk} area={area} wall={wall} sel={sel} onSel={setSel} onDesk={setDesk} />
        <div className="wp-bar">
          {edit && !one ? <><span className="muted">{T.arrangeHint}</span></> : one ? <>
            <b>{one.spec.name}</b>
            <button type="button" className="btn ghost sm" onClick={() => { setDraft({ spec: one.spec, from: one.key }); top(); }}><Ic n="pen" sw={1.8} size={13} />{T.edit}</button>
            <button type="button" className="btn ghost sm" onClick={() => add({ ...one.spec })}><Ic n="copy" sw={1.8} size={13} />{T.copyOf}</button>
            <button type="button" className="btn ghost sm" onClick={() => { setDesk({ ...desk, items: desk.items.filter(p => p.key !== one.key) }); setSel(''); }}><Ic n="trash" sw={1.8} size={13} />{T.remove}</button>
          </> : <span className="muted">{desk.items.length ? T.drag : T.empty}</span>}
          {was && <button type="button" className="btn ghost sm" onClick={() => { setDesk(was); setWas(null); flash(T.restored); }}><Ic n="undo" sw={1.9} size={13} />{T.undo}</button>}
          <button type="button" className={'btn sm' + (edit ? '' : ' ghost')} aria-pressed={edit} onClick={() => { setEdit(!edit); setSel(''); }}>{edit ? <Ic n="check" sw={2} size={13} /> : <Ic n="move" sw={1.8} size={13} />}{edit ? T.finish : T.arrange}</button>
        </div>
        {one && !edit && <div className="wp-one">
          <Skins T={T} value={one.spec.skin} onPick={k => k && change(one.key, p => ({ ...p, spec: { ...p.spec, skin: k, accent: undefined } }))} />
          {isControl(one.spec) && <div className="wp-row"><span>{T.slots}</span><div className="seg">{(['c', 'b', 's'] as const).map(v => <button key={v} type="button" aria-pressed={one.spec.size === v} className={one.spec.size === v ? 'on' : ''} onClick={() => change(one.key, p => ({ ...p, spec: sized(p.spec, v) }))}>{SLOTS[v]}</button>)}</div></div>}
          <Slide label={T.size} min={60} max={200} step={5} value={Math.round(one.z * 100)} show={v => `${v / 100}×`} onChange={v => change(one.key, p => ({ ...p, z: v / 100 }))} />
          <div className="wp-row"><span>{T.accent}</span><span className="swatches"><button type="button" className={'swc theme' + (one.spec.accent ? '' : ' on')} aria-pressed={!one.spec.accent} aria-label={T.fromSkin} title={T.fromSkin} style={{ background: SKIN[one.spec.skin].acc }} onClick={() => change(one.key, p => ({ ...p, spec: { ...p.spec, accent: undefined } }))} /><Swatches value={one.spec.accent ?? ''} own={SKIN[one.spec.skin].acc} label={T.accent} onPick={c => change(one.key, p => ({ ...p, spec: { ...p.spec, accent: c } }))} /></span></div>
          {one.spec.layers.some(l => l.t?.includes('{left}')) && <label className="wp-row"><span>{T.to}</span><input className="inp" type="date" value={one.spec.to ?? ''} onChange={e => e.target.value && change(one.key, p => ({ ...p, spec: { ...p.spec, to: e.target.value } }))} /></label>}
        </div>}
      </div>
      <div className="field"><div className="ft"><b id="wp-lock">{T.lock}</b><small>{T.lockSub}</small></div><div className="fc"><button className={'sw' + (desk.locked ? ' on' : '')} role="switch" aria-checked={!!desk.locked} aria-labelledby="wp-lock" onClick={() => setDesk({ ...desk, locked: !desk.locked })} /></div></div>

      {!!skins.length && <div className="field wp-move"><div className="ft"><b>{T.move(skins.filter(known).length)}</b><small>{T.moveSub}{skins.some(x => !known(x)) ? ' ' + T.moveNot(skins.filter(x => !known(x)).map(x => x.name).join(', ')) : ''}</small></div><div className="fc"><button type="button" className="btn sm" onClick={moveIn}>{T.moveGo}</button></div></div>}
      <div className="grp">{T.sets}</div>
      <p className="muted note">{T.setsSub}</p>
      <div className="wp-sets">{SETS.map(x => <button key={x.id} type="button" className="wp-set" onClick={() => useSet(x)}><Mini items={layout(x, 1366, 720, W10)} area={[1366, 720]} wall={wall} /><b>{T.setNames[x.id]}</b></button>)}</div>

      <div className="grp">{T.shelf}</div>
      <div className="wp-gal">
        <div className="wp-side">
          <label className="wp-find"><Ic n="search" size={14} /><input type="search" value={find} placeholder={T.find} aria-label={T.find} spellCheck={false} onChange={e => setFind(e.target.value)} /></label>
          <div className="mk-tags">
            {cat('', T.all, 'app')}
            {GROUPS.map(g => cat(g, T.groups[g], GROUP_ICON[g]))}
            {cat('mine', T.mine, 'star')}
            {cat('people', T.people, 'people')}
          </div>
        </div>
        <div className="wp-main">
      {group !== 'mine' && <Skins T={T} any value={skin} onPick={setSkin} />}
      {parts.some(p => p.id === 'controls') && <div className="wp-row"><span>{T.slots}</span><div className="seg">{(['', 'c', 'b', 's'] as const).map(v => <button key={v} type="button" aria-pressed={slots === v} className={slots === v ? 'on' : ''} onClick={() => setSlots(v)}>{v ? SLOTS[v] : T.slotAny}</button>)}</div></div>}
      {group === 'mine' && !own.length && <p className="muted">{T.mineEmpty}</p>}
      {group === 'people' && !people && <p className="muted" role="status">{T.loading}</p>}
      {group === 'people' && people && (people.state || !people.list.length) && <div className="mk-note"><span>{people.state === 'offline' ? T.offline : T.peopleEmpty}</span><button type="button" className="btn ghost sm" onClick={loadPeople}>{T.again}</button></div>}
      {!!q && !parts.some(p => p.list.length) && <p className="muted" role="status">{T.nothing(find.trim())}</p>}
      <div className="wp-shelf" style={wall ? { backgroundImage: `url("${wall}")` } : undefined}>
        {parts.map(part => <div key={part.id} className="wp-part">
          {part.name && <h3>{part.name}</h3>}
          <div>{part.list.map(x => { const v = wear(x), z = x.size === 'l' ? .62 : isControl(x) ? 1 : .78; return (
          <div key={x.id} className="wp-item">
            <button type="button" className="wp-pick" aria-label={T.add(x.name)} title={T.add(x.name)} {...lift(v, z)}><WidgetView spec={v} z={z} back={wall ? { src: wall, x: 60, y: 40, w: 640, h: 400 } : undefined} /><i className="wp-plus" aria-hidden="true"><Ic n="plus" sw={2.6} size={12} /></i></button>
            <span className="wp-cap"><b title={group === 'people' ? people?.list.find(w => w.spec === x)?.about || undefined : undefined}>{x.name}{group === 'people' && people?.list.find(w => w.spec === x)?.by && <small>{people.list.find(w => w.spec === x)!.by}</small>}</b>
              <button type="button" className="wp-ic" aria-label={`${x.name}: ${T.edit}`} title={T.edit} onClick={() => { setDraft({ spec: group === 'mine' ? x : { ...v, id: 'own-' + fresh() }, from: '' }); top(); }}><Ic n="pen" sw={1.8} size={13} /></button>
              {group === 'mine' && <>
                <button type="button" className="wp-ic" aria-label={`${x.name}: ${T.share}`} title={T.share} onClick={() => setCard(x)}><Ic n="send" sw={1.8} size={13} /></button>
                <button type="button" className={'wp-ic' + (ask === x.id ? ' sure' : '')} aria-label={`${x.name}: ${ask === x.id ? T.sure : T.forget}`} title={ask === x.id ? T.sure : T.forget} onBlur={() => setAsk('')} onClick={() => { if (ask !== x.id) return setAsk(x.id); setOwn(own.filter(o => o.id !== x.id)); setAsk(''); }}><Ic n={ask === x.id ? 'check' : 'trash'} sw={1.8} size={13} /></button>
              </>}
            </span>
          </div>); })}</div>
        </div>)}
      </div>
        </div>
      </div>
      {carry && <div className="wp-carry" style={{ left: carry.x, top: carry.y }}><WidgetView spec={carry.spec} z={carry.k} back={wall ? { src: wall, x: 60, y: 40, w: 640, h: 400 } : undefined} /></div>}

      <div className="grp">{T.make}</div>
      <div className="field"><div className="ft"><b>{T.make}</b><small>{T.makeSub}</small></div><div className="fc"><button type="button" className="btn sm" onClick={() => { setDraft({ spec: { v: 1, id: 'own-' + fresh(), name: T.newName, size: 's', skin: 'smoke', layers: [{ k: 'text', x: 16, y: 56, w: 128, h: 48, t: '{time}', size: 40, weight: 600, align: 'c', font: 'display' }] }, from: '' }); top(); }}><Ic n="plus" sw={2} size={13} />{T.blank}</button></div></div>
      <div className="field"><div className="ft"><b>{T.codeTitle}</b><small>{T.codeSub}</small>{err && <small className="warn" role="alert">{err}</small>}</div>
        <div className="fc mk-code"><input className="inp" value={code} placeholder={T.codePh} aria-label={T.codeTitle} spellCheck={false} onChange={e => { setCode(e.target.value); setErr(''); }} onKeyDown={e => { if (e.key === 'Enter' && code.trim()) openCode(); }} /><button type="button" className="btn ghost sm" disabled={!code.trim()} onClick={() => openCode()}>{T.open}</button></div></div>
      {card && <ShareCard card={{ kind: 'widget', name: card.name, author: '', code: encode(card), acc: card.accent || SKIN[card.skin].acc }} wall={wall} art={w => <div className="pc-wall" style={w ? { backgroundImage: `url("${w}")` } : undefined}><WidgetView spec={card} z={card.size === 's' ? 1.5 : card.size === 'm' ? 1.3 : .82} /></div>} onClose={() => setCard(null)} flash={flash} />}
    </div>
  );
}

/** A desktop too small to touch: the picture of a layout. */
function Mini({ items, area, wall }: { items: Placed[]; area: [number, number]; wall: string }) {
  const k = 200 / area[0];
  return <span className="wp-mini" style={{ width: 200, height: area[1] * k, backgroundImage: wall ? `url("${wall}")` : undefined }}>{items.map(p => <span key={p.key} style={{ left: p.x * k, top: p.y * k }}><WidgetView spec={p.spec} z={p.z * k} back={{ src: wall, x: p.x * k, y: p.y * k, w: 200, h: area[1] * k }} /></span>)}</span>;
}

/** The desktop in small, to arrange: the real one follows every drop. */
function Stage({ T, edit, box, desk, area, wall, sel, onSel, onDesk }: { T: (typeof TEXT)['tr']; edit: boolean; box: RefObject<HTMLDivElement | null>; desk: Desk; area: [number, number]; wall: string; sel: string; onSel: (k: string) => void; onDesk: (d: Desk) => void }) {
  const [w, setW] = useState(600);
  const [held, setHeld] = useState<{ key: string; x: number; y: number } | null>(null), glass = useOwn().on;
  const grab = useRef({ dx: 0, dy: 0, sx: 0, sy: 0 });
  useEffect(() => { const el = box.current; if (!el) return; const r = new ResizeObserver(() => setW(el.clientWidth)); r.observe(el); return () => r.disconnect(); }, []);
  const k = w / area[0];
  const put = (key: string, x: number, y: number) => onDesk({ ...desk, items: desk.items.map(p => (p.key === key ? settle({ ...p, x, y }, ...area) : p)) });
  const down = (e: Pt, p: Placed) => { if (e.button) return; e.currentTarget.setPointerCapture(e.pointerId); grab.current = { dx: e.clientX - p.x * k, dy: e.clientY - p.y * k, sx: e.clientX, sy: e.clientY }; onSel(p.key); };
  const move = (e: Pt, p: Placed) => { const g = grab.current; if (!e.currentTarget.hasPointerCapture(e.pointerId) || (!held && Math.hypot(e.clientX - g.sx, e.clientY - g.sy) < 4)) return; setHeld({ key: p.key, x: (e.clientX - g.dx) / k, y: (e.clientY - g.dy) / k }); };
  const up = () => { if (held) onDesk({ ...desk, items: desk.items.map(p => (p.key === held.key ? rest({ ...p, x: held.x, y: held.y }, desk.items, ...area) : p)) }); setHeld(null); };
  return (
    <div ref={box} className="wp-stage" role="group" aria-label={T.stage} style={{ aspectRatio: `${area[0]} / ${area[1]}`, '--ar': area[0] / area[1], backgroundImage: wall ? `url("${wall}")` : undefined } as React.CSSProperties} onPointerDown={e => { if (e.target === e.currentTarget) onSel(''); }}>
      {edit && <svg className="wp-slots" width="100%" height="100%" aria-hidden="true"><defs><pattern id="wp-slot" x={((area[0] - EDGE - 73) % SLOT) * k} y={EDGE * k} width={SLOT * k} height={SLOT * k} patternUnits="userSpaceOnUse"><circle cx={36.5 * k} cy={36.5 * k} r={36 * k} /></pattern></defs><rect width="100%" height="100%" fill="url(#wp-slot)" /></svg>}
      {desk.items.map(q => { const p = held?.key === q.key ? { ...settle(q, ...area), x: held.x, y: held.y } : settle(q, ...area); return (
        <button key={p.key} type="button" className={'wp-w' + (sel === p.key ? ' on' : '') + (held?.key === p.key ? ' held' : '')} aria-pressed={sel === p.key} aria-label={p.spec.name} style={{ left: p.x * k, top: p.y * k, borderRadius: radiusOf(p.spec, glass) * p.z * k }}
          onPointerDown={e => down(e, p)} onPointerMove={e => move(e, p)} onPointerUp={up} onPointerCancel={() => setHeld(null)} onFocus={() => onSel(p.key)}
          onKeyDown={e => { const d = { ArrowLeft: [-8, 0], ArrowRight: [8, 0], ArrowUp: [0, -8], ArrowDown: [0, 8] }[e.key]; if (d) { e.preventDefault(); put(p.key, p.x + d[0], p.y + d[1]); } }}>
          <WidgetView spec={p.spec} z={p.z * k} back={{ src: wall, x: p.x * k, y: p.y * k, w, h: area[1] * k }} />
        </button>); })}
      {edit && desk.items.map(q => { const p = held?.key === q.key ? { ...q, ...held } : settle(q, ...area); return <button key={'x' + q.key} type="button" className="wd-off" style={{ left: Math.max(1, p.x * k - 8), top: Math.max(1, p.y * k - 8) }} aria-label={T.off(q.spec.name)} onClick={() => onDesk({ ...desk, items: desk.items.filter(x => x.key !== q.key) })}><Ic n="minus" sw={2.8} size={11} /></button>; })}
    </div>
  );
}

/** Where a widget is made: its card large, its parts beside it. Dragging a part moves it. */
function Workshop({ T, start, wall, onSave, onClose }: { T: (typeof TEXT)['tr']; start: Spec; wall: string; onSave: (s: Spec) => void; onClose: () => void }) {
  const [spec, setSpec] = useState(start), [i, setI] = useState(0);
  const past = useRef<Spec[]>([]), lastAt = useRef(0), [canUndo, setCanUndo] = useState(false);
  const input = useRef<HTMLInputElement>(null), hold = useRef<{ i: number; dx: number; dy: number } | null>(null);
  const [W, H] = SIZES[spec.size], z = spec.size === 's' ? 1.9 : spec.size === 'm' ? 1.35 : 1.15;
  /** One pull of a slider is one step back, not fifty. */
  const put = (n: Spec, step = false) => { const t = Date.now(); if (step || t - lastAt.current > 600) { past.current = [...past.current.slice(-59), spec]; setCanUndo(true); } lastAt.current = step ? 0 : t; setSpec(n); };
  const l = spec.layers[i];
  const upd = (c: Partial<Layer>, step = false) => put({ ...spec, layers: spec.layers.map((x, n) => (n === i ? { ...x, ...c } : x)) }, step);
  const undo = () => { const p = past.current.pop(); if (p) { setSpec(p); setI(Math.min(i, p.layers.length - 1)); lastAt.current = 0; } setCanUndo(past.current.length > 0); };
  const add = (k: Kind) => { const b = START[k], w = Math.min(b.w!, W), h = Math.min(b.h!, H); put({ ...spec, layers: [...spec.layers, { k, ...b, w, h, x: Math.round((W - w) / 2), y: Math.round((H - h) / 2) }] }, true); setI(spec.layers.length); };
  const drop = () => { put({ ...spec, layers: spec.layers.filter((_, n) => n !== i) }, true); setI(Math.max(0, i - 1)); };
  const swap = (d: number) => { const a = [...spec.layers], j = i + d; [a[i], a[j]] = [a[j], a[i]]; put({ ...spec, layers: a }, true); setI(j); };
  const insert = (t: string) => { const el = input.current, v = l.t ?? '', a = el?.selectionStart ?? v.length, b = el?.selectionEnd ?? a; upd({ t: (v.slice(0, a) + `{${t}}` + v.slice(b)).slice(0, 200) }, true); };
  const resize = (size: Size) => { const [w, h] = SIZES[size]; put({ ...spec, size, layers: spec.layers.map(x => ({ ...x, w: Math.min(x.w, w), h: Math.min(x.h, h), x: Math.max(0, Math.min(x.x, w - Math.min(x.w, w))), y: Math.max(0, Math.min(x.y, h - Math.min(x.h, h))) })) }, true); };

  const down = (e: Pt) => {
    const el = (e.target as HTMLElement).closest<HTMLElement>('[data-i]');
    if (!el || e.button) return;
    const n = Number(el.dataset.i), x = spec.layers[n];
    e.currentTarget.setPointerCapture(e.pointerId);
    setI(n);
    hold.current = { i: n, dx: e.clientX / z - x.x, dy: e.clientY / z - x.y };
  };
  const move = (e: Pt) => {
    const g = hold.current;
    if (!g) return;
    const x = spec.layers[g.i], snap = (v: number, len: number, full: number) => { const q = Math.round(v / 2) * 2, mid = (full - len) / 2; return Math.abs(v - mid) < 4 ? Math.round(mid) : Math.max(-20, Math.min(full - 4, q)); };
    const nx = snap(e.clientX / z - g.dx, x.w, W), ny = snap(e.clientY / z - g.dy, x.h, H);
    if (nx !== x.x || ny !== x.y) put({ ...spec, layers: spec.layers.map((y, n) => (n === g.i ? { ...y, x: nx, y: ny } : y)) });
  };
  const up = () => { hold.current = null; };
  const ok = clean(spec);

  return (
    <div className="wpage">
      <div className="wk-head"><button type="button" className="btn ghost sm" onClick={onClose}><Ic n="back" sw={2} size={13} />{T.cancel}</button><b>{T.editor}</b><button type="button" className="btn ghost sm" disabled={!canUndo} onClick={undo}><Ic n="undo" sw={1.9} size={13} />{T.undo}</button><button type="button" className="btn sm" disabled={!ok} onClick={() => ok && onSave(ok)}>{T.save}</button></div>
      <div className="wk-canvas" style={wall ? { backgroundImage: `url("${wall}")` } : undefined}>
        <div className="wk-card" tabIndex={0} role="group" aria-label={T.card} onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up}
          onKeyDown={e => { if (!l) return; const n = e.shiftKey ? 8 : 1, d = { ArrowLeft: [-n, 0], ArrowRight: [n, 0], ArrowUp: [0, -n], ArrowDown: [0, n] }[e.key]; if (d) { e.preventDefault(); upd({ x: Math.max(-20, Math.min(W, l.x + d[0])), y: Math.max(-20, Math.min(H, l.y + d[1])) }); } else if (e.key === 'Delete') drop(); }}>
          <WidgetView spec={spec} z={z} mark={i} />
        </div>
      </div>
      <div className="wk-cols">
        <div className="wk-side">
          <label className="wp-row"><span>{T.name}</span><input className="inp" maxLength={40} value={spec.name} spellCheck={false} onChange={e => put({ ...spec, name: e.target.value })} /></label>
          <div className="wp-row"><span>{T.card}</span><div className="seg">{CARDS.map(v => <button key={v} type="button" aria-pressed={spec.size === v} className={spec.size === v ? 'on' : ''} onClick={() => resize(v)}>{T.cards[v]}</button>)}</div></div>
          <div className="grp">{T.layers}</div>
          <div className="wk-list" role="group" aria-label={T.layers}>{spec.layers.map((x, n) => <button key={n} type="button" aria-pressed={n === i} className={n === i ? 'on' : ''} onClick={() => setI(n)}><b>{T.kinds[x.k]}</b><small>{x.k === 'text' ? x.t : x.v ? T.sources[x.v] : ''}</small></button>)}</div>
          <select className="inp" aria-label={T.addLayer} value="" disabled={spec.layers.length >= MAX_LAYERS} onChange={e => { if (e.target.value) add(e.target.value as Kind); }}><option value="">{T.addLayer}</option>{KINDS.map(k => <option key={k} value={k}>{T.kinds[k]}</option>)}</select>
        </div>
        {l && <div className="wk-side">
          <div className="wk-tools"><b>{T.kinds[l.k]}</b><button type="button" className="wp-ic" disabled={i === spec.layers.length - 1} aria-label={T.up} title={T.up} onClick={() => swap(1)}><Ic n="up" size={14} /></button><button type="button" className="wp-ic" disabled={!i} aria-label={T.down} title={T.down} onClick={() => swap(-1)}><Ic n="chevd" size={14} /></button><button type="button" className="wp-ic" aria-label={T.del} title={T.del} onClick={drop}><Ic n="trash" size={14} /></button></div>
          {l.k === 'text' && <>
            <label className="wp-row"><span>{T.text}</span><input ref={input} className="inp" maxLength={200} value={l.t ?? ''} spellCheck={false} onChange={e => upd({ t: e.target.value })} /></label>
            <label className="wp-row"><span>{T.insert}</span><select className="inp" value="" onChange={e => { if (e.target.value) insert(e.target.value); }}><option value="">…</option>{TOKENS.map(t => <option key={t} value={t}>{T.tokens[t]}</option>)}</select></label>
            <label className="wp-row"><span>{T.font}</span><select className="inp" value={l.font ?? ''} onChange={e => upd({ font: e.target.value as Layer['font'] }, true)}>{FONTS.map(f => <option key={f} value={f}>{T.fonts[f]}</option>)}</select></label>
            <Slide label={T.fontSize} min={8} max={140} value={l.size ?? 14} onChange={v => upd({ size: v, h: Math.max(l.h, Math.ceil(v * 1.25)) })} />
            <Slide label={T.thick} min={200} max={900} step={100} value={l.weight ?? 400} onChange={v => upd({ weight: v })} />
            <div className="wp-row"><span>{T.align}</span><div className="seg">{(['l', 'c', 'r'] as const).map(v => <button key={v} type="button" aria-pressed={(l.align ?? 'l') === v} className={(l.align ?? 'l') === v ? 'on' : ''} onClick={() => upd({ align: v }, true)}>{T.aligns[v]}</button>)}</div></div>
          </>}
          {(l.k === 'ring' || l.k === 'bar') && <label className="wp-row"><span>{T.shows}</span><select className="inp" value={l.v ?? 'day'} onChange={e => upd({ v: e.target.value as Layer['v'] }, true)}>{SOURCES.map(v => <option key={v} value={v}>{T.sources[v]}</option>)}</select></label>}
          {l.k === 'ctl' && <label className="wp-row"><span>{T.shows}</span><select className="inp" value={l.c} onChange={e => upd({ c: e.target.value as Layer['c'] }, true)}>{CONTROLS.map(v => <option key={v} value={v}>{WORDS[document.documentElement.lang === 'tr' ? 'tr' : 'en'].names['c-' + v]}</option>)}</select></label>}
          {l.k === 'ring' && <Slide label={T.line} min={2} max={40} value={l.size ?? 9} onChange={v => upd({ size: v })} />}
          {['text', 'ring', 'bar', 'box'].includes(l.k) && <div className="wp-row"><span>{T.tone}</span><span className="wk-tone"><span className="seg">{(['', 'soft', 'acc'] as const).map(v => <button key={v} type="button" aria-pressed={(l.tone ?? '') === v} className={(l.tone ?? '') === v ? 'on' : ''} onClick={() => upd({ tone: v || undefined }, true)}>{T.tones[v]}</button>)}</span><Swatches value={l.tone?.startsWith('#') ? l.tone : ''} label={T.custom} onPick={c => upd({ tone: c })} /></span></div>}
          <Slide label={T.width} min={4} max={W} value={Math.min(W, l.w)} onChange={v => upd(l.k === 'ring' ? { w: v, h: v } : { w: v })} />
          {l.k !== 'ring' && <Slide label={T.height} min={2} max={H} value={Math.min(H, l.h)} onChange={v => upd({ h: v })} />}
          <Slide label={T.opacity} min={5} max={100} step={5} value={Math.round((l.o ?? 1) * 100)} onChange={v => upd({ o: v / 100 })} />
        </div>}
      </div>
      <div className="grp">{T.skin}</div>
      <Skins T={T} value={spec.skin} onPick={k => k && put({ ...spec, skin: k }, true)} />
      <div className="wp-row"><span>{T.accent}</span><span className="swatches"><button type="button" className={'swc theme' + (spec.accent ? '' : ' on')} aria-pressed={!spec.accent} aria-label={T.fromSkin} title={T.fromSkin} style={{ background: SKIN[spec.skin].acc }} onClick={() => put({ ...spec, accent: undefined }, true)} /><Swatches value={spec.accent ?? ''} own={SKIN[spec.skin].acc} label={T.accent} onPick={c => put({ ...spec, accent: c })} /></span></div>
    </div>
  );
}
