// The pet's studio: put together from its parts, seen moving while it is made. In Settings and in the setup.
import { Suspense, lazy, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { packs, settings, lang } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { useBlink, type Mood } from './face';
import { COUNT, INKS, PARTS, PLAIN, SIZES, STARTS, TEMPERS, TRICKS, drawPet, petPicture, sound, started, surprise, trickMs, type Part, type Recipe, type Trick } from './made';
import { bondOf } from './bond';
import { PetSketch } from './sketchpad';
import { useFigureDrop, type Bring } from './body/bring';
import { figureOf } from './body/figure';
import { askLuna, lunaOpen } from '../ui/look';
import { toLuna } from '../ui/luna';
import type { Layers } from './sketch';
import * as i18n from '../i18n/pet/studio';
import './studio.css';

const FigureStudio = lazy(() => import('./body/studio').then(m => ({ default: m.FigureStudio })));

const GROUPS = { body: ['body', 'ears', 'coat', 'tail', 'wings'], face: ['eyes', 'mouth', 'cheeks'], wear: ['hair', 'outfit', 'hat', 'neck', 'aura'], colour: [], soul: [] } as const;
type Group = keyof typeof GROUPS;
export const SWATCHES = ['#4a4552', '#f7efe9', '#ee8342', '#8a5a3c', '#e9e2f4', '#d8493f', '#f5b7c8', '#8fc7ea', '#7fb069', '#ffd766', '#6d5bd0', '#20202a', '#ffe3d3', '#d9a27c', '#6f4631'];

/** Keeps the pet as a pack and lets it live on this PC. */
/** Anybody can try the studio; a companion moves in with Luna. Says so, and Settings opens its Luna page. */
export async function needsLuna() {
  if (lunaOpen('companion') || await askLuna()) return;
  toLuna();
  throw i18n.T[lang()].luna;
}
export async function adopt(name: string, recipe: Recipe | null, picture = '', layers?: Layers, bare = false) {
  await needsLuna();
  const pic = (mood: Mood) => petPicture(recipe!, { mood, layers, bare }), idle = recipe ? pic('idle') : picture;
  const kept = await packs.saveLocal({ moonpack: 2, name: `${name} (pet)`, pet: { name, faces: 'right', moods: { idle: { frames: [idle], fps: 1 } }, ...(recipe ? { recipe: { ...recipe, ...(bare ? { bare: 1 } : {}) } } : {}), ...(layers ? { layers } : {}) } });
  await moveIn(kept.id);
  return kept;
}
/** The pack's pet lives on this PC from now on. */
export async function moveIn(id: string) {
  await settings.set({ ...(await settings.get()), pet_pack: id });
  await invoke('pet_show', { on: true }).catch(() => {});
}

/** A picture of the user's own, small enough to keep; an animated GIF stays as it is. */
async function ownPicture(f: File): Promise<string> {
  const read = () => new Promise<string>((ok, no) => { const r = new FileReader(); r.onload = () => ok(String(r.result)); r.onerror = no; r.readAsDataURL(f); });
  if (f.type === 'image/gif' && f.size < 1_400_000) return read();
  const i = await createImageBitmap(f), k = Math.min(1, 320 / Math.max(i.width, i.height)), c = document.createElement('canvas');
  c.width = Math.max(1, Math.round(i.width * k)); c.height = Math.max(1, Math.round(i.height * k));
  c.getContext('2d')!.drawImage(i, 0, 0, c.width, c.height);
  return c.toDataURL('image/webp', 0.92);
}

export function PetStudio({ from, name: named = '', done, small = false, bring: first = null }: { bring?: Bring | null; from?: unknown; name?: string; done?: (name: string) => void; small?: boolean }) {
  const T = i18n.T[lang()], file = useRef<HTMLInputElement>(null), blink = useBlink();
  const [r, setR] = useState<Recipe>(() => (from && !figureOf(from) ? sound(from) : PLAIN));
  const [name, setName] = useState(named), [group, setGroup] = useState<Group>('body'), [err, setErr] = useState(''), [busy, setBusy] = useState(false);
  const [act, setAct] = useState<{ trick: Trick; n: number } | null>(null), t = useRef(0), [eye, setEye] = useState<[number, number]>([0, 0]);
  const put = (x: Partial<Recipe>) => setR(o => ({ ...o, ...x }));
  const play = (trick: Trick) => { clearTimeout(t.current); setAct(a => ({ trick, n: (a?.n ?? 0) + 1 })); t.current = window.setTimeout(() => setAct(null), trickMs(trick)); };
  const live = useMemo(() => drawPet(r, { id: 'live', trick: act?.trick ?? '', eye, blink }), [r, act, eye, blink]);
  const person = r.body === 'chibi', parts = (GROUPS[group] as readonly Part[]).filter(p => (p === 'hair' || p === 'outfit' ? person : p === 'coat' ? !person : true));
  const keep = async (make: () => Promise<[Recipe | null, string]>) => {
    setErr(''); setBusy(true);
    try { const [recipe, pic] = await make(), n = name.trim() || T.unnamed; await adopt(n, recipe, pic); if (recipe) play('cheer'); done?.(n); } catch (e) { setErr(String(e)); }
    setBusy(false);
  };
  const bond = bondOf(), [way, setWay] = useState<'figure' | 'made' | 'drawn'>(figureOf(from) || first ? 'figure' : 'made'), [bring, setBring] = useState(first);
  useFigureDrop(true, b => { setWay('figure'); setBring(b); });
  const ways = <div className="seg psways" role="tablist">{(['figure', 'made', 'drawn'] as const).map(k => <button type="button" role="tab" key={k} aria-selected={way === k} className={way === k ? 'on' : ''} onClick={() => setWay(k)}>{T.ways[k]}</button>)}</div>;
  if (way === 'figure') return <>{ways}<Suspense fallback={null}><FigureStudio from={figureOf(from)} name={named} done={done} small={small} bring={bring} /></Suspense></>;
  if (way === 'drawn') return <>{ways}<PetSketch busy={busy} keep={(n, recipe, layers, bare) => { setErr(''); setBusy(true); adopt(n, recipe, '', layers, bare).then(() => done?.(n), e => setErr(String(e))).finally(() => setBusy(false)); }} />{err && <p className="err" role="alert">{err}</p>}</>;
  return (<>{ways}
    <section className={'petstudio' + (small ? ' small' : '')} aria-label={T.title}
      onPointerMove={e => { const b = e.currentTarget.querySelector('.pslive')!.getBoundingClientRect(), x = (e.clientX - b.x - b.width / 2) / 260, y = (e.clientY - b.y - b.height / 2) / 260, d = Math.max(1, Math.hypot(x, y)); setEye([Math.round(x / d * 8) / 8, Math.round(y / d * 8) / 8]); }}>
      <div className="psstage">
        <button type="button" className="pslive" key={act?.n} aria-label={name || T.unnamed} onClick={() => play(TRICKS[Math.floor(Math.random() * TRICKS.length)])} dangerouslySetInnerHTML={{ __html: live }} />
        <input className="inp psname" value={name} maxLength={24} placeholder={T.unnamed} aria-label={T.name} spellCheck={false} onChange={e => setName(e.target.value)} />
        {bond.pats > 0 && <p className="psbond">{T.together(bond.days, bond.pats)}</p>}
        <div className="psacts">
          <button type="button" className="btn ghost sm" onClick={() => { setR(surprise()); play('cheer'); }}><Ic n="refresh" sw={1.8} size={13} />{T.surprise}</button>
          <button type="button" className="btn main sm" disabled={busy} onClick={() => keep(async () => [r, ''])}>{T.save}</button>
        </div>
        {err && <p className="err" role="alert">{err}</p>}
      </div>
      <div className="psside">
        <div className="psstarts" role="group" aria-label={T.starts}>{Object.keys(STARTS).map(k => <button type="button" key={k} title={k} aria-label={k} onClick={() => { setR(started(k)); play('wave'); }}><img src={petPicture(started(k), {}, true)} alt="" draggable={false} /></button>)}</div>
        <div className="seg" role="tablist">{(Object.keys(GROUPS) as Group[]).map(g => <button type="button" role="tab" key={g} aria-selected={group === g} className={group === g ? 'on' : ''} onClick={() => setGroup(g)}>{T.groups[g]}</button>)}</div>
        <div className="psparts">
          {parts.map(p => <div key={p}><h4>{T.parts[p]}</h4><div className="pstiles" role="radiogroup" aria-label={T.parts[p]}>
            {PARTS[p].map(v => <button type="button" role="radio" key={v} title={T.words[v]} aria-label={T.words[v]} aria-checked={r[p] === v} onClick={() => put({ [p]: v })}><img src={petPicture({ ...r, [p]: v } as Recipe, {}, true)} alt="" draggable={false} /></button>)}
          </div></div>)}
          {group === 'colour' && <>
            {INKS.filter(k => k !== 'mane' || person).map(k => <div key={k}><h4>{T.inks[k]}</h4><div className="psinks">
              {SWATCHES.map(c => <button type="button" key={c} aria-label={c} aria-pressed={r[k] === c} style={{ background: c }} onClick={() => put({ [k]: c })} />)}
              <input type="color" aria-label={T.inks[k]} value={r[k]} onChange={e => put({ [k]: e.target.value })} />
            </div></div>)}
            {(Object.keys(SIZES) as (keyof typeof SIZES)[]).map(k => <label className="pssize" key={k}><span>{T.sizes[k]}</span><input type="range" min={SIZES[k][0]} max={SIZES[k][1]} step={0.01} value={r[k]} onChange={e => put({ [k]: +e.target.value })} /></label>)}
          </>}
          {group === 'soul' && <>
            <div className="pstempers" role="radiogroup" aria-label={T.groups.soul}>{TEMPERS.map(k => <button type="button" role="radio" key={k} aria-checked={r.temper === k} onClick={() => { put({ temper: k }); play(({ calm: 'love', playful: 'dance', curious: 'peek', sleepy: 'stretch', cheeky: 'flip' } as const)[k]); }}><b>{T.tempers[k][0]}</b><small>{T.tempers[k][1]}</small></button>)}</div>
            <h4>{T.tricks}</h4>
            <div className="pstricks">{TRICKS.map(k => <button type="button" key={k} title={T.words[k]} aria-label={T.words[k]} onClick={() => play(k)}><img src={petPicture(r, { trick: k }, true)} alt="" draggable={false} /></button>)}</div>
          </>}
        </div>
        <div className="psown"><span><b>{T.own}</b><small>{T.ownSub}</small></span><button type="button" className="btn ghost sm" disabled={busy} onClick={() => file.current?.click()}><Ic n="folder" sw={1.8} size={13} />…</button>
          <input ref={file} type="file" accept="image/png,image/webp,image/gif,image/jpeg" hidden onChange={e => { const f = e.target.files?.[0]; e.target.value = ''; if (f) keep(async () => [null, await ownPicture(f).catch(() => { throw T.ownBad; })]); }} /></div>
      </div>
    </section>
  </>);
}
export const countWords = () => COUNT.toLocaleString(lang() === 'tr' ? 'tr-TR' : 'en-US');
