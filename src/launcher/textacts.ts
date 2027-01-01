// "düzelt", "kısalt", "tr hello there": jobs the model does on a piece of text, either the text
// typed after the word or, with nothing after it, the text selected in the app that was in front.

import type { AiCmd } from '../ui/look';
import { fold, uncap } from '../ui/text';

export type TextTask = 'fix' | 'short' | 'formal' | 'tr' | 'en' | 'sum' | 'explain' | 'reply';
export const TASKS: TextTask[] = ['fix', 'short', 'formal', 'tr', 'en', 'reply', 'sum', 'explain'];

/** Jobs that give text back in place of the selection; the others tell something about it, or (a reply) go elsewhere. */
export const replaces = (t: TextTask) => t !== 'sum' && t !== 'explain' && t !== 'reply';

const WORDS: [RegExp, TextTask[]][] = [
  [/^(?:düzelt|duzelt|fix|imla|grammar)$/i, ['fix']],
  [/^(?:kısalt|kisalt|shorten)$/i, ['short']],
  [/^(?:resmi|resmileştir|resmilestir|profesyonel|formal|professional)$/i, ['formal']],
  [/^(?:türkçe|turkce|türkçeye|turkceye|turkish)$/i, ['tr']],
  [/^(?:ingilizce|ingilizceye|english)$/i, ['en']],
  [/^(?:çevir|cevir|translate)$/i, ['tr', 'en']],
  [/^(?:özetle|ozetle|özet|ozet|summari[sz]e|summary|tldr)$/i, ['sum']],
  [/^(?:açıkla|acikla|explain)$/i, ['explain']],
  [/^(?:yanıtla|yanitla|cevapla|cevap|reply|respond)$/i, ['reply']],
];

/**
 * The jobs a query asks for and the text they work on ('' = the selection), or null.
 * "ai", "yz" or "seçili" alone offers every job on the selection; "tr …" and "en …" need text
 * after them, so typing "en" to find an app doesn't bring up a translation.
 */
export function textTask(raw: string): { tasks: TextTask[]; text: string } | null {
  const s = raw.trim();
  if (/^(?:ai|yz|seçili|secili|seçim|secim|selection)$/i.test(uncap(s))) return { tasks: TASKS, text: '' };
  const m = /^(\S+)(?:\s+([\s\S]+))?$/.exec(s);
  if (!m) return null;
  // (the word by itself: in "AÇIKLA Bu ne demek" only it is in capitals)
  const word = uncap(m[1]), text = (m[2] ?? '').trim();
  if (text && /^(?:tr)$/i.test(word)) return { tasks: ['tr'], text };
  if (text && /^(?:en)$/i.test(word)) return { tasks: ['en'], text };
  const hit = WORDS.find(([re]) => re.test(word));
  return hit ? { tasks: hit[1], text } : null;
}

/** One of the user's own commands whose word starts the query, and the text after it. */
export function customTask(raw: string, cmds: AiCmd[]): { cmd: AiCmd; text: string } | null {
  const m = /^(\S+)(?:\s+([\s\S]+))?$/.exec(raw.trim());
  if (!m) return null;
  const cmd = cmds.find(c => c.key.trim() && c.prompt.trim() && fold(c.key.trim()) === fold(m[1]));
  return cmd ? { cmd, text: (m[2] ?? '').trim() } : null;
}
