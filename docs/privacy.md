[← FoolMoon](../README.md)

# Privacy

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
  [Your own API key](models.md#your-own-api-key)).
- **Live captions**, **searching inside a video**, **finding by description**, **showing where to press**, explained errors and due dates
  work on this PC only, with models that run on it. Your browsers' history is read when you ask for something in it. What was heard in a
  video, the jobs you showed and your sticky notes are kept sealed for your Windows account. A shown job never keeps a password.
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
- **Achievements** are counted on this PC: how often you did a thing, in all and month by month for a year, never what it was. Friends see the tags you choose to wear and your
  moon's phase, nothing else. The counts go along in your backup, and counting can be turned off. While a friend says to wear the maker's
  tag, the account server is asked for the short list of who really may, at most once a day and without saying who asks.
- **The store** is asked for when you open it. What you put in is public, with your username beside it. The server counts likes and uses of
  signed-in people.
- **Luna**: with an account, the account server or the payment gate is asked whether it is open. Starting the free week sends hashes made from
  this PC's numbers, never the numbers; they are kept after the account is gone, so that a week is given once. What Luna costs is asked for
  without saying who asks. Paying happens in your browser, on the payment service's own page: no card number comes near FoolMoon.
- **What the pet learned** of your habits (with Luna) stays on this PC, sealed. No model is asked about it and nothing of it is sent. You can
  read it, turn it off and wipe it in Settings ▸ Appearance.
- **MoonBrowser** may ask FoolMoon's model something, over a pipe inside this PC. It gets words back, never a key, and is told whether the
  model runs here or online.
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
  them. While that is on, other apps' notifications are also looked through on this PC for a one-time code,
  and only one that has a code is kept; **One-time codes** in the same place turns it off. The newest 100 are kept in memory, never written to disk, and go only to the model you use
  when you ask MoonAgent about them.
- **"Hey Moon"** listens on your PC only. Nothing is recorded to disk or sent anywhere.
- **Only my voice** (Settings ▸ Dictation) learns your voice from four sentences. They stay in memory until it is learned; 385 numbers
  that describe the voice are kept (they are made more exact by what is surely you), sealed on this PC in `%APPDATA%\app.foolmoon\myvoice.bin`, and "Delete my voice" removes them.
- **Sound recordings** run only from when you start one until you end it, and the notch shows it all that time. Voices are told apart
  and words written down on this PC; what was said is sealed like your notes, the sound lies beside it as an ordinary file in
  `%APPDATA%\app.foolmoon\meet` until you delete the recording. A summary goes to the model you use, only when you ask for one.
- **Screenshots** for computer use are kept in memory for the current task and go only to the
  model you use. So do the pictures Lens hands to MoonAgent and the ones Moon Live takes with each
  message: never written to disk, gone after that message.
- **Search inside files** reads your documents and the words in your pictures on this PC, the pictures with Windows' own text
  recogniser, and keeps its index here; nothing of it is sent.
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
