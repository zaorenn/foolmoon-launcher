// FoolMoon's windows are clear until their page paints them; what the page leaves out, the desktop
// shows through. This looks at a page all over and names the places where it would.
import type { Page } from '@playwright/test';

export const clear = (page: Page) => page.evaluate(() => {
  const cv = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
  cv.canvas.width = cv.canvas.height = 1;
  const alpha = (c: string) => { cv.clearRect(0, 0, 1, 1); cv.fillStyle = c; cv.fillRect(0, 0, 1, 1); return cv.getImageData(0, 0, 1, 1).data[3] / 255; };
  const out: string[] = [];
  for (let i = 0; i < 9; i++) for (let j = 0; j < 9; j++) {
    const x = Math.round(3 + (innerWidth - 6) * i / 8), y = Math.round(3 + (innerHeight - 6) * j / 8);
    let left = 1;
    for (const e of document.elementsFromPoint(x, y)) left *= 1 - alpha(getComputedStyle(e).backgroundColor);
    if (left > 0.12) out.push(`${x},${y}: ${Math.round(left * 100)}% clear`);
  }
  return out;
});
