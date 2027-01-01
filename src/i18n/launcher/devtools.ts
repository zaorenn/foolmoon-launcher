// The words of src/launcher/devtools.ts, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const S = {
  tr: {
    uuid: 'Yeni UUID', pass: (n: number) => `${n} karakterlik şifre`, fresh: 'her açılışta yenisi', color: 'Renk', base: 'Sayı tabanı', unix: 'Unix zamanı', now: 'Şu an',
    b64: 'Base64', url: 'URL kodlama', json: 'JSON', valid: (n: number) => `geçerli · ${n} öğe`, invalid: 'geçersiz', bad: 'çözülemedi',
    pct: 'Yüzde', of: (a: string, b: string) => `%${a} × ${b}`, share: (a: string, b: string) => `${a} ÷ ${b}`,
    enc: 'kodlandı', dec: 'çözüldü',
    coin: 'Yazı tura', heads: 'Tura', tails: 'Yazı', dice: 'Zar', between: (a: number, b: number) => `${a} ile ${b} arasında`, oneOf: (n: number) => `${n} seçenekten biri`,
    vatIn: 'KDV dahil', vatOut: 'KDV hariç', vat: (r: string, v: string) => `%${r} KDV · ${v}`,
  },
  en: {
    uuid: 'New UUID', pass: (n: number) => `${n}-character password`, fresh: 'a new one every time', color: 'Colour', base: 'Number base', unix: 'Unix time', now: 'Now',
    b64: 'Base64', url: 'URL encoding', json: 'JSON', valid: (n: number) => `valid · ${n} item${n === 1 ? '' : 's'}`, invalid: 'not valid', bad: 'could not decode',
    pct: 'Percent', of: (a: string, b: string) => `${a}% of ${b}`, share: (a: string, b: string) => `${a} as a share of ${b}`,
    enc: 'encoded', dec: 'decoded',
    coin: 'Coin toss', heads: 'Heads', tails: 'Tails', dice: 'Dice', between: (a: number, b: number) => `between ${a} and ${b}`, oneOf: (n: number) => `one of ${n}`,
    vatIn: 'With VAT', vatOut: 'Without VAT', vat: (r: string, v: string) => `${r}% VAT · ${v}`,
  },
};
