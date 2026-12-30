// The words of src/settings/res.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).
import { possessive } from '../tr';

export const T = {
  tr: {
    title: 'Kaynak kullanımı',
    now: (m: string, c: string) => `Şu an ${m} bellek ve işlemcinin %${possessive(c)}: FoolMoon ve kendisi için başlattığı her şey, Görev Yöneticisi’nin saydığı gibi.`,
    kinds: { app: 'FoolMoon', windows: 'Pencereler (WebView2)', model: 'Model sunucusu (llama.cpp)', dictation: 'Dikte (Whisper)', voice: 'Sesli yanıt', services: 'Bağlı ajanlar ve servisler (MCP)' } as Record<string, string>,
    unload: 'Boşalt', unloadSub: 'Belleği şimdi geri verir; gerektiğinde kendiliğinden yeniden yüklenir.', freeIdle: 'Boştaki motorları kapat',
    idle: 'Kullanılmayan motorları kapat', idleSub: 'Model sunucusu, Whisper ve sesli yanıt bu kadar süre kullanılmazsa kapanır ve belleği geri verir; gerektiğinde yeniden yüklenir (ilk yanıt birkaç saniye gecikir). Sohbet modeli en geç açılandır: ekran kartında yer oldukça bir saat açık kalır. Hızlı açılanlar beklemez: Pocket sesi konuşması bitince, Whisper son kayıttan bir iki dakika sonra kapanır. “Hey Moon” dinlerken Whisper açık kalır.',
    min: (n: number) => `${n} dakika sonra`, never: 'Hiç kapatma', cpu: (c: string) => `%${c}`,
  },
  en: {
    title: 'Resource use',
    now: (m: string, c: string) => `Right now ${m} of memory and ${c}% of the processor: FoolMoon and everything it started for itself, counted the way Task Manager does.`,
    kinds: { app: 'FoolMoon', windows: 'Windows (WebView2)', model: 'Model server (llama.cpp)', dictation: 'Dictation (Whisper)', voice: 'Spoken replies', services: 'Connected agents and services (MCP)' } as Record<string, string>,
    unload: 'Unload', unloadSub: 'Gives the memory back now; it loads again by itself when needed.', freeIdle: 'Stop idle engines',
    idle: 'Stop unused engines', idleSub: 'The model server, Whisper and spoken replies stop after this long unused and give their memory back; they load again when needed (the first reply waits a few seconds). The chat model takes the longest to load: it stays for an hour while the graphics card has room. Those that are quickly back do not wait: the Pocket voice goes when it has finished speaking, Whisper a minute or two after the last recording. While “Hey Moon” listens, Whisper stays.',
    min: (n: number) => `After ${n} minutes`, never: 'Never', cpu: (c: string) => `${c}%`,
  },
};
