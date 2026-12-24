// The settings most people look for, for each app that has a great many: what its page shows first. The rest is one press away, and
// the search always looks through all of them. A key an app no longer has is passed over.

import type { AppId, AppItem, AppSet } from './appsets';

/** An app with fewer settings than this shows them all at once. */
const MANY = 20;

export const BASICS: Partial<Record<AppId, string[]>> = {
  moonfiles: [
    'general/language:lang', 'appearance/theme:follow-foolmoon-look', 'appearance/theme:text-size', 'appearance/window:animations', 'files/layout:view',
    'files/view:h1', 'files/view:ext', 'files/behaviour:single-click', 'tabs/tabs:new-tab-opens', 'files/delete:confirm-del', 'files/preview:preview',
    'shell/dock:dock-show', 'shell/integration:catch-explorer', 'peek/window:dl-enabled', 'search/hypersearch:quick-search',
  ],
  moonterm: [
    'theme', 'font_family', 'font_size', 'background_opacity', 'background_blur', 'screen_effect', 'background_image', 'windows_shell', 'working_dir',
    'cursor_style', 'copy_on_select', 'native_tab_persistence', 'tab_bar_position', 'warn_on_quit_with_running_process',
  ],
  moontask: ['language', 'theme', 'autostart', 'closeToTray', 'trayIcon', 'trayCard', 'trayMenu', 'history', 'updateNotify', 'hardwareAcceleration'],
  moonnotes: [
    'general/language', 'general/start', 'general/autostart', 'general/tray', 'appearance/follow', 'appearance/mode', 'appearance/motion', 'appearance/ui-size',
    'appearance/line-height', 'appearance/page-width', 'appearance/outline', 'editing/markdown', 'editing/typewriter', 'drawing/pen', 'drawing/weight',
  ],
  moonbrowser: [
    'moon.follow', 'sidebar.position_start', 'sidebar.visibility', 'moon.start.layout', 'moon.palette', 'moon.get.handoff', 'moon.shield.on',
    'moon.guard.on', 'dom.security.https_only_mode', 'moon.vpn.on', 'moon.rest.on', 'moon.rest.budget',
  ],
};

export const countOf = (a: AppSet) => a.sheet.pages.reduce((n, p) => n + p.items.length, 0);

/** The few settings an app's page shows first, in the order above; null when it is better shown whole. */
export function basicsOf(a: AppSet): AppItem[] | null {
  const want = BASICS[a.id];
  if (!want || countOf(a) <= MANY) return null;
  const all = new Map(a.sheet.pages.flatMap(p => p.items).map(i => [i.key, i]));
  const some = want.map(k => all.get(k)).filter(i => i !== undefined);
  return some.length < 4 ? null : some;
}

/** The settings that are not as they came, apart from `some`: what one has changed is not to be looked for. */
export function changedOf(a: AppSet, some: AppItem[]): AppItem[] {
  return a.sheet.pages.flatMap(p => p.items).filter(i => !some.includes(i) && i.default !== null && (i.key in a.wishes ? a.wishes[i.key] ?? i.default : i.value) !== i.default);
}
