import { useEffect, useState } from 'react';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { on, packs, type Pack, type PackInfo, type Settings } from '../ui/bridge';
import { themePack, type Look } from '../ui/look';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/settings/packs';

const TEXT = i18n.TEXT;

/** The kept packs, kept current as packs are added and removed. */
export function usePacks() {
  const [list, setList] = useState<PackInfo[]>([]);
  useEffect(() => {
    const load = () => packs.list().then(setList, () => {});
    load();
    const un = on('packs-changed', load);
    return () => { un.then(f => f()); };
  }, []);
  return list;
}

/**
 * Settings ▸ Appearance ▸ Themes and pets: the packs added so far, adding one from a file (picked
 * or dropped on the window), and saving the current look as a pack to share.
 */
export function PacksCard({ L, s, list, theme, look, pickTheme, pickPet, flash }: {
  L: 'tr' | 'en'; s: Settings; list: PackInfo[]; theme: string; look: Look;
  pickTheme: (v: string) => Promise<void>; pickPet: (id: string) => void; flash: (t: string) => void;
}) {
  const T = TEXT[L];
  const [err, setErr] = useState('');
  const [drag, setDrag] = useState(false);
  const [name, setName] = useState('');

  const add = async (path?: string) => {
    setErr('');
    try {
      const i = await packs.import(path);
      if (!i) return;
      // a pack is added to be used: its theme and pet come on at once
      if (i.theme) await pickTheme('pack:' + i.id);
      if (i.pet) pickPet(i.id);
      flash(T.added(i.name));
    } catch (e) { setErr(String(e)); }
  };

  // removing asks once more: a pack added from a file cannot be brought back without that file
  const [sure, setSure] = useState('');
  const remove = async (id: string) => {
    if (sure !== id) { setSure(id); setTimeout(() => setSure(x => (x === id ? '' : x)), 2500); return; }
    setSure('');
    setErr('');
    try {
      if (theme === 'pack:' + id) await pickTheme('blood');
      // its pet goes with it: the moon comes back instead of a pet that is no longer there
      if (s.pet_pack === id) pickPet('');
      await packs.remove(id);
    } catch (e) { setErr(String(e)); }
  };

  // .moonpack files dropped anywhere on the window
  useEffect(() => {
    const un = getCurrentWebview().onDragDropEvent(ev => {
      const p = ev.payload;
      if (p.type === 'enter' || p.type === 'over') setDrag(true);
      else if (p.type === 'leave') setDrag(false);
      else if (p.type === 'drop') {
        setDrag(false);
        const files = p.paths.filter(x => x.toLowerCase().endsWith('.moonpack'));
        if (!files.length) { setErr(T.notPack); return; }
        files.reduce((all, f) => all.then(() => add(f)), Promise.resolve());
      }
    });
    return () => { un.then(f => f()); };
  }, [theme, s]);

  const tp = theme.startsWith('pack:') ? themePack() : null;
  const fallback = tp?.name || (theme === 'new' ? 'New Moon' : 'Blood Moon');

  const save = async () => {
    setErr('');
    const colors: Record<string, string> = { ...(tp?.colors ?? {}) };
    // an accent or tint picked in Settings is part of the look being shared
    if (look.accent) { colors.acc = look.accent; delete colors.acc2; delete colors.sel; }
    if (look.tint) colors.tint = look.tint;
    const from = tp ? await packs.get(tp.id).catch(() => null) : null;
    const pet = s.pet_pack ? (await packs.get(s.pet_pack).catch(() => null))?.pet : undefined;
    const pack: Pack = {
      moonpack: 1, name: name.trim() || fallback, author: from?.author ?? '',
      theme: { base: tp ? tp.base : theme === 'new' ? 'new' : 'blood', colors, look: { notch: look.notch, grain: look.grain, blur: look.blur, opacity: look.opacity, material: look.material, paper: look.paper, ...(look.notchColor ? { notchColor: look.notchColor } : {}) } },
      ...(pet ? { pet } : {}),
    };
    try { if (await packs.save(pack)) flash(T.saved); } catch (e) { setErr(String(e)); }
  };

  return (
    <>
      <div className="grp">{T.grp}</div>
      <p className="muted msub">{T.sub}</p>
      <div className={'packs' + (drag ? ' drag' : '')} data-drop={T.drop}>
        {!list.length && <p className="muted">{T.empty}</p>}
        {list.map(p => {
          const tOn = theme === 'pack:' + p.id, pOn = s.pet_pack === p.id;
          return (
            <div className="pack" key={p.id}>
              <span className="pkic">
                {p.preview ? <img src={p.preview} alt="" draggable={false} /> : <span className="pksw">{p.swatch.map((c, i) => <i key={i} style={{ background: c }} />)}</span>}
              </span>
              <span className="pkt"><b>{p.name}</b><em>{[p.author, p.theme && T.theme, p.pet && T.pet(p.pet)].filter(Boolean).join(' · ')}</em></span>
              {p.theme && <button aria-pressed={tOn} className={'btn ghost sm' + (tOn ? ' on' : '')} onClick={() => pickTheme(tOn ? 'blood' : 'pack:' + p.id)}>{tOn ? <><Ic n="check" sw={2} size={12} />{T.themeOn}</> : T.useTheme}</button>}
              {p.pet && <button aria-pressed={pOn} className={'btn ghost sm' + (pOn ? ' on' : '')} onClick={() => pickPet(pOn ? '' : p.id)}>{pOn ? <><Ic n="check" sw={2} size={12} />{T.petOn}</> : T.usePet}</button>}
              <button className={'x' + (sure === p.id ? ' sure' : '')} title={T.remove} aria-label={sure === p.id ? T.sure : T.remove} onClick={() => remove(p.id)}>{sure === p.id ? T.sure : <Ic n="x" sw={2} size={11} />}</button>
            </div>
          );
        })}
      </div>
      <div className="field"><div className="ft"><b>{T.add}</b><small>{T.addSub}</small></div><div className="fc"><button className="btn ghost sm" onClick={() => add()}><Ic n="folder" sw={1.8} size={13} />{T.open}</button></div></div>
      <div className="field">
        <div className="ft"><b>{T.exp}</b><small>{T.expSub}</small></div>
        <div className="fc pkexp">
          <input className="inp" placeholder={fallback} aria-label={T.name} value={name} maxLength={60} spellCheck={false} onChange={e => setName(e.target.value)} onKeyDown={e => { if (e.key === 'Enter') save(); }} />
          <button className="btn ghost sm" onClick={save}><Ic n="down" sw={1.8} size={13} />{T.save}</button>
        </div>
      </div>
      {err && <p className="err" role="alert">{err}</p>}
    </>
  );
}
