// The words of src/settings/servers.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    title: 'Başka bir bilgisayar ya da kendi API anahtarın',
    lead: 'Evdeki başka bir bilgisayarda LM Studio ya da Ollama açıksa onun adresini yaz; OpenAI, Anthropic, Gemini, OpenRouter, Groq gibi bir servisi kullanmak için türünden onu seçip anahtarını gir.',
    add: 'Sunucu ekle', kind: 'Tür', name: 'Ad', base: 'Adres', key: 'API anahtarı', keySaved: 'Kayıtlı (değiştirmek için yaz)', keyNone: 'Gerekmiyorsa boş bırak', keyPaste: 'Servisten aldığın anahtarı yapıştır', keyDrop: 'Anahtarı kaldır', keyDropped: 'Kaydedince kaldırılacak', getKey: 'Anahtar al',
    model: 'Model', modelAuto: 'Listeden seç ya da yaz', modelType: 'Model adını yaz', test: 'Bağlantıyı dene', testing: 'Deneniyor…', save: 'Kaydet', cancel: 'Vazgeç',
    ok: (n: number) => n ? `Bağlandı · ${n} model` : 'Bağlandı', use: 'Kullan', inUse: 'Kullanılıyor', edit: 'Düzenle', remove: 'Kaldır', sure: 'Kaldırılsın mı?',
    off: 'Ulaşılamıyor',
    lanHint: 'LM Studio’da sunucuyu ağda paylaş (Developer ▸ Serve on Local Network) ve o bilgisayarın adresini yaz: 192.168.1.20:1234. Ollama için OLLAMA_HOST=0.0.0.0 ayarla, port 11434.',
    cloudHint: 'Bu servisi kullanırken yazdıkların, araçların sonuçları (okunan dosyalar dahil) ve ekran görüntüleri o servise gider. Anahtar Windows Kimlik Bilgisi Yöneticisi’nde saklanır, yalnızca bu adrese gönderilir.',
    presets: { lms: 'LM Studio (başka bilgisayar)', ollama: 'Ollama (başka bilgisayar)', xai: 'xAI (Grok)', other: 'Başka bir OpenAI uyumlu servis' } as Record<string, string>,
  },
  en: {
    title: 'Another computer, or your own API key',
    lead: 'If LM Studio or Ollama runs on another computer at home, enter its endpoint; to use a service such as OpenAI, Anthropic, Gemini, OpenRouter or Groq, pick it under Type and enter your key.',
    add: 'Add a server', kind: 'Type', name: 'Name', base: 'Endpoint', key: 'API key', keySaved: 'Saved (type to replace)', keyNone: 'Leave empty if none is needed', keyPaste: 'Paste the key from the service', keyDrop: 'Remove the key', keyDropped: 'Removed when you save', getKey: 'Get a key',
    model: 'Model', modelAuto: 'Pick from the list or type', modelType: 'Type the model’s name', test: 'Test connection', testing: 'Testing…', save: 'Save', cancel: 'Cancel',
    ok: (n: number) => n ? `Connected · ${n} models` : 'Connected', use: 'Use', inUse: 'In use', edit: 'Edit', remove: 'Remove', sure: 'Remove it?',
    off: 'Unreachable',
    lanHint: 'In LM Studio, share the server on the network (Developer ▸ Serve on Local Network) and enter that computer’s address: 192.168.1.20:1234. For Ollama set OLLAMA_HOST=0.0.0.0; the port is 11434.',
    cloudHint: 'With this service, what you type, what the tools return (files read included) and screenshots go to it. The key is kept in Windows Credential Manager and only sent to this address.',
    presets: { lms: 'LM Studio (another computer)', ollama: 'Ollama (another computer)', xai: 'xAI (Grok)', other: 'Another OpenAI-compatible service' } as Record<string, string>,
  },
};
