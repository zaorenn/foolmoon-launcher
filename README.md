<p align="center">
  <img src="assets/icon.svg" width="104" alt="">
</p>

<h1 align="center">FoolMoon</h1>

<p align="center">
  <b>One look, one search and one assistant for the whole Windows desktop.</b><br>
  A launcher on the Windows key, a notch that lives, a taskbar you shape yourself, and an AI agent that runs on the model you choose.
</p>

<p align="center">
  <a href="https://github.com/zaorenn/foolmoon-launcher/releases"><img src="https://img.shields.io/github/v/release/zaorenn/foolmoon-launcher?include_prereleases&label=beta&color=b8262d" alt="Latest beta release"></a>
  <a href="https://github.com/zaorenn/foolmoon-launcher/actions/workflows/build.yml"><img src="https://github.com/zaorenn/foolmoon-launcher/actions/workflows/build.yml/badge.svg" alt="Build"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-555" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-555" alt="AGPL-3.0 license"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#what-you-get">What you get</a> ·
  <a href="#the-apps">Apps</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <img src="docs/first-run.webp" width="880" alt="The setup: ten looks to choose from, what they are made of, and the FoolMoon mark in the chosen material">
</p>

FoolMoon puts a search box on the Windows key and a small notch at the top of the screen, and dresses
everything around them in the same material and colour: the taskbar, the Start menu, widgets, screenshots
and six more apps. MoonAgent, the assistant inside, opens apps, sorts files, plays music, answers messages
and works the mouse and keyboard when a task needs it, on a model on this PC, on another computer at home
or in the cloud with your own key.

It is written in Rust and TypeScript on [Tauri](https://tauri.app). No account is needed, there is no
telemetry, and it speaks Turkish and English throughout.

> [!NOTE]
> FoolMoon is in beta. It updates itself, keeps your settings from one version to the next, and says what
> changed in the [changelog](CHANGELOG.md).

## Install

1. Download the newest setup from [Releases](https://github.com/zaorenn/foolmoon-launcher/releases) and run it. It installs for your
   Windows account only and asks for no administrator rights.
2. On the first start, build your own FoolMoon: a look, a taskbar, a notch, a model for MoonAgent and how
   private you want to be. Every step can be skipped and changed later.

| | |
| --- | --- |
| **System** | Windows 11, or Windows 10 (1809 or later), 64-bit |
| **Needed first** | Nothing. The setup brings WebView2 and the Visual C++ runtime if they are missing |
| **Updates** | Settings ▸ About, or the notch. An update is installed only if its Ed25519 signature and SHA-256 are right |
| **Removing it** | Windows Settings ▸ Apps. The uninstaller asks whether your settings should go too |

Each release is tested on a fresh Windows machine before it is published: installed, updated from the version
before it, and removed. Do not install a build from an unofficial mirror. The old 1.8.0 repository is not updated by the
0.9 beta: uninstall that version first, and keep its settings if you want to carry them over.

## What you get

| | |
| --- | --- |
| **[Launcher](docs/features.md#launcher)** | Apps, files, settings and commands on the Windows key, with sums, conversions, time zones, clipboard history, snippets, emoji and window layouts |
| **[Notch](docs/features.md#notch)** | The song with synced lyrics, a file shelf, notifications answered in place, timers, dictation and MoonAgent's work, step by step |
| **[Taskbar](docs/features.md#dock)** | One bar or islands, at any edge, with its own Start menu, tray, clock and quick settings |
| **[MoonAgent](docs/features.md#moonagent)** | An assistant that does things, by typing or by voice, and asks before it deletes, closes or sends anything |
| **[Voice](docs/features.md#voice)** | "Hey Moon", dictation into any app, and natural voices, all able to run offline |
| **[MoonCall](docs/features.md#mooncall)** | Messages, files, calls and screen sharing straight from PC to PC, encrypted end to end |
| **[Widgets](docs/features.md#widgets)** | 30 ready ones, 15 themes, 8 layouts and a workshop for your own |
| **[Devices](docs/features.md#devices)** | An Android phone and your other PCs beside this one, over your own network |
| **[MoonPlay](docs/features.md#moonplay)** | The games of every shop on one screen, copies of their saves, and the lowest prices |
| **[Look](docs/features.md#look-and-feel)** | Materials from moonstone to liquid glass, in your colour, for every window and app at once |

### Press the Windows key and type

Results are ranked by what you use. `5 km to mi`, `100 usd to try` and `3pm london in tokyo` are answered in
the list itself, and `timer 10m tea` starts a countdown in the notch.

<p align="center">
  <img src="docs/launcher.webp" width="720" alt="5 km to mi, answered in the launcher itself">
</p>

### Ask MoonAgent

Type a request and press Tab, or hold Shift + Right Alt and say it. Every step shows in the notch while it
happens. The notch widens to the side with the words as they are spoken, and one click opens the whole answer.
Closing apps, deleting files and sending messages always wait for your OK.

<p align="center">
  <img src="docs/agent.webp" width="720" alt="MoonAgent in the notch: the steps of a task, and a question before a file is deleted">
</p>

### Shape the desktop by hand

The notch and the taskbar each have a workshop in Settings: a small desktop where you drag, throw and mix until it
is yours. Ready looks give each a start, and every part of it is there as an ordinary setting too.

<table>
  <tr>
    <td width="50%"><img src="docs/notch.webp" alt="The notch's workshop: the notch on a small desktop, the box of materials under it, and ready looks"></td>
    <td width="50%"><img src="docs/dock.webp" alt="The taskbar's workshop: its islands on a small desktop, paints to throw at it, and ready looks"></td>
  </tr>
  <tr>
    <td><img src="docs/widgets.webp" alt="Settings ▸ Widgets: a layout of widgets on a small copy of the desktop"></td>
    <td><img src="docs/mooncall.webp" alt="MoonCall: friends and groups in one list, a conversation in bubbles with a file and an answer"></td>
  </tr>
</table>

The [full tour](docs/features.md#a-quick-tour) shows the rest: waiting for a render, screen corners, desks, the clipboard, Lens
and Moon Live.

## Choosing a model

MoonAgent works with any chat model; one trained for tool use does best.

| Where it runs | What you need |
| --- | --- |
| On this PC | Nothing: download a suggested model in Settings ▸ MoonAgent. [LM Studio](https://lmstudio.ai) and [Ollama](https://ollama.com) are found by themselves |
| On another computer at home | LM Studio or Ollama shared on your network |
| An online service | Your own key: OpenAI, OpenRouter, Groq, Gemini, Anthropic, DeepSeek, Mistral or any OpenAI-compatible address |
| ChatGPT, only to talk | Your own ChatGPT account |

How to set up each of them: [Choosing a model](docs/models.md).

## The apps

Each is installed, updated and removed from FoolMoon's Apps page, wears the same look, and also works alone.

| App | What it is |
| --- | --- |
| [MoonFiles](https://github.com/zaorenn/moonfiles) | A file manager that never waits, with Peek previews (Space on a file) and the taskbar |
| [MoonBrowser](https://github.com/zaorenn/moonbrowser) | The Firefox engine as Mozilla builds it, in a window of its own, with spaces |
| [MoonTerm](https://github.com/zaorenn/moonterm) | A terminal with tabs, splits, screen effects and a picture of yours behind the text |
| [MoonNotes](https://github.com/zaorenn/moonnotes) | Quiet notes in your own folders, with a whiteboard and a drawing studio inside |
| [MoonTask](https://github.com/zaorenn/moontask) | A task manager that keeps answering while the PC is busy |
| [MoonGet](https://github.com/zaorenn/moonget) | Downloads over many connections, torrents, and video you watch before it is finished |

## Documentation

| | |
| --- | --- |
| [Everything FoolMoon does](docs/features.md) | The tour with pictures, and the full list, part by part |
| [Choosing a model](docs/models.md) | On this PC, on another one, online, or ChatGPT |
| [Keys](docs/keys.md) | Every shortcut, keyboard mode, and how the keyboard hook behaves |
| [Packs](docs/packs.md) | The `.moonpack` format: themes and pets of your own |
| [Privacy](docs/privacy.md) | Every connection FoolMoon can make, and what is kept where |
| [MoonKeep](docs/moonkeep.md) | A backup server of your own for MoonCall |
| [Building from source](docs/building.md) | Tools, checks and how the code is laid out |

## Privacy

FoolMoon goes online only for something you ask for or have switched on. Settings ▸ Privacy has four levels, from
Full Moon, where everything is as you set it, to New Moon, where FoolMoon's connections may reach this PC alone.
Chats, memory, clipboard history and notes are sealed on disk for your Windows account, and API keys are kept in
Windows Credential Manager. [Every connection, one by one](docs/privacy.md).

## Free, and Luna

What is free today stays free, with no payment and no account. **Luna** is a membership that is still being made and is
not on sale: the grain material and the notch's and dictation's new animations are the first things in it, and new
things come to it first and to everybody later. What it costs and what is in it will be said before
anybody can buy it.

## Stability

Every feature is meant to keep working the same way from one version to the next: settings and
data carry over, nothing is taken away without a version that says so in
[CHANGELOG.md](CHANGELOG.md), and fixing what is there comes before adding more. A feature ships
when it is finished: tested, in both languages, and with Settings saying what it does and, where
something stands in its way, why. Settings that most people never need sit under **Advanced** at
the foot of each page; searching Settings finds them too.

## Code signing policy

- Every setup is built from the source in this repository by GitHub Actions, in the open; nothing is built on anybody’s own PC.
- Author, reviewer and approver of every release: [zaorenn](https://github.com/zaorenn). A release is approved by hand, one at a time.
- FoolMoon does not transfer any information to other networked systems unless the user asks for it or has it switched on: see [Privacy](docs/privacy.md) for
  each case.
- The updater accepts only setups signed with the project’s own key. The setup does not carry a Windows publisher certificate yet,
  so Windows may say that the publisher is unknown.

## Taking part

Found a bug or missing something? [Open an issue](https://github.com/zaorenn/foolmoon-launcher/issues) and say which version you use (Settings ▸ About). To build
FoolMoon yourself and run its checks, see [Building from source](docs/building.md). Looks and pets are the easiest
thing to add: see [Packs](docs/packs.md).

## License

[AGPL-3.0-or-later](LICENSE), with the additional terms in [NOTICE](NOTICE): use it, change it and pass it on, also for money, but give the
source of what you pass on or run for others under the same licence, say in it that it is based on FoolMoon by zaorenn, mark what you changed,
and give it a name and a logo of your own.
Versions published before this change stay under the MIT License.

The work of others inside the app, with its licences, is listed in [THIRD_PARTY.txt](THIRD_PARTY.txt), which is
installed beside FoolMoon too (`node scripts/notices.mjs` writes it).
