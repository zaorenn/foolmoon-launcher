// The words of src/settings/connections.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const TEXT = {
  tr: {
    lead: 'MoonAgent’a hizmet bağla: e-postalarını okuyup özetlesin, GitHub’da iş açsın, takvimine baksın. Bağlanan her hizmetin araçlarını kendisi kullanır.',
    add: 'Hizmet bağla', linked: 'Bağlı hizmetler', none: 'Henüz bağlı hizmet yok. Yukarıdan birini seç.',
    safe: 'Bir şeyi değiştirecek ya da gönderecek her adımda notch’ta senden onay ister. Token ve adresler yalnızca bu bilgisayarda durur.',
    connect: 'Bağla', connecting: 'Bağlanıyor…', ready: (n: number) => `Bağlı · ${n} araç`, off: 'Kapalı', error: 'Bağlanamadı', remove: 'Kaldır', sure: 'Kaldırılsın mı?', retry: 'Yeniden dene',
    github: 'GitHub', githubSub: 'Depolar, issue’lar, PR’lar', mail: 'Gmail, Outlook, Takvim', mailSub: 'Zapier ile 8000+ uygulama', url: 'Başka bir hizmet', urlSub: 'MCP adresi olan her şey', json: 'Gelişmiş', jsonSub: 'Claude Desktop biçiminde JSON',
    githubSteps: ['Aşağıdaki düğmeyle GitHub’da bir token oluştur (Repository access: istediğin depolar; izinler: Contents, Issues, Pull requests).', 'Token’ı kopyalayıp buraya yapıştır ve Bağla’ya bas.'], githubPh: 'github_pat_…', githubHelp: 'Token oluştur',
    mailSteps: ['mcp.zapier.com’da ücretsiz bir MCP sunucusu oluştur ve Gmail, Outlook ya da Google Takvim’i ekle (giriş bir kez orada yapılır).', 'Connect sekmesindeki sunucu adresini kopyalayıp buraya yapıştır.'], mailPh: 'https://mcp.zapier.com/api/mcp/s/…/mcp', mailHelp: 'Zapier MCP’yi aç',
    urlSteps: ['Hizmetin MCP adresini (streamable HTTP) yaz. Gerekirse token’ı da ekle.'], name: 'Ad', token: 'Token (isteğe bağlı)',
    jsonSteps: ['Claude Desktop ya da başka bir uygulamadaki mcpServers ayarını olduğu gibi yapıştır. Komutla çalışan sunucular (npx, uvx…) bu bilgisayarda çalıştırılır.'],
    badUrl: 'Adres https:// ile başlamalı.', badJson: 'JSON okunamadı: ', needName: 'Bir ad yaz.',
    skills: 'Skill’ler', skillsSub: 'Bir iş türü için hazır talimatlar (SKILL.md klasörleri, Claude skill’leriyle aynı biçim). MoonAgent ilgili işte skill’i kendisi okur.', noSkills: 'Henüz skill yok.', addSkill: 'Skill klasörü ekle', openSkills: 'Klasörü aç', skillAdded: 'Skill eklendi',
    agents: 'Diğer ajanlar', agentsSub: 'Kurulu ajanlara MoonAgent iş devredebilir (“bunu Claude Code’a yaptır”). Birini MoonAgent’ın kendisi yapmak için Ayarlar ▸ Ana sayfa’dan seç: kim olduğunu bilir, FoolMoon’un araçlarını aynı izinlerle kullanır. OpenCode’un ücretsiz modelleri yalnızca OpenCode üzerinden çalışır; bazıları yazdıklarını eğitimde kullanır. ChatGPT notch’ta yalnızca sohbet eder: kendi hesabınla girersin, dosyalarına ve araçlara erişmez, cevapları MoonAgent’ın sesi okur. Bu yolun sınırı ChatGPT sitesindeki sohbetten düşüktür. Codex ise iş yapar: ChatGPT planınla çalışır, dosya değiştirmeden ya da komut çalıştırmadan önce sana sorar.', install: 'Kur', installing: 'Kuruluyor…', installed: 'Kurulu', notInstalled: 'Kurulu değil', copy: 'Kurulum komutunu kopyala', copied: 'Kopyalandı',
  },
  en: {
    lead: 'Link services to MoonAgent so it can read and summarise your mail, open GitHub issues or check your calendar. It uses each linked service’s tools by itself.',
    add: 'Link a service', linked: 'Linked services', none: 'No service linked yet. Pick one above.',
    safe: 'Every step that changes or sends something asks you in the notch first. Tokens and addresses stay on this PC.',
    connect: 'Link', connecting: 'Connecting…', ready: (n: number) => `Linked · ${n} tools`, off: 'Off', error: 'Could not connect', remove: 'Remove', sure: 'Remove it?', retry: 'Try again',
    github: 'GitHub', githubSub: 'Repos, issues, PRs', mail: 'Gmail, Outlook, Calendar', mailSub: '8000+ apps through Zapier', url: 'Another service', urlSub: 'Anything with an MCP address', json: 'Advanced', jsonSub: 'JSON in Claude Desktop format',
    githubSteps: ['Create a token on GitHub with the button below (Repository access: the repos you want; permissions: Contents, Issues, Pull requests).', 'Paste the token here and press Link.'], githubPh: 'github_pat_…', githubHelp: 'Create a token',
    mailSteps: ['Create a free MCP server at mcp.zapier.com and add Gmail, Outlook or Google Calendar (you sign in once, there).', 'Copy the server address from its Connect tab and paste it here.'], mailPh: 'https://mcp.zapier.com/api/mcp/s/…/mcp', mailHelp: 'Open Zapier MCP',
    urlSteps: ['Enter the service’s MCP address (streamable HTTP), and its token if it needs one.'], name: 'Name', token: 'Token (optional)',
    jsonSteps: ['Paste the mcpServers setting from Claude Desktop or another app as it is. Servers started by a command (npx, uvx…) run on this PC.'],
    badUrl: 'The address must start with https://.', badJson: 'Could not read the JSON: ', needName: 'Enter a name.',
    skills: 'Skills', skillsSub: 'Ready instructions for a kind of task (SKILL.md folders, the same format as Claude skills). MoonAgent reads the right one by itself.', noSkills: 'No skills yet.', addSkill: 'Add a skill folder', openSkills: 'Open folder', skillAdded: 'Skill added',
    agents: 'Other agents', agentsSub: 'MoonAgent can hand work to installed agents (“have Claude Code do this”). To make one of them MoonAgent itself, pick it in Settings ▸ Home: it knows who it is and uses FoolMoon’s tools with the same permissions. OpenCode’s free models work only through OpenCode; some of them learn from what you write. ChatGPT only talks, in the notch: you sign in with your own account, it reaches no files or tools, and MoonAgent’s voice reads its answers. This way has a lower limit than the chat on ChatGPT’s site. Codex does work: it runs on your ChatGPT plan and asks you before it changes a file or runs a command.', install: 'Install', installing: 'Installing…', installed: 'Installed', notInstalled: 'Not installed', copy: 'Copy the install command', copied: 'Copied',
  },
};
