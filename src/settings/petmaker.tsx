// Settings ▸ Appearance ▸ Pet: the way into the pet's studio.
import { Suspense, lazy, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, packs, type PackInfo, type PetPack, type Settings } from '../ui/bridge';
import { Field, Toggle } from './field';
import { COUNT, STARTS, petPicture, started } from '../pet/made';
import { toLuna, useLuna } from '../ui/luna';
import { useFigureDrop, type Bring } from '../pet/body/bring';
import { T as TEXT } from '../i18n/pet/studio';

const PetStudio = lazy(() => import('../pet/studio').then(m => ({ default: m.PetStudio })));

type Habit = { key: string; kind: 'app' | 'song' | 'music' | 'focus' | 'break' | 'dark'; what: string; after: string; days: number; state: 'ask' | 'always' | 'never' };
/** What the pet learned to offer (routine.rs): to read, to change and to wipe. */
export function PetHabits() {
  const T = TEXT[lang()].habits, luna = useLuna('companion'), [l, setL] = useState<{ on: boolean; list: Habit[] } | null>(null);
  const load = () => invoke<{ on: boolean; list: Habit[] } | null>('routine_list').then(setL, () => {});
  useEffect(() => { load(); }, []);
  const set = (key: string, state: string) => invoke('routine_set', { key, state }).then(load, () => {});
  if (!l) return null;
  return <>
    <Field title={T.title} sub={T.sub}><Toggle on={l.on && luna} onChange={v => (luna ? set('', v ? 'on' : 'off') : toLuna())} /></Field>
    {l.on && <div className="pethabits">
      {l.list.length ? <ul>{l.list.map(h => <li key={h.key}><span>{T.line[h.kind](h.what, h.after.startsWith('hour:') ? h.after.slice(5) + ':00' : h.after)}</span>
        <select value={h.state} aria-label={T.state} onChange={e => set(h.key, e.target.value)}>{(['ask', 'always', 'never'] as const).map(k => <option key={k} value={k}>{T[k]}</option>)}</select>
        {h.after && <button type="button" className="btn ghost sm" onClick={() => set(h.key, 'forget')}>{T.forget}</button>}</li>)}</ul> : <p className="muted">{T.none}</p>}
      <button type="button" className="btn ghost sm" onClick={() => set('', 'wipe')}>{T.wipe}</button>
    </div>}
  </>;
}

/** The pet's own words, written by a model on this PC (petmind.rs): off until it is turned on here. */
export function PetMind() {
  const T = TEXT[lang()].mind, luna = useLuna('companion'), [m, setM] = useState<{ on: boolean; about: string; talks: number } | null>(null);
  const load = () => invoke<typeof m>('petmind_get').then(setM, () => {});
  useEffect(() => { load(); }, []);
  if (!m) return null;
  const on = m.on && luna, set = (n: Partial<typeof m>) => { const v = { ...m, ...n }; setM(v); invoke('petmind_set', { on: v.on, about: v.about }).catch(load); };
  return <>
    <Field title={T.title} sub={T.sub}><Toggle on={on} onChange={v => (luna ? set({ on: v }) : toLuna())} /></Field>
    {on && <div className="petmind">
      <label className="pnotes"><span className="plabel">{T.about}</span><textarea className="inp" rows={3} maxLength={600} defaultValue={m.about} placeholder={T.ph} data-ctx onBlur={e => { if (e.target.value.trim() !== m.about) set({ about: e.target.value.trim() }); }} /></label>
      {m.talks > 0 && <button type="button" className="btn ghost sm" onClick={() => invoke('petmind_forget').then(() => setM({ ...m, talks: 0 }), () => {})}>{T.forget}</button>}
    </div>}
  </>;
}

export function PetMaker({ s, list, flash, changed }: { s: Settings; list: PackInfo[]; flash: (t: string) => void; changed: () => void }) {
  const T = TEXT[lang()], luna = useLuna('companion'), [open, setOpen] = useState(false), [pet, setPet] = useState<PetPack | null>(null), id = s.pet_pack || '';
  useEffect(() => { let on = true; setPet(null); if (id) packs.get(id).then(p => { if (on) setPet(p?.pet ?? null); }, () => {}); return () => { on = false; }; }, [id, list]);
  // a character of one's own, chosen here or dropped anywhere on the window, opens the studio with it
  const [bring, setBring] = useState<Bring | null>(null), take = (b: Bring) => { setBring(b); setOpen(true); };
  useFigureDrop(!open, take);
  const own = !!pet?.recipe && !pet.layers;
  return (
    <div className="petmaker">
      <Field title={T.open} sub={T.openSub(COUNT.toLocaleString(lang() === 'tr' ? 'tr-TR' : 'en-US'))}>
        <span className="petrow" aria-hidden="true">{Object.keys(STARTS).slice(0, 6).map(k => <img key={k} src={petPicture(started(k), {}, true)} alt="" />)}</span><button type="button" className="btn main sm" aria-expanded={open} onClick={() => { setBring(null); setOpen(!open); }}>{open ? T.close : own ? T.edit : T.title}</button>
      </Field>
      <Field title={T.figure.own} sub={T.figure.ownSub}><button type="button" className="btn ghost sm" onClick={() => take({})}>{T.figure.bring}</button></Field>
      {!luna && <p className="muted">{T.luna}</p>}
      {open && <Suspense fallback={null}><PetStudio key={id} bring={bring} from={own ? pet!.recipe : undefined} name={own ? pet!.name : ''} done={n => { setBring(null); flash(T.saved(n)); changed(); }} /></Suspense>}
    </div>
  );
}
