// The words of src/settings/accounts.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).
export const TEXT = {
  tr: {
    title: 'Hesabını bağla',
    router: 'OpenRouter', routerSub: 'MoonAgent’ın işlerini yüzlerce model arasından seçtiğine yaptırır. Harcama kendi OpenRouter hesabından düşer; ücretsiz modeller de var.',
    routerGo: 'OpenRouter’ı bağla', routerOn: (m: string) => m ? `Bağlı · ${m}` : 'Bağlı', month: (d: string) => `bu ay ${d}`, left: (d: string) => `${d} kaldı`, routerManage: 'Anahtarı yönet', routerDone: 'OpenRouter bağlandı. MoonAgent artık onu kullanıyor.', again: 'Yeniden bağla',
    luna: 'Luna’da', lunaSub: 'Anahtarını aşağıdan elle eklemek herkese açık.',
    gpt: 'ChatGPT planını kullan', gptSub: 'Kendi ChatGPT hesabınla sohbet et. Yalnız konuşur: bilgisayarında iş yapmaz, ekranını ve dosyalarını görmez. Luna gerekmez. OpenAI buna her planda izin vermiyor.',
    gptGo: 'ChatGPT ile devam et', gptOther: 'Başka hesap', gptOn: 'Planın kullanılıyor', model: 'ChatGPT modeli', auto: 'Önerilen model', manage: 'Kullanımı yönet', leave: 'Çıkış yap', sure: 'Emin misin?',
    left1: 'ChatGPT’den çıkıldı.', leftHalf: 'Bu bilgisayardan çıkıldı ama OpenAI’a haber verilemedi. ChatGPT ▸ Ayarlar’dan FoolMoon’un bağlantısını kaldırabilirsin.',
    first: 'Artık ChatGPT planını kullanıyorsun', firstSub: 'Çentikte ChatGPT’yi seçip yazdıkların planının kullanımından düşer. Sınırını ChatGPT ayarlarından belirleyebilirsin.', got: 'Anladım',
    wait: 'Tarayıcıda açılan sayfada giriş yapıp izin ver…', stop: 'Vazgeç', twice: 'OpenAI ilk girişi tamamlamadı, sayfa bir kez daha açıldı. Az önce seçtiğin hesabı ve çalışma alanını seç.',
  },
  en: {
    title: 'Connect your account',
    router: 'OpenRouter', routerSub: 'Has MoonAgent’s work done by the model you pick, out of hundreds. What it costs comes off your own OpenRouter account; there are free models too.',
    routerGo: 'Connect OpenRouter', routerOn: (m: string) => m ? `Connected · ${m}` : 'Connected', month: (d: string) => `${d} this month`, left: (d: string) => `${d} left`, routerManage: 'Manage the key', routerDone: 'OpenRouter is connected. MoonAgent uses it from now on.', again: 'Connect again',
    luna: 'With Luna', lunaSub: 'Adding your key by hand, below, is open to everybody.',
    gpt: 'Use your ChatGPT plan', gptSub: 'Chat with your own ChatGPT account. It only talks: it does nothing on your PC and does not see your screen or files. No Luna needed. OpenAI does not allow it on every plan.',
    gptGo: 'Continue with ChatGPT', gptOther: 'Another account', gptOn: 'Using ChatGPT plan', model: 'ChatGPT model', auto: 'Suggested model', manage: 'Manage usage', leave: 'Sign out', sure: 'Are you sure?',
    left1: 'Signed out of ChatGPT.', leftHalf: 'Signed out on this PC, but OpenAI could not be told. You can remove FoolMoon’s connection in ChatGPT ▸ Settings.',
    first: 'You’re using your ChatGPT plan', firstSub: 'What you write after choosing ChatGPT in the notch counts against your plan’s usage. You can set its limit in ChatGPT’s settings.', got: 'Got it',
    wait: 'Sign in and allow it on the page that opened in your browser…', stop: 'Cancel', twice: 'OpenAI did not finish the first sign-in, so its page opened once more. Choose the same account and workspace as before.',
  },
};
