import { useState } from 'react';
import { Ic } from '../ui/icons';
import { lang } from '../ui/bridge';
import { T as ALL_T } from '../i18n/settings/guide';
import { Tours } from './tours';

const L = lang();
const T = ALL_T[L];

type Cat = 'all' | 'notch' | 'launcher' | 'browser' | 'family' | 'cloud';

export function GuideTab({ goTab, account }: { goTab: (tab: string) => void; account: boolean }) {
  const [cat, setCat] = useState<Cat>('all');
  const [place, setPlace] = useState<'island' | 'top' | 'bottom'>('island');
  const [tabsMode, setTabsMode] = useState<'inside' | 'side'>('inside');
  const [playing, setPlaying] = useState(true);
  const [glanced, setGlanced] = useState(false);
  const [tabVpn, setTabVpn] = useState(true);

  const cats: [Cat, string][] = [
    ['all', T.all],
    ['notch', T.catNotch],
    ['launcher', T.catLauncher],
    ['browser', T.catBrowser],
    ['family', T.catFamily],
    ['cloud', account ? T.catCloud : T.catSafe],
  ];

  const show = (c: Exclude<Cat, 'all'>) => cat === 'all' || cat === c;

  return (
    <div className="guide-wrap">
      <div className="field">
        <div className="ft">
          <span className="fth"><b>{T.title}</b></span>
          <small>{T.sub}</small>
        </div>
      </div>

      <Tours />

      <div className="guide-cats">
        {cats.map(([id, label]) => (
          <button key={id} type="button" className={'guide-chip' + (cat === id ? ' on' : '')} aria-pressed={cat === id} onClick={() => setCat(id)}>
            {label}
          </button>
        ))}
      </div>

      <div className="guide-grid">
        {show('notch') && (
          <article className="gcard">
            <div className="gdemo">
              <div className={'gd-desk p-' + place}>
                <div className="gd-pill"><i>{T.lblNow}</i></div>
              </div>
              <div className="seg gd-seg">
                {(['island', 'top', 'bottom'] as const).map(p => (
                  <button key={p} type="button" className={place === p ? 'on' : ''} onClick={() => setPlace(p)}>
                    {p === 'island' ? T.notchIsland : p === 'top' ? T.notchTop : T.notchBottom}
                  </button>
                ))}
              </div>
            </div>
            <h3>{T.notchShapeTitle}</h3>
            <p>{T.notchShapeDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('notch')}>{T.openSetting}</button>
          </article>
        )}

        {show('notch') && (
          <article className="gcard">
            <div className="gdemo">
              <div className={'gd-tabsbox m-' + tabsMode}>
                <div className="gd-panel"><b>{T.lblNow}</b></div>
                <div className="gd-tabs">
                  <span className="on"><Ic n="note" size={12} sw={2} />{tabsMode === 'side' && T.lblNow}</span>
                  <span><Ic n="sparkle" size={12} sw={2} />{tabsMode === 'side' && T.lblMoon}</span>
                  <span><Ic n="box" size={12} sw={2} />{tabsMode === 'side' && T.lblShelf}</span>
                  <span><Ic n="timer" size={12} sw={2} />{tabsMode === 'side' && T.lblFocus}</span>
                  <span><Ic n="chip" size={12} sw={2} />{tabsMode === 'side' && T.lblSys}</span>
                </div>
              </div>
              <div className="seg gd-seg">
                <button type="button" className={tabsMode === 'inside' ? 'on' : ''} onClick={() => setTabsMode('inside')}>{T.tabsInside}</button>
                <button type="button" className={tabsMode === 'side' ? 'on' : ''} onClick={() => setTabsMode('side')}>{T.tabsSide}</button>
              </div>
            </div>
            <h3>{T.notchTabsTitle}</h3>
            <p>{T.notchTabsDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('notch')}>{T.openSetting}</button>
          </article>
        )}

        {show('notch') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <div className="gd-cover"><Ic n="note" size={18} sw={2} /></div>
              <div className="gd-meta"><b>{T.lblSampleSong}</b><small>{T.lblSampleArtist}</small></div>
              <button type="button" className="btn sm" aria-label={playing ? T.lblPause : T.lblPlay} onClick={() => setPlaying(v => !v)}>
                <Ic n={playing ? 'pause' : 'play'} size={13} sw={2} />
              </button>
            </div>
            <h3>{T.notchMusicTitle}</h3>
            <p>{T.notchMusicDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('notch')}>{T.openSetting}</button>
          </article>
        )}

        {show('notch') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <span className="gd-dlbadge"><Ic n="down" size={13} sw={2.2} />{T.demoDownloading}</span>
              <span className="gd-dlbadge"><Ic n="box" size={13} sw={2} />{T.lblShelf}</span>
            </div>
            <h3>{T.notchShelfTitle}</h3>
            <p>{T.notchShelfDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('notch')}>{T.openSetting}</button>
          </article>
        )}

        {show('notch') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <span className="gd-dlbadge"><Ic n="timer" size={13} sw={2} />{T.lblFocus}</span>
              <span className="gd-dlbadge"><Ic n="pulse" size={13} sw={2} />CPU</span>
            </div>
            <h3>{T.notchFocusTitle}</h3>
            <p>{T.notchFocusDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('general')}>{T.openSetting}</button>
          </article>
        )}

        {show('launcher') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <kbd className="gd-kbd">Win</kbd>
              <kbd className="gd-kbd">Alt + Space</kbd>
              <kbd className="gd-kbd">Win + 1…9</kbd>
            </div>
            <h3>{T.launchKeyTitle}</h3>
            <p>{T.launchKeyDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('keys')}>{T.openSetting}</button>
          </article>
        )}

        {show('launcher') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <span className="gd-dlbadge"><Ic n="search" size={13} sw={2} />YouTube</span>
              <span className="gd-dlbadge"><Ic n="play" size={13} sw={2} />{T.lblPlay}</span>
            </div>
            <h3>{T.launchYtTitle}</h3>
            <p>{T.launchYtDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('moon')}>{T.openSetting}</button>
          </article>
        )}

        {show('launcher') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <span className="gd-dlbadge"><Ic n="calc" size={13} sw={2} />2+2</span>
              <span className="gd-dlbadge"><Ic n="clip" size={13} sw={2} />Win+V</span>
              <span className="gd-dlbadge"><Ic n="win" size={13} sw={2} />Tile</span>
            </div>
            <h3>{T.launchToolsTitle}</h3>
            <p>{T.launchToolsDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('windows')}>{T.openSetting}</button>
          </article>
        )}

        {show('browser') && (
          <article className="gcard">
            <div className="gdemo">
              <div className={'gd-glance' + (glanced ? ' kept' : '')}>
                <button type="button" className="gd-gbtn" onClick={() => setGlanced(v => !v)}>
                  {glanced ? T.mbGlanceAdded : T.mbGlanceBtn}
                </button>
                <span className="gd-gurl">https://example.com</span>
              </div>
            </div>
            <h3>{T.mbGlanceTitle}</h3>
            <p>{T.mbGlanceDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('general')}>{T.openSetting}</button>
          </article>
        )}

        {show('browser') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <button type="button" className={'gd-vpn' + (tabVpn ? ' on' : '')} aria-pressed={tabVpn} onClick={() => setTabVpn(v => !v)}>
                <Ic n="shield" size={13} sw={2.1} />
                {tabVpn ? T.mbVpnOn : T.mbVpnOff}
              </button>
            </div>
            <h3>{T.mbVpnTitle}</h3>
            <p>{T.mbVpnDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('general')}>{T.openSetting}</button>
          </article>
        )}

        {show('browser') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <span className="gd-dlbadge"><Ic n="globe" size={13} sw={2} />Spaces</span>
              <span className="gd-dlbadge"><Ic n="down" size={13} sw={2} />MoonGet</span>
            </div>
            <h3>{T.mbSpacesTitle}</h3>
            <p>{T.mbSpacesDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('general')}>{T.openSetting}</button>
          </article>
        )}

        {show('family') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <span className="gd-dlbadge"><Ic n="folder" size={13} sw={2} />MoonFiles</span>
              <span className="gd-dlbadge"><Ic n="win" size={13} sw={2} />Dock</span>
            </div>
            <h3>{T.famFilesTitle}</h3>
            <p>{T.famFilesDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('look')}>{T.openSetting}</button>
          </article>
        )}

        {show('family') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <span className="gd-dlbadge"><Ic n="down" size={13} sw={2} />MoonGet</span>
              <span className="gd-dlbadge"><Ic n="refresh" size={13} sw={2} />8 → 32</span>
            </div>
            <h3>{T.famGetTitle}</h3>
            <p>{T.famGetDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('about')}>{T.openSetting}</button>
          </article>
        )}

        {show('family') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <span className="gd-dlbadge"><Ic n="pulse" size={13} sw={2} />MoonTask</span>
              <span className="gd-dlbadge"><Ic n="term" size={13} sw={2} />MoonTerm</span>
              <span className="gd-dlbadge"><Ic n="doc" size={13} sw={2} />MoonNotes</span>
            </div>
            <h3>{T.famOtherTitle}</h3>
            <p>{T.famOtherDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('look')}>{T.openSetting}</button>
          </article>
        )}

        {show('family') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <span className="gd-dlbadge"><Ic n="phone" size={13} sw={2} />MoonCall</span>
              <span className="gd-dlbadge"><Ic n="cam" size={13} sw={2} /></span>
              <span className="gd-dlbadge"><Ic n="screen" size={13} sw={2} /></span>
            </div>
            <h3>{T.famCallTitle}</h3>
            <p>{T.famCallDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('call')}>{T.openSetting}</button>
          </article>
        )}

        {account && show('cloud') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <span className="gd-dlbadge"><Ic n="check" size={13} sw={2.2} />{T.badgeCloud}</span>
              <span className="gd-dlbadge"><Ic n="upload" size={13} sw={2} />{T.badgeSync}</span>
            </div>
            <h3>{T.cloudAcctTitle}</h3>
            <p>{T.cloudAcctDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('account')}>{T.openSetting}</button>
          </article>
        )}

        {show('cloud') && (
          <article className="gcard">
            <div className="gdemo gd-row">
              <span className="gd-dlbadge"><Ic n="lock" size={13} sw={2} />{T.badgeLock}</span>
              <span className="gd-dlbadge"><Ic n="shield" size={13} sw={2} />{T.badgeVault}</span>
            </div>
            <h3>{T.cloudSecTitle}</h3>
            <p>{T.cloudSecDesc}</p>
            <button type="button" className="btn ghost sm" onClick={() => goTab('about')}>{T.openSetting}</button>
          </article>
        )}
      </div>
    </div>
  );
}
