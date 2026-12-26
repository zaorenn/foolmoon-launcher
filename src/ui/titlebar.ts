import { getCurrentWindow } from '@tauri-apps/api/window';
import { lang } from './bridge';
import { stir } from './ember';
import './titlebar.css';

/**
 * The top of a window, drawn by the page itself: Windows' own strip is a flat band of one colour, and the window is to be one piece of
 * whatever it is made of, from its top edge down. It is moved by it, a double click fills the screen, and the buttons are where Windows
 * has them. The window is built without Windows' strip (`.decorations(false)` in src-tauri).
 */
const T = { tr: ['Simge durumuna küçült', 'Ekranı kapla ya da geri al', 'Pencereyi kapat'], en: ['Minimise', 'Fill the screen, or back', 'Close the window'] };
const DRAW = ['M1 5.5h9', 'M1.5 1.5h8v8h-8z', 'M1.3 1.3l8.4 8.4M9.7 1.3l-8.4 8.4'];
const DO = ['minimize', 'toggleMaximize', 'close'] as const;

export function titleBar(name = '') {
  const bar = document.createElement('header');
  bar.className = 'tbar';
  bar.setAttribute('data-tauri-drag-region', '');
  const label = document.createElement('span');
  label.textContent = name;
  bar.append(label);
  const L = lang();
  DRAW.forEach((d, i) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.tabIndex = -1; // (as in Windows: Alt+F4 and Win+arrows are the keys for these)
    b.innerHTML = `<svg viewBox="0 0 11 11" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true"><path d="${d}"/></svg>`;
    b.title = T[L][i];
    b.setAttribute('aria-label', b.title);
    b.onclick = () => void getCurrentWindow()[DO[i]]();
    bar.append(b);
  });
  const front = () => bar.classList.toggle('away', !document.hasFocus());
  addEventListener('focus', front);
  addEventListener('blur', front);
  document.documentElement.dataset.tbar = '1';
  document.body.prepend(bar);
  // a window of grain lights up as it opens (nothing in any other)
  const lights = () => { if (!document.hidden) setTimeout(() => stir(document.body, 'open'), 40); };
  document.addEventListener('visibilitychange', lights);
  lights();
}
