// The look in three questions: which moon, made of what and, of grain, what its light falls on. Everything finer is under Advanced.
import { useMemo, type CSSProperties } from 'react';
import { silk } from '../ui/ember';
import { Ic } from '../ui/icons';
import { KINDS, choice, kindOf, readTheme, toKind, type Kind, type Look } from '../ui/look';
import { toLuna, useLuna } from '../ui/luna';
import { SCENES, cssVars, resolve } from '../ui/material';
import { TEXT } from '../i18n/settings/lookpick';
import { TEXT as LUNA_T } from '../i18n/settings/luna';
import { useWallpaper } from './stage';
import './luna.css';
import './lookpick.css';

type Props = { L: 'tr' | 'en'; theme: string; look: Look; onMoon: (v: string) => void; onKind: (k: Kind) => void };
const Moons = ({ L, theme, onMoon }: Pick<Props, 'L' | 'theme' | 'onMoon'>) => (
  <div className="seg" role="radiogroup" aria-label={TEXT[L].moon}>
    {([['blood', 'Blood Moon'], ['new', 'New Moon']] as const).map(([v, name]) => <button key={v} type="button" role="radio" aria-checked={theme === v} className={theme === v ? 'on' : ''} onClick={() => onMoon(v)}><span className={'dotc ' + v} />{name}</button>)}
  </div>
);
const shut = (k: Kind, luna: boolean) => k === 'grain' && !luna;
const Mark = () => <i className="lunamark"><Ic n="moon" sw={2.4} size={9} /></i>;

/** The same two questions without pictures, for the first page. */
export function LookBrief({ L, theme, look, onMoon, onKind }: Props) {
  const T = TEXT[L], luna = useLuna(), on = kindOf(look);
  return (
    <div className="lp brief">
      <Moons L={L} theme={theme} onMoon={onMoon} />
      <div className="seg" role="radiogroup" aria-label={T.kind}>
        {KINDS.map(k => <button key={k} type="button" role="radio" aria-checked={on === k} className={on === k ? 'on' : ''} title={shut(k, luna) ? LUNA_T[L].locked : undefined} onClick={() => { if (shut(k, luna)) toLuna(); else if (on !== k) onKind(k); }}>{T[k]}{shut(k, luna) && <Mark />}</button>)}
      </div>
    </div>
  );
}

export function LookPick({ L, theme, look, onMoon, onKind, onLook }: Props & { onLook: (patch: Partial<Look>) => void }) {
  const T = TEXT[L], luna = useLuna(), wall = useWallpaper(), on = kindOf(look), th = readTheme(theme);
  const of = (k: Kind) => resolve(choice({ ...look, ...toKind(look, k, true) }, th));
  const film = (() => { const x = of('grain'); return x.wash ? silk(x.wash, x.tokens.canvas, false) : ''; })();
  // each scene in the colour, the strength and the light it would be worn in
  const x = resolve(choice(look, th)), seen = on === 'grain' ? JSON.stringify([x.wash && { ...x.wash, scene: 0 }, x.tokens.canvas]) : '';
  const scenes = useMemo(() => { const [w, ground] = seen ? JSON.parse(seen) : [null, '']; return SCENES.map((_, scene) => (w ? silk({ ...w, scene }, ground, false) : ground)); }, [seen]);
  return (
    <section className="lp" aria-label={T.title}>
      <div className="lp-q"><b>{T.moon}</b><Moons L={L} theme={theme} onMoon={onMoon} /></div>
      <div className="gk" role="radiogroup" aria-label={T.kind}>
        {KINDS.map(k => (
          <button key={k} type="button" role="radio" aria-checked={on === k} className={on === k ? 'on' : ''} title={shut(k, luna) ? LUNA_T[L].locked : undefined} onClick={() => { if (shut(k, luna)) toLuna(); else if (on !== k) onKind(k); }}>
            <span className="gk-face" style={wall ? { backgroundImage: `url(${wall})` } : undefined} aria-hidden="true">
              {k === 'grain' ? <span className="gk-film" style={{ background: film || '#17090b' }} /> : <span className={k === 'glass' ? 'lq' : 'gk-stone'} style={cssVars(of(k)) as CSSProperties} />}
            </span>
            <b>{T[k]}{shut(k, luna) && <Mark />}</b><small>{T.sub[k]}</small>
          </button>
        ))}
      </div>
      {on === 'grain' && !luna && <p className="muted">{LUNA_T[L].ended}</p>}
      {on === 'grain' && luna && <>
        <div className="lp-h">{T.scene}</div>
        <div className="lp-sc" role="radiogroup" aria-label={T.scene}>
          {SCENES.map((s, i) => <button key={s} type="button" role="radio" aria-checked={x.finish.scene === i} className={x.finish.scene === i ? 'on' : ''} onClick={() => onLook({ finish: { ...look.finish, scene: i } })}><i style={{ background: scenes[i] }} />{T.scenes[s]}</button>)}
        </div>
      </>}
    </section>
  );
}
