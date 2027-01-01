// The bend of the lens buttons (end of tokens.css): an SVG filter whose map pushes what lies under the rim of a pill inwards, as a drop of glass does.

const W = 96, H = 32, R = H / 2;

/** Red says how far a pixel is taken from the side, green from above; 128 is not at all. */
function map(): string {
  const c = document.createElement('canvas');
  c.width = W; c.height = H;
  const g = c.getContext('2d')!, img = g.createImageData(W, H);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    // from the middle line of the pill outwards: 0 there, 1 at the rim
    const px = x + 0.5, py = y + 0.5, mx = Math.min(W - R, Math.max(R, px));
    const dx = px - mx, dy = py - R, d = Math.hypot(dx, dy) / R;
    const bend = Math.min(1, d) ** 4, l = Math.hypot(dx, dy) || 1, i = (y * W + x) * 4;
    img.data[i] = 128 - (dx / l) * bend * 127;
    img.data[i + 1] = 128 - (dy / l) * bend * 127;
    img.data[i + 2] = 128;
    img.data[i + 3] = 255;
  }
  g.putImageData(img, 0, 0);
  return c.toDataURL();
}

/** Puts the filter into the page, once. */
export function lensOn() {
  if (document.getElementById('fm-lens')) return;
  const box = document.createElement('div');
  box.innerHTML = `<svg width="0" height="0" style="position:absolute" aria-hidden="true"><filter id="fm-lens" x="0" y="0" width="100%" height="100%" primitiveUnits="objectBoundingBox" color-interpolation-filters="sRGB"><feImage href="${map()}" x="0" y="0" width="1" height="1" preserveAspectRatio="none" result="m"/><feDisplacementMap in="SourceGraphic" in2="m" scale="0.07" xChannelSelector="R" yChannelSelector="G"/></filter></svg>`;
  document.body.append(box.firstElementChild!);
}
