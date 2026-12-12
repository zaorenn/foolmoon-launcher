// The words of src/settings/models.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).
import type { ModelFit } from '../../ui/bridge';

export const TEXT = {
  tr: {
    title: 'Bu bilgisayar için önerilen', noGpu: 'Ekran kartı bulunamadı', ram: 'RAM', vram: 'VRAM', cores: 'çekirdek',
    agent: 'Asistan modeli', agentSub: 'Sohbet eder, araçları kullanır, görevleri planlar.',
    vision: 'Bilgisayar kullanımı', visionSub: 'Ekranı görür, düğmeleri bulur ve tıklar.',
    get: 'İndir', use: 'Kullan', inUse: 'Kullanımda', retry: 'Tekrar dene', cancel: 'Durdur', remove: 'Sil', sure: 'Silinsin mi?',
    fit: { gpu: 'Ekran kartında hızlı', mixed: 'Kart + RAM, kullanılabilir', cpu: 'İşlemcide, daha yavaş', no: 'Bu bilgisayara büyük' } as Record<ModelFit, string>,
    all: 'Tüm modeller', hide: 'Gizle',
    seesNote: 'Asistan modelin ekranı zaten görebiliyor; ayrı bir bilgisayar kullanımı modeli tıklamaları daha isabetli yapar.',
    phase: { starting: 'Hazırlanıyor', engine: 'Motor indiriliyor', model: 'İndiriliyor', vision: 'Görme modülü' } as Record<string, string>,
    paused: 'Durduruldu; kaldığı yerden devam eder.',
    resume: 'Sürdür', partial: (gb: string) => `${gb} GB indi; kaldığı yerden devam eder.`, discard: 'Yarım indirmeyi sil',
    where: 'Modeller', free: 'boş', move: 'Taşı', moving: 'Taşınıyor…',
    local: 'Her şey bu bilgisayarda çalışır; indirdikten sonra internet gerekmez.',
  },
  en: {
    title: 'Suggested for this PC', noGpu: 'No graphics card found', ram: 'RAM', vram: 'VRAM', cores: 'cores',
    agent: 'Assistant model', agentSub: 'Talks, uses the tools and plans tasks.',
    vision: 'Computer use', visionSub: 'Sees the screen, finds buttons and clicks them.',
    get: 'Download', use: 'Use', inUse: 'In use', retry: 'Try again', cancel: 'Stop', remove: 'Delete', sure: 'Delete it?',
    fit: { gpu: 'Fast on the graphics card', mixed: 'Card + RAM, usable', cpu: 'On the processor, slower', no: 'Too large for this PC' } as Record<ModelFit, string>,
    all: 'All models', hide: 'Hide',
    seesNote: 'Your assistant model can already see the screen; a dedicated computer-use model makes clicks more precise.',
    phase: { starting: 'Getting ready', engine: 'Downloading the engine', model: 'Downloading', vision: 'Vision module' } as Record<string, string>,
    paused: 'Stopped; it continues where it left off.',
    resume: 'Continue', partial: (gb: string) => `${gb} GB is here; it continues from there.`, discard: 'Delete the unfinished download',
    where: 'Models', free: 'free', move: 'Move', moving: 'Moving…',
    local: 'Everything runs on this PC; no internet is needed after the download.',
  },
};
