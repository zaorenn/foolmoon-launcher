import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic, AppIcon } from '../ui/icons';
import { family, lang, on, type FamilyApp, type FamilyPage } from '../ui/bridge';
import type { Look } from '../ui/look';
import { T as ALL_T } from '../i18n/settings/winshell';

const L = lang();
const T = ALL_T[L];

type WinShellStatus = {
  moonfilesInstalled: boolean;
  moontaskInstalled: boolean;
  shellGuardAvailable: boolean;
  shellGuardEnabled: boolean;
  explorerIsShell: boolean;
  hasShellAppRuntime: boolean;
  taskMgrReplace: boolean;
  dock: {
    enabled: boolean;
    position: string;
    autohide: boolean;
    backdropAlways: boolean;
    cornerRadius: number;
    hyperisland: boolean;
    configExists: boolean;
  };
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

  const setDock = (patch: Partial<WinShellStatus['dock']>) =>
    runWs(() => invoke<WinShellStatus>('winshell_set_dock', {
      enabled: patch.enabled,
      position: patch.position,
      autohide: patch.autohide,
      backdropAlways: patch.backdropAlways,
      cornerRadius: patch.cornerRadius,
      hyperisland: patch.hyperisland,
    }));

  const setTweak = (name: string, onVal: boolean) =>
    runWs(() => invoke<WinShellStatus>('winshell_set_tweak', { name, on: onVal }));

  const applyPreset = async (preset: 'full_eco' | 'perch_glass') => {
    await runWs(() => invoke<WinShellStatus>('winshell_apply_preset', { preset }), preset === 'perch_glass' ? T.presetPerchOk : T.presetEcoOk);
    if (preset === 'perch_glass') {
      updLook({ notch: 'perch', place: 'island', tabsPlace: 'side' });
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
        <small>{sub}</small>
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
          <button type="button" className="btn ghost sm" disabled={busy} onClick={() => applyPreset('perch_glass')}>
            <Ic n="palette" size={13} sw={2} />{T.presetPerch}
          </button>
          <button type="button" className="btn ghost sm" disabled={busy} onClick={restoreDefaults}>
            <Ic n="refresh" size={13} sw={2} />{T.presetRestore}
          </button>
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
            <div className="field ws-row">
              <div className="ft"><span className="fth"><b>{T.dockPos}</b></span></div>
              <div className="fc">
                <div className="seg">
                  <button type="button" className={ws.dock.position !== 'right' ? 'on' : ''} aria-pressed={ws.dock.position !== 'right'} disabled={busy} onClick={() => setDock({ position: 'bottom' })}>{T.dockBottom}</button>
                  <button type="button" className={ws.dock.position === 'right' ? 'on' : ''} aria-pressed={ws.dock.position === 'right'} disabled={busy} onClick={() => setDock({ position: 'right' })}>{T.dockRight}</button>
                </div>
              </div>
            </div>
            <div className="field ws-row">
              <div className="ft"><span className="fth"><b>{T.dockStyle}</b></span></div>
              <div className="fc">
                <div className="seg">
                  <button type="button" className={!ws.dock.backdropAlways ? 'on' : ''} aria-pressed={!ws.dock.backdropAlways} disabled={busy} onClick={() => setDock({ backdropAlways: false })}>{T.dockIsland}</button>
                  <button type="button" className={ws.dock.backdropAlways ? 'on' : ''} aria-pressed={ws.dock.backdropAlways} disabled={busy} onClick={() => setDock({ backdropAlways: true })}>{T.dockBar}</button>
                </div>
              </div>
            </div>
            {toggleRow(T.dockAutohide, '', ws.dock.autohide, false, v => setDock({ autohide: v }))}
            {toggleRow(T.dockHyper, '', ws.dock.hyperisland, false, v => setDock({ hyperisland: v }))}
            <div className="field ws-row">
              <div className="ft"><span className="fth"><b>{T.dockRadius}</b></span></div>
              <div className="fc">
                <div className="range">
                  <input
                    type="range"
                    aria-label={T.dockRadius}
                    min={8}
                    max={28}
                    value={ws.dock.cornerRadius}
                    style={{ '--v': (ws.dock.cornerRadius - 8) / 20 } as React.CSSProperties}
                    onChange={e => setWs({ ...ws, dock: { ...ws.dock, cornerRadius: Number(e.target.value) } })}
                    onPointerUp={e => setDock({ cornerRadius: Number((e.target as HTMLInputElement).value) })}
                    onKeyUp={e => setDock({ cornerRadius: Number((e.target as HTMLInputElement).value) })}
                  />
                  <span>{T.px(ws.dock.cornerRadius)}</span>
                </div>
              </div>
            </div>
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
