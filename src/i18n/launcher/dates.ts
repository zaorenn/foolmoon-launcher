// The words of src/launcher/dates.ts, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const S = {
  tr: { day: 'Gün hesabı',
    days: (n: number) => `${n.toLocaleString('tr-TR')} gün`, parts: (w: number, d: number) => (w ? `${w.toLocaleString('tr-TR')} hafta${d ? ` ${d} gün` : ''}` : 'bir haftadan az'),
    away: (n: number) => (n === 0 ? 'bugün' : n === 1 ? 'yarın' : n === -1 ? 'dün' : n > 0 ? `${n.toLocaleString('tr-TR')} gün sonra` : `${(-n).toLocaleString('tr-TR')} gün önce`),
    between: 'İki gün arası', since: (w: string) => `${w} gününden beri`, until: (w: string) => `${w} gününe`, years: (n: number) => `${n} yaşında`, birthday: (n: number) => (n > 364 ? 'doğum günü bugün' : `doğum gününe ${n} gün`),
  },
  en: { day: 'Counting days',
    days: (n: number) => `${n.toLocaleString('en-US')} ${n === 1 ? 'day' : 'days'}`, parts: (w: number, d: number) => (w ? `${w.toLocaleString('en-US')} ${w === 1 ? 'week' : 'weeks'}${d ? ` ${d} ${d === 1 ? 'day' : 'days'}` : ''}` : 'less than a week'),
    away: (n: number) => (n === 0 ? 'today' : n === 1 ? 'tomorrow' : n === -1 ? 'yesterday' : n > 0 ? `in ${n.toLocaleString('en-US')} days` : `${(-n).toLocaleString('en-US')} days ago`),
    between: 'Between two days', since: (w: string) => `Since that ${w}`, until: (w: string) => `Until that ${w}`, years: (n: number) => `${n} years old`, birthday: (n: number) => (n > 364 ? 'birthday today' : `birthday in ${n} ${n === 1 ? 'day' : 'days'}`),
  },
};
