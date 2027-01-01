// Makes the README's pictures from what `$env:SHOTS=1; npm run test:ui -- shots -g readme` took.
// Needs ffmpeg on the PATH. Run it from the repository's root: node docs/pictures.mjs
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { chromium } from '@playwright/test';

const FROM = 'test-results/shots';
const one = { 'first-run': 1400, launcher: 1300, clipboard: 1300, keyboard: 1300, notch: 1600, dock: 1600, widgets: 1600, discover: 1600, 'settings-models': 1500, 'settings-server': 1500, voice: 1300, agent: 1300, desks: 1600, waits: 1300, corners: 1500, keys: 1500 };
for (const [name, width] of Object.entries(one)) {
  const from = `${FROM}/readme-${name}.png`;
  if (!existsSync(from)) { console.error(`${from} is missing`); process.exitCode = 1; continue; }
  // the two notch pictures stand at the top of a tall page: keep the part with something in it
  const cut = name === 'voice' ? 'crop=iw:240:0:0,' : name === 'waits' ? 'crop=iw:450:0:0,' : '';
  const r = spawnSync('ffmpeg', ['-y', '-v', 'error', '-i', from, '-vf', `${cut}scale=${width}:-2:flags=lanczos`, '-c:v', 'libwebp', '-quality', '86', `docs/${name}.webp`], { stdio: 'inherit' });
  if (r.status) process.exitCode = 1;
}
// (mooncall.webp and moonbrowser.webp are of the real windows: glass is not in a page's picture)
// and the ones put together from them
const browser = await chromium.launch({ channel: 'msedge', args: ['--disable-features=msWindowTabManagerPublic'] });
for (const [name, height] of Object.entries({ hero: 900, luna: 800, looks: 800 })) {
  const page = await browser.newPage({ viewport: { width: 1600, height } });
  await page.goto(pathToFileURL(`docs/${name}.html`).href);
  await page.evaluate(() => Promise.all([...document.images].map(i => i.decode())));
  await page.screenshot({ path: `${FROM}/${name}.png` });
  if (spawnSync('ffmpeg', ['-y', '-v', 'error', '-i', `${FROM}/${name}.png`, '-c:v', 'libwebp', '-quality', '90', `docs/${name}.webp`], { stdio: 'inherit' }).status) process.exitCode = 1;
}
await browser.close();
