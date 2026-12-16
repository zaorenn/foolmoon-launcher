// The launcher's search: what a name is found by, in which order, and which letters are marked.
// Run with `npm test`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { aka, guess, hits, keyed, learnable, match, score, settle } from '../src/launcher/rank';
import { loose } from '../src/ui/text';

/** The names found for what is typed, best first, as the launcher ranks them. */
function found(names: string[], typed: string): string[] {
  const q = loose(typed.trim());
  const list = names.flatMap(name => {
    const k = keyed(name);
    const m = match(k, q);
    const g = m ?? guess(k, q);
    return g ? [{ name, s: g.s, sure: !!m }] : [];
  });
  return settle(list).map(x => x.name);
}
const marked = (name: string, typed: string) => hits(name, loose(typed.trim())).map(([s, e]) => name.slice(s, e));

const APPS = ['Visual Studio Code', 'Visual Studio 2022', 'Spotify', 'Discord', 'Google Chrome', 'PowerPoint', 'Windows PowerShell', 'Word', 'WordPad', 'Epson Scan', 'Steam', 'Core Temp', 'Adobe Photoshop 2026', 'Hesap Makinesi', 'Ayarlar', 'Çizim', 'İnternet Seçenekleri', 'MSEdge', 'OneNote', 'qBittorrent', 'Notepad++'];

test('the whole name, then its start, then a word of it', () => {
  assert.deepEqual(found(APPS, 'word'), ['Word', 'WordPad']);
  assert.equal(found(APPS, 'visual')[0].startsWith('Visual Studio'), true);
  assert.equal(found(['Barcode Studio', 'Visual Studio Code', 'Code Writer'], 'code')[0], 'Code Writer');
  assert.deepEqual(found(['Barcode Studio', 'Visual Studio Code', 'Code Writer'], 'code'), ['Code Writer', 'Visual Studio Code', 'Barcode Studio']);
});

test('one letter keeps the order of the list', () => {
  assert.deepEqual(found(['Spotify', 'Steam', 'Scan'], 's'), ['Spotify', 'Steam', 'Scan']);
});

test('words in order, out of order, and initials', () => {
  assert.equal(found(APPS, 'vs code')[0], 'Visual Studio Code');
  assert.equal(found(APPS, 'studio code')[0], 'Visual Studio Code');
  assert.equal(found(APPS, 'code studio')[0], 'Visual Studio Code');
  assert.equal(found(APPS, 'vsc')[0], 'Visual Studio Code');
  assert.equal(found(APPS, 'ps')[0].includes('Power') || found(APPS, 'ps')[0] === 'Epson Scan', true);
});

test('capitals inside a word start a word too', () => {
  assert.equal(found(APPS, 'point')[0], 'PowerPoint');
  assert.equal(found(APPS, 'pp')[0], 'PowerPoint');
  assert.equal(found(APPS, 'edge')[0], 'MSEdge');
  assert.equal(found(APPS, 'note')[0], 'Notepad++');
  assert.ok(found(APPS, 'note').includes('OneNote'));
  assert.deepEqual(keyed('MSEdge').ws.map(x => x.w), ['msedge', 'edge']);
});

test('slips of the fingers: swapped, missing, doubled and wrong letters', () => {
  for (const [typed, app] of [
    ['dsicord', 'Discord'], ['dicsord', 'Discord'], ['disocrd', 'Discord'], ['diiscord', 'Discord'], ['discrod', 'Discord'], ['idscord', 'Discord'], ['dsic', 'Discord'],
    ['spotfy', 'Spotify'], ['sptoify', 'Spotify'], ['spottify', 'Spotify'], ['spotifi', 'Spotify'], ['psotify', 'Spotify'],
    ['chrme', 'Google Chrome'], ['chorme', 'Google Chrome'], ['chrone', 'Google Chrome'], ['gogle chrme', 'Google Chrome'],
    ['phtoshp', 'Adobe Photoshop 2026'], ['photohsop', 'Adobe Photoshop 2026'], ['stem', 'Steam'], ['setam', 'Steam'],
    ['visul studio 2022', 'Visual Studio 2022'],
    ['hespa', 'Hesap Makinesi'], ['aayrlar', 'Ayarlar'],
  ]) assert.equal(found(APPS, typed)[0], app, `${typed} -> ${found(APPS, typed)}`);
});

test('a guess shows only when nothing was found as typed', () => {
  // "core" is one letter from "code"
  assert.deepEqual(found(['Core Temp', 'Visual Studio Code'], 'code'), ['Visual Studio Code']);
  assert.deepEqual(found(['Core Temp'], 'code'), ['Core Temp']);
});

test('three letters or fewer are never guessed from, and far-off words are not found', () => {
  assert.deepEqual(found(['Google Chrome', 'Calculator', 'Spotify'], 'crm'), []);
  assert.deepEqual(found(APPS, 'xqzt'), []);
  assert.deepEqual(found(APPS, 'banana'), []);
  assert.deepEqual(found(APPS, 'spreadsheet'), []);
  assert.deepEqual(found(APPS, 'kahve'), []);
});

test('Turkish letters are found with and without their marks', () => {
  for (const typed of ['çiz', 'ciz', 'ÇİZ', 'CIZ']) assert.equal(found(APPS, typed)[0], 'Çizim', typed);
  for (const typed of ['internet', 'İNTERNET', 'ınternet', 'secenek', 'seçenek']) assert.equal(found(APPS, typed)[0], 'İnternet Seçenekleri', typed);
});

test('the letters marked are the ones that matched', () => {
  assert.deepEqual(marked('Visual Studio Code', 'vs code'), ['V', 'S', 'Code']);
  assert.deepEqual(marked('Spotify', 'spotfy'), ['Spot', 'fy']);
  assert.deepEqual(marked('PowerPoint', 'pp'), ['P', 'P']);
  assert.deepEqual(marked('PowerPoint', 'point'), ['Point']);
  assert.deepEqual(marked('İnternet Seçenekleri', 'sece'), ['Seçe']);
  assert.deepEqual(marked('Discord', 'dsicord'), ['Discord']);
  assert.deepEqual(marked('Visual Studio Code', 'code vis'), ['Vis', 'Code']);
  // İ folds to one letter and an emoji is two units long; the ranges stay on the name's own letters
  assert.deepEqual(marked('ISIĞI Aç', 'ac'), ['Aç']);
  assert.deepEqual(marked('🎵 Müzik', 'muz'), ['Müz']);
  assert.deepEqual(marked('Spotify', ''), []);
});

test('another name counts only when each word typed starts one of its words', () => {
  const calc = keyed('calculator');
  assert.ok(aka(calc, 'calc') > 3);
  assert.equal(aka(calc, 'ulator'), 0);
  assert.equal(aka(calc, 'ca'), 0);
  assert.ok(aka(keyed('task manager taskmgr'), 'task man') > 3);
});

test('what is learned from: things that come back, never one-off rows or the dangerous ones', () => {
  for (const k of ['aspotify', 'a{1AC14E77}\\taskmgr.exe', 's123', 'lgoogle', 'w-left-half', 'c-clip', 'sys-lock', 'fC:\\Users\\me\\a.pdf', 'f\\\\nas\\film.mkv']) assert.equal(learnable(k), true, k);
  for (const k of ['t12', 'timer-new', 'todo-new', 'note-new', 'tx-fix', 'txc-1', 'focus', 'f-more', 'fb-google', 'fb-agent', 'fb-snips', 'e🔥', 'e-more', 'url', 'vol-set', 'help-q', 'sys-shutdown', 'sys-restart', 'sys-sign-out', 'sys-empty-trash']) assert.equal(learnable(k), false, k);
});

test('a thousand apps are ranked well inside one frame', () => {
  const words = ['Studio', 'Code', 'Manager', 'Player', 'Photo', 'Video', 'Office', 'Visual', 'Power', 'Cloud', 'Music', 'Note', 'Game', 'Server', 'Client', 'Tool'];
  const names = Array.from({ length: 1000 }, (_, i) => `${words[i % 16]} ${words[(i * 7) % 16]} ${words[(i * 3 + 5) % 16]} ${i}`);
  names.forEach(keyed);
  const typed = ['s', 'st', 'stu', 'stud', 'studi', 'stduio', 'visual code', 'pwoer', 'musci', 'zzzzzz'];
  const t = performance.now();
  for (let r = 0; r < 5; r++) for (const q of typed) found(names, q);
  const each = (performance.now() - t) / (5 * typed.length);
  // a frame at 180 Hz is 5.5 ms; a slow CI machine gets some room
  assert.ok(each < 12, `${each.toFixed(2)} ms for a keystroke`);
  assert.ok(score('Spotify', 'spot') > 4);
});
