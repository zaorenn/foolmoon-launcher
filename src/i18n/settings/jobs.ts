// The words of src/settings/jobs.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: { head: 'Şu an çalışıyor', cancel: 'İptal', stopping: 'Durduruluyor…', starting: 'Başlıyor…', mb: (d: string, t: string) => `${d} / ${t} MB` },
  en: { head: 'Running now', cancel: 'Cancel', stopping: 'Stopping…', starting: 'Starting…', mb: (d: string, t: string) => `${d} / ${t} MB` },
};
