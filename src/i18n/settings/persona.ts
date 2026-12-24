// The words of src/settings/persona.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    who: 'Kişilik', name: 'Adı', nameSub: 'Kendini bu adla tanıtır.', you: 'Senin adın', youSub: 'Boş bırakırsan adınla hitap etmez.', yourName: 'Adın',
    reply: 'Cevap dili', replySub: 'Sen hangi dilde konuşursan konuş, cevaplar ve sesli okuma bu dilde olur.', replyAuto: 'Konuştuğum dilde',
    tone: 'Tavrı', length: 'Cevap uzunluğu', formal: '“Siz” diye hitap etsin', formalSub: 'Kapalıyken “sen” der.',
    notes: 'Kendi talimatların', notesSub: 'Her şeyden önce bunlara uyar. Örnek: “Bana patron de.” ya da “Saatleri 24 saat biçiminde söyle.”', notesPh: 'MoonAgent’a nasıl davranmasını istediğini yaz…',
    tones: { friendly: ['Samimi', 'Sıcak, yardımsever bir arkadaş gibi'], professional: ['Profesyonel', 'Kibar, net, şakasız'], playful: ['Esprili', 'Hafif mizahlı ama işini bilen'], calm: ['Sakin', 'Yumuşak ve rahatlatıcı'], direct: ['Kısa ve net', 'Lafı dolandırmadan'] },
    lengths: { short: 'Kısa', balanced: 'Dengeli', detailed: 'Ayrıntılı' },
    tryT: 'Dene', tryQ: 'Kendini bir iki cümleyle tanıtır mısın, bugün bana nasıl yardım edebilirsin?', trying: 'Düşünüyor…', listen: 'Sesli dinle',
    mem: 'Hafıza', memSub: 'Konuşurken anlattığın kalıcı şeyleri hatırlar. “Bunu hatırla: …” ya da “… unut” diyebilirsin. Hepsi yalnızca bu bilgisayarda durur.', memEmpty: 'Henüz hatırladığı bir şey yok.', forgetAll: 'Hepsini unut', forget: 'Unut', sure: 'Emin misin?',
    learned: 'Öğrendikleri', learnedSub: 'Bir iş olmadığında ve sen nasıl yapılacağını anlattığında, bir dahakine doğru yapmak için not alır: bir dosyanın yeri, hangi uygulamanın kullanılacağı, bir adla neyi kastettiğin. Seni yanlış anladığında “hayır, … demek istedim” de: yaptığını geri alır, doğrusunu yapar ve aynı yanlışı bir daha yapmaz.', meant: (said: string, text: string) => `“${said}” deyince: ${text}`, learnedEmpty: 'Henüz öğrendiği bir şey yok.',
    intro: 'Tanışma', introDone: 'Seni tanıdı: adın, nasıl konuşmasını istediğin ve bilgisayarı ne için kullandığın.', introTodo: 'Bir model bağlandığında notch’ta kendini tanıtıp seni tanımak için birkaç soru soracak.', introAgain: 'Yeniden tanış', introNow: 'Şimdi tanış', introBusy: 'MoonAgent şu an meşgul.',
  },
  en: {
    who: 'Personality', name: 'Name', nameSub: 'It introduces itself by this name.', you: 'Your name', youSub: 'Leave empty and it will not call you by name.', yourName: 'Your name',
    reply: 'Reply language', replySub: 'Whatever language you speak, answers and the voice use this one.', replyAuto: 'The language I speak',
    tone: 'Manner', length: 'Reply length', formal: 'Formal tone', formalSub: 'Off: a casual, everyday tone.',
    notes: 'Your own instructions', notesSub: 'It follows these before anything else. For example: “Call me boss.” or “Say times in 24-hour format.”', notesPh: 'Tell MoonAgent how you want it to behave…',
    tones: { friendly: ['Friendly', 'Like a warm, helpful friend'], professional: ['Professional', 'Polite, precise, no jokes'], playful: ['Playful', 'A light sense of humour'], calm: ['Calm', 'Gentle and reassuring'], direct: ['Direct', 'Straight to the point'] },
    lengths: { short: 'Short', balanced: 'Balanced', detailed: 'Detailed' },
    tryT: 'Try it', tryQ: 'Introduce yourself in a sentence or two: how can you help me today?', trying: 'Thinking…', listen: 'Listen',
    mem: 'Memory', memSub: 'It remembers lasting things you tell it. Say “remember that …” or “forget …”. Everything stays on this PC.', memEmpty: 'Nothing remembered yet.', forgetAll: 'Forget them all', forget: 'Forget', sure: 'Sure?',
    learned: 'Learned', learnedSub: 'When something did not work and you explained how to do it, it keeps a note to get it right next time: where a file is, which app to use, what you mean by a name. When it gets you wrong, say “no, I meant …”: it takes back what it did, does the right thing and does not make the same mistake again.', meant: (said: string, text: string) => `When you say “${said}”: ${text}`, learnedEmpty: 'Nothing learned yet.',
    intro: 'Getting to know you', introDone: 'It knows you: your name, how you want it to talk and what you use the PC for.', introTodo: 'When a model is connected, it introduces itself in the notch and asks a few questions to get to know you.', introAgain: 'Get to know me again', introNow: 'Get to know me now', introBusy: 'MoonAgent is busy right now.',
  },
};
