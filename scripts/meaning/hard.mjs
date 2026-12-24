// The public training sentences the model took wrongly for a command, out of what `cargo test many_people` prints for them: node hard.mjs <its output>
import fs from 'fs';
// what a sentence has to be about for the model to be right after all; the public set has no kind for these
const ABOUT = {
  trash: /çöp|geri dönüş|recycle|trash|\bbin\b/, list_timers: /hatırlat|alarm|remind|zamanlay|timer|kronomet/, todos_read: /yapıl|yapma|görev|iş|liste|task|to do|todo|list|do i/,
  cancel_timer: /hatırlat|alarm|remind|zamanlay|timer/, day_report: /günüm|gündem|bugün|özet|my day|today|agenda|summary/, shutdown: /bilgisayar|\bpc\b|computer|system|sistem/, sleep: /bilgisayar|\bpc\b|computer/,
  battery: /pil|şarj|batter|charge/, screenshot: /ekran|screen/, dark_mode: /mod|tema|mode|theme/, minimize: /pencere|masaüst|window|desktop/, pc_report: /bilgisayar|disk|bellek|computer|ram/,
  volume_up: /ses|volume|loud|sound/, volume_down: /ses|volume|quiet|sound/, note: /not|note|yaz|write/, now_playing: /çalan|çalıyor|şarkı|playing|song/,
  timer: /dakika|saat|saniye|minute|hour|second/, alarm: /alarm|uyandır|wake|hatırlat|remind|haber ver|uyar/, open_app: null, close_app: null, play_music: /müzik|şarkı|çal|music|song|play/, pause: null, next: null, play: null,
};
const out = [];
for (const l of fs.readFileSync(process.argv[2], 'utf8').split('\n')) {
  const m = l.match(/^  chat -> (\w+) [\d.]+: (.+)$/);
  if (!m || !(m[1] in ABOUT)) continue;
  if (m[1] == 'open_app' && /(uygulama|\bapp\b|program|chrome|spotify|youtube|facebook|twitter|instagram|klasör|folder)/.test(m[2])) continue;
  // things it does do
  if (/hesap makines|calculator|snap|outlook|stocks|gündemimi|lyft|grubhub|sepeti ni|uyarılarım|alerts|gücü|the power|power off|do today|fitbit/.test(m[2])) continue;
  if (!ABOUT[m[1]]?.test(m[2])) out.push('chat\t' + m[2]);
}
fs.writeFileSync('hard.tsv', out.join('\n') + '\n'); console.log(out.length);
