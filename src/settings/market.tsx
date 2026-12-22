import { useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, packs, store, type DockLook, type Pack, type PackInfo } from '../ui/bridge';
import { LOOK, choosePackTheme, pref, readTheme, themePack, upgrade, type Look, type PackColors } from '../ui/look';
import { loose } from '../ui/text';
import { Ic } from '../ui/icons';
import { TEXT } from '../i18n/settings/market';
import { NOTCH_KEYS, SCENES, TAGS, WINDOW_KEYS, only, type Tag } from './scenes';
import { DeskStage, useWallpaper, type StageTheme } from './stage';
import { buildMoonpackV2 } from './studio';
import './market.css';

type Entry = { key: string; name: string; author: string; about: string; tags: string[]; look: Partial<Look>; theme: StageTheme; dock: DockLook | null; pack?: Pack; base?: string };
type Shelf = { items: { id: string; name: string; author: string; about: string; tags: string[]; pack: Pack }[]; state: '' | 'offline' | 'closed' };
type Status = { moonfilesInstalled: boolean; dock: DockLook & { enabled: boolean } };
type Part = 'win' | 'notch' | 'dock';
type Before = { theme: string; pack: PackColors | null; look: Look; dock: DockLook | null };

const DOCK_KEYS: (keyof DockLook)[] = ['tint', 'position', 'size', 'autohide', 'backdropAlways', 'maximizedBackdrop', 'cornerRadius', 'opaque', 'opacity', 'adaptiveTone', 'magnify', 'hyperisland', 'labels', 'windowTitles', 'appsLeft', 'search', 'trayCompact', 'iconShadow', 'runningDivider'];
const dockOf = (d: DockLook): DockLook => Object.fromEntries(DOCK_KEYS.filter(k => d[k] !== undefined).map(k => [k, d[k]]));
const packTheme = (p: Pack): StageTheme => ({ base: p.theme?.base === 'new' ? 'new' : 'blood', colors: p.theme?.colors ?? {} });
const ofPack = (key: string, p: Pack, about = '', tags: string[] = []): Entry => ({ key, name: p.name, author: p.author ?? '', about, tags, look: { accent: '', stone: '', finish: {}, ...upgrade(p.theme?.look) }, theme: packTheme(p), dock: p.dock ?? null, pack: p });
const READY: Entry[] = SCENES.map(s => ({ key: 'scene:' + s.id, name: s.name, author: '', about: '', tags: s.tags, look: s.look, theme: { base: s.base, colors: {} }, dock: s.dock, base: s.base }));
const kept = (): Before | null => { try { return JSON.parse(sessionStorage.getItem('fm.before') || 'null'); } catch { return null; } };

/** Settings ▸ Discover: whole desktops, ready-made or shared, seen on this one before anything changes. */
export function MarketTab({ L, look, theme, list, pickTheme, setLook, flash }: {
  L: 'tr' | 'en'; look: Look; theme: string; list: PackInfo[];
  pickTheme: (v: string) => Promise<void>; setLook: (l: Look, theme?: string) => void; flash: (t: string, bad?: boolean) => void;
}) {
  const T = TEXT[L], wallpaper = useWallpaper();
  const [from, setFrom] = useState<'ready' | 'people' | 'mine'>('ready');
  const [tag, setTag] = useState<Tag | ''>('');
  const [q, setQ] = useState('');
  const [shelf, setShelf] = useState<Shelf | null>(null);
  const [mine, setMine] = useState<Entry[]>([]);
  const [pick, setPick] = useState<Entry | null>(null);
  const [parts, setParts] = useState<Record<Part, boolean>>({ win: true, notch: true, dock: true });
  const [ws, setWs] = useState<Status | null>(null);
  const [before, setBefore] = useState<Before | null>(kept);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState('');
  const [name, setName] = useState(''), [author, setAuthor] = useState(''), [code, setCode] = useState('');
  const top = useRef<HTMLDivElement>(null);

  useEffect(() => { invoke<Status>('winshell_status').then(setWs, () => {}); }, []);
  const load = () => { setShelf(null); invoke<Shelf>('market_list').then(s => setShelf(s ?? { items: [], state: 'closed' }), () => setShelf({ items: [], state: 'offline' })); };
  useEffect(() => { if (from === 'people' && !shelf) load(); }, [from]);
  useEffect(() => {
    let on = true;
    Promise.all(list.filter(p => p.theme).map(p => packs.get(p.id).then(x => x && ofPack('mine:' + p.id, x), () => null))).then(v => { if (on) setMine(v.filter((x): x is Entry => !!x)); });
    return () => { on = false; };
  }, [list]);

  const all = from === 'ready' ? READY : from === 'mine' ? mine : (shelf?.items ?? []).map(i => ofPack('shelf:' + i.id, i.pack, i.about, i.tags));
  const words = loose(q.trim());
  const shown = useMemo(() => all.filter(e => (!tag || e.tags.includes(tag)) && (!words || loose([e.name, e.author, e.about, ...e.tags.map(t => T.tags[t] ?? t)].join(' ')).includes(words))), [all, tag, words]);

  const canDock = !!ws?.moonfilesInstalled;
  const nowDock = ws ? dockOf(ws.dock) : {};
  // the stage shows what pressing Apply gives: parts left out stay as they are now
  const stageLook = pick ? { ...look, ...(parts.win ? only(pick.look, WINDOW_KEYS) : {}), ...(parts.notch ? only(pick.look, NOTCH_KEYS) : {}) } : look;
  const stageTheme = pick && parts.win ? pick.theme : readTheme(theme);
  const stageDock = pick?.dock && parts.dock && canDock ? { ...nowDock, ...pick.dock } : nowDock;

  const choose = (e: Entry) => { setPick(e); setErr(''); top.current?.closest('main')?.scrollTo({ top: 0, behavior: look.anim === 'full' ? 'smooth' : 'auto' }); };
  const setDock = (d: DockLook) => invoke<Status>('winshell_set_dock', { patch: d }).then(setWs);
  const doing = async (fn: () => Promise<void>) => { setErr(''); setBusy(true); try { await fn(); } catch (e) { setErr(String(e)); } finally { setBusy(false); } };

  const apply = () => doing(async () => {
    if (!pick) return;
    const was: Before = { theme, pack: themePack(), look, dock: ws && canDock ? nowDock : null };
    let next = look;
    if (parts.win) {
      if (pick.pack) {
        const id = pick.key.startsWith('mine:') ? pick.key.slice(5) : (await packs.saveLocal(pick.pack)).id;
        // the pack's colours; what else it says about the look is taken part by part below
        choosePackTheme(id, pick.name, { base: pick.theme.base, colors: pick.theme.colors, look: {} });
        next = { ...look };
        setLook(next, 'pack:' + id);
      } else await pickTheme(pick.base ?? 'blood');
      next = { ...next, ...only(pick.look, WINDOW_KEYS) };
    }
    if (parts.notch) next = { ...next, ...only(pick.look, NOTCH_KEYS) };
    setLook(next);
    if (parts.dock && pick.dock && canDock) await setDock(pick.dock);
    sessionStorage.setItem('fm.before', JSON.stringify(was));
    setBefore(was);
    flash(T.applied(pick.name));
  });
  const undo = () => doing(async () => {
    if (!before) return;
    if (before.pack && before.theme.startsWith('pack:')) { localStorage.setItem('fm.themepack', JSON.stringify(before.pack)); pref.set('theme', before.theme); }
    else await pickTheme(before.theme);
    setLook({ ...LOOK, ...before.look }, before.theme);
    if (before.dock && canDock) await setDock(before.dock);
    sessionStorage.removeItem('fm.before');
    setBefore(null); setPick(null);
    flash(T.undone);
  });

  const own = (): Pack => ({ ...buildMoonpackV2(name, theme, look, author.trim()), ...(canDock ? { dock: nowDock } : {}) });
  const copy = () => doing(async () => { await store.copy(await packs.encodeShare(own())); flash(T.copied); });
  const keep = () => doing(async () => { const i = await packs.saveLocal(own()); setFrom('mine'); flash(T.kept(i.name)); });
  const send = () => doing(async () => {
    const p = own(), c = await packs.encodeShare(p);
    api.open('https://github.com/zaorenn/foolmoon-launcher/issues/new?' + new URLSearchParams({ title: '[market] ' + p.name, body: c }));
  });
  const peek = () => doing(async () => { const p = await invoke<Pack>('market_peek', { code: code.trim() }); setCode(''); choose({ ...ofPack('code', p), about: T.fromCode }); });

  const chip = (p: Part, label: string, off?: string) => (
    <button key={p} type="button" className={'mk-part' + (parts[p] && !off ? ' on' : '')} aria-pressed={parts[p] && !off} disabled={!!off} title={off} onClick={() => setParts(x => ({ ...x, [p]: !x[p] }))}><Ic n={parts[p] && !off ? 'check' : 'plus'} sw={2.2} size={12} />{label}</button>
  );
  const some = parts.win || parts.notch || (parts.dock && canDock && !!pick?.dock);

  return (
    <div className="market">
      <p className="lead">{T.lead}</p>
      <div className="mk-top" ref={top}>
        <DeskStage look={stageLook} theme={stageTheme} dock={stageDock} wallpaper={wallpaper} />
        <div className="mk-bar">
          <div className="mk-name"><b>{pick ? pick.name : T.now}</b><small>{pick ? [pick.author && T.by(pick.author), pick.about].filter(Boolean).join(' · ') || pick.tags.map(t => T.tags[t] ?? t).join(' · ') : T.nowSub}</small></div>
          {pick && <div className="mk-parts" role="group" aria-label={T.parts}>
            {chip('win', T.win)}{chip('notch', T.notch)}{pick.dock && chip('dock', T.dock, canDock ? undefined : T.dockNeeds)}
          </div>}
          {before && <button type="button" className="btn ghost sm" disabled={busy} onClick={undo}><Ic n="undo" sw={1.9} size={13} />{T.undo}</button>}
          {pick && <button type="button" className="btn sm" disabled={busy || !some} title={some ? undefined : T.nothing} onClick={apply}>{T.apply}</button>}
        </div>
        {pick?.dock && canDock && parts.dock && !ws?.dock.enabled && <p className="mk-hint">{T.dockOff}</p>}
      </div>
      {err && <p className="err" role="alert">{err}</p>}

      <div className="mk-pick">
        <div className="seg">{(['ready', 'people', 'mine'] as const).map(v => <button key={v} type="button" aria-pressed={from === v} className={from === v ? 'on' : ''} onClick={() => { setFrom(v); setTag(''); }}>{T[v]}</button>)}</div>
        <input className="inp" value={q} placeholder={T.find} aria-label={T.find} spellCheck={false} onChange={e => setQ(e.target.value)} />
      </div>
      {from !== 'mine' && all.length > 0 && <div className="mk-tags">
        <button type="button" className={'mk-tag' + (!tag ? ' on' : '')} aria-pressed={!tag} onClick={() => setTag('')}>{T.all}</button>
        {TAGS.map(t => <button key={t} type="button" className={'mk-tag' + (tag === t ? ' on' : '')} aria-pressed={tag === t} onClick={() => setTag(tag === t ? '' : t)}>{T.tags[t]}</button>)}
      </div>}

      {from === 'people' && !shelf && <p className="muted" role="status">{T.loading}</p>}
      {from === 'people' && shelf && (shelf.state || !shelf.items.length) && <div className="mk-note"><span>{shelf.state === 'closed' ? T.closed : shelf.state === 'offline' ? T.offline : T.empty}</span><button type="button" className="btn ghost sm" onClick={load}>{T.again}</button></div>}
      {from === 'mine' && !mine.length && <p className="muted">{T.mineEmpty}</p>}
      {all.length > 0 && !shown.length && <p className="muted">{T.none}</p>}
      <div className="mk-grid">
        {shown.map(e => (
          <button key={e.key} type="button" className={'mk-card' + (pick?.key === e.key ? ' on' : '')} aria-pressed={pick?.key === e.key} onClick={() => choose(e)}>
            <DeskStage look={{ ...LOOK, ...e.look } as Look} theme={e.theme} dock={e.dock ?? nowDock} wallpaper={wallpaper} />
            <span><b>{e.name}</b><small>{e.author || e.tags.map(t => T.tags[t] ?? t).join(', ')}</small></span>
          </button>
        ))}
      </div>

      <div className="grp">{T.shareTitle}</div>
      <p className="muted note">{T.shareSub}</p>
      <div className="mk-line">
        <input className="inp" value={name} maxLength={60} placeholder={T.name} aria-label={T.name} spellCheck={false} onChange={e => setName(e.target.value)} />
        <input className="inp" value={author} maxLength={60} placeholder={T.author} aria-label={T.author} spellCheck={false} onChange={e => setAuthor(e.target.value)} />
        <button type="button" className="btn ghost sm" disabled={busy} onClick={copy}><Ic n="copy" sw={1.8} size={13} />{T.copy}</button>
        <button type="button" className="btn ghost sm" disabled={busy} onClick={keep}><Ic n="box" sw={1.8} size={13} />{T.keep}</button>
        {shelf && shelf.state === '' && <button type="button" className="btn ghost sm" disabled={busy || !name.trim()} onClick={send}><Ic n="upload" sw={1.8} size={13} />{T.send}</button>}
      </div>
      <div className="field"><div className="ft"><b>{T.codeTitle}</b><small>{T.codeSub}</small></div>
        <div className="fc mk-code"><input className="inp" value={code} placeholder={T.codePh} aria-label={T.codeTitle} spellCheck={false} onChange={e => setCode(e.target.value)} onKeyDown={e => { if (e.key === 'Enter' && code.trim()) peek(); }} /><button type="button" className="btn ghost sm" disabled={busy || !code.trim()} onClick={peek}>{T.show}</button></div></div>
    </div>
  );
}
