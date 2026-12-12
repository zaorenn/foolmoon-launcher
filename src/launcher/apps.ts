import { loose } from '../ui/text';

/**
 * An app's name in English or on disk, read from its Start menu id: Calculator's
 * "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App" gives "calculator", Task Manager's
 * "{1AC14E77-…}\taskmgr.exe" gives "taskmgr". On a Turkish Windows "calc", "notepad" or "cmd" then
 * find Hesap Makinesi, Not Defteri and Komut İstemi, as Start's own search does. Windows' own apps
 * also carry their name in the other language, so "hesap" finds Calculator on an English Windows.
 * The twin of `alias` and `SAME` in apps.rs, which the agent uses.
 */
const NOISE = new Set(['app', 'apps', 'exe', 'lnk', 'url', 'com', 'microsoft', 'windows', 'squirrel', 'www']);

const SAME: [string, string][] = [
  ['hesap makinesi', 'calculator'],
  ['not defteri', 'notepad'],
  ['ayarlar', 'settings'],
  ['gorev yoneticisi', 'task manager'],
  ['dosya gezgini', 'file explorer'],
  ['komut istemi', 'command prompt'],
  ['denetim masasi', 'control panel'],
  ['ekran alintisi araci', 'snipping tool'],
  ['kayit defteri duzenleyicisi', 'registry editor'],
  ['ses kaydedici', 'sound recorder'],
  ['fotograflar', 'photos'],
  ['takvim', 'calendar'],
  ['kamera', 'camera'],
  ['haritalar', 'maps'],
  ['hava durumu', 'weather'],
  ['saat', 'clock'],
];

export function appAlias(id: string, name = '') {
  const words = id
    // a Store app's publisher hash
    .replace(/_[a-z0-9]{13}(?=!|$)/i, '')
    .split(/[\\/!._\s-]+/)
    // WindowsCalculator, and MSEdge after its capitals
    .flatMap(w => w.replace(/([a-z])([A-Z])/g, '$1 $2').replace(/([A-Z]+)([A-Z][a-z])/g, '$1 $2').split(' '))
    .map(w => w.toLowerCase())
    // GUIDs, version numbers and the words every id carries
    .filter(w => w.length > 1 && !/[{}]/.test(w) && !/^\d+$/.test(w) && !(/\d/.test(w) && /^[0-9a-f]+$/.test(w)) && !NOISE.has(w));
  const n = loose(name);
  const other = SAME.find(([tr, en]) => n === tr || n === en);
  if (other) words.push(...(n === other[0] ? other[1] : other[0]).split(' '));
  return [...new Set(words)].join(' ');
}
