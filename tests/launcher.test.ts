// The launcher's answers that need no window: the calculator, conversions, the developer tools,
// text jobs and letter matching. Run with `npm test`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { calc } from '../src/launcher/calc';
import { appAlias } from '../src/launcher/apps';
import { convert, unitSymbols } from '../src/launcher/convert';
import { UNIT_NAMES } from '../src/i18n/launcher/units';
import { devTool, password } from '../src/launcher/devtools';
import { textTask, customTask, replaces, TASKS } from '../src/launcher/textacts';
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
