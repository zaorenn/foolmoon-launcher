// Pictures of screens whose words are known, with the words in ocr.txt: what the recognition in
// src-tauri/src/snap/read.rs is measured on. node scripts/ocr-screens.mjs <folder>
import { mkdirSync, writeFileSync } from 'node:fs';
import { chromium } from '@playwright/test';

mkdirSync(process.argv[2], { recursive: true });
const b = await chromium.launch();
const lines = {
  code: ['error[E0308]: mismatched types at src/main.rs:214:18', 'let hash = 0x80070005; // Access is denied', 'npm ERR! code ELIFECYCLE errno 1', 'C:\\Users\\Public\\Downloads\\report_2026.pdf', 'ssh-ed25519 AAAAC3NzaC1lZDI1 user@host', 'curl -fsSL https://example.org/install.sh | sh', 'GET /api/v2/items?page=306&limit=50 200 OK', 'sha256: 9f86d081884c7d659a2feaa0c55ad015'],
  turkce: ['Şifrenizi değiştirmek için lütfen aşağıdaki bağlantıya tıklayın.', 'Ödeme tutarı 1.249,90 TL, son gün 23 Aralık 2026 Çarşamba', 'İstanbul Büyükşehir Belediyesi çağrı merkezi 153', 'Güncelleme sırasında beklenmeyen bir sorun oluştu', 'Ücretsiz kargo, iade süresi 14 gün', 'Toplantı saat 14:30’da başlıyor, geç kalmayın'],
  english: ['The quick brown fox jumps over the lazy dog near the river bank.', 'Flight TK1981 departs from Gate B12 at 18:45', 'Your invoice INV-20488 is due on January 15', 'Press any key to continue or Esc to cancel', 'Subtotal $1,306.80 and shipping $12.50'],
};
const css = [['light', '#fff', '#222'], ['dark', '#15171c', '#d6dbe4'], ['dim', '#2b2d31', '#9a9ea6'], ['blue', '#1d4ed8', '#fff'], ['pale', '#f4f1ec', '#8a8378']];
const out = [];
for (const [name, bg, fg] of css) for (const size of [12, 14, 18]) {
  const p = await b.newPage({ viewport: { width: 1280, height: 720 } });
  const col = (t, f) => `<div style="font:${size}px/1.7 ${f};white-space:nowrap">${lines[t].map(l => `<div>${l.replace(/&/g, '&amp;')}</div>`).join('')}</div><br>`;
  await p.setContent(`<body style="margin:30px;background:${bg};color:${fg}">${col('code', 'Consolas')}${col('turkce', '"Segoe UI"')}${col('english', '"Segoe UI"')}`);
  await p.screenshot({ path: `${process.argv[2]}/ocr-${name}-${size}.png` });
  await p.close();
}
writeFileSync(`${process.argv[2]}/ocr.txt`, Object.values(lines).flat().join('\n'));
await b.close();
