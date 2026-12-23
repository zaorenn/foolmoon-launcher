// What a message asks for, read on this PC in an instant: a one-time code to copy, a link to open,
// and two or three short answers that fit it. No model is asked and nothing leaves the PC.

/** Words that say "this message carries a code", Turkish and English. */
const CODE_WORD = /(kod|şifre|sifre|parola|doğrula|dogrula|onay|code|passcode|password|otp|pin|verif|token|2fa)/i;
/** Digits that are not a code: money, a time, a date, a phone number's part. */
const NOT_CODE = /^(?:19|20)\d\d$/;

/** The one-time code in a message, ready to copy ("Kodunuz 482 913" is 482913), or nothing. */
export function codeIn(text: string): string | null {
  if (!CODE_WORD.test(text)) return null;
  const found: { v: string; near: number }[] = [];
  const at = [...text.matchAll(new RegExp(CODE_WORD.source, 'gi'))].map(m => m.index ?? 0);
  for (const m of text.matchAll(/(?<![\d.,:/+-])(?:[A-Z]{1,3}-)?(\d{3}[ -]\d{3}|\d{4,8})(?![\d:/]|[.,]\d|\s?(?:TL|₺|\$|€|USD|EUR|GB|MB|dk|min|saniye|sec)\b)/g)) {
    const v = m[1].replace(/[ -]/g, '');
    if (NOT_CODE.test(v)) continue;
    const i = m.index ?? 0;
    found.push({ v, near: Math.min(...at.map(a => Math.abs(a - i))) });
  }
  found.sort((a, b) => a.near - b.near);
  return found[0]?.v ?? null;
}

/** The first web address in a message. */
export function linkIn(text: string): string | null {
  const m = text.match(/https?:\/\/[^\s<>"']+/i);
  return m ? m[0].replace(/[).,;:!?\]]+$/, '') : null;
}

/**
 * Short answers that fit a message, at most three, in the language it was written in (Turkish when
 * it reads as Turkish, else the interface's). Empty when nothing fits better than typing.
 */
export function quick(text: string, L: 'tr' | 'en'): string[] {
  // small letters as both languages write them: a Turkish I is ı, an English one i
  const t = text.trim().toLowerCase(), both = [t, text.trim().toLocaleLowerCase('tr-TR')];
  if (!t || t.length > 400 || codeIn(text)) return [];
  const has = (re: RegExp) => both.some(x => re.test(x));
  const tr = L === 'tr' ? !/\b(the|you|are|what|when|how|please|thanks)\b/.test(t) : /[ğışçöü]|\b(mi|mı|mu|mü|misin|mısın|ne|nerede|nasıl|selam|merhaba|tamam|teşekkürler|geliyor|var|yok)\b/.test(t);
  const say = (a: string[], b: string[]) => (tr ? a : b);
  if (has(/\b(neredesin|nerdesin|nerede kaldın|where are you|on your way)\b/)) return say(['Yoldayım', '10 dakikaya oradayım', 'Biraz gecikeceğim'], ['On my way', 'There in 10 minutes', 'Running a bit late']);
  if (has(/(teşekkür|sağ ?ol|eyvallah|\bthank|\bthx\b)/)) return say(['Rica ederim', 'Ne demek 🙂'], ['You’re welcome', 'Anytime 🙂']);
  if (has(/(günaydın|good morning)/)) return say(['Günaydın ☀️'], ['Good morning ☀️']);
  if (has(/(iyi geceler|good night)/)) return say(['İyi geceler 🌙'], ['Good night 🌙']);
  if (has(/(doğum günün|iyi ki doğdun|kutlu olsun|happy birthday|congrat|tebrik)/)) return say(['Çok teşekkür ederim! 🎉'], ['Thank you so much! 🎉']);
  if (has(/(nasılsın|naber|ne haber|how are you|what’?'?s up)/)) return say(['İyiyim, sen?', 'İyi, senden naber?'], ['Good, you?', 'All good! You?']);
  if (has(/(müsait|uygun mu|arayabilir|konuşabilir|free to|available|can i call|can we talk)/)) return say(['Müsaitim', 'Birazdan ararım', 'Şu an müsait değilim'], ['I’m free', 'I’ll call you shortly', 'Not right now']);
  if (has(/(mı|mi|mu|mü)(sın|sin|sun|sün|yız|yiz|dır|dir)?\s*\?*$/) || (has(/\?\s*$/) && has(/\b(mı|mi|mu|mü|misin|mısın|musun|müsün|is|are|do|does|did|can|will|shall|have|has|would|could)\b/))) return say(['Evet', 'Hayır', 'Birazdan yazarım'], ['Yes', 'No', 'I’ll write in a bit']);
  if (has(/\?\s*$/)) return say(['Birazdan yazarım'], ['I’ll write in a bit']);
  if (has(/^(selam|merhaba|slm|hey|hi|hello)\b/)) return say(['Selam!'], ['Hey!']);
  return say(['Tamam', '👍'], ['OK', '👍']);
}

/** Whether a button hangs up or refuses: it is the red one of a call. */
export const refuses = (label: string) => /(reddet|kapat|bitir|decline|hang|reject|end|dismiss|ignore|yok say)/i.test(label);

/** Times a notification can come back at: in ten minutes, in an hour, this evening while that is still ahead, the next morning. */
export function laters(now: Date): { id: 'ten' | 'hour' | 'evening' | 'morning'; at: number }[] {
  const t = now.getTime(), at = (day: number, h: number) => new Date(now.getFullYear(), now.getMonth(), now.getDate() + day, h).getTime();
  return [
    { id: 'ten', at: t + 600_000 }, { id: 'hour', at: t + 3_600_000 },
    ...(at(0, 20) - t > 5_400_000 && now.getHours() >= 5 ? [{ id: 'evening' as const, at: at(0, 20) }] : []),
    // after midnight the morning is still today's
    { id: 'morning', at: at(now.getHours() < 5 ? 0 : 1, 9) },
  ];
}
