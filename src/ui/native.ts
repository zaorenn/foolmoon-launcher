/**
 * Makes the webview behave like a native window rather than a browser page: no browser context
 * menu, no reload/print/find/view-source shortcuts, no page zoom, no dragging images or links
 * out. Imported first by every window.
 */
import { lang } from './bridge';

// The pages are written with lang="tr"; the language picked in Settings is what screen readers,
// hyphenation and the spelling of upper and lower case should follow.
document.documentElement.lang = lang();
const BLOCKED = new Set(['F3', 'F5', 'F7', 'F12', 'Ctrl+R', 'Ctrl+Shift+R', 'Ctrl+P', 'Ctrl+F', 'Ctrl+G', 'Ctrl+Shift+G', 'Ctrl+J', 'Ctrl+U', 'Ctrl+S', 'Ctrl+O', 'Ctrl+H', 'Ctrl+N', 'Ctrl+T', 'Ctrl+W', 'Ctrl+=', 'Ctrl+-', 'Ctrl+0', 'Ctrl++', 'Ctrl+Shift+I', 'Ctrl+Shift+J', 'Ctrl+Shift+C', 'Alt+ArrowLeft', 'Alt+ArrowRight', 'BrowserBack', 'BrowserForward', 'BrowserRefresh']);

function combo(e: KeyboardEvent) {
  const k = e.key.length === 1 ? e.key.toUpperCase() : e.key;
  return [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', k].filter(Boolean).join('+');
}

// Capture phase on window, so it runs before anything else; components that want one of these
// combinations (e.g. Ctrl+Shift+C "copy") still get it because only the default is prevented.
window.addEventListener('keydown', e => { if (BLOCKED.has(combo(e))) e.preventDefault(); }, true);
window.addEventListener('contextmenu', e => {
  const t = e.target as HTMLElement;
  // Text fields keep cut/copy/paste through our own handling only; never the browser menu.
  if (!t.closest('[data-ctx]')) e.preventDefault();
}, true);
window.addEventListener('wheel', e => { if (e.ctrlKey) e.preventDefault(); }, { passive: false, capture: true });
window.addEventListener('dragstart', e => e.preventDefault(), true);
window.addEventListener('auxclick', e => { if (e.button === 1) e.preventDefault(); }, true);
