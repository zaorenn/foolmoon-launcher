// What friends see of oneself: the card as they get it, changed while one looks at it.
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { ask, Face, Hue, HUES, say, type Snap, T } from './parts';
import { Handle } from './people';
import { Effect, EFFECTS } from './effects';
import { COVERS, EDGES, type Look, type Pic, useLook } from './looks';
import { draw, FREE_TAGS, G, INKS, MOST as TAGS, Name, Tag, useTrophies, Worn } from './tags';
import { settings } from '../ui/bridge';

/** The face, and what stands behind the name. */
const SHAPE = { pic: { w: 192, h: 192, show: [160, 160] }, back: { w: 720, h: 270, show: [320, 120] } } as const;
type Kind = keyof typeof SHAPE;
const MOST = 400_000, LARGEST = 40e6;
/** The part of the picture that is seen, as a JPEG small enough to be sent to everybody. */
function shrink(b: ImageBitmap, at: At, kind: Kind) {
  const c = document.createElement('canvas'), s = SHAPE[kind];
  c.width = s.w; c.height = s.h;
  const g = c.getContext('2d')!;
  g.fillStyle = '#16161a';
  g.fillRect(0, 0, s.w, s.h);
  g.imageSmoothingQuality = 'high';
  place(g, b, at, s.w, s.h);
  for (const q of [0.9, 0.8, 0.65, 0.45]) {
    const x = c.toDataURL('image/jpeg', q).split(',')[1];
    if (x.length <= MOST) return x;
  }
  return '';
}
const text = (f: Blob) => new Promise<string>((yes, no) => { const r = new FileReader(); r.onload = () => yes(String(r.result).split(',')[1] ?? ''); r.onerror = no; r.readAsDataURL(f); });
type At = { x: number; y: number; z: number };
/** `x` and `y` as shares of what sticks out on either side, so the circle is always full. */
function place(g: CanvasRenderingContext2D, b: ImageBitmap, { x, y, z }: At, tw: number, th: number) {
  const k = Math.max(tw / b.width, th / b.height) * z, w = b.width * k, h = b.height * k;
  g.drawImage(b, (tw - w) * x, (th - h) * y, w, h);
}
type Cut = { b: ImageBitmap; kind: Kind; /** It moves: the whole file, for the app to cut. */ gif?: File };

function Crop({ cut: { b, kind, gif }, busy, onDone, onClose }: { cut: Cut; busy: boolean; onDone: (at: At) => void; onClose: () => void }) {
  const [at, setAt] = useState<At>({ x: 0.5, y: 0.5, z: 1 });
  const [w, h] = SHAPE[kind].show;
  const pic = useRef<HTMLCanvasElement>(null), from = useRef<{ x: number; y: number; at: At } | null>(null);
  useEffect(() => { const g = pic.current!.getContext('2d')!; g.imageSmoothingQuality = 'high'; g.clearRect(0, 0, w * 2, h * 2); place(g, b, at, w * 2, h * 2); }, [b, at, w, h]);
  const hold = (n: number) => Math.min(1, Math.max(0, n));
  const by = (x: number, y: number, was = at) => {
    const k = Math.max(w / b.width, h / b.height) * was.z, dx = b.width * k - w, dy = b.height * k - h;
    setAt({ ...was, x: dx > 0.5 ? hold(was.x - x / dx) : 0.5, y: dy > 0.5 ? hold(was.y - y / dy) : 0.5 });
  };
  const zoom = (z: number) => setAt(a => ({ ...a, z: Math.min(4, Math.max(1, z)) }));
  return (
    <div className={'crop ' + kind}>
      <canvas ref={pic} width={w * 2} height={h * 2} style={{ width: w, height: h }} tabIndex={0} role="img" aria-label={T.pfMove}
        onPointerDown={e => { e.currentTarget.setPointerCapture(e.pointerId); from.current = { x: e.clientX, y: e.clientY, at }; }}
        onPointerMove={e => { const f = from.current; if (f) by(e.clientX - f.x, e.clientY - f.y, f.at); }}
        onPointerUp={() => { from.current = null; }} onPointerCancel={() => { from.current = null; }}
        onWheel={e => zoom(at.z * (e.deltaY < 0 ? 1.1 : 1 / 1.1))}
        onKeyDown={e => { const d = ({ ArrowLeft: [8, 0], ArrowRight: [-8, 0], ArrowUp: [0, 8], ArrowDown: [0, -8] } as Record<string, [number, number]>)[e.key]; if (d) { e.preventDefault(); by(...d); } }} />
      <span className="cropby">
        <small role="status">{busy ? T.pfBusy : gif ? T.pfMoves : T.pfMove}</small>
        <input type="range" min={1} max={4} step={0.01} value={at.z} aria-label={T.pfZoom} onChange={e => zoom(Number(e.target.value))} />
        <span><button type="button" className="act" disabled={busy} onClick={onClose}>{T.fCancel}</button><button type="button" className="act main" disabled={busy} onClick={() => onDone(at)}>{T.pfUse}</button></span>
      </span>
    </div>
  );
}

/** What stands behind a name: a pattern in one's colours, or a picture. */
export function Cover({ of, hue, look, pic }: { of?: string; hue: number; look?: Look; pic?: Pic }) {
  const known = useLook(of), l = look ?? known, own = l?.cover === 'own' ? pic ?? known?.behind : undefined;
  return <div className={'banner' + (l?.cover ? ' ' + l.cover : '')} style={{ ['--hue' as string]: hue, ['--hue2' as string]: l?.hue2 ?? hue }} aria-hidden="true">{own && <img src={own.still} alt="" draggable={false} />}{own?.moves && <img className="alive" src={own.moves} alt="" draggable={false} />}</div>;
}

export function Profile({ snap, load, onBad }: { snap: Snap; load: () => void; onBad: (t: string) => void }) {
  const me = snap.me!, was: Look = me.look ?? {};
  const [name, setName] = useState(me.name);
  const [about, setAbout] = useState(was.about ?? '');
  const [cut, setCut] = useState<Cut | null>(null);
  const [busy, setBusy] = useState(false);
  const file = useRef<HTMLInputElement>(null), kind = useRef<Kind>('pic');
  const behind = useLook(me.id)?.behind;
  const won = useTrophies();
  const fail = (e: unknown) => onBad(say(e));
  const who = (n: string, hue: number) => { onBad(''); ask({ do: 'me', name: n, hue }).then(load, fail); };
  const set = (p: Look, b: { pic?: string; back?: string } = {}) => {
    onBad('');
    const l = { ...was, about: about.trim(), ...p };
    return ask({ do: 'look', look: { hue2: l.hue2 ?? null, cover: l.cover ?? '', edge: l.edge ?? '', effect: l.effect ?? '', ink: l.ink ?? '', tags: l.tags ?? [], moon: won && !won.off ? won.phase : l.moon ?? null, about: l.about ?? '' }, ...b }).then(load, fail);
  };
  const choose = (k: Kind) => { kind.current = k; file.current?.click(); };
  const pick = async (f?: File) => {
    if (!f) return;
    onBad('');
    if (f.size > LARGEST) return onBad(T.pfLarge);
    const gif = new TextDecoder().decode(await f.slice(0, 4).arrayBuffer()) === 'GIF8';
    try { setCut({ b: await createImageBitmap(f), kind: kind.current, gif: gif ? f : undefined }); } catch { onBad(T.pfBad); }
  };
  const use = async (at: At) => {
    const c = cut!, back = c.kind === 'back';
    setBusy(true);
    try {
      const x = c.gif ? await invoke<string>('call_gif', { data: await text(c.gif), back, x: at.x, y: at.y, zoom: at.z }) : shrink(c.b, at, c.kind);
      if (!x) throw 0;
      await set(back ? { cover: 'own' } : {}, { [c.kind]: x });
      setCut(null);
    } catch { onBad(T.pfBad); }
    setBusy(false);
  };
  // what comes with the phases of one's moon stands last, closed until then; what is worn already stays
  const choice = (label: string, kind: string, list: string[], now: string, names: Record<string, string>, onPick: (k: string) => void, show: (k: string) => React.ReactNode, words = false) => (
    <div className="pfrow"><b>{label}</b><span className={'pfpick' + (words ? ' words' : '')} role="radiogroup" aria-label={label}>{[...['', ...list].map(id => ({ id, open: true, phase: 0 })), ...won?.earned.filter(e => e.kind === kind) ?? []].map(({ id: k, open, phase }) => {
      const shut = !open && now !== k, name = names[k || 'none'], t = shut ? `${name} · ${G.opens(won!.names[phase])}` : name;
      return <button key={k} type="button" role="radio" aria-checked={now === k} aria-disabled={shut || undefined} aria-label={t} title={t} className={now === k ? 'on' : shut ? 'shut' : ''} onClick={() => { if (!shut) onPick(k); }}>{show(k)}{shut && <Ic n="lock" size={11} />}</button>;
    })}</span></div>
  );
  const tags = was.tags ?? [];
  const wear = (id: string) => {
    if (tags.includes(id)) return set({ tags: tags.filter(t => t !== id) });
    return tags.length < TAGS ? set({ tags: [...tags, id] }) : onBad(G.most);
  };
  const tagList = (list: string[]) => <span className="tagpick" style={{ ['--hue' as string]: me.hue, ['--hue2' as string]: was.hue2 ?? me.hue }}>{list.filter(id => draw(id, won)).map(id => <button key={id} type="button" aria-pressed={tags.includes(id)} aria-label={tags.includes(id) ? G.take(draw(id, won)!.name) : draw(id, won)!.name} className={tags.includes(id) ? 'on' : ''} onClick={() => wear(id)}><Tag id={id} /></button>)}</span>;
  const mine = [...(won?.maker ? ['maker'] : []), ...won?.goals.filter(g => g.at.length).map(g => `${g.id}.${g.at.length}`) ?? []];
  // (a step higher takes the place of the one that is worn)
  const grown = tags.map(t => { const [w, n] = t.split('.'); return n ? `${w}.${Math.max(Number(n), won?.goals.find(g => g.id === w)?.at.length ?? 0)}` : t; });
  useEffect(() => { if (won && !won.off && (grown.join() !== tags.join() || (tags.length > 0 && was.moon !== won.phase))) set({ tags: grown }); }, [won, tags.join()]); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <div className="pf">
      <div className="pfcard">
        <Cover hue={me.hue} look={was} pic={behind} />
        <Effect key={was.effect} kind={was.effect} />
        <button type="button" className="bigav pfface" onClick={() => choose('pic')} title={T.pfPic} aria-label={T.pfPic}><Face who={me.id} hue={me.hue} on size={80} /><em><Ic n="image" size={16} /></em></button>
        <span className="pfname"><Name hue={me.hue} look={was}>{me.name}</Name><Worn look={{ ...was, moon: won?.off ? was.moon : won?.phase }} />{(about.trim() || !was.about) && <small>{about.trim() || T.pfAboutHint}</small>}</span>
      </div>
      <input ref={file} type="file" accept="image/*" hidden onChange={e => { pick(e.target.files?.[0]); e.target.value = ''; }} />
      {cut ? <Crop cut={cut} busy={busy} onClose={() => setCut(null)} onDone={use} />
        : <span className="pfbtns"><button type="button" className="act" onClick={() => choose('pic')}><Ic n="image" size={15} />{T.pfPic}</button>{was.pic && <button type="button" className="act" onClick={() => set({}, { pic: '' })}>{T.pfNoPic}</button>}<button type="button" className="act" onClick={() => choose('back')}><Ic n="image" size={15} />{T.pfBack}</button>{was.back && <button type="button" className="act" onClick={() => set({ cover: was.cover === 'own' ? '' : was.cover }, { back: '' })}>{T.pfNoBack}</button>}</span>}
      <Handle />
      <label className="fld"><span>{T.sName}</span><input value={name} maxLength={32} spellCheck={false} onChange={e => setName(e.target.value)} onBlur={() => { const n = name.trim(); if (n && n !== me.name) who(n, me.hue); }} onKeyDown={e => { if (e.key === 'Enter') e.currentTarget.blur(); }} /></label>
      <label className="fld"><span>{T.pfAbout}</span><textarea value={about} maxLength={190} rows={2} placeholder={T.pfAboutHint} onChange={e => setAbout(e.target.value)} onBlur={() => { if (about.trim() !== (was.about ?? '')) set({}); }} /></label>
      <div className="pfrow"><b>{T.sColour}</b><Hue value={me.hue} onChange={h => who(name.trim() || me.name, h)} /></div>
      <div className="pfrow"><b>{T.pfHue2}</b><span className="hues" role="radiogroup" aria-label={T.pfHue2}>
        <button type="button" role="radio" aria-checked={was.hue2 == null} aria-label={T.pfNone} title={T.pfNone} className={was.hue2 == null ? 'on' : ''} onClick={() => set({ hue2: null })}><Ic n="x" size={14} /></button>
        {HUES.map(h => <button key={h} type="button" role="radio" aria-checked={was.hue2 === h} aria-label={`${h}°`} className={was.hue2 === h ? 'on' : ''} onClick={() => set({ hue2: h })}><Face hue={h} on size={24} /></button>)}
      </span></div>
      {choice(G.ink, 'ink', INKS, was.ink ?? '', G.inks, k => set({ ink: k }), k => <Name hue={me.hue} look={{ ...was, ink: k }}>{me.name || G.inks[k || 'none']}</Name>, true)}
      <div className="pfrow"><b>{G.title}</b><p className="pfsub">{G.sub}</p>
        <h4>{G.mine}</h4>{mine.length ? tagList(mine) : <p className="pfsub">{G.none}</p>}
        <h4>{G.free}</h4>{tagList(FREE_TAGS)}
        <button type="button" className="act all" onClick={() => settings.open('trophies').catch(() => {})}><Ic n="star" size={15} />{G.all}</button>
      </div>
      {choice(T.pfCover, 'cover', was.back ? [...COVERS, 'own'] : COVERS, was.cover ?? '', T.pfCovers, k => set({ cover: k }), k => <Cover hue={me.hue} look={{ ...was, cover: k }} pic={behind} />)}
      {choice(T.pfEffect, 'effect', EFFECTS, was.effect ?? '', T.pfEffects, k => set({ effect: k }), k => T.pfEffects[k || 'none'], true)}
      {choice(T.pfEdge, 'edge', EDGES, was.edge ?? '', T.pfEdges, k => set({ edge: k }), k => <Face hue={me.hue} on size={26} look={{ ...was, edge: k, pic: '' }} />)}
    </div>
  );
}
