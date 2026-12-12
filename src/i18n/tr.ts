// Turkish endings put on a name or a number follow how it is said, not how it is spelled:
// "Codex’e" but "Claude Code’a", "Gemini’ye", "%1’i" but "%0,6’sı".

const VOWELS = 'aeıioöuü';
const BACK = 'aıou';

/** How a few names are said, where their spelling would mislead. */
const SAID: Record<string, string> = { 'claude code': 'kod', 'gemini cli': 'ay', codex: 'kodeks', moonagent: 'ecent' };

const ONES = ['', 'bir', 'iki', 'üç', 'dört', 'beş', 'altı', 'yedi', 'sekiz', 'dokuz'];
const TENS = ['', 'on', 'yirmi', 'otuz', 'kırk', 'elli', 'altmış', 'yetmiş', 'seksen', 'doksan'];

/** The last word of a whole number said aloud: 40 → "kırk", 2000 → "bin". */
function lastWordOf(digits: string) {
  const d = digits.replace(/^0+/, '');
  if (!d) return 'sıfır';
  const at = (i: number) => Number(d[d.length - 1 - i] ?? 0);
  if (at(0)) return ONES[at(0)];
  if (at(1)) return TENS[at(1)];
  if (at(2)) return 'yüz';
  const n = d.length;
  return n <= 6 || /[1-9]/.test(d.slice(-6, -3)) ? 'bin' : n <= 9 || /[1-9]/.test(d.slice(-9, -6)) ? 'milyon' : 'milyar';
}

/** The last word heard when `text` is said: a number's last spoken word, a known name's reading. */
function heard(text: string) {
  // the names are English, so looked up in English letters; anything else read as Turkish (Işık)
  const said = SAID[text.trim().toLowerCase()];
  if (said) return said;
  const t = text.trim().toLocaleLowerCase('tr');
  // a number at the end: 0,6 is "sıfır virgül altı", 12.5 "on iki nokta beş"
  const num = /(\d+)(?:[.,](\d+))?\s*%?$/.exec(t);
  if (num) return lastWordOf(num[2] ?? num[1]);
  return t;
}

const lastVowel = (w: string) => [...w].reverse().find(c => VOWELS.includes(c)) ?? 'e';
const endsInVowel = (w: string) => VOWELS.includes(w.slice(-1));

/** "Codex" → "Codex’e", "Gemini" → "Gemini’ye", "Ay" → "Ay’a": to someone or something. */
export function dative(text: string) {
  const w = heard(text), v = lastVowel(w);
  return `${text}’${endsInVowel(w) ? 'y' : ''}${BACK.includes(v) ? 'a' : 'e'}`;
}

/** "0,6" → "0,6’sı", "1" → "1’i", "40" → "40’ı": its share, its part. */
export function possessive(text: string) {
  const w = heard(text), v = lastVowel(w);
  const h = 'aı'.includes(v) ? 'ı' : 'ei'.includes(v) ? 'i' : 'ou'.includes(v) ? 'u' : 'ü';
  return `${text}’${endsInVowel(w) ? 's' : ''}${h}`;
}
