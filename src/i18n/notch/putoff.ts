// The words of src/notch/putoff.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    more: 'Sonraya bırak, sustur…', later: 'Sonra', at: { ten: '10 dakika', hour: '1 saat', evening: 'Akşam', morning: 'Sabah' } as Record<string, string>,
    quiet: 'Sustur', whoTip: 'Kişi ya da uygulamanın tümü', hour: '1 saat', today: 'Bugün', always: 'Hep', until: (t: string) => `${t} saatine kadar`,
    close: 'Yakın', closeOff: 'Odaktayken de gelsin', closeOn: (n: string) => `${n} odaktayken de gelir`,
    waiting: (n: number) => `${n} bildirim sonraya kaldı`, first: (t: string) => `ilki ${t}`, now: 'Şimdi getir', forget: 'Vazgeç', back: 'Sonraya bırakmıştın', hushed: 'Susturuldu: kart olarak gelmez', slideAway: 'Kapat', slideLater: '1 saat sonra',
  },
  en: {
    more: 'Later, quiet…', later: 'Later', at: { ten: '10 minutes', hour: '1 hour', evening: 'Evening', morning: 'Morning' } as Record<string, string>,
    quiet: 'Quiet', whoTip: 'The person, or the whole app', hour: '1 hour', today: 'Today', always: 'Always', until: (t: string) => `Until ${t}`,
    close: 'Close', closeOff: 'Let through while I focus', closeOn: (n: string) => `${n} gets through while you focus`,
    waiting: (n: number) => (n === 1 ? '1 notification comes back later' : `${n} notifications come back later`), first: (t: string) => `the first at ${t}`, now: 'Bring it back now', forget: 'Forget it', back: 'You put it off', hushed: 'Silenced: it does not come as a card', slideAway: 'Put away', slideLater: 'In an hour',
  },
};
