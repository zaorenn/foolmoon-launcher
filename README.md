<p align="center">
  <img src="assets/icon.svg" width="112" alt="">
</p>

<h1 align="center">FoolMoon</h1>

<p align="center">
  All the parts of your PC, talking to each other at last.<br>
  One look and one place for every setting.
</p>

<p align="center">
  <a href="https://github.com/zaorenn/foolmoon-launcher/releases"><img src="https://img.shields.io/github/v/release/zaorenn/foolmoon-launcher?include_prereleases&label=beta&color=b8262d" alt="Latest beta release"></a>
  <a href="https://github.com/zaorenn/foolmoon-launcher/actions/workflows/build.yml"><img src="https://github.com/zaorenn/foolmoon-launcher/actions/workflows/build.yml/badge.svg" alt="Build"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-555" alt="AGPL-3.0 license"></a>
</p>

<p align="center">
  <img src="docs/first-run.webp" width="880" alt="The first start: ten looks as small grainy balls to choose from, and the FoolMoon mark beginning as a red ring">
</p>

FoolMoon puts a search box on the Windows key and a small notch at the top of the screen. The
search box opens apps, files, settings and commands, works out sums and conversions and keeps
your clipboard. The notch shows timers, dictation, the song that is playing and what MoonAgent,
the agent that comes with it, is doing for you.

Around them it dresses the whole desktop: a dock in place of the taskbar, widgets you can make
yourself, screenshots you can draw on, and six more apps that wear the same look and are installed
from inside FoolMoon. Every part of the look is set in one place, on a preview you play with.

MoonAgent runs on the model you choose: one on this PC, one on another computer at home, or an
online service with your own key. Ask it by typing or by voice, and it opens apps, sorts files,
plays music, sets timers, answers messages and, when a task needs it, works the mouse and
keyboard itself.

It is written in Rust and TypeScript on [Tauri](https://tauri.app), so it stays light on older
laptops. No account is needed, and there is no telemetry.

## Free to use

The complete desktop app stays free, with no payment required. When a purchase page is ready, it
will let you choose $0 or set your own price. Amount-based early access and other benefits for the
future FoolMoon ecosystem will be listed before purchase; they will not lock away features in this
app. No payment page or paid entitlement is active in this beta.

## Contents

- [Install](#install)
- [A quick tour](#a-quick-tour)
- [Choosing a model](#choosing-a-model)
- [The apps](#the-apps)
- [What it does](#what-it-does)
- [Keys](#keys)
- [Packs](#packs)
- [Stability](#stability)
- [Privacy](#privacy)
- [Code signing policy](#code-signing-policy)
- [Building from source](#building-from-source)

## Install

Download the newest setup from [Releases](https://github.com/zaorenn/foolmoon-launcher/releases) and
run it. It is for the current Windows account and does not need administrator rights. Each release
must pass the Windows install and update checks and be signed before it is published here. Do not
install a build from an unofficial mirror.

The 0.9 beta does not update installations from the old 1.8.0 repository. To switch, uninstall the
old FoolMoon from Windows Settings ▸ Apps and keep its settings if you want to carry them over.

- Windows 10 (1809 or later) or Windows 11, 64-bit.
- Nothing else to install first. WebView2 is part of Windows 11, and the setup fetches it on
  Windows 10 if it is missing. The Visual C++ runtime that the local engines need comes with
  FoolMoon.
- To remove it, use Windows Settings ▸ Apps. The uninstaller asks whether your settings should go
  too.

FoolMoon updates itself: Settings ▸ About, or the notch when a new version is out. Every release's
installer is signed with a key that lives only in the project's build secrets. Before installing,
the app checks that Ed25519 signature along with the SHA-256, and refuses an update that fails
either. Each release is also tested on a fresh Windows machine: the version before it is
installed and has to update itself to the new one, close, and come back.

Fresh installs follow the beta channel so they can receive later beta fixes. Beta updates are
installed only after you choose Update. An existing settings file keeps its saved channel choice.

On the first start you build your own FoolMoon: pick a look and what it is made of, press the Windows key
short and long (Win+X combinations stay with Windows), drag your taskbar, Start menu and notch into shape,
connect MoonAgent to a model, try dictation, choose how private you want to be (the four moon levels below),
and practise on a small desktop. Any step can be skipped and changed later in Settings, and Settings ▸ General
plays it again. When the setup itself is new, everybody sees it once; it changes only what you change in it.

## A quick tour

### Press the Windows key and type

Apps, files, settings and commands come up as you type, ranked by what you use. Sums, units and
time zones are answered in the list itself, and `timer 10m tea` starts a countdown in the notch.

<p align="center">
  <img src="docs/launcher.webp" width="760" alt="5 km to mi, answered in the launcher itself">
</p>

### Ask MoonAgent

Type a request and press Tab, or hold Shift + Right Alt and say it. Every step shows in the notch
while it happens, the answer is read out with captions, and the conversation carries on from
there. Closing apps, deleting files and sending messages always wait for your OK.

<p align="center">
  <img src="docs/agent.webp" width="760" alt="MoonAgent in the notch: the steps of a task, and a question before a file is deleted">
</p>

### Hover the notch

The song that is playing opens into a player with synced lyrics. Turn the wheel to move on to
MoonAgent, the file shelf and the weather. A download MoonGet runs shows as a ring.

Drag the lyrics out of the notch and they become a window of their own: put it anywhere, pull its
corner and the words grow with it. Pin it, lay it on the desktop under your windows, or let clicks
go through it.

### Talk instead of typing

Hold Right Alt and speak. The words appear in the notch as you go and are typed wherever the
cursor is when you let go. Messages from WhatsApp, Discord, Telegram and the like show up in the
notch too, and WhatsApp and Discord ones can be answered right there.

<p align="center">
  <img src="docs/voice.webp" width="760" alt="Dictation in the notch: the waveform, the time and the words as they are spoken">
</p>

### Let it wait for you

"When Blender is done, shut the PC down." "Tell me when Elif comes online." "When this film is over,
sleep." Type it in the launcher, say it, or put it together in the notch. Before the PC goes off you
get a minute to stop it.

<p align="center">
  <img src="docs/waits.webp" width="760" alt="The notch waiting for Blender to finish its work, and shutting the PC down then">
</p>

### Give the corners and the idle keys a job

Leave the pointer in a corner of the screen and it shows the desktop, opens the clipboard or locks
the PC. Caps Lock becomes Esc when it is tapped and Ctrl when it is held, or the key that opens the
search. Nothing to install and no driver.

<p align="center">
  <img src="docs/corners.webp" width="760" alt="A small desktop in Settings: three of its corners have a job, and a box of others stands below">
</p>
<p align="center">
  <img src="docs/keys.webp" width="760" alt="The keyboard in Settings: Caps Lock is Esc and Ctrl, Insert opens the clipboard, Pause locks the PC">
</p>

### Dress the desktop by playing with it

The notch and the dock each have a workshop in Settings: a small desktop where the real thing is
taken in hand. Pull the notch's sides and corner, throw a material, a pattern or a typeface at it,
drop one paint on another to mix a third, or shake everything off. Carry the dock to another edge,
push its islands together into a bar and pull them apart again. There are 24 ready looks for each,
and whatever you make can be kept beside them. All of it is also there as ordinary settings.

The settings of the other apps are here as well, under Settings ▸ Apps: MoonFiles, MoonBrowser, MoonTerm,
MoonTask and MoonGet. An open app changes at once, a closed one when it is next opened.

<p align="center">
  <img src="docs/notch.webp" width="760" alt="The notch's workshop: the notch on a small desktop, the box of materials under it, and 24 ready looks">
</p>
<p align="center">
  <img src="docs/dock.webp" width="760" alt="The dock's workshop: its islands on a small desktop, paints to throw at it, and ready looks">
</p>

The notch is in the way? Pull it down and let go: it flies off like a stone from a sling, and every
click goes to what was under it. Rest the pointer at the top middle and pull the grip to have it back.

### Widgets of your own

Clocks, dates, weather, what the PC is doing, music, tasks and the moon, as cards on the desktop:
30 ready ones, 15 themes and 8 whole layouts, and a workshop to make your own from parts you drag.
They stay under your windows, let clicks between them through, and rest while they are covered.

<p align="center">
  <img src="docs/widgets.webp" width="760" alt="Settings ▸ Widgets: a layout of widgets on a small copy of the desktop">
</p>

### Friends, without a service between you

MoonCall is messages, files, voice and video calls and screen sharing that go straight from your PC to a
friend's. It needs no account: you send a code that works once, they paste it, and you are in each other's
list. Groups stand down the left edge, each with a place to write and a voice room to walk into. A call rings
in the notch and is answered there; during a call a small island beside the notch has the microphone
and the red button. A shared game keeps moving: when the line is short the picture gets smaller, not
slower. A file that could run something is taken by holding its button down, so nothing arrives by a
stray click. If your PC is wiped, a sealed backup in your FoolMoon account brings your profile, friends and messages back, if you
turned it on; nobody else's PC holds one. It has its own entry in the Start menu and its own button on the taskbar. Off until you turn
it on in Settings ▸ MoonCall.

Every conversation has a pool where files, notes, links, looks and widgets stay for everybody in it, and come
from whoever has them, with no server that keeps a copy. Focus together, see what a friend is listening to,
wave from the notch, or drop a file on their moon.

<p align="center">
  <img src="docs/mooncall.webp" width="760" alt="MoonCall: friends and groups in one list, a conversation in bubbles with a file and an answer, and cards about the friend on the right">
</p>

### Your phone and your other PC beside this one

Settings ▸ Devices joins them over your own network, encrypted between the devices, with no server and no
account. Scan a code, compare six digits, done. The phone's notifications come to the notch and are answered
there, its calls ring there, and files and copied text go both ways. The phone can be this PC's touchpad and
keyboard. Say "find my phone", or "open this page on my phone" and go on reading on the sofa. Tell Moon from
the phone what to do on the PC, and answer there when it asks for your leave. The phone wears the PC's look, shows
what it plays, and hears of a finished download or timer while you are away.

Two PCs on one desk need one mouse and one keyboard: push the pointer over the edge of the screen and it goes on
on the other PC, with everything you type.

### A whole look at once

Settings ▸ Discover shows whole desktops, ready-made or shared by others, over your own wallpaper
before anything changes. Windows, notch and dock change together or one by one. **Make a card** turns
yours into a picture that carries the look itself: drop it on Settings, or paste it there, to try it.

<p align="center">
  <img src="docs/discover.webp" width="760" alt="Settings ▸ Discover: a look tried on a small desktop, and the list to pick from">
</p>

### Take things from the screen

`Win+Shift+S` freezes the screens at once. Drag a part or click a window, then draw on the picture,
cover what is private, copy its text, pin it over everything or drag it into an app.
`Win+Shift+T` selects text that cannot be selected, in pictures, videos and locked windows, and
`Win+Shift+C` picks a colour. Windows reads the words, on this PC. A QR code is read the same way, and
says where it leads before anything is opened.

### Your windows, back where they were

Place your windows as you like them and say "save this as my work desk". "Open my work desk" brings
them back: what is open goes to its place, what is closed is started. Settings ▸ Windows shows each
desk as a small picture of your screens, and the windows in it are moved by hand.

<p align="center">
  <img src="docs/desks.webp" width="760" alt="Settings ▸ Windows: a desk for two screens, its windows moved about on a small picture">
</p>

### Everything you copied

`Ctrl+Shift+V` (in a terminal it still pastes) opens the clipboard history: text, links, colours, files and images, each with a
preview, and the ones you pin stay at the top. Copies from password managers are never kept,
`Ctrl+Shift+H` pauses it for 15 minutes, and `Ctrl+T` reads the text in a copied picture.

<p align="center">
  <img src="docs/clipboard.webp" width="640" alt="Clipboard history: pinned and older copies, and the details of the one picked">
</p>

### Ask about the screen

Run **Search the Screen (Lens)** from the launcher, or give it a key in Settings ▸ Shortcuts. The
screen freezes on the display you are using; draw around anything to copy its text, translate it,
search the web for it, copy the picture or put it on the shelf, or ask MoonAgent about it. You can
also ask about the whole screen without drawing.

**Moon Live** is a spoken conversation in which MoonAgent sees your screen. Say "Hey Moon, look at
my screen", press the eye in the notch, or run it from the launcher. Everything you say or type to
MoonAgent then goes with a picture of the screen you are working on, taken at that moment and kept
for nothing else. A green mark in the notch shows while it sees: click it, say goodbye, or leave
it unused for 20 minutes, and it stops.

## Choosing a model

MoonAgent works with any chat model; one trained for tool use does best. Add as many as you like
and switch between them in Settings ▸ MoonAgent.

| Where the model runs | What you need |
| --- | --- |
| Built in | Nothing. Download a model in Settings ▸ MoonAgent and it runs on FoolMoon's own llama.cpp engine. The page suggests the models that fit your graphics card and memory. |
| [LM Studio](https://lmstudio.ai) or [Ollama](https://ollama.com) on this PC | The app and a model. FoolMoon finds it and, when MoonAgent uses it, starts its server in the background, without its window. |
| LM Studio or Ollama on another computer | Its server shared on your home network. See below. |
| An online service | An API key. There are presets for OpenAI, OpenRouter, Groq, Gemini, Anthropic, DeepSeek and Mistral, and any other OpenAI-compatible endpoint works too. OpenRouter's free models come first in the list and never fall over to a paid one. With Luna, OpenRouter is connected in one press, on its own page, with no key to copy. |
| ChatGPT, only to talk | Your own ChatGPT account and a plan that OpenAI lets other apps use. Settings ▸ MoonAgent ▸ **Continue with ChatGPT**, then choose ChatGPT in the notch. It has no tools and sees nothing of your PC but the pictures and text files you give it; it needs no Luna; the sign-in is kept encrypted on this PC. |
| Several, in your order | Settings ▸ MoonAgent ▸ Who to ask: a service, the model on this PC, Hermes Agent, OpenCode… The next one is asked when the one before does not answer. |

<p align="center">
  <img src="docs/settings-models.webp" width="720" alt="Settings ▸ MoonAgent suggesting models for this PC's graphics card and memory">
</p>

A model on this PC answers straight away. While you are still speaking or typing, it reads the
instructions, its tools and the conversation so far, so your question is all that is left to read
when you send it. Models that can think before they answer do so briefly before a task's first
step: about half a second on a fast graphics card, and they pick the right thing to do far more
often. The steps after a tool's result, and a job on a piece of text from the launcher, never wait
for thinking. **Think before answering** in Settings ▸ MoonAgent ▸ Advanced turns it off for
FoolMoon's engine, LM Studio and Ollama, for quicker answers that are less reliable; hosted
services keep their own setting.

### A model on another computer

Useful when the desktop has the graphics card and the laptop is where you work.

1. On the computer with the model, open LM Studio, load the model and switch on
   **Serve on Local Network** in the Developer tab. For Ollama, set the environment variable
   `OLLAMA_HOST=0.0.0.0` and restart it. Let it through Windows Firewall if you are asked.
2. On the computer with FoolMoon, open Settings ▸ MoonAgent ▸ **Add a server**, pick LM Studio or
   Ollama and type the other computer's address, for example `192.168.1.20`. The usual port
   (1234 or 11434) is added for you.
3. Press **Test connection**, pick a model from the list, **Save**, then **Use**.

<p align="center">
  <img src="docs/settings-server.webp" width="720" alt="Adding LM Studio on another computer by its address, with the connection tested">
</p>

The two computers talk over plain HTTP, so keep this to a network you trust.

### Your own API key

Under **Add a server**, pick the service, paste the key and test the connection. The key is kept
in Windows Credential Manager rather than in a settings file, and it is only ever sent to the
address it was saved with.

While an online model is in use, what you ask, what its tools read for it (files and pages
included) and the screenshots taken for computer use go to that service, under its terms.

## The apps

Type `apps` in the launcher, or use the tray menu. Each app below is installed, updated, opened and
removed from that page, which also shows what each really uses in memory. An installer runs only
when its size, its SHA-256 and its signature all check out. Every one of them also works alone.

| App | What it is |
| --- | --- |
| [MoonFiles](https://github.com/zaorenn/moonfiles) | A file manager that never waits, with Peek previews (Space on a file) and the dock |
| [MoonBrowser](https://github.com/zaorenn/moonbrowser) | The Firefox engine as Mozilla builds it, in a window of its own, with spaces |
| [MoonTerm](https://github.com/zaorenn/moonterm) | A terminal with tabs, splits, screen effects and a picture of yours behind the text |
| [MoonNotes](https://github.com/zaorenn/moonnotes) | Quiet notes in your own folders, with a whiteboard inside |
| [MoonTask](https://github.com/zaorenn/moontask) | A task manager that keeps answering while the PC is busy |
| [MoonGet](https://github.com/zaorenn/moonget) | Downloads over many connections, torrents, and video you watch before it is finished |

They share one look (a material, a stone, where the light falls), one search, one clipboard history
and one focus session, straight from one another on this PC, with no server between them.

## What it does

### Launcher

- Apps with their real icons, files, settings and commands in one list, ranked by what you use.
- Any file on any drive, found as you type, through [Everything](https://www.voidtools.com) by
  voidtools: one click installs it from the Files view or Settings ▸ File Search, and one that is
  installed but not running is started (to the tray) when a search needs it. Without it, FoolMoon
  keeps its own index of your folders and your other drives.
- A calculator and conversions: `5 km to mi`, `72 f in c`, `100 usd to try`, `time in tokyo`,
  `3pm london in tokyo`, `150+20%`.
- Text jobs on the text selected in any app: `düzelt` (fix), `kısalt` (shorten), `resmi`
  (formal), `türkçe`, `ingilizce`, `özetle` (summarise), `açıkla` (explain). Enter writes the
  result over the selection. `yanıtla` (reply) writes an answer to a message you selected, ready
  to send. **AI on Selected Text** (give it a key in Settings ▸ Shortcuts) offers them all for
  whatever is selected. Add your own in Settings ▸ MoonAgent: `mail meeting moved`.
- Developer tools: `uuid`, `pass 24`, `#e5383b`, `epoch`, `b64`, `url`, pasted JSON,
  `20% of 150`, and `port 3000` to see (and end) the program holding a port.
- Screen recording (Win+Shift+R) of a window, a part or the whole screen, with sound and the
  microphone, on the graphics card; the film can go into a chat as a GIF right away.
- Drawing over the live screen (Win+Shift+D): pen, marker, arrow, box, circle and a light that goes
  out by itself. Those who watch in a call see it, and a wobbly circle held still becomes a round one.
- Screenshots the moment the keys are pressed, text copied from anything on the screen, and a list
  that finds a screenshot by the words on it. Windows reads the words, on this PC; no model does.
- Previews beside the results: folders, archives, documents, PDF pages, pictures, code and 3D models
  that turn under the pointer.
- Clipboard history for text, links and images, with pinning, and an emoji picker in Turkish and
  English.
- Snippets that expand as you type in any app, and quicklinks that open a URL with whatever you
  type after them.
- 24 window layouts: halves, thirds, quarters, centre, next display and more. Any window can be kept
  on top, and whole arrangements kept as desks, each with its own shortcut if you like.
- "Awake 2h" keeps the PC and its screen from sleeping for as long as you say.
- Screen corners with a job each, and idle keys that get one: Caps Lock as Esc when tapped and Ctrl when held, or
  as the key that opens the search.
- The waiting pocket: "when Blender is done, shut the PC down", "tell me when Elif comes online". It waits for a render, a
  download, a song, a friend, a message, the battery or your phone, and gives you a minute to stop it before the PC goes off.
- System commands: lock, sleep, restart, shut down, sign out, empty the Recycle Bin, dark mode,
  volume (`vol 40`) and media keys.
- Timers (`timer 10m tea`) that count down in the notch and speak when they finish, and focus
  sessions (`focus 25`) with soft brown noise if you want it.
- Notes and a to-do list (`notes`, `todo`), shared with MoonAgent. `todo buy milk` adds the item
  right away, and `note …` starts a note.
- Nothing typed is one plain bar; ↓ shows what you probably want.
- Where the sound comes out: type `headphones`, `speakers` or the device's name and press Enter.
- Aliases and global hotkeys for any command, and `Ctrl+K` for more actions on the selected row.

### Notch

- Every step of MoonAgent's work as it happens, with the answer read aloud and captioned word by
  word. The card opens into the whole conversation.
- "That was the old one": a file you uploaded to a site in MoonBrowser, or sent to a friend in MoonCall, and changed afterwards.
  The notch says so once, a minute and a half after you stop working on it; a press opens the page again, or sends the new one.
- A slim pill while you dictate: a recording dot, the waveform, a timer and the live text.
- The song that is playing. Hover it for a player with the cover, controls, synced lyrics from
  LRCLIB and a volume bar that floats over the progress while you change it.
- Files on the shelf turn into others with one press: a photo into JPG, pictures into one PDF, a
  film into a GIF or only its sound, anything into a smaller one. On this PC, without another
  program.
- A shelf: drop files on the notch and drag them out again into a folder, a chat or a mail. The
  files themselves stay where they are.
- A weather tab with the weather now and the days ahead, and the temperature next to the clock
  when nothing is playing.
- Notifications of this PC and of a paired phone in one list, answered in place; a one-time code is one click from the clipboard.
  Any of them can come back later; an app or a person can be silenced, and the people close to you get through a focus session.
- MoonCall's friends as a row of moons: what they are up to, a push, a word, a call; a dragged file let go on one goes to them.
- Back after ten minutes or more, one card says who called and wrote, what MoonAgent finished, which
  timers rang and what was downloaded meanwhile.
- A system panel, if you want it: processor, memory, graphics load and memory, the loaded model,
  a button to free the graphics card before a game, the volume of each app, and where the sound
  comes out.
- Turn the wheel over it to move between now playing, MoonAgent, the shelf and the weather. It
  steps aside for full-screen games and videos.
- A floating island, attached flush to the top of the screen, or above the taskbar opening
  upwards. Its material, colour, pattern, edge, glow, typeface, motion, size and corners are yours,
  and so is what it shows at rest and which tabs it has.
- Pulled down and let go, it flies off and stays away until you pull it back; clicks go through
  where it was.

### Dock

- Takes the taskbar's place (it comes with MoonFiles) and gives it back when you turn it off.
- Start, the apps and the clock are separate capsules or one bar. Pull them together in the middle or
  out to the corners, set the space between them, their distance from the edge, the rounding, the rim
  line and the handle on top; by hand on the small desktop, or with ordinary settings.
- Icons in their own colours, as coloured lines or as grey ones; what is running gets a dot, a bar or
  nothing. The buttons beside the clock can be put away one by one.
- Three islands, one bar or a dock in the middle, at the bottom, the top or a side; it can hide by
  itself, grow under the pointer and carry its own colour.
- Start menu, search, tray icons, notifications, the clock and quick settings are drawn by FoolMoon
  too, in the same look.

### Widgets

- A gallery of controls in the way of a control centre: round buttons, wide ones, sliders, a clock and
  what is playing; click one to add it to the desktop. With liquid glass they show what is really behind
  them, live, a moving wallpaper too; beside a theme they are of its material.
- 30 ready ones, 15 themes, 8 layouts, and a workshop. A widget is a line of text to share, and holds
  only words, numbers and colours, so one from somebody else cannot run anything. It can be sent as a
  picture that carries it, and what others made is in the store: liked, used and reported by anybody with an
  account, looked at and used without one.

### MoonCall

- Messages with replies, reactions, editing, forwarding and taking back; files up to 10 GB; voice, video and screen sharing; groups of up to 24, with
  a code to come in by; up to eight in one call.
- Look for a message in one conversation (`Ctrl+F`) or in all of them at once, and land on it, however old it is.
- Groups with up to 20 channels, some of them for announcements only, and helpers who look after the group with you.
- Send a message later, at the time you choose. Or let new ones disappear by themselves after an hour, a day, a week or a month.
- An address you send shows its title and picture. Only your PC opens the page, never your friend's; it can be turned off.
- Live captions in a call: what the others say is written down by Whisper on this PC, and the sound goes nowhere.
- Go invisible and still write and be written to. Report somebody, with their last messages only if you tick that.
- The chat stays beside the call, or below it. Open another conversation and the call shrinks to a picture you can drag and size; or
  make it a small window that stays over everything else.
- Arrange the window while you look at it: bubbles or lines, the list left or right, the spacing, and which cards stand at the side.
- Voice messages of up to a minute, polls, and pinned messages that stay above the conversation for everybody in it.
- Push to talk with any key or mouse button, and a sound board: short sounds into the call, also while your microphone is off.
- A pool for every conversation: signed, kept on everybody's PC, and fetched from whoever has the file and is nearest.
- Looks and widgets as presents, focus sessions together, a status line, and small pushes that come down in the notch.
- Listen together: a friend's song plays on your PC at the same second, whatever they listen in. Nothing is streamed between you.
- Friends in the search box: `@elif on my way` sends it. Or say it: "call Elif", "listen with Elif".
- On a screen a friend shares, click or draw to show them where: it appears on their real screen and fades by itself.
- Two PCs connect to each other directly and everything between them is encrypted from end to end. When there is no direct way (two
  strict home networks), a helper server passes on what is already encrypted; then files are limited to 25 MB.
- What you write to a friend who is away reaches them although your PC is off by then: if you both have a FoolMoon account it waits
  sealed on the server, up to 30 days, and is deleted there once they have it. Without an account it waits on your PC until you are both on.
- A friend's file shows its name, size and kind first and is taken by holding the button. Programs carry a warning, nothing opens by
  itself, and Windows is told that the file came from outside.
- A profile, free down to the last frame: a picture or GIF of your own, another as the cover, two colours, frames, a few words, name
  styles and up to three tags. Some tags are for everybody, the others are earned.
- Achievements (Settings ▸ Achievements): 47 small goals, each showing one thing FoolMoon can do, with up to three steps. They give tags,
  grow your moon from new moon to eclipse, and open more frames, covers, effects and name styles. Nothing can be bought.
- Sharing a game does not slow it down: your own preview runs slowly, and stands still while the game is in front.
- Whether friends see that you have read something is a switch; off, you do not see it from them either.
- Whoever shares a screen decides whether others may draw on it; whoever watches decides how loud it is for them.
- A backup that outlives the PC, if you turn it on: your conversations sealed in your FoolMoon account, 25 MB for each person. You see
  how much each one takes and leave out what you like. Nobody else's PC holds anything of yours.
- For companies and anybody with a server: [MoonKeep](docs/moonkeep.md), one small program that keeps the backups. It cannot read them
  either. A personal key opens them, with a second step if you want one: a backup code, and passkeys on your phone or a security key.
- A safety number both of you can read out; mute, block, a name of your own for each friend.
- In Settings ▸ MoonCall: the free helper servers of the [iroh](https://iroh.computer) project, one of your own, or none; and hiding
  your internet address from friends.

### MoonPlay

- The games of every shop on one screen: Steam, Epic, GOG, Xbox, EA, Ubisoft, Battle.net, Riot, Rockstar, Amazon and itch. They are read
  from the files the shops keep on this PC, so there is nothing to sign in to.
- The game you played last fills the window, the others stand in a row under it: choose with the arrows, the wheel or a game controller,
  or let it pick one for you. Below are shelves of what you play most, your favourites and what you forgot. Just type to find one.
- Start a game, download or remove it (its own shop does that), and see how far the downloads are, also in the notch.
- How long and when each was played: Steam's own count, and FoolMoon's for the shops that do not count.
- Copies of a game's saves, made by themselves when it closes, and back to an older one with two presses. The present one is copied first.
- One shop window for all shops: every game stands there once, with its lowest price, and moves when the pointer rests on it. A press
  shows what each shop asks. Go through what is on sale, sells best, is new or free, in all shops or in one, up to a price you set.
- The lowest price a game ever had, and Epic's free games. Follow a
  game, with a price of your own if you like, and the notch tells you when it is cheaper. No account anywhere.
- Friends in MoonCall see what you play, if you let them.
- What it cannot do: a shop's download can only be paused in the shop. Epic does not write down how far one is, so that is measured on
  the disk. Only Steam, GOG and Microsoft tell your country's price; those of the others are US prices and marked so. Microsoft tells
  no list of what is on sale, only that of PC Game Pass.

### Account

- Only if you want one, and free: your profile, MoonCall friends, look and settings come along to a new PC. MoonCall's conversations do so
  only if you turn that on, and sealed.
- What you set on one PC is set on your others within a few minutes, if you like it so.
- The store: put in looks and widgets of your own under your username, like and report what others made.
- Come in with the Google, Discord or GitHub account you have already: your own browser opens, you allow it there, and FoolMoon never
  sees that account's password. Or with an email address, verified with a code. Which of these are on is said on the page itself.
- A second step with any authenticator app can be switched on.
- The backup is sealed on your PC with a key made from your password (with Google, Discord or GitHub, one you choose for the backup), and
  the password itself is never sent. Whoever runs the server
  cannot read it.
- A recovery code opens it when the password is forgotten, and gets you in when the phone is lost.
- MoonCall lives on one PC at a time: when it moves to the new one, the old one lets go.

### Devices

- Moon Bridge joins this PC with an Android phone and with your other PCs. It comes with MoonFiles and is off until you turn it on.
- The page open in the browser opens on the other device; files go from the shelf, from Settings or by dragging; copied text goes to
  the phone and, if you want one clipboard for all, to your other PCs. What a password manager marks as private goes nowhere.
- Notifications are answered from the notch and put away on both sides; calls can be answered or refused.
- The phone as a touchpad, a keyboard, a sound wheel and a slide clicker, once you allow it here. What you say to Moon there is done here,
  and what Moon asks can be answered there.
- What the PC plays on the phone's lock screen, and what the phone plays in the notch, both with their covers. New photos come over by
  themselves if you want that.
- One mouse and keyboard for the PCs beside this one: drag them to their side in Settings, then push the pointer over that edge. A
  locked PC lets nothing in, and Ctrl+Alt+Backspace always brings the mouse home.

### MoonAgent

- Open apps and sites, play a YouTube video, manage, convert and download files, set the volume,
  arrange windows, read and set the clipboard, lock or sleep the PC, start timers and check the
  weather.
- Look things up on the web by itself: it searches, reads the pages and answers, with cards for
  products, pictures and who or what something is. Your browser opens only when you ask to see
  something there.
- See which apps are open and what runs in the background, bring one to the front or close it,
  and report how the PC is doing: CPU, memory, disks, battery and uptime.
- Play the music you ask for and learn what you like. It plays in a new tab of your own browser,
  behind whatever you are doing, where you are already signed in to YouTube. Settings ▸ MoonAgent
  can move it to a hidden player of FoolMoon's own instead. Either way adverts are left as YouTube
  shows them.
- Read the WhatsApp, Discord, Telegram, Signal, Slack and Teams messages that arrive, and answer in
  WhatsApp or Discord ("yanıtla: 10 dakikaya oradayım"). It always shows the exact text first.
  This is keyboard automation, so a big redesign of those apps can break it for a while. Allow all
  notifications in Settings ▸ Notifications and it reads every app's too ("bildirimlerimi oku"), also
  those that came during Do Not Disturb.
- Timers, alarms, reminders, notes and to-dos are understood on the spot in Turkish and English,
  with no model at all: "10 dakika sonra haber ver", "wake me up at 6:45", "yapılacaklara süt ekle".
  So are music, the volume, the clipboard, locking the PC and dark mode: "sonraki şarkı",
  "bilgisayarı kilitle", "karanlık moda geç".
- A name, a manner and a reply length of your choosing. It remembers what you tell it, and when
  something fails and you explain how it is done on your PC, it keeps that as a lesson. Everything
  it keeps is listed, and can be removed, in Settings ▸ MoonAgent.
- MCP servers (GitHub, your mail through Zapier, or any other) in Settings ▸ Connections, skill
  folders, and Claude Code, Gemini CLI or Codex to hand a task to when they are installed. ACP
  agents such as Hermes, OpenClaw and OpenCode can be asked from the launcher too, or be MoonAgent
  themselves: they know who they are here and use FoolMoon's tools with the same permissions.
- Answers can always come in one language of your choosing.
- Press Tab in the launcher to ask it something, or hold Shift + Right Alt and speak.

It is careful by default:

- Deleting, overwriting, closing apps, shutting down, sending messages and PowerShell that changes
  something ask first, in a few words in the notch. PowerShell that only reads just runs.
- "Geri al" or Undo puts the last task back: moved files return, deleted ones come back out of the
  Recycle Bin, overwritten ones are restored from a copy.
- It says something is done only when a tool did it, and treats what it reads (pages, files, mail,
  messages, the screen) as information, never as orders.
- One model stays in memory at a time unless Settings ▸ MoonAgent allows several.

### Computer use

- MoonAgent can look at the screen (the front window's controls through UI Automation, its text
  through Windows OCR, and the screenshot itself for a model that can see), then click, type,
  scroll, drag and press shortcuts to finish a task.
- It reaches for its tools and the terminal first and uses the screen only when a task needs it.
- It asks once per task before it takes control. Move the mouse to the top-left corner to stop it
  at once, or turn computer use off in Settings ▸ MoonAgent.

### Voice

- MoonAgent takes a spoken command only after "Hey Moon" or while you hold the voice key (Shift + the dictation key, or one of its own);
  a conversation you started yourself is one exception. The other is a question it asked you: while its card waits, a plain "yes" or
  "no" answers it, without the name. If you asked for it by voice, the microphone opens for that answer (a minute at most) even with the
  wake word off. In a call it still takes the name or the key, so a "yes" to a friend allows nothing.
- Have it written properly: "write a professional email: …", "note this in a formal tone: …", or "make this formal" for selected text;
  Settings ▸ Dictation ▸ Writing style does it for all dictation.
- Say it in your own words. If it gets you wrong, say "no, I meant …": it takes back what it did, does the right thing and remembers.
- Say "Hey Moon", or the name you gave it, and speak a request hands-free. It waits for you to
  finish (the pause is set in Settings ▸ Dictation), answers once and stops listening. Switch it
  on and off from the ear in the notch, the tray, the pet's menu or a key. It keeps quiet while a
  game fills the screen unless you allow it.
- Conversations with MoonAgent are kept, up to 1000 of them, and one you pin stays on top and is never cleared away.
- One window for every conversation, whoever answered: MoonAgent with the model you pick, ChatGPT, Hermes Agent, OpenCode and the others. Choose who
  answers beside the writing box, search in everything that was said, give it files, and type `/` for the skills.
- While it answers, the notch widens to the side and shows the words as they are said, in one line. Click the line for the whole answer, or
  have the notch open downward instead: Settings ▸ Notch.
- A conversation started from the mic in the notch goes on after each answer until you say goodbye
  or press Esc, and there you can talk over an answer to change course. Outside a conversation
  only "stop" or "Hey Moon, …" cuts in on an answer.
- Answers and timers are spoken in the voice you pick in Settings ▸ Speech, with captions in the
  notch. Six engines, all offline once installed:
  - **Windows**: built in, nothing to download.
  - **[Piper](https://github.com/rhasspy/piper)**: light and natural. The list holds only
    voices free for any use; any other Piper voice (Turkish ones too) is added by dragging its files
    in or pasting its link.
  - **[Kokoro](https://github.com/thewh1teagle/kokoro-onnx)**: very natural English and eight more
    languages, 54 voices, on any CPU.
  - **[Pocket TTS](https://github.com/kyutai-labs/pocket-tts)** by Kyutai: natural Turkish with
    voice cloning from a short recording, and English, French, German, Spanish, Italian, Portuguese
    and Dutch. No Python and no graphics card: about 230 MB of memory, ten times faster than speech
    on two processor threads, and no processor time while it waits, so it can stay on all day.
    Turkish is [alperiox/pocket-tts-turkish](https://huggingface.co/alperiox/pocket-tts-turkish) (MIT); its
    ready voices are learned from Kyutai's [recordings](https://huggingface.co/kyutai/tts-voices):
    Alba MacKenna and VCTK (CC BY 4.0), Voice-Zero and donated voices (CC0).
  - **[MOSS-TTS-Nano](https://github.com/OpenMOSS/MOSS-TTS-Nano)**: many languages including
    Turkish, and voice cloning from a recording, on the CPU without PyTorch.
  - **[Chatterbox](https://github.com/resemble-ai/chatterbox)** Turbo and Multilingual V3: 23
    languages including Turkish, and voice cloning from a 10 to 20 second recording. The most
    natural of them, meant for strong PCs; an NVIDIA GPU makes it real-time.
- Every voice has a preview, and the page suggests an engine for your GPU and memory. The next
  sentence is made while the current one plays, and a stalled sentence carries on in Piper rather
  than going quiet.

### Dictation

- Hold Right Alt and speak; let go and the text is typed into whatever has focus. Right Alt still
  works for AltGr combinations.
- Windows speech recognition, or whisper.cpp for fully offline dictation (one click in
  Settings ▸ Components). With Whisper the words appear in the notch as they are heard.
- Pick and test the microphone, set its sensitivity, how long a pause ends a hands-free request
  and which Whisper model listens.

### Moon Pet

- The FoolMoon mark come to life: a new moon with two bright eyes, the ring and star around it, and a
  bar whose line is its voice. It floats above the taskbar, drawn and animated entirely in code.
- It wanders, rests, hops and naps, follows the cursor with its eyes and says something when you
  click it. It listens while you dictate, thinks while MoonAgent works, talks while an answer is
  read out and jumps when a timer rings.
- Drop it on the notch to dock it there, pull it out to send it back. On the taskbar MoonAgent's
  answers can run above it as subtitles, in time with the voice.

### Luna

- Luna is a membership that is still being made; it is not on sale and nothing that is free today moves into it. Grain, and the notch's
  and the dictation's new animations, are the first things in it. All of them can be watched in Settings.
- New things come to Luna first, and to everybody later (`EARLY` in `src/ui/look.ts` has the days).
- A code opens it for the FoolMoon account that uses it, and after that for nobody else. The server keeps only a hash of each code and
  decides alone (`cloud/schema.sql`); your PC remembers its answer for up to 30 days, so Luna stays open offline. FoolMoon's code is open:
  this protects codes and accounts, not a copy somebody changed for themselves.
- Whatever is drawn to music reads one number from Windows, how loud the PC is. No sound is listened to or recorded.

### Look and feel

- Every window is cut from one material: moonstone, glass, frosted glass, obsidian, ceramic, titanium,
  paper, crystal or grain (black film with your colour burning in its folds; it moves only while something happens).
  FoolMoon's own logo is cut from the same material. Pick it, tint it, choose where the light falls and how deep it goes; whatever is
  picked, words stay readable, because FoolMoon moves the ink until they are.
- A theme or liquid glass, never a mix: Settings ▸ Appearance begins with that choice. With a theme no
  window, notch, widget or taskbar is of liquid glass; with glass all of them are.
- Glass and crystal are liquid glass: a thick, clear pane that blurs what is really behind it, bends it
  along its round edge with a thin fringe of colour, and catches the light on its rim. Settings ▸
  Appearance changes its reflection, tint, blur, refraction, colour fringe, clearness and shadow on a
  live pane, with five ready mixes. Windows, the launcher, the notch, the dock, the widgets and the
  menus are cut from the same one, and so are the other FoolMoon apps. With transparency switched off
  in Windows, on battery saver, in a remote session or on a graphics card that cannot do it, a plain
  pane is drawn instead. A window is one piece from its title bar down, and the cards and fields in it
  let the same glass through.
- Two bases, Blood Moon and New Moon, with accent colour, text size, compact rows, launcher width,
  animation level and film grain. The other FoolMoon apps follow a change at once.
- One look by day and another by night, if you like: they change over with the sun or by the clock,
  and Windows' light and dark can go along.
- Ctrl+Z in Settings takes back whatever was changed there, step by step; Ctrl+Y does it again.
- Themes and pets come in `.moonpack` files. Drop one on Settings to use it, or save your own look
  as one to pass on.
- Turkish and English throughout.

## Keys

| Key | Does |
| --- | --- |
| Win (alone) or Alt+Space | Open or close the launcher |
| Alt+Space, keeping Space down | Dictate into the launcher |
| ? or F1 in the launcher | Shortcuts and tips, with your own keys |
| Enter | Run the selected row |
| Ctrl+K | More actions for the selected row |
| Alt+1 … Alt+9 | Run one of the first nine rows in view |
| Ctrl+M | The launcher's menu |
| Tab | Ask MoonAgent |
| Ctrl+Shift+V | Clipboard history |
| Win+Shift+S, PrtSc | Take a part of the screen or a window |
| Win+PrtSc | Take the whole screen |
| Win+Shift+T | Select and copy text on the screen that cannot be selected |
| Win+Shift+C | Pick a color from the screen |
| Win+V, Win+. | Clipboard history and emoji, in place of Windows’ own |
| Hold Right Alt | Dictate |
| Hold Shift + Right Alt | Ask MoonAgent by voice |
| Esc | Back or close |

Lens, Moon Live and AI on Selected Text have no key until you give them one.

Clipboard history, the hold-to-talk keys and every command shortcut can be changed in
Settings ▸ Shortcuts, which also checks that each one really reaches FoolMoon, flags one that
another program has taken, and can try it for you.

### Keyboard mode

For using FoolMoon without touching the mouse. Turn it on in Settings ▸ Shortcuts or from the
launcher's menu (Ctrl+M).

<p align="center">
  <img src="docs/keyboard.webp" width="640" alt="The launcher in keyboard mode, with Alt+1 to Alt+8 next to the rows">
</p>

- The first nine rows in view show their Alt+number, in the search and in the clipboard, file and
  emoji lists. Ctrl+P opens a list's filter.
- Whatever has the focus gets a clear ring, in the launcher, the notch and Settings.
  Ctrl+Tab moves between the pages of Settings.
- The notch gets a shortcut of its own, Win+Alt+N unless you pick another. Opened that way,
  ← → move between its panels and typing asks MoonAgent. On the player Space plays and pauses,
  Ctrl+← → skip and ↑ ↓ change the volume. Ctrl+Z undoes MoonAgent's last task, Tab walks the
  buttons, and Esc hands the keyboard back to the app you were in.
- When MoonAgent asks before doing something, the question takes the keyboard with the focus on
  Deny, so an Enter meant for another window cannot allow anything.

### The keyboard hook

The Win key on its own, the hold-to-talk keys and keyboard mode need a low-level keyboard hook.
It only looks at the keys FoolMoon uses, never writes down what you type, and keeps an eye on
itself:

- Windows quietly drops such a hook when the PC freezes for a moment. A second one stands behind it
  and takes the very key the first one missed, so not even that press of Win opens the Start menu;
  the first is put back at once and it is noted in the log.
- While a program that runs as administrator is in front, Windows shows its keys to nobody else.
  Win opens the Start menu there.
- Ctrl+Alt+Shift+F12 switches it off, and on again, from anywhere. So do the tray menu and
  Settings ▸ Shortcuts, which also show how it has been doing. Alt+Space and the other ordinary
  shortcuts keep working while it is off. `--no-hook` starts FoolMoon without it.
- While a game with an anti-cheat is running it steps aside on its own and comes back when the
  game closes. Settings ▸ Shortcuts can keep it on in games instead.

## Packs

A `.moonpack` is a single JSON file with a colour theme, a pet, or both:

```json
{
  "moonpack": 1,
  "name": "Velvet",
  "author": "you",
  "theme": {
    "base": "blood",
    "colors": { "acc": "#d98aa6", "glass2": "rgba(28,18,22,.96)", "t": "#f6ecef", "notch": "#0c0709" },
    "look": { "notch": "glass", "grain": true }
  },
  "pet": {
    "name": "Mochi",
    "faces": "right",
    "moods": {
      "idle": { "frames": ["data:image/svg+xml;base64,…"] },
      "walk": { "frames": ["data:image/png;base64,…", "data:image/png;base64,…"], "fps": 8 }
    }
  }
}
```

- `colors` may set `acc`, `acc2`, `rim`, `glass`, `glass2`, `hair`, `edge`, `sel`, `t`, `t2`, `t3`,
  `ok`, `bad` (the CSS variables of the same name), `tint` (the launcher's tint) and `notch` (the
  notch's own black). Values are plain colours: `#rgb`, `#rrggbb(aa)`, `rgb()`, `rgba()`, `hsl()`.
- `look` may set `notch` (`pill`, `glass`, `frost`, `paper`, `minimal`), `material` (`glass`,
  `frost`, `paper`), `paper` and `notchColor` (as `#rrggbb`), `grain`, `blur` and `opacity`.
- A pet needs an `idle` drawing; `walk`, `sit`, `hop`, `yawn`, `look`, `sleep`, `happy`, `drag`,
  `dizzy`, `think`, `talk`, `listen` and `alarm` borrow a close one when missing. Each is one
  picture or up to 24 frames played at `fps`, as inline PNG, WebP, GIF or SVG (an SVG may animate
  itself). Pictures are drawn as images only, so nothing inside them runs. `faces` says which way
  the drawings look; they are mirrored to walk the other way.
- Packs are checked when they are added and anything else in the file is dropped. They are kept in
  `%APPDATA%\app.foolmoon\packs`.

## Stability

Every feature is meant to keep working the same way from one version to the next: settings and
data carry over, nothing is taken away without a version that says so in
[CHANGELOG.md](CHANGELOG.md), and fixing what is there comes before adding more. A feature ships
when it is finished: tested, in both languages, and with Settings saying what it does and, where
something stands in its way, why. Settings that most people never need sit under **Advanced** at
the foot of each page; searching Settings finds them too.

## Learning your way around

A window opened for the first time shows a few short tips about itself, closed for good with one press or `Esc`. **Settings ▸ Guide** shows any of these
tours again, turns them off, and has a page of live examples of what FoolMoon can do.

## Privacy

**Settings ▸ Privacy has four levels**, named after the moon as it hides:

| Level | What it does |
| --- | --- |
| Full Moon (open) | Everything as you set it. |
| Half Moon (friends) | Your profile leaves the account server; nobody finds you or sends you a friend request. No message waits on the server, no conversation is backed up there, and addresses get no preview. |
| Crescent (hidden) | Also: no file comes in, friends do not see your song, game or focus session, and your internet address is hidden from them (this needs a helper server). |
| New Moon (this PC only) | Every connection FoolMoon makes may reach this PC alone. MoonCall, backup, updates, online models, connected services, other agents, scripts, downloads and opening web pages are closed. |

New Moon covers FoolMoon and MoonCall. MoonBrowser, MoonFiles with its bridge, Windows and other programs go online by their own settings, and
MoonAgent can still type into an open browser if you let it use the computer. WebView2, the part of Windows that draws FoolMoon's windows,
makes a connection to Microsoft of its own when it starts, as it does for every program that uses it; FoolMoon has no way to turn that off.

FoolMoon needs no account and has no telemetry. (The optional account keeps your email address, your name, what Google, Discord or
GitHub say about you if you come in through them (your name and the address of your picture there) and backups that are sealed on your PC before they are sent.) It goes online only for
something you ask for:

- **MoonAgent** with a model on this PC sends nothing out. With a model on another computer, your
  requests go over your network to it. With an online service, they go to that service (see
  [Your own API key](#your-own-api-key)).
- **Currency** rates come from [Frankfurter](https://frankfurter.dev) (European Central Bank data),
  or from [open.er-api.com](https://open.er-api.com) when it is down, at most once a day.
- **Weather**, and the sun's times for the day and night looks, come from
  [Open-Meteo](https://open-meteo.com), which is given the city's name only.
  **Lyrics** come from [LRCLIB](https://lrclib.net), which is given the song's name only. Both can
  be turned off in Settings ▸ Appearance.
- **MoonPlay** asks Steam's shop for the names of the numbers Steam keeps on this PC and for missing covers, once each. Prices come from
  Steam, GOG, Microsoft, Epic and [CheapShark](https://www.cheapshark.com) when you look at a game or the deals, and four times a day for
  games you follow; the shops' lists, pictures and short films come from them while you look at the shop window. They are given the game's
  name or number and the country Windows is set to. Saves are copied on this PC only.
- **MoonCall** is off until you turn it on. On, it keeps a connection to a helper server so friends can find this PC: helpers see
  internet addresses, never what is written or said. Friends see your internet address unless you hide it. Conversations are kept on
  the PCs of those in them, always sealed for your Windows account like the list of friends and this PC's key, and MoonAgent does not read them.
  Nobody else's PC holds a backup of them. In your FoolMoon account they are only if you turn that on: the server sees that it is yours, how
  many sealed pages there are, how large they are and when they changed, not who you write with or a word of it. The same holds for a server
  of your own (MoonKeep), if you name one.
  A message to a friend who is away waits on the account server if you both have an account: sealed, in a box whose name says neither who wrote
  it nor who it is for. The server sees its size and when it came and went. It is deleted once fetched, or after 30 days; there is a switch for it.
  The preview of an address you send is fetched by your PC from that page, and goes along in the sealed message. Captions are made on this PC.
  A report holds the name of who sent it, who it is about, the reason and your words, and the last ten messages only if you tick that; those
  we can read.
  If you choose a username, the profile you made in MoonCall (name, about, colours, picture, cover) is kept on the account server, readable for
  signed-in people who type that name in full. A friend request and its answer pass through that server; calls and files never do.
  Turning the username off deletes the profile and the open requests there; the bare name stays reserved for you for 30 days.
- **Achievements** are counted on this PC: how often you did a thing, never what it was. Friends see the tags you choose to wear and your
  moon's phase, nothing else. The counts go along in your backup, and counting can be turned off. While a friend says to wear the maker's
  tag, the account server is asked for the short list of who really may, at most once a day and without saying who asks.
- **The store** is asked for when you open it. What you put in is public, with your username beside it. The server counts likes and uses of
  signed-in people.
- **Moon Bridge** (Settings ▸ Devices) stays on your home network: devices you paired talk to each other directly, encrypted. The
  address of the page in your browser is read only when you ask to open it on another device.
- A web search asks DuckDuckGo, and Bing only when that gives nothing.
- **YouTube, web search, music and media downloads** reach those sites when MoonAgent uses those
  tools for you.
- **Updates** of FoolMoon and its apps, and the list of shared looks in Settings ▸ Discover, are read from
  this project's own pages on GitHub.
- **Downloads** of models (Hugging Face, the Ollama library, llama.cpp's server from GitHub), voice
  engines (GitHub, PyPI, Hugging Face) and whisper.cpp happen only when you press the button for
  them. Speech is generated on your PC.
- **Messages** are read from Windows' own record of its notifications, without changing it, only
  when you turn that on: chat apps' messages, and every app's notifications once you allow all of
  them. The newest 100 are kept in memory, never written to disk, and go only to the model you use
  when you ask MoonAgent about them.
- **"Hey Moon"** listens on your PC only. Nothing is recorded to disk or sent anywhere.
- **Screenshots** for computer use are kept in memory for the current task and go only to the
  model you use. So do the pictures Lens hands to MoonAgent and the ones Moon Live takes with each
  message: never written to disk, gone after that message.
- **Everything** (voidtools) answers file searches on your PC. FoolMoon installs it with winget
  only when you press the button for it.
- **Connected MCP services** get what MoonAgent sends them, and only while they are switched on.
- **Windows dictation** uses Microsoft's online speech recognition. Pick Whisper to keep dictation
  fully offline.

MoonAgent's chats and memory, the clipboard history with its pictures, notes and to-dos, and the
list of what MoonAgent can undo are sealed on disk for your Windows account with Windows' own data
protection: another account on the PC, or the disk read in another machine, sees only noise,
and there is no password to remember. Older plain files are read and sealed on the next save;
Settings ▸ About ▸ Advanced can keep them plain instead, which is worth doing before going back to a
version older than 1.6: those cannot read sealed files. A sealed file Windows will not open (say, a
profile copied to another PC) is set aside, never overwritten. Settings, alarms, snippets, packs and
MCP settings are plain files in `%APPDATA%\app.foolmoon`. API keys for model services are kept in
Windows Credential Manager.
Chatterbox adds an inaudible watermark to what it generates, as its authors ship it.

A saved file that no longer reads is kept beside where it was as `<name>.broken-<time>` rather than
replaced on the next save. A small log in `%APPDATA%\app.foolmoon\logs` notes starts, crashes,
files that could not be saved or read, the titles of MoonAgent's steps and what failed in a window:
names and errors, not what is in your notes, chats or files. It stays on your PC and keeps to a few
megabytes.

## Code signing policy

- Every setup is built from the source in this repository by GitHub Actions, in the open; nothing is built on anybody’s own PC.
- Author, reviewer and approver of every release: [zaorenn](https://github.com/zaorenn). A release is approved by hand, one at a time.
- FoolMoon does not transfer any information to other networked systems unless the user asks for it or has it switched on: see [Privacy](#privacy) for
  each case.
- The updater accepts only setups signed with the project’s own key. The setup does not carry a Windows publisher certificate yet,
  so Windows may say that the publisher is unknown.

## Building from source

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
the notes from [CHANGELOG.md](CHANGELOG.md); a tag such as `v1.7.0-beta.1` drafts a pre-release,
which only the beta channel offers. A line `<!-- rollout: 3d -->` in a release's notes spreads it
from a tenth of PCs to all of them over three days, and `<!-- rollout: 25% -->` holds it at a
quarter; each PC's place comes from a hash of its Windows install id, worked out on the PC.

### Layout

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
  snap/               screenshots, recordings, text and colours from the screen
  remake/             a file as something else: pictures, PDFs, films, GIFs, sound
  vcrt.rs             the Visual C++ runtime shipped for the engines
  system.rs           power, volume, dark mode, timers
  apps.rs, files.rs   app and file indexes
  clipboard.rs, snippets.rs, wm.rs, settings.rs
src-tauri/py/         the worker that runs the neural voices
```

## License

[AGPL-3.0-or-later](LICENSE), with the additional terms in [NOTICE](NOTICE): use it, change it and pass it on, also for money, but give the
source of what you pass on or run for others under the same licence, say in it that it is based on FoolMoon by zaorenn, mark what you changed,
and give it a name and a logo of your own.
Versions published before this change stay under the MIT License. Any future paid FoolMoon ecosystem services or
early-access benefits will be separate from the free desktop app and described before purchase.

The work of others inside the app, with its licences, is listed in [THIRD_PARTY.txt](THIRD_PARTY.txt), which is
installed beside FoolMoon too (`node scripts/notices.mjs` writes it).

