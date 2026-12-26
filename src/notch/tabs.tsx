// The open notch's tabs: every one in sight and a click away, with its name under it, and the board they are arranged on. The board
// opens in the notch itself (the slider at the end of the row, a right click or a long press on a tab): the tabs are dragged into
// their order, taken off or put back, given a colour, and the row is made larger, smaller, or moved.
import { Reorder, motion } from 'motion/react';
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { lang } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { ACCENTS, LOCKED_TABS, TAB_IDS, getLook, setLook, tabsOf, tabsPatch, type Look, type TabId } from '../ui/look';
import { T as PANELS } from '../i18n/notch/panels';
import { TEXT } from '../i18n/notch/tabs';
import './tabs.css';

const L = lang(), W = TEXT[L], P = PANELS[L];
const ICON: Record<TabId, string> = { now: 'moon', agent: 'sparkle', inbox: 'chats', friends: 'people', loads: 'down', shelf: 'box', weather: 'sun', sys: 'chip', clip: 'clip', focus: 'timer' };
/** The whole name, for a tip and a screen reader; the short one stands under the sign. */
const full = (t: TabId) => P[t];
const tinted = (l: Pick<Look, 'tabTint'>, t: TabId) => (l.tabTint?.[t] ? ({ '--tab': l.tabTint[t] } as CSSProperties) : undefined);
const upd = (p: Partial<Look>) => setLook({ ...getLook(), ...p });

type Row = {
  panel: TabId; list: TabId[]; look: Look; music: boolean; busy?: boolean; keys?: boolean;
  /** What waits in a tab: things on the shelf, new notifications, friends' messages. */
  count: number; fresh?: number; waves?: number;
  /** Beside the notch: names under each other where it is tall enough for them, else only the signs. */
  side?: false | 'icons' | 'col'; top?: boolean;
  pick: (t: TabId) => void;
  arrange: (t?: TabId) => void;
};
export function Pager({ panel, list, look, music, busy, keys, count, fresh = 0, waves = 0, side, top, pick, arrange }: Row) {
  const names = side === 'col' ? 'all' : side ? 'none' : look.tabNames ?? 'all', size = look.tabSize ?? 'm';
  const held = useRef(0), long = useRef(false);
  const marks: Partial<Record<TabId, number>> = { shelf: count, inbox: fresh, friends: waves };
  useEffect(() => () => clearTimeout(held.current), []);
  return (
    <div className={`pager n-${names} z-${size}` + (side ? ' side side-' + side : top ? ' top' : '')}>
      {keys && !side && !top && <span className="kb pk">←</span>}
      {list.map(t => (
        <button
          key={t} type="button" tabIndex={-1} className={'pg' + (panel === t ? ' on' : '')} style={tinted(look, t)} title={full(t)} aria-label={full(t)} aria-pressed={panel === t}
          onPointerDown={e => { if (e.button) return; long.current = false; clearTimeout(held.current); held.current = window.setTimeout(() => { long.current = true; arrange(t); }, 520); }}
          onPointerUp={() => clearTimeout(held.current)} onPointerLeave={() => clearTimeout(held.current)}
          onContextMenu={e => { e.preventDefault(); e.stopPropagation(); clearTimeout(held.current); arrange(t); }}
          onClick={e => { e.stopPropagation(); if (!long.current) pick(t); }}
        >
          {panel === t && <motion.i className="hi" layoutId="pg-hi" transition={{ type: 'spring', stiffness: 600, damping: 40 }} />}
          <span className="pi"><Ic n={(t === 'now' && music ? 'note' : ICON[t]) as never} sw={1.9} />{!!marks[t] && <em className={t === 'shelf' ? '' : 'new'}>{marks[t]! > 99 ? '99+' : marks[t]}</em>}{t === 'agent' && busy && panel !== 'agent' && <i className="busy" />}</span>
          {(names === 'all' || (names === 'on' && panel === t)) && <span className="pn">{W[t]}</span>}
        </button>
      ))}
      <button type="button" tabIndex={-1} className="pg-edit" title={W.edit} aria-label={W.edit} onClick={e => { e.stopPropagation(); arrange(); }}><Ic n="tune" sw={1.9} /></button>
      {keys && !side && !top && <span className="kb pk">→</span>}
    </div>
  );
}

const Seg = <V extends string>({ label, now, of, set }: { label: string; now: V; of: readonly (readonly [V, string])[]; set: (v: V) => void }) => (
  <span className="tbseg" role="group" aria-label={label}><small>{label}</small>{of.map(([v, name]) => <button key={v} type="button" aria-pressed={now === v} className={now === v ? 'on' : ''} onClick={() => set(v)}>{name}</button>)}</span>
);

/** Where the tabs are arranged; it stands where the row was. */
export function TabBoard({ look, at, close }: { look: Look; at?: TabId; close: () => void }) {
  const [one, setOne] = useState<TabId | undefined>(at);
  const tabs = tabsOf(look), off = TAB_IDS.filter(t => !tabs.includes(t)), locked = !!one && LOCKED_TABS.includes(one);
  const moved = useRef(false);
  const tint = (c: string) => { if (!one) return; const { [one]: _, ...rest } = look.tabTint ?? {}; upd({ tabTint: c ? { ...rest, [one]: c } : rest }); };
  return (
    <motion.div className="pager tboard" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.14 }} onClick={e => e.stopPropagation()} onWheel={e => e.stopPropagation()} role="group" aria-label={W.edit}>
      <Reorder.Group as="div" axis="x" values={tabs} onReorder={t => { moved.current = true; upd(tabsPatch(t)); }} className="tbrow">
        {tabs.map(t => (
          <Reorder.Item as="div" key={t} value={t} className={'tbtab' + (one === t ? ' on' : '')} style={tinted(look, t)} whileDrag={{ scale: 1.12, zIndex: 3 }} role="button" tabIndex={0} aria-pressed={one === t} aria-label={full(t)} title={full(t)}
            onPointerDown={() => { moved.current = false; }} onClick={() => { if (!moved.current) setOne(one === t ? undefined : t); }}
            onKeyDown={e => {
              const by = { ArrowLeft: -1, ArrowRight: 1 }[e.key], i = tabs.indexOf(t);
              if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); e.stopPropagation(); setOne(one === t ? undefined : t); }
              else if (by && tabs[i + by]) { e.preventDefault(); e.stopPropagation(); const n = [...tabs]; [n[i], n[i + by]] = [n[i + by], n[i]]; upd(tabsPatch(n)); }
            }}
          ><Ic n={ICON[t] as never} sw={1.9} /><span>{W[t]}</span></Reorder.Item>
        ))}
      </Reorder.Group>
      <div className="tbline">
        {one ? (
          <>
            <small>{W[one]}</small>
            <button type="button" className={'tbdot own' + (look.tabTint?.[one] ? '' : ' on')} title={W.plain} aria-label={W.plain} onClick={() => tint('')} />
            {ACCENTS.map(c => <button key={c} type="button" className={'tbdot' + (look.tabTint?.[one] === c ? ' on' : '')} style={{ background: c }} aria-label={`${W.colour} ${c}`} onClick={() => tint(c)} />)}
            <span className="sp" />
            {locked ? <small>{W.always}</small> : <button type="button" className="tbbtn" onClick={() => { upd(tabsPatch(tabs.filter(t => t !== one))); setOne(undefined); }}><Ic n="hide" sw={2} size={12} />{W.hide}</button>}
          </>
        ) : off.length ? (
          <><small>{W.off}</small>{off.map(t => <button key={t} type="button" className="tbbtn" title={W.show(full(t))} aria-label={W.show(full(t))} onClick={() => upd(tabsPatch([...tabs, t]))}><Ic n="plus" sw={2.2} size={10} />{W[t]}</button>)}</>
        ) : <small>{W.hint}</small>}
      </div>
      <div className="tbline segs">
        <Seg label={W.names} now={look.tabNames ?? 'all'} of={[['all', W.all], ['on', W.on], ['none', W.none]]} set={tabNames => upd({ tabNames })} />
        <Seg label={W.size} now={look.tabSize ?? 'm'} of={[['s', W.s], ['m', W.m], ['l', W.l]]} set={tabSize => upd({ tabSize })} />
        <Seg label={W.place} now={look.tabsPlace ?? 'inside'} of={[['inside', W.inside], ['top', W.top], ['side', W.side]]} set={tabsPlace => upd({ tabsPlace })} />
        <button type="button" className="tbbtn go" onClick={close}>{W.done}</button>
      </div>
    </motion.div>
  );
}
