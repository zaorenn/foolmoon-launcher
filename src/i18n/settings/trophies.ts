// The words of Settings ▸ Achievements (src/settings/trophies.tsx). Both languages need the same keys.
export const T = {
  tr: {
    lead: 'Her başarım FoolMoon’un bir özelliğini öğretir. Yaptıkça etiket kazanırsın, ayın büyür ve MoonCall profilin için yeni süsler açılır.',
    points: (n: number) => `${n.toLocaleString('tr')} puan`, next: (n: number, m: string) => `${m} için ${n} puan daha`, top: 'Bütün evreleri tamamladın', done: (n: number, of: number) => `${of} başarımdan ${n} tanesi sende`,
    show: 'Göster', wear: 'Etiketini seç', opens: 'Ayınla açılanlar', opensSub: 'Bunları MoonCall profilinden takarsın.', at: (m: string) => `${m} evresinde`, got: 'Açık', secret: 'Gizli başarım', secretSub: 'Bulununca ne olduğunu görürsün.', now: 'Yeni', all: 'tamam', step: (n: number) => `${n}. kademe`,
    maker: 'Kurucu etiketi hesabına bağlı. Onu senden başka kimse takamaz.',
    groups: { start: 'İlk adımlar', hands: 'Elinin altında', moon: 'MoonAgent', day: 'Gün içinde', style: 'Kendi zevkin', call: 'Arkadaşlar', play: 'Oyun', safe: 'Güvende', secret: 'Gizli' } as Record<string, string>,
    kinds: { ink: 'İsim stili', edge: 'Çerçeve', cover: 'Kapak', effect: 'Efekt' } as Record<string, string>,
    count: 'Başarımları say', countSub: 'Yalnızca kaç kez yaptığın sayılır ve bu bilgisayarda durur. Ne açtığın ya da ne yazdığın tutulmaz.', tell: 'Kazanınca haber ver', tellSub: 'Çentikte küçük bir kart çıkar.', clear: 'Hepsini sıfırla', sure: 'Emin misin? Geri alınamaz', off: 'Şu an sayılmıyor.',
  },
  en: {
    lead: 'Each achievement teaches one thing FoolMoon can do. You earn tags, your moon grows, and new looks open for your MoonCall profile.',
    points: (n: number) => `${n.toLocaleString('en')} points`, next: (n: number, m: string) => `${n} more points to ${m}`, top: 'You went through every phase', done: (n: number, of: number) => `${n} of ${of} achievements are yours`,
    show: 'Show me', wear: 'Choose your tag', opens: 'Opened by your moon', opensSub: 'Wear them from your MoonCall profile.', at: (m: string) => `At ${m}`, got: 'Open', secret: 'Hidden achievement', secretSub: 'You see what it was once you find it.', now: 'New', all: 'complete', step: (n: number) => `Step ${n}`,
    maker: 'The maker’s tag belongs to your account. Nobody else can wear it.',
    groups: { start: 'First steps', hands: 'At hand', moon: 'MoonAgent', day: 'During the day', style: 'Your taste', call: 'Friends', play: 'Games', safe: 'Safe', secret: 'Hidden' } as Record<string, string>,
    kinds: { ink: 'Name style', edge: 'Frame', cover: 'Cover', effect: 'Effect' } as Record<string, string>,
    count: 'Count achievements', countSub: 'Only how often you did something is counted, and it stays on this PC. What you opened or wrote is not kept.', tell: 'Say when one is earned', tellSub: 'A small card in the notch.', clear: 'Start all over', sure: 'Sure? This can’t be undone', off: 'Not counted right now.',
  },
};
