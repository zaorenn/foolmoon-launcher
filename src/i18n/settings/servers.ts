// The words of src/settings/servers.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    title: 'Başka bir bilgisayar ya da kendi API anahtarın',
    lead: 'Evdeki başka bir bilgisayarda LM Studio ya da Ollama açıksa onun adresini yaz; NVIDIA, OpenAI, Anthropic, Gemini, OpenRouter, Groq gibi bir servisi kullanmak için türünden onu seçip anahtarını gir.',
    quick: 'API anahtarını buraya yapıştır, gerisi kendiliğinden olsun', nvidiaKey: 'NVIDIA’dan ücretsiz anahtar al', odd: 'Bu anahtarın hangi servisten olduğu yazılışından anlaşılmıyor. «Sunucu ekle»den türünü seç.', nvidiaHint: 'NVIDIA’nın ücretsiz anahtarı denemek içindir ve dakikadaki istek sayısı sınırlıdır; dolunca biraz bekle.',
    add: 'Sunucu ekle', kind: 'Tür', name: 'Ad', base: 'Adres', key: 'API anahtarı', keySaved: 'Kayıtlı (değiştirmek için yaz)', keyNone: 'Gerekmiyorsa boş bırak', keyPaste: 'Servisten aldığın anahtarı yapıştır', keyDrop: 'Anahtarı kaldır', keyDropped: 'Kaydedince kaldırılacak', getKey: 'Anahtar al',
    model: 'Model', modelAuto: 'Listeden seç ya da yaz', modelType: 'Model adını yaz', test: 'Bağlantıyı dene', testing: 'Deneniyor…', save: 'Kaydet', cancel: 'Vazgeç',
    ok: (n: number) => n ? `Bağlandı · ${n} model` : 'Bağlandı', use: 'Kullan', inUse: 'Kullanılıyor', edit: 'Düzenle', remove: 'Kaldır', sure: 'Kaldırılsın mı?',
    off: 'Ulaşılamıyor',
    lanHint: 'LM Studio’da sunucuyu ağda paylaş (Developer ▸ Serve on Local Network) ve o bilgisayarın adresini yaz: 192.168.1.20:1234. Ollama için OLLAMA_HOST=0.0.0.0 ayarla, port 11434.',
    cloudHint: 'Bu servisi kullanırken yazdıkların, araçların sonuçları (okunan dosyalar dahil) ve ekran görüntüleri o servise gider. Anahtar Windows Kimlik Bilgisi Yöneticisi’nde saklanır, yalnızca bu adrese gönderilir.',
    free: 'ücretsiz', freeHint: 'Listenin başındaki «ücretsiz» modeller için para ödemezsin: dakikada 20, günde 50 istek (hesaba bir kez 10 kredi eklenince 1000). Dolu olan ücretsiz modelin yerine FoolMoon başka bir ücretsizi kullanır, ücretli olana geçmez. Bazı ücretsiz modeller yazdıklarını eğitimde kullanır; hangilerine izin verdiğini openrouter.ai/settings/privacy sayfasından seçersin.',
    presets: { lms: 'LM Studio (başka bilgisayar)', ollama: 'Ollama (başka bilgisayar)', xai: 'xAI (Grok)', other: 'Başka bir OpenAI uyumlu servis' } as Record<string, string>,
  },
  en: {
    title: 'Another computer, or your own API key',
    lead: 'If LM Studio or Ollama runs on another computer at home, enter its endpoint; to use a service such as NVIDIA, OpenAI, Anthropic, Gemini, OpenRouter or Groq, pick it under Type and enter your key.',
    quick: 'Paste an API key here and the rest is done for you', nvidiaKey: 'Get a free key from NVIDIA', odd: 'Which service this key is from cannot be told by its looks. Pick the type under “Add a server”.', nvidiaHint: 'NVIDIA’s free key is meant for trying things out and allows only so many requests a minute; when it is full, wait a little.',
    add: 'Add a server', kind: 'Type', name: 'Name', base: 'Endpoint', key: 'API key', keySaved: 'Saved (type to replace)', keyNone: 'Leave empty if none is needed', keyPaste: 'Paste the key from the service', keyDrop: 'Remove the key', keyDropped: 'Removed when you save', getKey: 'Get a key',
    model: 'Model', modelAuto: 'Pick from the list or type', modelType: 'Type the model’s name', test: 'Test connection', testing: 'Testing…', save: 'Save', cancel: 'Cancel',
    ok: (n: number) => n ? `Connected · ${n} models` : 'Connected', use: 'Use', inUse: 'In use', edit: 'Edit', remove: 'Remove', sure: 'Remove it?',
    off: 'Unreachable',
    lanHint: 'In LM Studio, share the server on the network (Developer ▸ Serve on Local Network) and enter that computer’s address: 192.168.1.20:1234. For Ollama set OLLAMA_HOST=0.0.0.0; the port is 11434.',
    cloudHint: 'With this service, what you type, what the tools return (files read included) and screenshots go to it. The key is kept in Windows Credential Manager and only sent to this address.',
    free: 'free', freeHint: 'The models marked “free” at the top of the list cost nothing: 20 requests a minute and 50 a day (1000 once 10 credits were added to the account). When a free model is full, FoolMoon uses another free one, never one that costs. Some free models learn from what you write; choose which ones you allow at openrouter.ai/settings/privacy.',
    presets: { lms: 'LM Studio (another computer)', ollama: 'Ollama (another computer)', xai: 'xAI (Grok)', other: 'Another OpenAI-compatible service' } as Record<string, string>,
  },
};
