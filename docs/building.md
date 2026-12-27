[← FoolMoon](../README.md)

# Building from source

You need [Node.js](https://nodejs.org) 24 or later, [Rust](https://rustup.rs) stable with the MSVC
toolchain, and the Visual Studio C++ build tools.

```powershell
npm ci
```

```powershell
npx tauri dev
```

```powershell
npx tauri build
```

The installer ends up in `src-tauri/target/release/bundle/nsis/`. To try a build of your own the
way users get it, `.\install.ps1 -Installer <path to the setup>` installs it silently.

The checks that run on every push:

```powershell
npx tsc --noEmit
```

```powershell
npm test
```

`npm test` covers the launcher's answers, that Turkish and English have the same words (in
`src/i18n` and in the Rust messages) and that no window's style sheets style one thing twice.

```powershell
npm run test:ui
```

`npm run test:ui` opens every window's page in Edge against the Vite dev server, with a stand-in for
the Rust side (`e2e/tauri.ts`), and checks that each opens and its main things work: the launcher's
search, sums, timers and cheat sheet, every Settings page, search and Advanced, the chat, the notch,
the pet and the first run.

```powershell
$env:SHOTS=1; npm run test:ui -- shots
```

```powershell
node docs/pictures.mjs
```

The first takes pictures instead: every window and Settings page, in Turkish and English, filled with
made-up apps, notes, chats and so on, into `test-results/shots/` for looking it all over by eye. The second makes the pictures of this page from them.

```powershell
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

CI also installs every build on a fresh Windows machine, starts it, checks that the runtime the
engines need is in place and uninstalls it again, and has the latest release update itself to the
new build. Pushing a `v*` tag drafts a release with the installer, its checksum and signature and
the notes from [CHANGELOG.md](../CHANGELOG.md); a tag such as `v1.7.0-beta.1` drafts a pre-release,
which only the beta channel offers. A line `<!-- rollout: 3d -->` in a release's notes spreads it
from a tenth of PCs to all of them over three days, and `<!-- rollout: 25% -->` holds it at a
quarter; each PC's place comes from a hash of its Windows install id, worked out on the PC.

## Layout

```
src/                  React front end, one folder per window
  launcher/           search, conversions, clipboard, emoji, files, notes, forms
  notch/              agent steps and chat, dictation, timers, messages, player, shelf
  chat/               the MoonAgent chat window
  call/               MoonCall: friends, conversations and calls
  play/               MoonPlay: the games, their saves and what they cost
  pet/                Moon Pet
  widgets/            the widgets on the desktop, their themes and ready ones
  lens/, mark/        asking about the screen, drawing on a picture
  settings/           settings window
  onboarding/         first-run setup
  ui/                 shared tokens, icons, theme and the bridge to Rust
  i18n/               every window's words, Turkish and English side by side
tests/                checks without a window (npm test)
market/               the looks on Settings ▸ Discover ▸ Community
e2e/                  the windows in Edge (npm run test:ui)
crates/foolmoon-core/ what every FoolMoon app shares: the look, search, the clipboard, the setup kit
crates/mooncall/      MoonCall's engine: codes, messages, files and the way for a call's sound and picture
src-tauri/src/        Rust back end
  lib.rs              start-up, the windows and the hotkey commands
  cmd/                the commands the windows call, one file per area
  winkey.rs           keyboard hook (Windows key, dictation key, snippets)
  moon/, tools/       MoonAgent (finding models, the loop, chats, persona) and its tools
  servers.rs          model servers added by address, and API keys
  engine.rs           the built-in llama.cpp engine and model downloads
  computer.rs         screen reading, mouse and keyboard for computer use
  intent.rs           timers, alarms, notes and to-dos understood without a model
  memory.rs           what MoonAgent remembers and the lessons it learns
  guard.rs, undo.rs   untrusted-text guard and the undo journal
  acp.rs              ACP client for external agents
  mcp.rs, skills.rs   MCP servers and skill folders
  messages.rs, wpn.rs notifications (Windows' own record of them) and replies
  wake.rs, barge.rs   "Hey Moon", and talking over a spoken answer
  dictation.rs        recording, Windows speech and whisper.cpp
  tts.rs              voices and their engines
  player.rs           the background music player
  notch.rs, shelf.rs  the notch and its file shelf
  pet.rs, packs.rs    the Moon Pet window, theme and pet packs
  family.rs           the Apps page: installing, updating and removing the other apps
  winshell.rs         the dock and the other parts of Windows FoolMoon can stand in for
  widgets.rs, market.rs  the widgets' window, the shared looks
  call.rs             holds MoonCall's engine while it is on, rings, passes its events to the windows
  play/               MoonPlay: the shops' games, play time, copies of saves, prices
  hear.rs             listening along with a friend: keeps the player here level with theirs
  trophies.rs         achievements: what is counted, and what it opens
  pals.rs             MoonCall's friends by name, in what is said to MoonAgent
  keeps.rs            what was kept on purpose: screens, habits, spending, birthdays
  snap/               screenshots, recordings, the last minutes held ready, text and colours from the screen
  remake/             a file as something else: pictures, PDFs, films, GIFs, sound
  vcrt.rs             the Visual C++ runtime shipped for the engines
  system.rs           power, volume, dark mode, timers
  apps.rs, files.rs   app and file indexes
  clipboard.rs, snippets.rs, wm.rs, settings.rs
src-tauri/py/         the worker that runs the neural voices
```
