/**
 * One slow clock for everything that loops.
 *
 * The browser moves an endless animation on every refresh of the screen, 180 times a second on a
 * fast one, however few pictures it is made of; three dots breathing cost as much as a video. So
 * each endless CSS animation is stopped as soon as it starts and moved on from here, together with
 * all the others, fifteen times a second. The style sheets stay as they are, nothing runs while
 * there is nothing endless or while the window is hidden, and what plays once is left alone.
 */
const EVERY = 1000 / 15;

const from = new WeakMap<Animation, number>();
let timer = 0;

const endless = (a: Animation) => a.effect?.getTiming().iterations === Infinity;

function beat() {
  const now = performance.now();
  let any = false;
  for (const a of document.getAnimations()) {
    let t = from.get(a);
    if (t === undefined) {
      // one a style sheet holds still stays still
      if (a.playState !== 'running' || !endless(a)) continue;
      t = now - Number(a.currentTime ?? 0);
      from.set(a, t);
      a.pause();
    }
    any = true;
    a.currentTime = now - t;
  }
  if (!any) stop();
}
function stop() { clearInterval(timer); timer = 0; }
function start() { if (!timer && !document.hidden) { beat(); timer = window.setInterval(beat, EVERY); } }

if (typeof document !== 'undefined' && 'getAnimations' in document) {
  document.addEventListener('animationstart', start, true);
  document.addEventListener('visibilitychange', () => { if (document.hidden) stop(); else start(); });
}
