// The words of src/settings/order.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    title: 'Kime sorulsun?',
    lead: 'MoonAgent önce birinciye sorar. O yanıt vermezse (kapalıysa, internet yoksa, günlük hakkı bittiyse) sıradakine geçer. Yarım kalmış bir iş başkasına baştan yaptırılmaz.',
    pc: 'Bu bilgisayardaki model', pcSub: 'FoolMoon, LM Studio ya da Ollama', agent: 'Ajan', off: 'Ulaşılamıyor', gone: 'Kurulu değil', none: 'Model yok',
    up: (n: string) => `${n}: öne al`, down: (n: string) => `${n}: geriye al`, drop: (n: string) => `${n}: sıradan çıkar`,
    add: 'Yanıt vermezse sorulacakları ekle:',
    more: 'OpenRouter gibi bir servisi yukarıdan ekleyince, Hermes Agent ya da OpenCode’u kurunca burada da görünür.',
    away: 'Listedeki servis ve ajanlara yazdıkların bu bilgisayardan çıkar.',
  },
  en: {
    title: 'Who to ask',
    lead: 'MoonAgent asks the first one. If it does not answer (it is closed, there is no internet, its daily limit is used up), the next one is asked. A job left half done is never started again by another.',
    pc: 'The model on this PC', pcSub: 'FoolMoon, LM Studio or Ollama', agent: 'Agent', off: 'Unreachable', gone: 'Not installed', none: 'No model',
    up: (n: string) => `${n}: move up`, down: (n: string) => `${n}: move down`, drop: (n: string) => `${n}: take off the list`,
    add: 'Add who to ask when there is no answer:',
    more: 'A service such as OpenRouter shows here once you add it above, and Hermes Agent or OpenCode once they are installed.',
    away: 'What you write to the services and agents on the list leaves this PC.',
  },
};
