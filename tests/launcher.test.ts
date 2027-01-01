// The launcher's answers that need no window: the calculator, conversions, the developer tools,
// text jobs and letter matching. Run with `npm test`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { calc } from '../src/launcher/calc';
import { appAlias } from '../src/launcher/apps';
import { convert, unitSymbols } from '../src/launcher/convert';
import { UNIT_NAMES } from '../src/i18n/launcher/units';
import { devTool, freshDev, password, qrText } from '../src/launcher/devtools';
import { textTask, customTask, replaces, TASKS } from '../src/launcher/textacts';
import { pagesFor } from '../src/launcher/pages';
import { S as PAGES } from '../src/i18n/launcher/pages';
import { PLACES, WIN } from '../src/i18n/launcher/winpages';
import { brief, deviceNames, fold, loose } from '../src/ui/text';

test("an app's English or file name, from its Start menu id", () => {
  assert.equal(appAlias('Microsoft.WindowsCalculator_8wekyb3d8bbwe!App'), 'calculator');
  assert.equal(appAlias('Microsoft.WindowsNotepad_8wekyb3d8bbwe!App'), 'notepad');
  assert.equal(appAlias('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\taskmgr.exe'), 'taskmgr');
  assert.equal(appAlias('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\cmd.exe'), 'cmd');
  assert.equal(appAlias('Microsoft.ScreenSketch_8wekyb3d8bbwe!App'), 'screen sketch');
  assert.equal(appAlias('Microsoft.Office.WINWORD.EXE.15'), 'office winword');
  assert.equal(appAlias('com.squirrel.Discord.Discord'), 'discord');
  assert.equal(appAlias('MSEdge'), 'ms edge');
  // Windows' own apps carry their name in the other language too
  assert.equal(appAlias('Microsoft.WindowsCalculator_8wekyb3d8bbwe!App', 'Calculator'), 'calculator hesap makinesi');
  assert.equal(appAlias('Microsoft.WindowsNotepad_8wekyb3d8bbwe!App', 'Not Defteri'), 'notepad');
  assert.equal(appAlias('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\taskmgr.exe', 'Görev Yöneticisi'), 'taskmgr task manager');
});

test('calculator', () => {
  assert.equal(calc('2^10'), 1024);
  // a date, a phone number or a code is looked for, not worked out
  for (const s of ['2024-01-01', '12-05-2026', '2024-01', '555-123-4567', '0532-123-45-67', '12/05/2026', '1/5/26']) assert.equal(calc(s), null, s);
  assert.equal(calc('10-5'), 5);
  assert.equal(calc('100/5/2'), 10);
  assert.equal(calc('2024 - 1 - 1'), 2022);
  assert.equal(calc('10/4'), 2.5);
  // the sign binds looser than ^
  assert.equal(calc('-2^2'), -4);
  assert.equal(calc('0xff+1'), 256);
  // no float noise
  assert.equal(calc('0.1+0.2'), 0.3);
  // a bare number or a word is not a sum
  assert.equal(calc('5'), null);
  assert.equal(calc('abc'), null);
  assert.equal(calc('(1+2'), null);
});

test('numbers in a sum are read the way each language writes them', () => {
  assert.equal(calc('1,5+1', 'tr'), 2.5);
  assert.equal(calc('1.000+1', 'tr'), 1001);
  assert.equal(calc('1.234,5*2', 'tr'), 2469);
  assert.equal(calc('1,000+1', 'en'), 1001);
  assert.equal(calc('2,500,000/2', 'en'), 1250000);
  assert.equal(calc('1.5+1', 'en'), 2.5);
  // not three digits after the mark: it is the decimal point
  assert.equal(calc('1,5+1', 'en'), 2.5);
  assert.equal(calc('1.25*2', 'tr'), 2.5);
  assert.equal(calc('0.125*8', 'tr'), 1);
  // thousands grouped with spaces, and numbers a space apart that are not one
  assert.equal(calc('1 000 + 1', 'tr'), 1001);
  assert.equal(calc('2 500 000/2', 'en'), 1250000);
  assert.equal(calc('1 000,5*2', 'tr'), 2001);
  assert.equal(calc('4 4+1', 'tr'), null);
  assert.equal(calc('12 34+1', 'tr'), null);
  assert.equal(calc('2 + 3', 'tr'), 5);
  assert.equal(calc('( 1 + 2 ) * 3', 'tr'), 9);
  // a minus sign copied from a calculator or a document
  assert.equal(calc('7−2', 'tr'), 5);
  assert.equal(calc('.5+.5', 'en'), 1);
});

test('a percentage added or taken off is a share of what comes before it', () => {
  assert.equal(calc('150+20%'), 180);
  assert.equal(calc('80-25%'), 60);
  // written before its number, as Turkish writes it
  assert.equal(calc('150 + %18', 'tr'), 177);
  assert.equal(calc('150 * %20', 'tr'), 30);
});

test('a share of a number, said the way each language says it', () => {
  assert.equal(calc('20% of 150', 'en'), 30);
  assert.equal(calc('%20 of 150', 'en'), 30);
  assert.equal(calc("150'nin %20'si", 'tr'), 30);
  assert.equal(calc("80'in %50'si", 'tr'), 40);
  assert.equal(calc("200'ün yüzde 15'i", 'tr'), 30);
  assert.equal(calc("dosyanın %50'si", 'tr'), null);
});

test('functions, constants, factorials and powers of ten', () => {
  assert.equal(calc('sqrt(16)'), 4);
  assert.equal(calc('karekök 16', 'tr'), 4);
  assert.equal(calc('√9'), 3);
  assert.equal(calc('3√9'), 9);
  // a function takes the number right after it
  assert.equal(calc('sqrt16+9'), 13);
  // degrees, as Windows' calculator starts out
  assert.equal(calc('sin(30)'), 0.5);
  assert.equal(calc('cos 60'), 0.5);
  assert.equal(calc('sin 180'), 0);
  assert.equal(calc('tan(45)'), 1);
  assert.equal(calc('sin(90°)'), 1);
  assert.equal(calc('tan 90'), null);
  assert.equal(calc('log 1000'), 3);
  assert.equal(calc('ln(e)'), 1);
  assert.equal(calc('abs(-3)'), 3);
  assert.equal(calc('2π'), 6.28318530717959);
  assert.equal(calc('2(3+1)'), 8);
  assert.equal(calc('5!'), 120);
  assert.equal(calc('3.5!'), null);
  assert.equal(calc('2.5e-3*4', 'en'), 0.01);
  assert.equal(calc('1,5e3+1', 'tr'), 1501);
  assert.equal(calc('3x4'), 12);
  // a word alone, or one that is not a function, is a search and not a sum
  for (const q of ['e', 'pi', '5e', 'e-posta', 'pi-hole', 'log in', 'sin', 'max 3', '!g cats', '5 km in m']) assert.equal(calc(q, 'en'), null, q);
});

test('unit conversions', () => {
  const near = (q: string, want: number, unit: string) => {
    const c = convert(q, 'en');
    assert.ok(c && c.value !== null, q);
    assert.ok(Math.abs(c.value - want) < 1e-6 * Math.max(1, want), `${q} gave ${c.value}`);
    assert.equal(c.unit, unit);
  };
  near('12 km to mi', 7.456454306848007, 'mi');
  near('1 lb kg', 0.45359237, 'kg');
  near('100 cm m', 1, 'm');
  near('5 gb mb', 5000, 'MB');
  const f = convert('72f in c', 'en');
  assert.ok(f && f.value !== null && Math.abs(f.value - 22.22) < 0.01);
  assert.equal(f!.fromUnit, '°F');
});

test('every unit has a name to show under the number, in both languages', () => {
  for (const lang of ['tr', 'en'] as const) {
    const names: Record<string, string> = UNIT_NAMES[lang];
    assert.deepEqual(unitSymbols().filter(u => !names[u]), [], lang);
    assert.deepEqual(Object.keys(names).filter(u => !unitSymbols().includes(u)), [], `${lang} names a unit there is no way to convert to`);
  }
});

test('what is left to luck, and a price with its tax', () => {
  for (const [q, l, is] of [['yazı tura', 'tr', /^(Yazı|Tura)$/], ['YAZI TURA', 'tr', /^(Yazı|Tura)$/], ['flip a coin', 'en', /^(Heads|Tails)$/], ['zar at', 'tr', /^[1-6]$/], ['ZAR AT', 'tr', /^[1-6]$/], ['roll a dice', 'en', /^[1-6]$/],
    ['2d6', 'en', /^[1-6] \+ [1-6] = \d+$/], ['rastgele 5-7', 'tr', /^[5-7]$/], ['5 ile 7 arasında rastgele sayı', 'tr', /^[5-7]$/], ['random number', 'en', /^\d{1,3}$/], ['random 9 9', 'en', /^9$/], ['seç pizza, döner', 'tr', /^(pizza|döner)$/]] as const) {
    freshDev();
    const v = devTool(q, l)?.copy ?? 'nothing';
    assert.match(v, is, q);
    assert.equal(devTool(q, l)!.copy, v, 'the same while it stands there');
  }
  const seen = new Set<string>();
  for (let i = 0; i < 400; i++) { freshDev(); seen.add(devTool('zar', 'tr')!.copy); }
  assert.equal(seen.size, 6);
  for (const q of ['zara', 'random', 'rastgele', 'seç pizza', '0 zar', 'pick', 'kdv']) assert.equal(devTool(q, 'tr'), null, q);
  for (const [q, l, v, s] of [['1000 kdv', 'tr', '1200', '1.200'], ['1.250,50 tl + kdv', 'tr', '1500.6', '1.500,6'], ['1000 kdv 10', 'tr', '1100', '1.100'], ['1000 %10 kdv', 'tr', '1100', '1.100'], ['1200 kdv dahil', 'tr', '1000', '1.000'],
    ['1200 KDV DAHİL', 'tr', '1000', '1.000'], ['1100 kdv dahil %10', 'tr', '1000', '1.000'], ['100 vat 21', 'en', '121', '121']] as const) assert.deepEqual([devTool(q, l)?.copy, devTool(q, l)?.right], [v, s], q);
  assert.equal(devTool('100 vat', 'en'), null);
});

test('uuid and passwords', () => {
  const u = devTool('uuid', 'en');
  assert.match(u!.copy, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  for (const n of [8, 24, 64]) assert.equal([...password(n)].length, n);
  assert.notEqual(password(24), password(24));
});

test('colours', () => {
  assert.equal(devTool('#e5383b', 'en')!.copy, 'rgb(229, 56, 59)');
  assert.equal(devTool('rgb(229,56,59)', 'en')!.copy, '#e5383b');
  assert.match(devTool('#e5383b', 'en')!.l2, /hsl\(359, 77%, 56%\)/);
});

test('unix times', () => {
  const now = Date.UTC(2026, 11, 8, 12, 0, 0);
  assert.equal(devTool('epoch', 'en', now)!.copy, String(now / 1000));
  assert.equal(devTool('1733600000', 'en', now)!.copy, '2024-12-07T19:33:20.000Z');
});

test('base64, url and json', () => {
  assert.equal(devTool('b64 hello', 'en')!.copy, 'aGVsbG8=');
  assert.equal(devTool('b64d aGVsbG8=', 'en')!.copy, 'hello');
  // a long pasted text, and one that is not plain ASCII
  const long = 'çğış '.repeat(60_000) + 'son';
  assert.equal(devTool('b64d ' + devTool('b64 ' + long, 'en')!.copy, 'en')!.copy, long);
  assert.equal(devTool('b64 çay', 'tr')!.copy, 'w6dheQ==');
  assert.equal(devTool('url a b&c', 'en')!.copy, 'a%20b%26c');
  assert.equal(devTool('urld a%20b', 'en')!.copy, 'a b');
  const j = devTool('{"a":1}', 'en')!;
  assert.equal(j.copy, '{\n  "a": 1\n}');
  assert.equal(j.l2, 'valid · 1 item');
});

test('percentages in words, both languages', () => {
  assert.equal(devTool('20% of 150', 'en')!.copy, '30');
  assert.equal(devTool("150'nin %20'si", 'tr')!.copy, '30');
  assert.equal(devTool('30 is what percent of 120', 'en')!.copy, '25');
  assert.equal(devTool("30, 120'nin yüzde kaçı", 'tr')!.copy, '25');
});

test('text jobs', () => {
  assert.deepEqual(textTask('düzelt'), { tasks: ['fix'], text: '' });
  assert.deepEqual(textTask('Düzelt bu cümle'), { tasks: ['fix'], text: 'bu cümle' });
  assert.deepEqual(textTask('tr good morning'), { tasks: ['tr'], text: 'good morning' });
  assert.deepEqual(textTask('çevir'), { tasks: ['tr', 'en'], text: '' });
  assert.deepEqual(textTask('ai'), { tasks: TASKS, text: '' });
  // a reply to the selected message is written, not put over it
  assert.deepEqual(textTask('yanıtla'), { tasks: ['reply'], text: '' });
  assert.deepEqual(textTask('reply see you at 5?'), { tasks: ['reply'], text: 'see you at 5?' });
  assert.equal(replaces('reply'), false);
  assert.equal(replaces('fix'), true);
  // typing "en" to find an app is not a translation
  assert.equal(textTask('en'), null);
  assert.equal(textTask('endnote'), null);
});

test('your own commands', () => {
  const cmds = [{ id: 'a', key: 'Mail', name: 'E-posta', prompt: 'Write a short email.' }, { id: 'b', key: 'sql', name: '', prompt: '  ' }];
  assert.deepEqual(customTask('mail toplantı ertelendi', cmds), { cmd: cmds[0], text: 'toplantı ertelendi' });
  assert.deepEqual(customTask('MAIL', cmds), { cmd: cmds[0], text: '' });
  // a command with no prompt does nothing
  assert.equal(customTask('sql select', cmds), null);
  assert.equal(customTask('mailbox', cmds), null);
});

test('I, İ, ı and i are one letter', () => {
  assert.equal(fold('İSTANBUL'), fold('istanbul'));
  assert.equal(fold('Işık'), 'işik');
  assert.equal(loose('Çağrı'), 'cagri');
});

test('a microphone is called what tells it apart', () => {
  assert.deepEqual(deviceNames(['Headset Microphone (CORSAIR HS80 (USB) Headset)', 'Microphone (NVIDIA Broadcast)', 'Yeti']), ['CORSAIR HS80 (USB) Headset', 'NVIDIA Broadcast', 'Yeti']);
  // two inputs of one card keep their whole names, and so does one whose brackets say nothing
  assert.deepEqual(deviceNames(['Line In (Realtek)', 'Microphone (Realtek)', 'Camera (2)']), ['Line In (Realtek)', 'Microphone (Realtek)', 'Camera (2)']);
  assert.equal(brief('0123456789', 6), '01234…');
});

test('days are worked out the way people ask for them', () => {
  // (the PC's own zone: noon on Friday 1 January 2027)
  const now = new Date(2027, 0, 1, 12).getTime(), tr = (q: string) => devTool(q, 'tr', now), en = (q: string) => devTool(q, 'en', now);
  for (const [q, v] of [['29 ekime kaç gün', '301'], ['kalan gün 29 ekim', '301'], ['29 ekime kalan gün', '301'], ["29 Ekim'e kaç gün kaldı", '301'], ['yılbaşına kaç gün', '0'], ['cumaya kaç gün', '7'], ['15 ağustosa kaç gün', '226'], ['5 aralığa kaç gün', '338'], ['1.1.2026 beri kaç gün', '365'],
    ['1 marttan 5 hazirana kaç gün', '96'], ['1 mart ile 5 haziran arası', '96'], ['100 gün sonra', '11 Nisan 2027'], ['2 hafta önce', '18 Aralık 2026'], ['yarın + 1 ay', '2 Şubat 2027'], ['31.01.2027 + 1 ay', '28 Şubat 2027'], ['15.03.1995 yaş', '31'], ['1 Ocak 1990 kaç yaşında', '37'], ['3 saat sonra', '15:00'], ['29 ekim hangi gün', '29 Ekim 2027']]) assert.equal(tr(q)?.copy, v, q);
  for (const [q, v] of [['days until christmas', '358'], ['how many days until friday', '7'], ['days since july 4', '181'], ['days between 1/2/2027 and 2/1/2027', '30'], ['today + 6 weeks', 'February 12, 2027'], ['2028-02-29 + 1 year', 'February 28, 2029'], ['1 year ago', 'January 1, 2026'], ['days until 29 february', '424'], ['from december 30 to january 2', '3'], ['age march 15 1995', '31']]) assert.equal(en(q)?.copy, v, q);
  // what is no day stays a search
  for (const q of ['mart', 'cuma', '29 ekim', '31.02.2027 + 1 gün', 'rapor 5 mart', '1 elma kaç gün', 'bugün', 'may', 'day to day', 'ay + 3 gün']) assert.equal(tr(q) ?? en(q), null, q);
});
test('another base, heights, two units at once, a city by itself and big numbers in words', () => {
  assert.deepEqual(['0xff', '255 in hex', '0b1010', '10 binary'].map(q => devTool(q, 'en')?.copy), ['255', '0xFF', '10', '2']);
  const v = (q: string, l: 'tr' | 'en') => { const c = convert(q, l); return c && c.value !== null ? `${Number(c.value.toPrecision(6))} ${c.unit}` : c?.unit ?? null; };
  assert.deepEqual([v('5\'11"', 'en'), v('6ft 2in in m', 'en'), v('2 saat 30 dakika kaç dakika', 'tr'), v('2h 30m in minutes', 'en'), v('5 km 3 kg in m', 'en')], ['180.34 cm', '1.8796 m', '150 min', '150 min', null]);
  assert.equal(convert('new yorkta saat kaç', 'tr')?.from, 'New York');
  assert.equal(convert('3pm in london', 'en')?.to, Intl.DateTimeFormat().resolvedOptions().timeZone);
  assert.equal(convert('5 roma', 'tr'), null);
  assert.deepEqual([calc('%18 250'), calc('18% 250', 'en'), calc('3 bin * 2'), calc('12 milyon / 2 milyon'), calc('2 million / 4', 'en'), calc('3 bin + 1', 'en')], [45, 45, 6000, 6, 500000, null]);
});
test('a pasted page of numbers does not hold the window', () => {
  const t = performance.now();
  for (const s of ['9'.repeat(80_000), '1 '.repeat(20_000)]) for (const l of ['tr', 'en'] as const) assert.deepEqual([calc(s, l), convert(s, l), devTool(s, l)], [null, null, null]);
  assert.ok(performance.now() - t < 1500);
});
test('FoolMoon\'s own settings are found by a page\'s name and by what is looked for there', async () => {
  const ids = (q: string, l: 'tr' | 'en' = 'tr') => pagesFor(q, l).ours.map(p => p.id);
  assert.deepEqual([ids('başarım')[0], ids('BAŞARIM')[0], ids('rozet')[0], ids('gren')[0], ids('tema')[0], ids('achievements', 'en')[0], ids('notch ayarları')[0], ids('ayarlar'), ids('settings', 'en')], ['trophies', 'trophies', 'trophies', 'look', 'market', 'trophies', 'notch', ['general'], ['general']]);
  for (const q of ['', 'ab', 'excel', 'rapor tema']) assert.deepEqual(ids(q), [], q);
  // Windows' own, as its Start menu finds them
  const win = (q: string, l: 'tr' | 'en' = 'tr') => pagesFor(q, l).windows.map(p => p.id);
  for (const [q, id] of [['bluetooth', 'bluetooth'], ['parlaklık', 'display'], ['PARLAKLIK', 'display'], ['pil', 'powersleep'], ['yazıcı', 'printers'], ['duvar kağıdı', 'personalization-background'], ['güncelleme', 'windowsupdate'], ['wifi', 'network-wifi'], ['wi-fi', 'network-wifi'], ['program kaldır', 'appsfeatures'], ['ekran ayarları', 'display'], ['koyu mod', 'personalization-colors'], ['bitlocker', 'deviceencryption']]) assert.equal(win(q)[0], id, q);
  for (const [q, id] of [['brightness', 'display'], ['dark mode', 'personalization-colors'], ['uninstall', 'appsfeatures'], ['default browser', 'defaultapps'], ['windows update', 'windowsupdate']]) assert.equal(win(q, 'en')[0], id, q);
  for (const q of ['excel', 'chrome', 'rapor', 'windows']) assert.deepEqual(win(q), [], q);
  assert.equal(new Set(WIN.map(w => w[0])).size, WIN.length);
  // and its places: what each opens stands in system.rs
  const at = (q: string, l: 'tr' | 'en' = 'tr') => pagesFor(q, l).places[0]?.id;
  assert.deepEqual([at('aygit yoneticisi'), at('ÇÖP KUTUSU'), at('cop kutusu'), at('indirilenler'), at('bu bilgisayar'), at('recycle bin', 'en'), at('downloads', 'en'), at('rapor')], ['devices', 'trash', 'trash', 'downloads', 'pc', 'trash', 'downloads', undefined]);
  const rs = readFileSync('src-tauri/src/system.rs', 'utf8');
  for (const [id] of PLACES) assert.ok(rs.includes(`"${id}" => "`), id);
  // the same pages under the same names as in Settings
  (globalThis as Record<string, unknown>).__APP_VERSION__ = '1.0.0';
  const { T: SETTINGS } = await import('../src/i18n/settings/main');
  for (const l of ['tr', 'en'] as const) for (const [id, name] of Object.entries(PAGES[l].page)) if (id !== 'general') assert.equal(name, (SETTINGS[l] as Record<string, unknown>)[id], id);
});

test('what is typed with Caps Lock on, or with a capital first, is understood like the small letters', () => {
  const all = (q: string) => JSON.stringify([calc(q), convert(q, 'tr')?.to, convert(q, 'tr')?.kind, devTool(q, 'tr', 1.8e12)?.l1, textTask(q)?.tasks]);
  for (const q of ["250'nin %18'i", '2 milyon / 12', '100 dolar kaç lira', 'şifre 20', 'parola oluştur', 'generate a password 24', 'ingilizce merhaba', 'resmi yaz', 'açıkla', 'özetle', 'uuid', '1010 ikilik', '5 mil kaç km', '3 iş günü sonra', 'ai', 'seçili']) {
    assert.equal(all(q.toLocaleUpperCase('tr')), all(q), q);
    assert.equal(all(q[0].toLocaleUpperCase('tr') + q.slice(1)), all(q), q);
  }
  // the text itself stays as it was written
  assert.equal(textTask('İNGİLİZCE Merhaba Işıl')?.text, 'Merhaba Işıl');
  assert.equal(devTool('BASE64 ABC', 'en')?.right, 'QUJD');
});

test('a QR code of what is typed', () => {
  assert.equal(qrText('qr google.com'), 'https://google.com');
  assert.equal(qrText('QR KOD Merhaba İzmir'), 'Merhaba İzmir');
  assert.equal(qrText('karekod http://a.example/b'), 'http://a.example/b');
  for (const q of ['qr', 'qr kodunu oku', 'qr kodu aç', 'QR code open', 'qr kod nedir', 'qrcode']) assert.equal(qrText(q), null, q);
});
