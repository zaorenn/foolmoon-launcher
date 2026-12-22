import { Fragment, useEffect, useMemo, useRef, useState } from 'react';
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

const DOCK_STYLE_PRESETS: Record<DockStyleId, Partial<DockSettings>> = {
  floating_glass: {
    position: 'bottom', backdropAlways: false, cornerRadius: 22, opaque: false, opacity: 58,
    magnify: 'subtle', hyperisland: true, autohide: false, labels: false, windowTitles: false,
    appsLeft: false, search: 'icon', iconShadow: true, adaptiveTone: true,
  },
  center_dock: {
    position: 'bottom', backdropAlways: false, cornerRadius: 20, opaque: false, opacity: 68,
    magnify: 'full', hyperisland: true, autohide: false, labels: false, windowTitles: false,
    appsLeft: false, search: 'icon', iconShadow: true, lively: true,
  },
  split_islands: {
    position: 'bottom', backdropAlways: false, cornerRadius: 18, opaque: false, opacity: 70,
    magnify: 'subtle', hyperisland: true, autohide: false, labels: false, windowTitles: false,
    appsLeft: false, runningDivider: true, search: 'field',
  },
  translucent_bar: {
    position: 'bottom', backdropAlways: true, maximizedBackdrop: 'blur', cornerRadius: 0,
    opaque: false, opacity: 38, magnify: 'highlight', hyperisland: false, autohide: false,
    labels: false, appsLeft: false, adaptiveTone: true, search: 'icon',
  },
  soft_pills: {
    position: 'bottom', backdropAlways: false, cornerRadius: 26, opaque: false, opacity: 78,
    magnify: 'subtle', hyperisland: true, autohide: false, labels: false, appsLeft: false,
    lively: true, search: 'icon',
  },
  classic_compact: {
    position: 'bottom', size: 'small', backdropAlways: true, maximizedBackdrop: 'solid',
    cornerRadius: 8, opaque: true, opacity: 100, magnify: 'highlight', hyperisland: false,
    autohide: false, labels: true, windowTitles: true, appsLeft: true, search: 'field',
  },
  auto_minimal: {
    position: 'bottom', size: 'small', backdropAlways: false, cornerRadius: 16,
    opaque: false, opacity: 52, magnify: 'subtle', hyperisland: true, autohide: true,
    autohideSlide: true, labels: false, search: 'hidden',
  },
  vertical_right: {
    position: 'right', backdropAlways: false, cornerRadius: 18, opaque: false, opacity: 66,
    magnify: 'subtle', autohide: false, labels: false, search: 'icon',
  },
};

const EDIT_KEYS = [
  'position', 'size', 'autohide', 'autohideSlide', 'backdropAlways', 'maximizedBackdrop',
  'cornerRadius', 'opaque', 'opacity', 'adaptiveTone', 'magnify', 'hyperisland',
  'labels', 'windowTitles', 'appsLeft', 'search', 'trayCompact', 'iconShadow', 'lively',
  'runningDivider', 'ownStart', 'ownControlCentre', 'ownCalendar',
] as const;

type WinShellStatus = {
  moonfilesInstalled: boolean;
  moontaskInstalled: boolean;
  shellGuardAvailable: boolean;
  shellGuardEnabled: boolean;
  explorerIsShell: boolean;
  hasShellAppRuntime: boolean;
  taskMgrReplace: boolean;
  dock: DockSettings;
  tweaks: Record<string, boolean>;
};

/** The tweaks, by what they are about: the name Windows' side knows, and its words. */
const TWEAKS: [keyof typeof T, [string, keyof typeof T][]][] = [
  ['twTaskbar', [['cleanTaskbarBloat', 'cleanBar'], ['taskbarLeft', 'taskbarLeft'], ['clockSeconds', 'clockSeconds'], ['endTask', 'endTask'], ['disableBingSearch', 'noBing'], ['noAds', 'noAds'], ['noRecent', 'noRecent']]],
  ['twSpeed', [['fastAnimations', 'fastAnim'], ['fastMenus', 'fastMenus'], ['fastStartup', 'fastStartup'], ['noTransparency', 'noTransparency'], ['noShake', 'noShake'], ['noSnapBar', 'noSnapBar']]],
  ['twFiles', [['classicContextMenu', 'classicMenu'], ['showFileExtensions', 'showExt'], ['showHidden', 'showHidden'], ['openThisPc', 'openThisPc'], ['compactExplorer', 'compactExplorer']]],
];

type Props = {
  page: 'dock' | 'windows';
  quiet?: boolean;
  setQuiet?: (on: boolean) => void;
  look: Look;
  updLook: (patch: Partial<Look>) => void;
  flash: (text: string, bad?: boolean) => void;
};

function detectDraftStyle(d: DockSettings): string {
  if (d.position === 'right') return 'vertical_right';
  if (d.autohide && d.search === 'hidden' && d.cornerRadius === 16) return 'auto_minimal';
  if (d.opaque && d.appsLeft && d.labels) return 'classic_compact';
  if (d.backdropAlways && !d.opaque && d.cornerRadius === 0) return 'translucent_bar';
  if (!d.backdropAlways && d.cornerRadius >= 25) return 'soft_pills';
  if (!d.backdropAlways && d.magnify === 'full' && d.cornerRadius === 20) return 'center_dock';
  if (!d.backdropAlways && d.search === 'field' && d.runningDivider) return 'split_islands';
  if (!d.backdropAlways && d.cornerRadius === 22 && d.opacity <= 62) return 'floating_glass';
  return '';
}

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

const PREVIEW_ICONS = ['folder', 'globe', 'pen', 'term'] as const;

function LiveDockStage({ d }: { d: DockSettings }) {
  const isRight = d.position === 'right';
  // hiding is shown when it is switched on, not each time the page opens
  const hid = useRef(d.autohide), turned = useRef(false);
  if (hid.current !== d.autohide) { hid.current = d.autohide; turned.current = true; }
  const isBar = d.backdropAlways;
  const alpha = d.opaque ? 0.96 : Math.max(0.18, Math.min(0.95, d.opacity / 100));
  const rad = `${Math.max(0, Math.min(28, d.cornerRadius))}px`;
  const surfStyle: React.CSSProperties = {
    borderRadius: isBar && d.cornerRadius === 0 ? 0 : rad,
    background: d.opaque
      ? (d.adaptiveTone ? 'rgba(235, 229, 221, 0.96)' : 'rgba(24, 26, 34, 0.96)')
      : `rgba(${d.adaptiveTone ? '26, 28, 38' : '18, 20, 28'}, ${alpha.toFixed(2)})`,
    color: d.opaque && d.adaptiveTone ? '#1f1b1d' : '#f4f6fb',
  };
  const icSz = d.size === 'large' ? 22 : d.size === 'medium' ? 19 : 16;
  const showLabels = !isRight && (d.labels || d.windowTitles);
  const clock = new Date().toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: '2-digit', minute: '2-digit' });

  const appItems = PREVIEW_ICONS.map((ic, idx) => (
    <span
      key={ic}
      className={'ws-st-app' + (idx === 1 ? ' active' : '') + (showLabels ? ' labeled' : '')}
      title={T.previewApps[idx]}
    >
      <span className="ws-st-ic" style={{ width: icSz + 10, height: icSz + 10 }}>
        <Ic n={ic} size={icSz - 2} sw={1.9} />
      </span>
      {showLabels && <em className="ws-st-lbl">{d.windowTitles && idx === 1 ? `${T.previewApps[idx]} — Home` : T.previewApps[idx]}</em>}
      {idx === 1 && <i className="ws-st-dot" />}
    </span>
  ));

  const startEl = d.ownStart ? (
    <span className="ws-st-btn" title={T.dockOwnStart}>
      <Ic n="moon" size={icSz - 3} sw={2} />
    </span>
  ) : null;

  const searchEl = d.search === 'field' && !isRight ? (
    <span className="ws-st-search">
      <Ic n="search" size={11} sw={2} />
      <span>{T.previewSearch}</span>
    </span>
  ) : d.search === 'icon' ? (
    <span className="ws-st-btn" title={T.dockSearch}>
      <Ic n="search" size={icSz - 4} sw={2} />
    </span>
  ) : null;

  const trayEl = (
    <span className={'ws-st-tray' + (d.trayCompact ? ' compact' : '')}>
      {d.ownControlCentre && <Ic n="tune" size={12} sw={2} />}
      {!d.trayCompact && <Ic n="vol" size={12} sw={2} />}
      {d.ownCalendar && <span className="ws-st-clock">{clock}</span>}
    </span>
  );

  return (
    <div
      className={[
        'ws-stage',
        isRight ? 'pos-right' : 'pos-bottom',
        isBar ? 'mode-bar' : 'mode-island',
        d.appsLeft ? 'align-left' : 'align-center',
        `mag-${d.magnify || 'subtle'}`,
        d.autohide && turned.current ? 'slips' : '',
        d.hyperisland ? 'is-hyper' : '',
        d.iconShadow ? 'is-shadow' : '',
        d.opaque && d.adaptiveTone ? 'is-light' : '',
      ].filter(Boolean).join(' ')}
      data-testid="ws-live-stage"
    >
      <div className="ws-stage-desk">
        <div className="ws-stage-win" aria-hidden="true">
          <span className="ws-stage-dots"><i /><i /><i /></span>
        </div>
        {d.autohide && <span className="ws-stage-hint">{T.previewAutohide}</span>}
      </div>

      {isBar ? (
        <div className="ws-st-bar" style={surfStyle}>
          <div className="ws-st-grp start">{startEl}{searchEl}</div>
          <div className="ws-st-grp apps">
            {appItems.slice(0, 2)}
            {d.runningDivider && <span className="ws-st-div" />}
            {appItems.slice(2)}
          </div>
          <div className="ws-st-grp tray">{trayEl}</div>
        </div>
      ) : (
        <div className="ws-st-islands">
          {(startEl || searchEl) && (
            <div className="ws-st-isl" style={surfStyle}>{startEl}{searchEl}</div>
          )}
          <div className="ws-st-isl apps" style={surfStyle}>
            {appItems.slice(0, 2)}
            {d.runningDivider && <span className="ws-st-div" />}
            {appItems.slice(2)}
          </div>
          <div className="ws-st-isl" style={surfStyle}>{trayEl}</div>
        </div>
      )}
    </div>
  );
}

export function WinShellHub({ page, quiet, setQuiet, look: _look, updLook, flash }: Props) {
  const [ws, setWs] = useState<WinShellStatus | null>(null);
  const [draft, setDraft] = useState<DockSettings | null>(null);
  const [fp, setFp] = useState<FamilyPage | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmRemove, setConfirmRemove] = useState<string>('');
  const [err, setErr] = useState('');

  const syncWs = (next: WinShellStatus) => {
    setWs(next);
    setDraft(next.dock);
  };

  const refresh = (resetDraft = false) => {
    invoke<WinShellStatus>('winshell_status').then(next => {
      setWs(next);
      setDraft(prev => (prev && !resetDraft ? prev : next.dock));
    }, () => {});
    family.page().then(setFp, () => {});
  };

  useEffect(() => {
    refresh(true);
    let stop: (() => void) | undefined;
    on('family', () => refresh(false)).then(u => { stop = u; }, () => {});
    return () => { stop?.(); };
  }, []);

  const dirty = useMemo(() => {
    if (!ws || !draft) return false;
    return EDIT_KEYS.some(k => draft[k] !== ws.dock[k]);
  }, [ws, draft]);

  const runWs = async <R,>(fn: () => Promise<R>, okMsg?: string) => {
    setErr(''); setBusy(true);
    try {
      const r = await fn();
      if (r && typeof r === 'object' && 'dock' in (r as object)) syncWs(r as unknown as WinShellStatus);
      if (okMsg) flash(okMsg);
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const patchDraft = (patch: Partial<DockSettings>) => {
    setDraft(prev => {
      if (!prev) return prev;
      const next = { ...prev, ...patch };
      next.activeStyle = detectDraftStyle(next);
      return next;
    });
  };

  const previewStyle = (id: DockStyleId) => {
    patchDraft({ ...DOCK_STYLE_PRESETS[id], activeStyle: id });
  };

  const applyDraft = () => {
    if (!ws || !draft) return;
    const patch: Record<string, unknown> = {};
    for (const k of EDIT_KEYS) {
      if (draft[k] !== ws.dock[k]) patch[k] = draft[k];
    }
    if (!Object.keys(patch).length) return;
    runWs(() => invoke<WinShellStatus>('winshell_set_dock', { patch }), T.appliedOk);
  };

  const discardDraft = () => {
    if (ws) setDraft(ws.dock);
  };

  const setDockEnabled = (enabled: boolean) =>
    runWs(() => invoke<WinShellStatus>('winshell_set_dock', { patch: { enabled } }));

  const setTweak = (name: string, onVal: boolean) =>
    runWs(() => invoke<WinShellStatus>('winshell_set_tweak', { name, on: onVal }));

  const applyPreset = async (preset: 'full_eco' | 'floating_glass') => {
    await runWs(() => invoke<WinShellStatus>('winshell_apply_preset', { preset }), preset === 'floating_glass' ? T.presetGlassOk : T.presetEcoOk);
    if (preset === 'floating_glass') {
      updLook({ notch: 'perch', place: 'island', tabsPlace: 'top' });
    }
    refresh(true);
  };

  const restoreDefaults = async () => {
    await runWs(() => invoke<WinShellStatus>('winshell_restore_windows'), T.presetRestoreOk);
    refresh(true);
  };

  const appAction = async (fn: () => Promise<unknown>) => {
    setErr(''); setBusy(true);
    try {
      await fn();
      refresh(false);
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const appStatus = (a: FamilyApp) => {
    if (a.running) {
      const mb = (a.memory / 1_048_576).toFixed(a.memory >= 100 * 1_048_576 ? 0 : 1);
      return a.newer ? T.running : `${T.running} · ${T.ramMb(mb)}`; // with three buttons in the row there is no room for more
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

  const view = draft ?? ws?.dock ?? null;

  return (
    <div className="ws-wrap">
      {page === 'dock' && ws && view && (
        <>
          <p className="lead">{T.lead}</p>
          {!ws.moonfilesInstalled && <p className="muted">{T.noDock}</p>}
          <div className="ws-card">
            {toggleRow(
              T.dockEnabled,
              T.dockEnabledSub,
              ws.dock.enabled,
              !ws.moonfilesInstalled && !ws.dock.enabled,
              v => setDockEnabled(v),
            )}
            <div className="ws-sticky">
            <LiveDockStage d={view} />

            {dirty && (
              <div className="ws-applybar" role="region" aria-label={T.unsavedChanges}>
                <span><Ic n="sparkle" size={13} sw={2} />{T.unsavedChanges}</span>
                <div className="ws-apply-acts">
                  <button type="button" className="btn ghost sm" disabled={busy} onClick={discardDraft}>{T.discardChanges}</button>
                  <button type="button" className="btn sm" disabled={busy} onClick={applyDraft}>{T.applyChanges}</button>
                </div>
              </div>
            )}

            </div>
        <div className="ws-styles">
          {DOCK_STYLES.map(id => {
            const active = view?.activeStyle === id;
            const info = T.styles[id];
            return (
              <button
                key={id}
                type="button"
                className={'ws-stcard' + (active ? ' on' : '')}
                aria-pressed={active}
                disabled={busy || !view}
                onClick={() => previewStyle(id)}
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
            <div className="ws-head"><h3>{T.fine}</h3></div>
            {segRow(T.dockPos, [['bottom', T.dockBottom], ['right', T.dockRight]], view.position === 'right' ? 'right' : 'bottom', v => patchDraft({ position: v }))}
            {segRow(T.dockStyle, [['island', T.dockIsland], ['bar', T.dockBar]], view.backdropAlways ? 'bar' : 'island', v => patchDraft({ backdropAlways: v === 'bar' }))}
            {segRow(T.dockSize, [['small', T.sizeSmall], ['medium', T.sizeMedium], ['large', T.sizeLarge]], view.size || 'small', v => patchDraft({ size: v }))}
            {segRow(T.dockSurface, [['glass', T.surfGlass], ['opaque', T.surfOpaque]], view.opaque ? 'opaque' : 'glass', v => patchDraft({ opaque: v === 'opaque' }))}
            <div className="field ws-row">
              <div className="ft"><span className="fth"><b>{T.dockOpacity}</b></span></div>
              <div className="fc">
                <div className="range">
                  <input
                    type="range"
                    aria-label={T.dockOpacity}
                    min={20}
                    max={100}
                    value={view.opacity}
                    style={{ '--v': (view.opacity - 20) / 80 } as React.CSSProperties}
                    onChange={e => patchDraft({ opacity: Number(e.target.value) })}
                  />
                  <span>{T.pct(view.opacity)}</span>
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
                    value={view.cornerRadius}
                    style={{ '--v': view.cornerRadius / 28 } as React.CSSProperties}
                    onChange={e => patchDraft({ cornerRadius: Number(e.target.value) })}
                  />
                  <span>{T.px(view.cornerRadius)}</span>
                </div>
              </div>
            </div>
            {segRow(T.dockMagnify, [['off', T.magOff], ['highlight', T.magHighlight], ['subtle', T.magSubtle], ['full', T.magFull]], view.magnify || 'subtle', v => patchDraft({ magnify: v }))}
            {segRow(T.dockAlign, [['center', T.alignCenter], ['left', T.alignLeft]], view.appsLeft ? 'left' : 'center', v => patchDraft({ appsLeft: v === 'left' }))}
            {segRow(T.dockSearch, [['field', T.searchField], ['icon', T.searchIcon], ['hidden', T.searchHidden]], view.search || 'field', v => patchDraft({ search: v }))}
            {toggleRow(T.dockAutohide, '', view.autohide, false, v => patchDraft({ autohide: v }))}
            {toggleRow(T.dockHyper, '', view.hyperisland, false, v => patchDraft({ hyperisland: v }))}
            {toggleRow(T.dockLabels, '', view.labels, false, v => patchDraft({ labels: v }))}
            {toggleRow(T.dockTitles, '', view.windowTitles, false, v => patchDraft({ windowTitles: v }))}
            {toggleRow(T.dockDivider, '', view.runningDivider, false, v => patchDraft({ runningDivider: v }))}
            {toggleRow(T.dockTrayCompact, '', view.trayCompact, false, v => patchDraft({ trayCompact: v }))}
            {toggleRow(T.dockAdaptive, '', view.adaptiveTone, false, v => patchDraft({ adaptiveTone: v }))}
          </div>
          <div className="ws-card">
            <div className="ws-head"><h3>{T.parts}</h3></div>
            {toggleRow(T.dockOwnStart, '', view.ownStart, false, v => patchDraft({ ownStart: v }))}
            {toggleRow(T.dockOwnCc, '', view.ownControlCentre, false, v => patchDraft({ ownControlCentre: v }))}
            {toggleRow(T.dockOwnCal, '', view.ownCalendar, false, v => patchDraft({ ownCalendar: v }))}
          </div>
        </>
      )}
      {page === 'windows' && (
        <>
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
                    className={'btn ghost sm' + (confirmRemove === a.id ? ' danger' : ' ico')}
                    title={T.remove}
                    aria-label={confirmRemove === a.id ? T.removeConfirm : T.remove}
                    disabled={busy}
                    onClick={() => {
                      if (confirmRemove !== a.id) { setConfirmRemove(a.id); return; }
                      setConfirmRemove('');
                      appAction(() => family.remove(a.id));
                    }}
                  >
                    {confirmRemove === a.id ? T.removeConfirm : <Ic n="trash" size={13} sw={1.9} />}
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      </div>

          {ws && view && (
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
            {setQuiet && toggleRow(T.quiet, T.quietSub, !!quiet, false, setQuiet)}
          </div>
          <div className="ws-card">
            <div className="ws-head">
              <div>
                <h3>{T.tweaksTitle}</h3>
                <p>{T.tweaksSub}</p>
              </div>
            </div>
            {TWEAKS.map(([grp, rows]) => (
              <section key={grp} className="ws-tw">
                <h4>{T[grp] as string}</h4>
                {rows.map(([id, k]) => <Fragment key={id}>{toggleRow(T[k] as string, T[(k + 'Sub') as keyof typeof T] as string, !!ws.tweaks[id], false, v => setTweak(id, v))}</Fragment>)}
              </section>
            ))}
          </div>
        </>
      )}
        </>
      )}

      {err && <p className="err" role="alert">{err}</p>}
    </div>
  );
}
