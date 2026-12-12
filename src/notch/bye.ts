// A spoken goodbye ends conversation mode after its answer. Only something that is nothing but a
// goodbye counts: "teşekkürler, yarın hava nasıl?" carries the conversation on.

const LEAD = '(?:tamam|peki|ok|okay|oh|evet|yes)';
const BYE = [
  'bu kadar', 'şimdilik bu kadar', 'teşekkürler', 'çok teşekkürler', 'teşekkür ederim', 'çok teşekkür ederim',
  'sağ ?ol', 'sağ ?olun', 'eyvallah', 'görüşürüz', 'hoşça kal', 'iyi geceler', 'bitti', 'kapat', 'sus', 'yeter',
  'thats all', 'thats it', 'thats enough', 'thanks', 'thanks a lot', 'thank you', 'thank you very much',
  'bye', 'bye bye', 'goodbye', 'good night', 'see you', 'stop', 'never ?mind',
].join('|');
const ONLY = new RegExp(`^(?:${LEAD} )*(?:${BYE})(?: (?:${BYE}|${LEAD}))*$`);

/** What speech recognition wrote, in lower case without punctuation: "Tamam, bu kadar." → "tamam bu kadar". */
const plain = (said: string) =>
  said.replace(/İ/g, 'i').toLowerCase().replace(/['’]/g, '').replace(/[^\p{L}\p{N}]+/gu, ' ').trim();

export const isGoodbye = (said: string) => ONLY.test(plain(said));
