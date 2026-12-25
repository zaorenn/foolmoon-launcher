// The games whose price is followed, and what the shops are downloading.
import { Ic } from '../ui/icons';
import { Art, type Lib, type Load, type Look, money, shopName, size, T } from './parts';

const Nothing = ({ icon, title, sub, children }: { icon: string; title: string; sub?: string; children?: React.ReactNode }) => <div className="nothing"><Ic n={icon} size={34} sw={1.4} /><b>{title}</b>{sub && <p>{sub}</p>}{children}</div>;
export { Nothing };

export function WishPage({ lib, open }: { lib: Lib; open: (l: Look) => void }) {
  if (!lib.wish.length) return <div className="page"><Nothing icon="bell" title={T.wishNone} sub={T.wishNoneSub} /></div>;
  const list = [...lib.wish].sort((a, b) => (b.best?.off ?? -1) - (a.best?.off ?? -1));
  return (
    <div className="page"><ul className="deals">{list.map(w => {
      const p = w.best;
      return <li key={w.steam + w.name}><button onClick={() => open({ name: w.name, steam: w.steam, art: w.art, game: lib.games.find(g => g.id === 'steam:' + w.steam) })}>
        <Art url={w.art} name={w.name} />
        <span className="what"><b>{w.name}</b><small>{p ? [shopName(p.shop), p.us && T.us, w.target !== null && T.aim(w.target.toLocaleString())].filter(Boolean).join(' · ') : T.waits}</small></span>
        {p && <span className="sum">{p.off > 0 && <i className="off">−{p.off}%</i>}{p.off > 0 && <s>{money(p.was, p.cur)}</s>}<b>{p.now === 0 ? T.free : money(p.now, p.cur)}</b></span>}
      </button></li>;
    })}</ul></div>
  );
}

export function LoadsPage({ loads, act }: { loads: Load[]; act: (id: string) => void }) {
  if (!loads.length) return <div className="page"><Nothing icon="down" title={T.loadsNone} sub={T.loadsNoneSub} /></div>;
  return (
    <div className="page"><ul className="pulls">{loads.map(l => {
      const part = l.total > 0 ? l.done / l.total : 0;
      return <li key={l.id}><Art id={l.id} name={l.name} /><div><b>{l.name}</b><small title={l.about ? T.about : undefined}>{[l.store, T.states[l.state] ?? l.state, l.total > 0 && (l.about ? '≈ ' : '') + T.of(size(l.done), size(l.total))].filter(Boolean).join(' · ')}</small>
        <span className="meter" role="progressbar" aria-label={l.name} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(part * 100)}><i style={{ transform: `scaleX(${part})` }} /></span></div>
        <button className="mpb" onClick={() => act(l.id)}>{T.openShop(l.store)}</button></li>;
    })}</ul></div>
  );
}
