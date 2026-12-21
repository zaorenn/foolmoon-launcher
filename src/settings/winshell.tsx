import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic, AppIcon } from '../ui/icons';
import { family, lang, on, type FamilyApp, type FamilyPage } from '../ui/bridge';
import type { Look } from '../ui/look';
import { T as ALL_T } from '../i18n/settings/winshell';

const L = lang();
const T = ALL_T[L];

const DOCK_STYLES = [
  'floating_glass',
  'center_dock',
  'split_islands',
  'translucent_bar',
  'soft_pills',
  'classic_compact',
  'auto_minimal',
  'vertical_right',
] as const;

type DockStyleId = (typeof DOCK_STYLES)[number];

type DockSettings = {
  enabled: boolean;
  position: string;
  size: string;
  autohide: boolean;
  autohideSlide: boolean;
  backdropAlways: boolean;
  maximizedBackdrop: string;
  cornerRadius: number;
  opaque: boolean;
  opacity: number;
  adaptiveTone: boolean;
  magnify: string;
  hyperisland: boolean;
  labels: boolean;
  windowTitles: boolean;
  appsLeft: boolean;
  search: string;
  trayCompact: boolean;
  iconShadow: boolean;
  lively: boolean;
  runningDivider: boolean;
  ownStart: boolean;
  ownControlCentre: boolean;
  ownCalendar: boolean;
  activeStyle: string;
  configExists: boolean;
};

type WinShellStatus = {
  moonfilesInstalled: boolean;
  moontaskInstalled: boolean;
  shellGuardAvailable: boolean;
  shellGuardEnabled: boolean;
  explorerIsShell: boolean;
  hasShellAppRuntime: boolean;
  taskMgrReplace: boolean;
  dock: DockSettings;
  tweaks: {
    classicContextMenu: boolean;
    disableBingSearch: boolean;
    cleanTaskbarBloat: boolean;
    showFileExtensions: boolean;
    fastAnimations: boolean;
  };
};

type Props = {
  look: Look;
  updLook: (patch: Partial<Look>) => void;
  flash: (text: string, bad?: boolean) => void;
};

function DockPreview({ id }: { id: DockStyleId }) {
  if (id === 'split_islands') {
    return (
      <div className={`ws-prev st-${id}`} aria-hidden="true">
        <div className="ws-islands">
          <span className="ws-isl"><i /><i /></span>
          <span className="ws-isl"><i /><i /><i /><i /></span>
          <span className="ws-isl"><i /><i /></span>
        </div>
      </div>
    );
  }
  return (
    <div className={`ws-prev st-${id}`} aria-hidden="true">
      <div className="ws-bar">
        <i /><i /><i /><i />
        {id === 'classic_compact' && <span className="ws-lbl" />}
      </div>
    </div>
  );
}

export function WinShellHub({ look: _look, updLook, flash }: Props) {
  const [ws, setWs] = useState<WinShellStatus | null>(null);
  const [fp, setFp] = useState<FamilyPage | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmRemove, setConfirmRemove] = useState<string>('');
  const [err, setErr] = useState('');

  const refresh = () => {
    invoke<WinShellStatus>('winshell_status').then(setWs, () => {});
    family.page().then(setFp, () => {});
  };

  useEffect(() => {
    refresh();
    let stop: (() => void) | undefined;
    on('family', () => refresh()).then(u => { stop = u; }, () => {});
    return () => { stop?.(); };
  }, []);

  const runWs = async <R,>(fn: () => Promise<R>, okMsg?: string) => {
    setErr(''); setBusy(true);
    try {
      const r = await fn();
      if (r && typeof r === 'object' && 'dock' in (r as object)) setWs(r as unknown as WinShellStatus);
      if (okMsg) flash(okMsg);
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const setDock = (patch: Partial<DockSettings>) =>
    runWs(() => invoke<WinShellStatus>('winshell_set_dock', { patch }));

  const applyStyle = (id: DockStyleId) =>
    runWs(() => invoke<WinShellStatus>('winshell_apply_dock_style', { styleId: id }), T.styleApplied(T.styles[id].name));

  const setTweak = (name: string, onVal: boolean) =>
    runWs(() => invoke<WinShellStatus>('winshell_set_tweak', { name, on: onVal }));

  const applyPreset = async (preset: 'full_eco' | 'floating_glass') => {
    await runWs(() => invoke<WinShellStatus>('winshell_apply_preset', { preset }), preset === 'floating_glass' ? T.presetGlassOk : T.presetEcoOk);
    if (preset === 'floating_glass') {
      updLook({ notch: 'perch', place: 'island', tabsPlace: 'top' });
    }
    refresh();
  };

  const restoreDefaults = async () => {
    await runWs(() => invoke<WinShellStatus>('winshell_restore_windows'), T.presetRestoreOk);
    refresh();
  };

  const appAction = async (fn: () => Promise<unknown>) => {
    setErr(''); setBusy(true);
    try {
      await fn();
      refresh();
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const appStatus = (a: FamilyApp) => {
    if (a.running) {
      const mb = (a.memory / 1_048_576).toFixed(a.memory >= 100 * 1_048_576 ? 0 : 1);
      return `${T.running} · ${T.ramMb(mb)}`;
    }
    if (a.installed) return `${T.installed}${a.version ? ` · v${a.version}` : ''}`;
    if (a.latest?.version) return `${T.notInstalled} · v${a.latest.version}`;
    return T.noRelease;
  };

  const toggleRow = (title: string, sub: string, onVal: boolean, disabled: boolean, onToggle: (v: boolean) => void) => (
    <div className="field ws-row">
      <div className="ft">
        <span className="fth"><b>{title}</b></span>
        {sub && <small>{sub}</small>}
      </div>
      <div className="fc">
        <button
          type="button"
          className={'sw' + (onVal ? ' on' : '')}
          role="switch"
          aria-checked={onVal}
          aria-label={title}
          disabled={disabled || busy}
          onClick={() => onToggle(!onVal)}
        />
      </div>
    </div>
  );

  const segRow = (title: string, options: [string, string][], current: string, onPick: (v: string) => void) => (
    <div className="field ws-row">
      <div className="ft"><span className="fth"><b>{title}</b></span></div>
      <div className="fc">
        <div className="seg">
          {options.map(([val, label]) => (
            <button key={val} type="button" className={current === val ? 'on' : ''} aria-pressed={current === val} disabled={busy} onClick={() => onPick(val)}>
              {label}
            </button>
          ))}
        </div>
      </div>
    </div>
  );

  return (
    <div className="ws-wrap">
      <div className="ws-card">
        <div className="ws-head">
          <div>
            <h3>{T.presetsTitle}</h3>
            <p>{T.presetsSub}</p>
          </div>
          {ws && (
            <span className={'ws-pill' + (ws.shellGuardEnabled ? ' ok' : '')}>
              <Ic n={ws.shellGuardEnabled ? 'check' : 'win'} size={12} sw={2.1} />
              {ws.shellGuardEnabled ? T.shellGuardCustom : T.shellGuardActive}
            </span>
          )}
        </div>
        <div className="ws-presets">
          <button type="button" className="btn sm" disabled={busy} onClick={() => applyPreset('full_eco')}>
            <Ic n="sparkle" size={13} sw={2} />{T.presetEco}
          </button>
          <button type="button" className="btn ghost sm" disabled={busy} onClick={() => applyPreset('floating_glass')}>
            <Ic n="palette" size={13} sw={2} />{T.presetGlass}
          </button>
          <button type="button" className="btn ghost sm" disabled={busy} onClick={restoreDefaults}>
            <Ic n="refresh" size={13} sw={2} />{T.presetRestore}
          </button>
        </div>
      </div>

      <div className="ws-card">
        <div className="ws-head">
          <div>
            <h3>{T.stylesTitle}</h3>
            <p>{T.stylesSub}</p>
          </div>
        </div>
        <div className="ws-styles">
          {DOCK_STYLES.map(id => {
            const active = ws?.dock.activeStyle === id;
            const info = T.styles[id];
            return (
              <button
                key={id}
                type="button"
                className={'ws-stcard' + (active ? ' on' : '')}
                aria-pressed={active}
                disabled={busy}
                onClick={() => applyStyle(id)}
              >
                <DockPreview id={id} />
                <b>{info.name}</b>
                <small>{info.desc}</small>
              </button>
            );
          })}
        </div>
      </div>

      <div className="ws-card">
        <div className="ws-head">
          <div>
            <h3>{T.appsTitle}</h3>
            <p>{T.appsSub}</p>
          </div>
          <button type="button" className="btn ghost sm" disabled={busy || fp?.checking} onClick={() => appAction(() => family.check())}>
            <Ic n="refresh" size={13} sw={2} />{T.checkUpdates}
          </button>
        </div>
        <div className="ws-apps">
          {(fp?.apps ?? []).filter(a => !a.retired).map(a => (
            <div className="ws-app" key={a.id}>
              <AppIcon id={a.id} size={28} />
              <div className="ws-app-info">
                <b>{a.name}</b>
                <small>{appStatus(a)}</small>
                {a.error && <small className="ws-app-err">{a.error}</small>}
              </div>
              <div className="ws-app-acts">
                {a.installed && !a.running && (
                  <button type="button" className="btn ghost sm" disabled={busy} onClick={() => appAction(() => family.open(a.id))}>{T.open}</button>
                )}
                {a.installed && a.running && (
                  <button type="button" className="btn ghost sm" disabled={busy} onClick={() => appAction(() => family.close(a.id, false))}>{T.close}</button>
                )}
                {!a.installed && a.latest && (
                  <button type="button" className="btn sm" disabled={busy} onClick={() => appAction(() => family.install(a.id))}>{T.install}</button>
                )}
                {a.installed && a.newer && (
                  <button type="button" className="btn sm" disabled={busy} onClick={() => appAction(() => family.install(a.id))}>{T.update}</button>
                )}
                {a.installed && (
                  <button
                    type="button"
                    className={'btn ghost sm' + (confirmRemove === a.id ? ' danger' : '')}
                    disabled={busy}
                    onClick={() => {
                      if (confirmRemove !== a.id) { setConfirmRemove(a.id); return; }
                      setConfirmRemove('');
                      appAction(() => family.remove(a.id));
                    }}
                  >
                    {confirmRemove === a.id ? T.removeConfirm : T.remove}
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      </div>

      {ws && (
        <>
          <div className="ws-card">
            <div className="ws-head">
              <div>
                <h3>{T.shellTitle}</h3>
                <p>{T.shellSub}</p>
              </div>
            </div>
            {toggleRow(
              T.shellGuard,
              ws.shellGuardAvailable ? T.shellGuardSub : T.shellGuardMissing,
              ws.shellGuardEnabled,
              !ws.shellGuardAvailable && !ws.shellGuardEnabled,
              v => runWs(() => invoke<WinShellStatus>('winshell_set_shell_guard', { on: v })),
            )}
            {toggleRow(
              T.taskReplace,
              T.taskReplaceSub,
              ws.taskMgrReplace,
              !ws.moontaskInstalled && !ws.taskMgrReplace,
              v => runWs(async () => {
                await family.taskKey(v);
                return invoke<WinShellStatus>('winshell_status');
              }),
            )}
            {toggleRow(
              T.dockEnabled,
              T.dockEnabledSub,
              ws.dock.enabled,
              !ws.moonfilesInstalled && !ws.dock.enabled,
              v => setDock({ enabled: v }),
            )}
          </div>

          <div className="ws-card">
            <div className="ws-head">
              <div>
                <h3>{T.dockTitle}</h3>
                <p>{T.dockSub}</p>
              </div>
            </div>
            {segRow(T.dockPos, [['bottom', T.dockBottom], ['right', T.dockRight]], ws.dock.position === 'right' ? 'right' : 'bottom', v => setDock({ position: v }))}
            {segRow(T.dockStyle, [['island', T.dockIsland], ['bar', T.dockBar]], ws.dock.backdropAlways ? 'bar' : 'island', v => setDock({ backdropAlways: v === 'bar' }))}
            {segRow(T.dockSize, [['small', T.sizeSmall], ['medium', T.sizeMedium], ['large', T.sizeLarge]], ws.dock.size || 'small', v => setDock({ size: v }))}
            {segRow(T.dockSurface, [['glass', T.surfGlass], ['opaque', T.surfOpaque]], ws.dock.opaque ? 'opaque' : 'glass', v => setDock({ opaque: v === 'opaque' }))}
            <div className="field ws-row">
              <div className="ft"><span className="fth"><b>{T.dockOpacity}</b></span></div>
              <div className="fc">
                <div className="range">
                  <input
                    type="range"
                    aria-label={T.dockOpacity}
                    min={20}
                    max={100}
                    value={ws.dock.opacity}
                    style={{ '--v': (ws.dock.opacity - 20) / 80 } as React.CSSProperties}
                    onChange={e => setWs({ ...ws, dock: { ...ws.dock, opacity: Number(e.target.value) } })}
                    onPointerUp={e => setDock({ opacity: Number((e.target as HTMLInputElement).value) })}
                    onKeyUp={e => setDock({ opacity: Number((e.target as HTMLInputElement).value) })}
                  />
                  <span>{T.pct(ws.dock.opacity)}</span>
                </div>
              </div>
            </div>
            <div className="field ws-row">
              <div className="ft"><span className="fth"><b>{T.dockRadius}</b></span></div>
              <div className="fc">
                <div className="range">
                  <input
                    type="range"
                    aria-label={T.dockRadius}
                    min={0}
                    max={28}
                    value={ws.dock.cornerRadius}
                    style={{ '--v': ws.dock.cornerRadius / 28 } as React.CSSProperties}
                    onChange={e => setWs({ ...ws, dock: { ...ws.dock, cornerRadius: Number(e.target.value) } })}
                    onPointerUp={e => setDock({ cornerRadius: Number((e.target as HTMLInputElement).value) })}
                    onKeyUp={e => setDock({ cornerRadius: Number((e.target as HTMLInputElement).value) })}
                  />
                  <span>{T.px(ws.dock.cornerRadius)}</span>
                </div>
              </div>
            </div>
            {segRow(T.dockMagnify, [['off', T.magOff], ['highlight', T.magHighlight], ['subtle', T.magSubtle], ['full', T.magFull]], ws.dock.magnify || 'subtle', v => setDock({ magnify: v }))}
            {segRow(T.dockAlign, [['center', T.alignCenter], ['left', T.alignLeft]], ws.dock.appsLeft ? 'left' : 'center', v => setDock({ appsLeft: v === 'left' }))}
            {segRow(T.dockSearch, [['field', T.searchField], ['icon', T.searchIcon], ['hidden', T.searchHidden]], ws.dock.search || 'field', v => setDock({ search: v }))}
            {toggleRow(T.dockAutohide, '', ws.dock.autohide, false, v => setDock({ autohide: v }))}
            {toggleRow(T.dockHyper, '', ws.dock.hyperisland, false, v => setDock({ hyperisland: v }))}
            {toggleRow(T.dockLabels, '', ws.dock.labels, false, v => setDock({ labels: v }))}
            {toggleRow(T.dockTitles, '', ws.dock.windowTitles, false, v => setDock({ windowTitles: v }))}
            {toggleRow(T.dockTrayCompact, '', ws.dock.trayCompact, false, v => setDock({ trayCompact: v }))}
            {toggleRow(T.dockAdaptive, '', ws.dock.adaptiveTone, false, v => setDock({ adaptiveTone: v }))}
            {toggleRow(T.dockOwnStart, '', ws.dock.ownStart, false, v => setDock({ ownStart: v }))}
            {toggleRow(T.dockOwnCc, '', ws.dock.ownControlCentre, false, v => setDock({ ownControlCentre: v }))}
            {toggleRow(T.dockOwnCal, '', ws.dock.ownCalendar, false, v => setDock({ ownCalendar: v }))}
          </div>

          <div className="ws-card">
            <div className="ws-head">
              <div>
                <h3>{T.tweaksTitle}</h3>
                <p>{T.tweaksSub}</p>
              </div>
            </div>
            {toggleRow(T.classicMenu, T.classicMenuSub, ws.tweaks.classicContextMenu, false, v => setTweak('classicContextMenu', v))}
            {toggleRow(T.noBing, T.noBingSub, ws.tweaks.disableBingSearch, false, v => setTweak('disableBingSearch', v))}
            {toggleRow(T.cleanBar, T.cleanBarSub, ws.tweaks.cleanTaskbarBloat, false, v => setTweak('cleanTaskbarBloat', v))}
            {toggleRow(T.showExt, T.showExtSub, ws.tweaks.showFileExtensions, false, v => setTweak('showFileExtensions', v))}
            {toggleRow(T.fastAnim, T.fastAnimSub, ws.tweaks.fastAnimations, false, v => setTweak('fastAnimations', v))}
          </div>
        </>
      )}

      {err && <p className="err" role="alert">{err}</p>}
    </div>
  );
}
