# Changelog

## 0.9.5-beta.7

### Fixed
- Teaching FoolMoon your voice no longer wakes Moon: the sentences begin with “Hey Moon”, and between two of them the name was listened for again, so Moon answered and the teaching broke off. The name is not listened for until the teaching is over.
- In a room with a fan or other steady noise the end of a sentence was not noticed while teaching, and it looked stuck for twelve seconds.
- Speaking over Moon: with headphones the voice turns low a tenth of a second after you begin, and what you say is read twice as soon as before. What you say then shows word by word in the notch, and small things in it are done while you are still speaking.
- A quick request (“volume 30”, “open YouTube”) is taken 0.6 seconds after its last word instead of 1.2.
- The notch no longer shows the whole answer for a moment when you cut in.

## 0.9.5-beta.6

### New
- While MoonBrowser fills the screen, FoolMoon's notch steps aside for the browser's own and the page keeps its full height; it is back when the browser is smaller or another window is in front, and what has to be seen (a call, a question, a reminder) still comes. It needs MoonBrowser 0.3.0-beta.11.
- Show me once: do a job by hand and FoolMoon keeps its steps, then does it again by its name, typed or said, or with a key of its own. Buttons are found by what they are called, so it works when the window stands elsewhere. Passwords are never kept: you type those yourself each time. Esc stops it.
- Show me where to press: “where do I turn on dark mode” and the button is marked on the screen, one after the other through menus. You do the pressing. By name it needs no model; from a description the model on this PC tells which one it is.
- Search inside a video: “the part where they talk about sleep” opens the video at that second. Subtitles lying beside it are read; without them the video is listened to once, on this PC. It looks at what is said, not at the picture.
- Find by description: “the page with the green table I looked at last week” is looked for in your browsers' history, your files and your screenshots, on this PC and only when you ask.
- The search takes what Windows' own Run box takes: `%appdata%`, `~\Downloads`, a path with Tab to go on, `\\server\share`, `shell:startup`, `ms-settings:display`, `regedit`, `services.msc`, `ping example.com`; Ctrl+Shift+Enter runs as administrator.
- Live captions for anything the PC plays, in your language. Whisper hears it and the model on this PC translates it; a low volume is heard as well as a high one.
- Sticky notes on a page, a whole site, a file or a program: the note comes up when that is opened.
- A desk brings back more than its windows: the browser's tab, the documents that were open, and a note of what was next.
- Due dates in the PDFs you download are found, and the notch offers to remind you. Nothing is set unless you say so.
- An error window is explained in the notch: what it means and what to do. Well-known ones are explained at once, others by the model on this PC when you press Explain.
- Strata can run MoonAgent's model (Settings, MoonAgent, Add a server). It is optional, and its steps are told there.
- A one-time code comes up in the notch, large, and one press copies it, from whichever app notified it: mail, a browser, a message on your phone. It can be turned off in Settings, Notifications.
- The models you have in LM Studio can be run by FoolMoon's own engine from where they lie. Nothing is copied, moved or deleted, LM Studio need not be open, and one that cannot be opened says why.
- Fast writing (Settings, MoonAgent): the model guesses the next words ahead. With Qwen3.5 9B on an RTX 4070 Ti SUPER a talk was 18% faster, and editing text and using tools 1.7 times as fast. It is off until you turn it on, and says first what it costs.
- A large mixture-of-experts model that does not fit the graphics card reads long text much sooner: 16,000 tokens in 6 to 8 seconds instead of 27 to 35 on the same card.
- Turkish, English and both in one sentence: “Chrome'da settings'i aç”, “volume'u 30 yap”, “müziği pause et” are done at once, without a model.
- MoonAgent begins while you are still talking: an app, a folder, a page, the volume or the music is done as soon as it is said, and the notch ticks it off. “Set it to 50, no, 30” puts it right. Only harmless things are begun this way, and it can be turned off (Settings, Dictation).
- What is asked in other words (“that is way too loud, bring it down”) is chosen from a list by the model that is loaded anyway, in about a tenth of a second instead of a whole answer. It acts only when it is sure and only on small things; the rest goes the usual way, and what needs your yes still asks.
- Serçe, a new voice: Turkish, English and sentences of both in one voice. 15 MB, one processor core, and no memory while it does not speak. The other voices stay.
- A job MoonAgent did in a few steps can be kept as a recipe with one press, or by saying “keep this as a recipe”. The same words do it again without a model. It stands among the jobs you showed it.
- When a model on this PC is stuck, a bigger one you have downloaded takes the job over, if it fits the graphics card.
- What MoonAgent changed is listed in the notch, and the last step alone can be taken back.
- A risky step is confirmed by sliding, or by holding as before.
- Two things at once split the notch: a timer or a download stands in a drop of its own beside it. It can be turned off.
- Lens buttons (Settings, Appearance; off at first): the glass buttons bend what lies under them, and the chosen tab glides like a drop.
- Dock layouts: ready arrangements of the dock, each with a small picture of itself, beside the ready looks.

### Lighter
- At rest FoolMoon no longer keeps a browser engine running. When the closed notch has stood still and the launcher has not been opened for a few minutes, a small picture drawn by Windows takes the notch's place, its clock going on, and WebView2 leaves memory altogether: 0 MB instead of 190 to 290 MB in our trial. The launcher is on the screen a few milliseconds after its key and can be used about 0.3 seconds later. WebView2 still runs while something is open or moving: a panel, music in the notch, a timer, a docked pet, widgets.
- While a game or a film fills the screen, also when you switch to another window for a moment, Whisper, the voice and the model on this PC leave the graphics card when nobody uses them. They come back by themselves when the game is gone.
- “Hey Moon” no longer keeps Whisper on the graphics card: a small listener (32 MB) on the processor waits for the name, and Whisper wakes only when it hears it. That gives back about 1 GB of the card all day. Who has “Hey Moon” on already finds the button for it in Settings, Dictation.

### Fixed
- On a PC without a graphics card, or with a weak one, a 3D character in the place of the camera no longer holds up the call in MoonCall.
- FoolMoon is there as soon as you sign in. Windows starts its own list late, one after the other, and FoolMoon came 35 seconds after the desktop; a task for the sign-in starts it at once. It goes with the same switch (Launch at login), and turning FoolMoon off in Task Manager's list still counts.
- The sleeping launcher counted itself as just used again and again.
- FoolMoon's engine could not be downloaded any more, because its makers changed where they keep it.
- Some sentences in the list of voice commands went to the model instead of being done at once.

## 0.9.5-beta.3

### New
- FoolMoon watches a place on the screen for you: choose a part of a window, and the notch says when it changes, or when a word you gave stands there. It works while the window lies behind others. “watch for done” in the launcher, or as a sentence: “tell me when the screen says finished”, “ekranda tamamlandı yazınca bilgisayarı kapat”. The picture is looked at on this PC and never kept.
- Long screenshots: choose what scrolls, and the whole page or list is scrolled and joined into one picture, a fixed heading in it only once.
- A window, or a part of one, kept small and live over everything else. Drag it, size it with the wheel, double click to go to the real one, right click to close. Windows draws it, so FoolMoon spends no processor time on it.
- The buttons, tabs, links and menus of the app you are in are found by typing and pressed with Enter.
- A calculation page: “rent = $1200”, “groceries: $350”, “total”, “total + 20%”, worked out line by line with names, units and exchange rates, and kept for the next time.
- “y = x^2” in the launcher draws the graph beside it. The wheel zooms, a drag moves it, and Enter copies the values as a table.
- Two copied texts are compared word by word: Ctrl+D on one in the clipboard history, then pick the other.
- Tidy the Downloads folder: you see what goes where, one press puts it away, another brings it all back. Nothing is written over.
- All of them can have a key of their own (Settings, Shortcuts) or a voice command of yours.

### Fixed
- The rows of the timeline show which one the pointer is on.
- On a PC without a graphics card a 3D companion no longer asks for the next picture before the last one is done.

## 0.9.5-beta.2

### New
- A pet of your own (Settings, Appearance, Pet studio): put it together from parts, draw it by hand, or bring a 3D character. A VRM from VRoid Studio works, and so does a GLB or FBX with a skeleton; an FBX may keep its pictures beside it, TGA ones too. The file stays on your PC. Keeping a companion of your own is part of Luna; trying the studio, the Moon Pet and picture packs stay free.
- With Luna, the companion notices what you do one thing after another, such as playing the same song when you write, and offers to do the next part. It learns on this PC only, asks before it does anything, and can be read, turned off or wiped in the settings.
- With Luna, the companion can speak its own words (Settings, Appearance, Pet; off until you turn it on). You write who it is and what it should know about you, and a right-click lets you write to it. The words come from the model on this PC, and nothing leaves it.
- A picture is found by the words seen in it: a screenshot, a receipt, a sign. Windows' own text recogniser reads them on this PC and nothing is sent. What documents and pictures say is in the launcher's first list too.
- With Luna, sound recordings: start one from the launcher, and when it ends who said what is written down person by person. Voices are told apart on this PC, nothing is sent, and the sound goes straight to the disk, so a long meeting needs no more memory than a short one.
- Only my voice (Settings, Dictation): say four sentences, and what is said without a key is answered only when it is you. It works on this PC, keeps numbers and never the sound, and knows you better the more you talk. It keeps other people and the television out; it is not a lock.
- The notch says which program uses your camera or your microphone: a green or amber sign, with its name when it begins. A press leads to Windows' switch for it. One that begins behind your back makes the notch show itself.
- “qr” and anything after it in the launcher makes a QR code of it, to be read off the screen with a phone or copied as a picture.
- What one leaves to luck in the launcher: “flip a coin”, “roll a dice”, “2d6”, “random 1-100”, “pick tea, coffee”. And a price with its VAT or without it: “100 vat 21”, “1200 kdv dahil”.
- Something done at a time, typed, written or said: “shut down the computer in half an hour”, “pause the music at 23:30”, “yarım saat sonra bilgisayarı kapat”. No model is asked, it stands among what the notch waits for, and the PC can be kept on until the last minute.
- The weather of a city as one types it, “istanbul weather”, and “last download” shows the file that came last.
- The launcher works out days and times: days until christmas, 100 days from now, 3 hours from now, an age, the days between two dates, 3pm in London told in your own time. Numbers in other bases, heights such as 5'11" and sums like 2 million / 12 too.
- The launcher finds the pages of Windows' settings as the Start menu does (bluetooth, brightness, printer, uninstall), its places such as the Recycle Bin, Downloads and Device Manager, and those of FoolMoon's own by name or by what you would look for there: badge, theme, dictation, grain.
- The month's card (Settings, Achievements): what you did in FoolMoon that month as a picture to copy or keep, with a moon as full as the days you were here. Only numbers are on it.
- The launcher's page rests when it is not used for a while, which gives its memory back.
- The notch's page rests too while the notch has stepped aside for an app, a game or a film. FoolMoon then needs about a sixth of its memory, and the notch is there again in a third of a second when the pointer comes to the edge, the desktop shows or something has to be told.
- MoonCall in pieces: no window any more, only the list, the picture, the conversation and the buttons, each of real glass on your desktop. Small, a call is one bar. The whole window is still there, one press away (MoonCall, Customize).
- With Luna, MoonCall keeps what is said, person by person, on this PC, and everybody in the call sees that it is written down. Ask its memory “what did we talk about on Tuesday evening?” and the conversation opens at that place; MoonAgent can be asked the same. Live captions stay free.
- With Luna, your companion speaks in your camera's place in MoonCall, its mouth following your voice.
- With Luna, companions meet in MoonCall: whoever turns it on sees theirs and the others' walk on top of the call's buttons, greet each other, and hop while their owner speaks. Off until you turn it on; only its parts and colours are sent.
- An FBX, VRM or GLB becomes a companion with one press or by dropping it on the settings; the pictures beside it are found by themselves.
- One piece, one more look beside the others (Settings, Taskbar): MoonFiles' own notch shows the time, the song and a moon that fills as a download goes on, and unfolds into the search panel, with what is inside a file shown beside it.
- The setup asks who keeps you company, and the look is chosen in three questions.
- Film grain has eight backgrounds.
- The notch as a taskbar lists an app's windows under it, holds your pinned apps and has glass of its own; the tray folds behind an arrow.
- A finished download is dragged straight out of the notch, and MoonBrowser's own downloads are listed there too.
- An API key finds the service it belongs to by itself, and OpenRouter is free for everybody.
- MoonAgent runs the browser by voice or in writing, in English and Turkish: “new tab”, “go to the YouTube tab”, “close the other tabs”, “scroll down”, “find refund on this page”, “skip 30 seconds”, “put this tab away until tomorrow”, “summarize this page”, “click sign in on this page”. It is taken only while a browser is in front or named. Most of it needs MoonBrowser; tabs, scrolling and zoom work in the other browsers too.
- MoonBrowser may borrow the model MoonAgent thinks with. It gets words back, never a key.

### Fixed
- No old Windows frame flashes round the pieces of MoonCall any more when another window comes to the front.
- The MOSS voice no longer crackles when it is loud, and a sentence it garbled or cut short is spoken again before you hear it. Turkish goes to Pocket when that is installed, as MOSS mixes up Turkish words.
- Letters typed at once after the launcher's key are kept also while its page is still being made, and also when a remote desktop or a program that moves keys about sends them.
- What is typed with Caps Lock on a Turkish keyboard is understood: “100 DOLAR KAÇ LİRA”, “ŞİFRE 20”, “EMOJİ KALP”.
- File results leave out the shortcuts Windows keeps to what was opened.
- “%18 250” in the launcher is 45, not 182.5.
- Answering from a notification never types into another app.
- The dock is found in every Windows session, and the tray's icons come back after an update.
- Windows' own taskbar comes back by itself when MoonFiles' taskbar and the small program that watches over it are both gone.
- A click above the pet closes its menu.
- The parts and tricks in the pet studio have their names in Turkish too.

## 0.9.0-beta.36

### New

- Taskbar around the notch (Settings, Notch; off at first): Start and the first of your pinned and open apps on its left, the others and the system area on its right, each on an island of the notch’s own stuff, with the same live glass. The notch stays in the middle of the screen and both sides are equally wide, and the islands stay while the notch is open. The middle button opens another window of an app. A new position, In the taskbar, puts the notch in the middle of Windows’ taskbar.
- With a MoonFiles newer than 1.4.0-beta.11, its dock leaves the main screen while the notch is the taskbar, and the programs’ own icons by the clock are on the notch’s island, the hidden ones behind an arrow.
- A copied picture, a screenshot mostly, shows on the notch for a few seconds: drag it into an app or a folder, or click it to open it.
- The notch’s clipboard tab shows the row under the pointer larger, and the arrows walk the rows.

### Lighter

- With the mouse untouched for a minute the notch looks for the pointer half as often.

### Fixed

- On a beta you hear of the next beta without turning the beta channel on. Until now the app said it was up to date while only betas were out.

## 0.9.0-beta.35
### Safer
- An agent's "always allow" no longer covers programs that can run anything, such as Python, Node or curl, and a yes counts only for the very command or file that was asked about. Files that hold passwords or keys are read only after you say yes.
- A downloaded program or model is used only when its SHA-256 matches what its source lists, or, for the older Piper and Kokoro files, what FoolMoon carries itself.
- MoonCall with your address hidden, or with your own helper only, no longer connects to helpers that others name.
- A very large 3D file, or an oversized answer from a connected service, is refused instead of filling the memory.

### Lighter
- The file search keeps its list in less memory and reads folders faster.
- Luna's and MoonAgent's models are read straight from their file instead of being copied into memory, and pictures are painted with less of it.

### Fixed
- Settings ▸ About counted the apps you opened from the launcher, and everything they started, as FoolMoon's "connected services". Only what FoolMoon started for itself is counted now.
- A dock that hangs no longer holds the launcher.
- Taken out of a group, you keep what was written there, and it does not come back as an invitation.
- A password that is refused while you recover your account no longer uses up the code from the e-mail.

## 0.9.0-beta.34
### MoonAgent
- A model on this PC is loaded once and stays: it was started again for the next question, for each tool and after FoolMoon itself was restarted. It gives the memory back after an hour without a question, or sooner when something else needs the graphics card.
- Every website looks like itself: ground, letters, opening, order, corners, picture and colours are chosen for what the site is about and for the words you ask with, and none repeats the ones before it. Name two colours and no third one joins them.
- Click a place on the page and say what should change there: "kaldır", "halftone yap", "give this button a neon glow". Text size, corners, space, alignment and where the button stands can be set by hand in the same box, and are there at once.
- Halftone, lines, grain and squares are ready patterns for the whole page. Any other wish about the look is written for your page by the model.
- What did not change is not called done: a change that leaves the page as it was, or is for something the page does not have, goes back to the model, and you are told when it could not be done.
- "Mırnav sitesini aç" opens the site MoonAgent made, not an address on the web.

### Windows key
- Windows' own Start and search stay shut while FoolMoon runs, with Ctrl+Esc and a long press as well. Should FoolMoon close, crash or hang, they are back at once. One switch in Settings ▸ Shortcuts gives them back for good.

### Fixed
- "Halftone yap" set the volume to a half, and other words with "half", "orta" or "max" in them could do the same.
- A site made with an older FoolMoon is changed without asking whether somebody else had worked on it.

## 0.9.0-beta.33
### MoonAgent
- Makes websites, and you watch it happen: "kafem için bir site yap", "build me a website for my band". The page opens in your browser at once, and MoonAgent's own pointer goes from place to place while the words appear. Ask for a change, "başlığı değiştir", "siteye fiyatlar bölümü ekle", "make it green", and the open page changes before your eyes. There are six designs, drawn for FoolMoon, that work on a phone as well. The site is one file in Documents\Sites that opens anywhere, with nothing loaded from the internet. "Geri al" takes back what was done.
- Finds the right tool more often, with small models as well: it is told which one a sentence is about, mends what is nearly right in a request, and when something goes wrong it remembers what worked instead. What it learned stands in Settings ▸ MoonAgent, where you can delete it.
- Writes Word documents: "fotosentez ödevi hazırla, 350 kelime, Word dosyası olsun", "write a two-page report on tides as a Word file". They have a title, headings, lists and tables in Word's own styles. When you say how long it should be and it came out too short, MoonAgent adds to it. A document that is already there is replaced only when you say yes, and "geri al" takes back what was written.
- Closing, deleting, sending, running a command and shutting down by voice take the job itself, not a "yes": "Discord'u kapat", "shut down the computer". The card shows the sentence and it is read out. With the mouse one click still does, and what cannot be taken back is pressed and held for a second. "No" always works at once.

### Taskbar
- Your phone in the Start menu, through Windows' own Phone Link: its battery, its messages, calls and photos, sending it a file, and what came last. It shows by itself when Phone Link is connected to a phone; one switch in Settings ▸ Taskbar puts it away. (Needs MoonFiles 1.4.0-beta.11.)

### Fixed
- "Download the video open in my browser" takes the open video; "launch the game Hades" looks for Hades; "tell me when the download in Steam is finished" waits for Steam.
- A capture could vanish while you were choosing an area, when a word lay beside the part being painted.
- When the ChatGPT sign-in is refused, FoolMoon says that the account's plan may be the reason.
- The setup stays quick on a PC without a graphics card, and looks as good there: its picture is light while it moves and drawn whole and sharp as soon as it rests.
- On every PC the setup's picture rests when nothing happens, and then takes nothing of the graphics card or the processor.
- In the setup the clock on the notch, and the words on the small desktop, can be read with every light look.
- "… ne demek" is answered in Turkish on a PC whose Windows is English, too.

## 0.9.0-beta.30
### Luna
- Hold the last five minutes of your main screen ready, and turn what has just happened into a video: "son 30 saniyeyi kaydet", "save the last 5 minutes". It is off until you switch it on in Settings ▸ Shortcuts, the notch shows it while it is on, and it stays on this PC, where the oldest is deleted all the time.
- "Ekranı fatura diye sakla", "keep this screen": what the window in front shows is kept as a picture with its words, and found again when you ask for it, "ekrandan sakladığım fatura". What you told MoonAgent is found the same way: "sana wifi hakkında ne söylemiştim". Windows for passwords and private browsing are left out.
- Habits, spending and birthdays in one sentence, with no model asked: "2 bardak su içtim, yaz", "markete 250 lira harcadım", "bu ay ne kadar harcadım", "Ada'nın doğum günü 3 Mart". Birthdays are told on the day.
- "Sabah özeti", "brief me": the weather, your to-dos, who wrote and whose birthday it is, in a few sentences.
- "İyice düşün", "think hard about": the question goes straight to the bigger model, which takes its time.

### Fixed
- "Hide private info" on a screenshot finds card and account numbers that Windows' text recognition passed over: a line it left out is read again by itself.
- "https://youtu.be/… mp3 indir": the address you give is the one that is downloaded. Its letters were looked for as if they were a name.
- MoonCall's buttons that lead to your account, to MoonCall's settings and to privacy open those pages. They did nothing.
- An app from the Store that Windows refuses to start the ordinary way is started through its other door, and when neither works, FoolMoon says so.
- Short gaps in the microphone's sound are written to the log once in ten minutes, not one by one.

## 0.9.0-beta.29
### Fixed
- A ChatGPT sign-in that OpenAI did not finish no longer shuts out every later try with "This account can't access this app": each new try begins anew. When OpenAI's page opens a second time, FoolMoon says why and what to choose there.
- Asking for the MP3 of a video downloaded before as MP4 no longer deletes the MP4. A download never replaces a file that is there: the new one is called "name (2)".

## 0.9.0-beta.28
### Luna
- When Luna's model gets better, the notch says so within minutes, with what is new. One press downloads it, tries it and puts it to use; FoolMoon does not restart, and no new FoolMoon is needed. Left alone, it comes by itself later. It goes to members of Luna only.

### MoonAgent
- Download what you are looking at: "bunu indir", "şu videoyu mp4 indir", "download this song as mp3 and open it". It takes the song that is playing or the video in the tab you used last, in the best quality there is, as MP3 or MP4. The program that does it, yt-dlp, is offered once and installed with one yes.
- It says "downloaded" only when the file is there, and says plainly why when it is not.
- "Hangi sekme açık", "what site am I on": it knows the tab open in your browser and takes it into account when you ask about it.
- Codex, on your own ChatGPT plan, can be given work: Settings ▸ Connections installs it with one press. It asks you before it changes a file or runs a command.

### MoonCall
- Leave a screen somebody shares without leaving the call. No picture is sent to you any more, and one press brings it back.

### Voice
- The answer is heard after about a third of a second instead of when the whole sentence is ready.
- Turkish sentences that begin with "i" are no longer garbled, and one answer keeps one voice from its beginning to its end.

### Fixed
- Dragging the lyrics out of the notch froze all of FoolMoon. So could signing in to the YouTube player.
- FoolMoon no longer starts to listen by itself: music and noise were taken for the wake word.
- Connecting ChatGPT no longer stops at "invalid_grant": a code that was not taken is asked for once more under the name this PC was given, as OpenAI wants it.
- Messages come in the language FoolMoon is in. Some came in English while every window was in Turkish.

## 0.9.0-beta.27
### Luna
- Luna understands you by itself. Its own model works out what you ask for, up to three things in one sentence, in Turkish and English, and does it in a moment: volume, music, apps, windows, timers, notes, messages, files and more. It runs on your PC, needs no graphics card, and sends nothing you say anywhere. What it is not sure of goes on to MoonAgent as before.
- The model comes by itself when Luna is open and a model has been given out (about 150 MB), and gets better without a new FoolMoon: a newer one is downloaded, checked and used while you work, and if anything is wrong with it the one before goes on. Settings ▸ Luna shows it, goes back a version or deletes it.
- Sums, units and money, the weather in any city, and translation, asked the way you would ask a person: "150'nin yüzde 18'i kaç", "how many feet is 1 metre 80", "Viyana'da hafta sonu hava nasıl".
- Grain can be see-through. Pull Settings ▸ Appearance ▸ Clearness and the desktop shows, softly blurred, behind the windows, the search window and the notch; the light and the fine grain stay over it, and the words stay easy to read. The search field and the chosen tab are part of it too, instead of dark plates on it.

### Settings
- The preview of the taskbar, the Start menu and the notch stays in sight all the way down the page, and Apply and Discard lie at the foot of the window as soon as there is something to apply.

### Fixed
- The light in a notch of grain grows and shrinks together with the notch. It used to go dark for a moment as the notch opened, and its folds were blown up on the way.
- A timer said as "on beş dakika" (fifteen minutes) was set to five; the same went for eleven to nineteen in Turkish.
- "Vienna" is the one in Austria, and "the weather at the station" is the weather where you are.
- "Tell me when the internet goes down", "when the music stops" and "when the battery hits ten" are understood.
- "Cancel the first timer" and "cancel the half-hour one" cancel that timer, not all of them.
- FoolMoon closes at once when you quit it.

## 0.9.0-beta.26
### A new setup, for everybody
- FoolMoon's setup is new, and this version shows it once to everybody. It begins black and red, and turns into the colour and the material you pick; meanwhile the FoolMoon mark puts itself together, one piece at each step. It opens like a film, with the sun coming up behind a dark moon, and the sky behind it lives and changes at every step.
- The taskbar and the notch are made in front of that sky, so you see them in the colours and the material you picked.
- All the ready looks and materials are there, liquid glass too. You build your own taskbar, Start menu and notch by dragging, press the Windows key short and long, and try the shelf, windows and lyrics on a small desktop.
- Coming from an earlier version you lose nothing: your settings and data stay, and only what you change in the setup changes. "Keep everything as it is" leaves it at once.

### The notch
- Every tab is in sight with its name under it, large enough to hit without aiming. Press and hold a tab, or click the sliders at the end of the row, and arrange them right there: drag them into order, hide them, give one a colour, make them larger, or move the row to the top or to the side.
- The shelf opens as soon as you start dragging a file, anywhere on the screen.

### Start and the panels
- A short press of Win opens the search window, a longer one the Start menu. (With MoonFiles 1.4.0-beta.10.)
- The Start menu, the notification centre, the clock and the tray can be laid out and shaped in many more ways.

### The logo
- FoolMoon's logo, and the pet, are cut from the material you chose: porcelain, glass, titanium, paper, in your own colour.

### Luna
- A page for Luna in Settings. Luna is not on sale yet; a code opens it for your FoolMoon account. Each code is for one person: the server ties it to the first account that uses it. New things come to Luna first and to everybody later. Everything that was free stays free.
- Grain, a new material: black film with your colour burning in its folds. The light moves when a window opens and when you speak, and stands still otherwise.
- New animations for the notch, each with its strength, speed and colours: round it to music, on a strong beat, when a charger goes in, how it opens and goes from tab to tab, and how your voice looks while you dictate.
- OpenRouter in one press: Settings ▸ MoonAgent ▸ Connect your account. You allow it on OpenRouter's page, MoonAgent works with the model you pick, and what you spent this month stands beside it. Adding a key by hand is open to everybody, as before.

### ChatGPT
- Connect your own ChatGPT account in Settings ▸ MoonAgent and choose ChatGPT in the notch: no other program to install any more. It only talks, counts against your ChatGPT plan, and is open to everybody. It sees neither your screen nor what you said to MoonAgent, and of your files only the pictures and texts you give it.

### MoonAgent
- While it answers, the notch widens to the side and shows the words as they are said, in one line, whoever answers. Click the line for the whole answer. Settings ▸ Notch has the old way, opening downward.
- Its window has every conversation: with MoonAgent, ChatGPT, Hermes Agent, OpenCode and the others. Choose who answers and with which model beside the writing box, search in everything that was said, add files, and type `/` for the skills.

### Lighter
- The taskbar no longer looks through every window of the PC each time a program opens or closes one that nobody sees. (With MoonFiles 1.4.0-beta.10.)
- The Pocket voice is loaded only while it speaks: seconds after the last word its 240 MB are free again. It gets ready while you are still talking, so its answer comes as soon as before.
- Whisper leaves a minute or two after the last dictation instead of ten or more, and gives back up to 1 GB of the graphics card. It is ready again in about a second, while you speak. With "Hey Moon" listening through it, it stays.
- Choosing "Full" no longer keeps the other engines loaded for an hour.

## 0.9.0-beta.25
### Lyrics outside the notch
- Drag the lyrics out of the notch, or press the button at the corner of the player: they become a window of their own. Put it anywhere and pull its corner; the words grow with it, down to a single line in a thin strip.
- Pin it so that it keeps its place, put it on the desktop under your windows, or let clicks go through it. It leaves with the music and comes back where it was.

### Lighter
- FoolMoon no longer looks 33 times a second whether the music changed; it sleeps until Windows says so.
- The small weather sign in the closed notch stands still. It was drawn anew fifteen times a second all day; it still rains and shines when the notch is open.
- The pet coming back to the taskbar no longer takes the keyboard from the window you type in.

### MoonCall
- A message written to a group in the very moment somebody else came in reaches them too, also in a channel.

## 0.9.0-beta.24
### Profile
- A cover or a profile picture that moves fills its place to the edges, without a strip of colour beside it, and the frame lies evenly round the face.
- The moving cover of a friend moves on their card.

## 0.9.0-beta.23
### The search window
- The first tip in the search window left it as small as its bar: the tip was cut off and no results came, whatever was typed. The window now takes its room each time it is shown, a tip is only drawn where it fits whole and beside what it speaks of, and typing ends the tips for good.

## 0.9.0-beta.22
### Answer without "Hey Moon"
- While MoonAgent waits for a yes or a no, just say "yes" or "no". Asked for by voice, it listens for that answer (a minute at most) even with the wake word off. In a call it still takes the name or the key, so a "yes" to a friend allows nothing.

### Achievements, tags and looks
- 47 small goals, each of which shows you something FoolMoon can do. They grow a moon through eight phases, which opens 16 looks. Everything is free, and what was free before stays free.
- Wear up to three tags; the first stands beside your name in MoonCall. They are counted on your PC only, and can be silenced, cleared or switched off.

### Sharing a game
- Your own preview of a shared screen runs slowly and rests while the game is in front, so that it no longer takes speed from the game.

### Account and store
- Everybody can delete their account, also those who came with Google, Discord or GitHub. A recovery code works once, then you make a new one.
- What you put in the store can be looked at again when reports have hidden it.
- Choose or change your @username in Settings ▸ Account.

### MoonAgent asks before it acts
- It opens documents, pictures and films by itself; for everything else it asks. A yes counts for exactly what was asked, and several questions wait in a queue.
- "Stop" also works while a model loads. An answer that was cut off runs nothing.
- Conversations can be pinned, and up to 1000 are kept. When one web search gives nothing, another is asked.

### Safer
- Downloads of engines, models and voices are checked against their published sums. The installer script checks the signature.
- The first start asks how private you want to be.
- Pages are read from the public internet only, and other programs can no longer allow pairing or remote use by themselves.

### Fixed
- A file of settings that could not be read is no longer written over. A message to a group reaches those who came in at the same moment. Long messages go in parts.
- When an update fails, the app that was closed for it opens again.
- More than a hundred smaller faults that were found and reported.

## 0.9.0-beta.21

### MoonCall: messages
- Write a message anew after it is sent (hover it, or press ↑ in an empty box), and send one on to up to five chats.
- Look for a message with `Ctrl+F` in one conversation, or in the search of the list through all of them. A press lands on it, however old it is.
- Send a message later, at a time you choose. New messages can also disappear by themselves after an hour, a day, a week or a month.
- An address you send shows its title and picture. Only your PC opens the page. Settings ▸ Chat turns it off.
- What you write to a friend whose PC is off reaches them, even if yours is off when they come back: it waits sealed on the account server and is deleted once they have it. Both of you need a FoolMoon account; there is a switch for it.

### MoonCall: groups and calls
- Groups have channels, up to 20, some of them for announcements only. Helpers can look after the group with you.
- Live captions in a call. Whisper on your PC writes them; the sound goes nowhere.
- Go invisible: friends see you as away, and your messages still come and go.
- Report somebody. Their last messages go along only if you tick that.

### Nobody keeps your backup but you
- Friends no longer keep a sealed backup for each other, and what they kept is deleted from their PCs.
- Instead you can keep your conversations sealed in your own FoolMoon account: 25 MB, off until you turn it on. You see how much each one takes and can leave some out. A server of your own (MoonKeep) still works.

### Account and store
- What you set on one PC is set on your others within a few minutes. A switch in Settings ▸ Account turns it off.
- The store is open in Discover and in Widgets: looks and widgets people made, by likes, use or age. Put in your own under your username, like, report, and take yours out again. Looking and using needs no account.

### MoonPlay among the apps
- MoonPlay and MoonCall stand on the search window's Apps page. Open them there and choose whether they are in the Start menu.

## 0.9.0-beta.20

### A theme, or liquid glass
- Settings ▸ Appearance begins with one choice. With **Themes** there is no liquid glass anywhere; with **Liquid glass** the windows, the notch, the widgets and the taskbar are all made of it. Each comes back as you left it.
- Widgets of liquid glass show what is really behind them, live: a moving wallpaper moves in them and bends at their edge. Until now they showed a still picture of the wallpaper.
- The search window has the corners of its theme on every material, not Windows' smaller ones.
- With a light theme and widgets on the desktop, a thin pale line no longer runs around the screen.

### MoonPlay
- Wallpaper Engine and other programs that Steam keeps among its games stay in the list, but no longer stand in front as the game you played last.

### Voices
- MoonAgent always speaks in the voice you chose. It went over to a Windows or Piper voice when a language was still being fetched or when the engine failed once. Now it stays with yours; if yours cannot speak, the answer is only written, and says so.
- A Turkish name in an English sentence no longer makes the sentence Turkish.
- Where Pocket TTS cannot use a cloned voice, because your replies are not in Turkish, Settings says so beside it.
- "Test" beside a voice engine now lets you hear it. It only looked whether the engine works, and stayed silent.

### Short tours
- The first time you open a window, a few short tips show what it can do: the search window, clipboard history, file search, screenshots, MoonAgent's conversations, MoonCall, MoonPlay and Settings. One press or Esc closes them for good.
- Settings ▸ Guide shows any of them again, and has a switch to turn them off.

### Four levels of privacy
- Settings ▸ Privacy: **Full Moon** (open), **Half Moon** (friends only), **Crescent** (hidden) and **New Moon** (this PC only).
- Half Moon takes your profile off the server and closes friend requests. Crescent also turns down every file, hides what you play and hear, and hides your internet address from friends.
- With New Moon no information leaves the PC through FoolMoon: MoonCall, backup, updates, weather, prices, web search, online models, connected services and scripts are all closed. What works without the internet keeps working.

### Add friends by username
- Choose a username in MoonCall or in Settings ▸ Account. Whoever types it in full sees your profile and can ask to be your friend. Nobody is listed or suggested, and part of a name finds nobody.
- Nobody can write to you or call you before you accept. You can decline, block, stop receiving requests, or delete the profile from the server at any time. It is off until you choose a name.
- FoolMoon's account shows the same picture, name and colours as MoonCall: one person, one profile.

### Your profile in MoonCall
- Ten effects that drift over your card while a friend looks at it (snow, petals, fireflies, shooting stars…), six more frames and five more covers. All free. They play once and then rest, so an open chat costs nothing.

### Dictation is faster
- The text is there right after you let the key go. With short sentences the preview could repeat itself for two to three seconds, and the final text waited for it.
- Spoken without a key, in a room with a fan or with a sensitive microphone, it now notices that you stopped speaking.

### You choose who MoonAgent asks, and who next
- Settings ▸ MoonAgent ▸ Who to ask: OpenRouter or another service, the model on this PC, Hermes Agent, OpenCode and the other agents, in your order. When one does not answer, the next one is asked.
- A job half done is never started again by another. Whoever answers uses the same tools with the same permissions, and it stays one conversation.

## 0.9.0-beta.19

### MoonPlay looks new
- The game you played last fills the window, the others stand in a row under it; the arrows, the wheel or a game controller choose, or it picks one for you.
- Shelves of what you play most, your favourites and what you have not opened for long. Typing finds a game at once.
- One shop window for all shops: a game stands there once, with its lowest price, and moves when the pointer rests on it. A press shows what each shop asks.
- Games that Microsoft sells for the console only are no longer taken for the cheapest price on a PC.

## 0.9.0-beta.18

### MoonPlay, a window of its own
- The games of eleven shops on one screen, without signing in to any of them: play, download, remove, and how long each was played.
- Saves are copied when a game closes, and an older one is put back with two presses.
- What a game costs in every shop, today's deals, Epic's free games, and a word in the notch when a game you follow gets cheaper.
- The shops' downloads stand in the notch's list, and MoonCall can show friends which game you play.

## 0.9.0-beta.17

### The taskbar is what its preview shows
- A look is applied whole: the light mode, the app's colours, "hide over a maximised window" and other settings from before no longer draw
  over it, and islands stay islands while a window is maximised. The preview works out its colours as MoonFiles does.
- "Leave my logos alone" keeps the Start logo and the app icons as they are whatever look is chosen.

### MoonCall: one picture on the whole screen, and anybody in front
- A shared screen can have the whole screen: its button, a double click or F11. The buttons lie on it and go away while the mouse rests.
- A press on somebody, or on one of several shared screens, brings them to the front; another press shows everybody alike.

### MoonCall is heard
- A call that opens, ends or is not answered, somebody who comes or goes, a shared screen, and the microphone and the sound switched on or
  off each have a short sound of their own, out of the speakers chosen for calls. The ring stops the moment it is answered. One switch in
  MoonCall's settings turns them off.

### In with Google, Discord or GitHub
- The optional FoolMoon account opens with an account you have already, in your own browser. No password of theirs is
  seen here. The ones that are switched on are shown on the page, more come later. A password you choose locks the backup, so that nobody but you can open it.

### The licence
- FoolMoon and MoonCall are now under the GNU AGPL-3.0-or-later instead of MIT. Anyone may use, change and pass them on; whoever passes on a
  changed version opens its source, says it is based on FoolMoon by zaorenn, marks what was changed, and uses a name and a logo of their own.
  The terms are in LICENSE and NOTICE. Versions published before stay MIT.

### Desks set the mood too
- A desk can bring its own volume, light or dark, focus session and look: “open my game desk” places the windows and changes them all at
  once, and “Back to how it was” takes them back.

### Moving in from Rainmeter
- Settings ▸ Widgets sees which Rainmeter skins are on the desktop and puts our widget of the same kind in the same place. Nothing of
  Rainmeter is changed, and one press undoes it.

### Told before the PC slows down
- With the memory nearly full, the notch says which program holds it.

### No release slower than the last
- scripts/speed.mjs starts a new build and the published one in turns on the same PC and fails when the new one starts slower or holds
  more memory.

### Commands said in your own words
- MoonAgent understands what you mean without a chosen sentence and without a big model: "it's too loud in here", "write down that the plumber
  comes on Friday", "get me this video". A small model of its own (29 MB) decides on the processor in about 20 ms, wakes when you begin to
  speak and leaves memory 45 seconds after it was last used. What it is not sure of goes to the model you chose. It is tested on 775
  sentences of forty very different people, and never shuts down the PC or empties the Recycle Bin unless the sentence names it.
- "Download this video" gets the video of the tab that is open.

### Understood wrongly once, not twice
- "Hayır, … demek istedim", "onu demedim, …" or "no, I meant …" right after something was done takes it back, does what you meant and remembers
  the two together. The same words, or nearly the same, are then taken the way you meant them. Only "hayır" asks what you wanted. What it
  learned is in Settings, Personality, Learned, where each can be removed; it stays on this PC.

### Say it your way, have it written properly
- "Resmi bir mail yaz: hocam yarın gelemiyorum" writes a proper e-mail where you are typing; "bunu profesyonel bir dille not al: …" keeps it as
  a note; "bunu resmileştir" reworks the selected text. Formal, e-mail, casual, shorter or only the spelling, in Turkish and English.
- Settings, Dictation, Writing style does it for everything you dictate. Facts stay as you said them; without a model it is typed as said.

### Shutting down, but not now
- "Shut down when downloads finish" or "indirmeler bitince bilgisayar kapansın" waits for them. A sentence about later that was not understood,
  or one that says not to ("bilgisayarı kapatma"), never shuts down, restarts or sends the PC to sleep on the spot.

### More to say in MoonCall
- **Voice messages**, up to a minute: record with the microphone beside the composer, see how loud it was, press anywhere in it to hear from there.
- **Polls**: a question with up to ten answers; everybody votes once and may change their mind.
- **Pinned messages** stay above the conversation for everybody in it. A press goes to the message, however old.
- **Sound board** in a call: eight sounds of its own and as many of yours as you like. They are heard also while your microphone is off, and the
  microphone stays off.

### Why is it slow?
- Ask it aloud, or press Look in the notch's System tab: FoolMoon looks for a second and says what is in the way, the worst first (memory, a program,
  the disk, a waiting update, battery saver…), with a button that closes the program. Nothing watches in between.
- The Apps page shows how each of our apps does: its work right now, and whether it crashed this week.

### Long commands in MoonTerm
- A command that ran 15 seconds or longer and ended while you looked elsewhere is told in the notch, with how long it took and whether it failed.
  A press opens MoonTerm.

### Push to talk in MoonCall
- Settings, Sound: choose a key or a side button of the mouse, and you are heard only while you hold it, behind a game too. The end of the
  last word is not cut. It is no keyboard hook: only that one key is looked at, and only during a call.

### While a game fills the screen
- Our windows on the other screens move as little as they can. The pet no longer hides when a maximised window covers a hidden taskbar.

### Starting after a crash
- When FoolMoon had crashed or was ended by force, the web engine it left behind could keep the next one from starting. It is cleared away now.

### Permissions by voice
- While a permission card is open, "evet" or "yes" allows it and "hayır" or "no" denies it, at once and without a model. It counts only
  after the wake word ("Hey Moon, evet") or with the voice key held: a card never opens the microphone, so talk in the room allows nothing.
  Something asked for by voice has its card read out. Anything that is neither yes nor no is never taken for a yes.
- A card nobody answered goes away when its time is up.

### OpenRouter, OpenCode, Hermes and the other agents
- Whichever agent you choose is MoonAgent now: it knows who it is here and what was said before it came, and it uses FoolMoon's own tools, with
  the same questions before anything risky and the same log. It gets them only while you wait for an answer.
- Volume, timers, apps, notes and the rest that needs no model is done on the spot with every agent, so free requests are not spent on it.
- OpenRouter: the free models are marked and come first, and only models that can use tools are listed. When a free one is full, another free
  one answers, never one that costs; a used-up daily limit is said in plain words.

### ChatGPT in the notch
- Pick ChatGPT in the notch's list to just talk to it, signed in with your own account through OpenAI's own program (Codex). It has no tools
  here, reaches no files and is not told what you have open; its answers are read in MoonAgent's voice. A button opens its site.

### A natural voice that can stay on all day
- Pocket TTS now speaks Turkish, and clones a voice from a short recording in Turkish. It is a small program of its own instead of 2 GB of
  Python: about 230 MB of memory, two processor threads while it speaks and nothing while it waits. A short sentence is ready in about a
  quarter of a second. It is the suggested voice now. If you had it before, install it once more.
- Numbers, hours, dates, percentages and units are read right in Turkish ("%30'a": "yüzde otuza").
- Two of its voices, Cosette and Jean, are gone: their recordings are not free for any use.
- What MoonAgent does without a model (volume, timers, apps, notes, your own commands) is said aloud in this voice too.

### Voices of your own
- A Piper voice whose settings name sounds of two letters, the most used Turkish one among them, speaks instead of being turned down.
- Settings, Speech, Piper: drag a voice in (its .onnx and .json, a folder or a zip) or paste the link of its page, and it is downloaded, tried
  out and chosen. A voice can be removed there too.
- Piper's list now holds only voices whose licence allows any use. The others are gone from it, the only Turkish one among them; the ones you
  downloaded already stay. For Turkish, add a voice, or use the Windows voice, MOSS or Chatterbox.

### One place for the settings of every app
- Settings has a new group, Apps: everything MoonFiles, MoonBrowser, MoonTerm, MoonTask and MoonGet can be set to is there, page by page as
  in the app itself, and Settings' search finds it too. Ctrl+Z takes a change back, and every row has a way back to its default.
- An app that is open changes at once; a closed one takes the change when you open it. Each app still writes its own settings, so two places
  never overwrite each other. What belongs to one folder, file or profile stays where it was.
- Each app needs its newest version for this; until then its page says so.
- Changing many settings one after the other no longer fills the memory, and a number is taken whether it is written 2 or 2.0.
- The settings of an app with a great many show the most used first, with those you have changed. All of them are one press away, and the
  search always looks through every one.
- Ctrl+Shift+V pastes in MoonTerm and every other terminal again. The clipboard history, which has the same shortcut, lets go of it while a
  terminal is in front.

### MoonCall comes back after a wipe
- Your profile, friends, settings and messages outlive the PC, with no account and nothing to install: up to five friends keep a sealed
  copy that they cannot open. On the new PC you type your personal key, and a friend who is online finds you by themselves. An invite code of
  theirs makes it quicker.
- The personal key is shown when MoonCall is turned on for the first time, and has to be written down before anything is backed up. If it is
  lost, nobody can open the backup. It can be renewed; the old one stops working.
- A second step, if you want it: a backup code, and passkeys on a phone or a security key.
- A server of your own can keep the backup, for companies and schools: MoonKeep, a small program for Windows and Linux (docs/moonkeep.md).
- When the same account runs on two PCs, the older one says so and stops writing over the backup.
- Everybody involved needs this version. Friends with an older one go on as before, but keep no backup.
- A message taken back, or a reaction, that went out just as a connection broke is sent again instead of being lost.

## 0.9.0-beta.16

### An account, if you want one
- Settings ▸ Account: sign up with your email (a code verifies it), and your profile, MoonCall friends, look and settings are backed up by
  themselves and come along to a new PC. Free. Nothing needs it, and chats are never sent.
- The backup is sealed on your PC with a key made from your password; the password itself is not sent either. Nobody else can read it, not
  even who runs the server.
- Two-step sign-in with any authenticator app. A recovery code opens the backup after a forgotten password and gets you in without the phone.
- MoonCall can move to the new PC with everybody in it; the old one lets go by itself.
- The account and its backup can be deleted at any time.

### The notch
- Of liquid glass it is one glass all the way: resting, on its way and open. While it opened and closed, a see-through pane without any blur
  stood in for the glass, and what was behind it showed through sharply.
- The glass has no colour but what is behind it. The colour of a song's cover no longer lies over it, and glass nobody picked a colour for is
  neutral.
- A file you uploaded with MoonBrowser, or gave a friend in MoonCall, and changed afterwards: the notch says once that the old one is there,
  with a button to open the page or to send the new one.

- **Files can be dropped on the shelf again.** The notch takes what is dragged onto it by itself instead of leaving it to the browser part,
  which had stopped listening. Links and selected words can be dropped as well. While something is dragged out, the empty part of the
  notch's window no longer takes what was meant for the window under it.
- A new tab, Downloads: what MoonGet fetches and what friends send over MoonCall, in one list with the same buttons for pause, resume, cancel
  and accept. A link put into it is downloaded.
- During a call an island of MoonCall's own stands beside the notch: who speaks, how long, microphone, deafen and hang up. The same buttons
  are in the notch's Friends tab, and a file can be sent to a friend from there.

### MoonCall
- **A shared game stays smooth.** The picture was made for reading text: when it did not fit, pictures were left out, down to one or two a
  second. Now it gets smaller instead of slower, up to 1080 lines and 60 pictures a second, and never asks for fewer than 30. While a call goes
  on, MoonCall is no longer slowed down behind a game that fills the screen. For text, "Sharp" is in the settings, with resolution and FPS.
- "File not found": a folder is packed into one file and sent, and a file dragged out of an archive or a browser is kept before it is gone.
  What went wrong is said with the file's name.
- A message no longer shows twice when both PCs reconnect at the same moment.
- The chat can be opened over a call that fills the screen. The pen is only taken with its button.
- The way to everybody in the call in milliseconds, at the bottom left; pointing at it shows each of them, with what is lost and how the
  shared screen comes in.
- Who speaks lights up. The microphone opens at a loudness that is found by itself or set by hand on a live bar; how loud you and the others
  are can be set too.
- Settings are one sheet in MoonCall itself. The list, the chat and the call are made larger and smaller by their edges, and words from 90 to
  130 %.
- Files up to 10 GB straight from PC to PC, with the time that is left, pause and resume.

### MoonCall, an app of its own
- MoonCall has its own logo, its own entry in the Start menu and its own button on the taskbar; pinned, it opens MoonCall.
- A profile, all of it free: a picture or a GIF of your own, another one as the cover (or one of five drawn ones), a second colour that tints
  your card, six frames and a few words about you. Friends see it, also while you are away; it goes straight to their PCs and is kept sealed
  there. GIFs are made small first, play on the card and under the pointer, and stand still while another window is in front.
- Whoever shares their screen can stop others drawing on it with one button beside the call's others.
- In a small window the buttons of a call no longer slip below its edge while a screen is shared.
- The sound of a shared screen is as loud as everyone wants it for themselves, apart from the voice.

### Updates of the apps
- An app that something starts again as soon as it closes (MoonFiles with its dock) is updated all the same. The update was given up when it
  was not gone within a few seconds.

### Liquid glass
- What shines and bends inside a window's edge turns the corner in a curve, as round as the look is. It met there at a right angle.

### The dock
- **What you choose for the dock stays.** A new setting could be written into the middle of a list in MoonFiles' settings file. MoonFiles then could not read the file, put it aside (`settings.toml.bozuk-…`) and lost the choice. Settings now land where they belong, in one step, and never while MoonFiles is writing.
- **One bar, one set of settings.** FoolMoon's page and MoonFiles' own Dock page now have the same settings, and what is changed in one shows in
  the other at once. A MoonFiles that was open used to keep its old values and could start a bar again that had been switched off here
  (needs MoonFiles 1.4.0-beta.5).
- Start's logo is chosen: the four squares, the moon, or a picture of yours. The preview shows the one the dock wears.
- The preview shows only what the MoonFiles on this PC draws. With one from before the capsules it says so, with a button for the update; until
  now the preview showed capsules, a rim and line icons the real dock did not have.

## 0.9.0-beta.15

### Notifications in the notch
- A message is answered from its card: in words, with one of two or three short answers that fit it, or with the app's own buttons. The answer
  goes through the app itself, so it works for any app whose notification takes one, not only the chat apps FoolMoon knew.
- A new tab keeps what came, this PC's and the phone's together: one line for a person, answered in place, put away on the phone too.
- A one-time code in a message is one click away from the clipboard. The answers and the code are found on this PC; no model is asked.
- Put one off for ten minutes, an hour, till evening or till morning: it comes back as a card at its time, also when FoolMoon was closed in
  between. Silence a person or a whole app for an hour, for today or for good: it waits in the list without a card.
- The people close to you get through a focus session. The rest wait for its end, as before.
- In the list a line can be pushed aside: right puts it away, left brings it back in an hour.
- Settings ▸ Notifications has all of it in one place. "Mute WhatsApp for an hour" and "unmute Ada" work without a model.
- The sparkle in the answer box lets MoonAgent's own model write one. It is sent only when you send it.
- A phone that rings can be answered or refused from the notch, also during a focus session.

### Devices
- Settings ▸ Devices joins this PC with your phone and your other PCs (Moon Bridge, through MoonFiles): a QR code to pair, who is here, batteries,
  files, the clipboard, "ring my phone", and whether a phone may be this PC's touchpad and keyboard. The pairing's question and its six digits
  come to the notch. Everything stays on the home network, encrypted between the devices.
- Go on reading on another device: the page open in the browser opens on the phone or the other PC, from the launcher, from Devices, or by
  saying "open this page on my phone". The address is read at that moment only.
- "Find my phone", "my phone's battery" and "send the clipboard to my phone" are understood without a model.
- One mouse and keyboard for your PCs. Put the other PC where it stands on your desk, in Settings ▸ Devices, and push the mouse over that
  edge: the pointer goes on there, and the keyboard with it. Pushed back, or with Ctrl+Alt+Backspace, it comes home. The Windows key and
  Alt+Tab work over there too. The other PC has to allow it, and no other program is needed.
- One clipboard for your PCs, when you switch it on. What a password manager marks as private no longer goes to any device; until now it went
  to the phone.
- How to add a second PC is shown step by step beside the phone's QR code.
- The shelf sends its files to a paired device; the notch plays and pauses what the phone plays, and shows its cover.
- Tell Moon from your phone. Write or say it in the Moon Bridge app, from the sofa or the kitchen: Moon does it on the PC and the answer comes
  back to the phone. It works only while "Let my devices use this PC" is on.
- When Moon needs your leave for a step and you are not at the PC, the question goes to the phone as well, with everything it is about. Whichever
  is answered first counts.
- While nobody is at the PC the phone hears of a timer that rang, a download that came, a MoonCall message or missed call, and a task Moon
  finished. Sitting at the PC, it stays quiet.
- What this PC plays shows on the phone and its lock screen, with the cover, and is paused and skipped from there. So does a laptop's battery.
- The phone's app wears this PC's look and changes with it. New photos and screenshots can come over by themselves.

### Settings
- The left side has nine lines at most instead of twenty-one: the pages stand in four groups (Desktop, Moon, Together, This PC), and the group you
  are in is open. Search, Ctrl+Tab and links to a page work as before.
- What friends may see of you (the song that plays, that you are focusing) is in Settings ▸ MoonCall too, not only in your status.

### Desks
- Keep the open windows together with their places under a name, and bring them back with a press: "save this as my work desk", "open my work
  desk". A program that is closed is opened and put in its place, one window per seat, on the screen it stood on.
- Settings ▸ Windows shows every desk as a small picture of your screens. The windows in it are moved by hand: a side gives half the screen, a
  corner a quarter, the top all of it; thrown off the picture, a window leaves the desk.
- A desk can have a shortcut, be set up when Windows starts, and minimise what is not on it. "Back to how it was" puts every window back.

### The waiting pocket
- Tell FoolMoon what to wait for and what to do then: "when Blender is done, shut the PC down", "tell me when Elif comes online", "when this film
  is over, sleep", "indirme bitince haber ver". Typed in the launcher, written on the notch's focus tab, or said aloud; no model is asked.
- It can wait for a program to close or to finish working (a render, an export, a build), for the downloads, for what plays now, for a friend in
  MoonCall, for a message from somebody, for the battery, the internet or your phone. Then it tells you, locks, sleeps, shuts down, or does
  what else you wrote.
- Before the PC goes off a card counts a minute down, and one press stops it. During a call the minute starts only once the call is over.
- A small hourglass on the resting notch says that something is waited for. While nothing is, nothing runs.
- The launcher says what a sentence will do while you type it, for everything MoonAgent does without a model.
- After one letter the apps you use come first, no longer the commands that happen to begin with it.

### Corners and idle keys
- The corners of the screen do something: leave the pointer in one for a moment and it shows the desktop, locks the PC, opens the clipboard, sets a
  desk up, or does whatever else a shortcut can do. Settings ▸ Windows has a small desktop whose corners the jobs are thrown at. They rest in
  games, in films and while something is dragged.
- A key that lies idle gets a job: Caps Lock is Esc when tapped and Ctrl when held, opens the search, deletes, or does nothing at all. The same
  goes for Insert, Scroll Lock, Pause, Num Lock, the menu key, the right Ctrl and Shift, and F1 to F12. Settings ▸ Shortcuts shows the keyboard and lights up
  what you press. With Shift the key is itself again, and no driver or second program is needed.
- "Turn off the screen", "show the desktop" and "show the open windows" can have a shortcut too.

### On the screen
- Win+Shift+T reads QR codes too. The code's address stands there before you open it; the code of a Wi-Fi gives its name and password. "Read the QR
  code" and "open the QR code on the screen" do it without a hand.
- Keep a window on top of the others: "keep this window on top", the launcher, or a shortcut. An edge in your colour shows that it is.
- Keep the PC and its screen awake, for as long as you say ("awake 2h", "keep the PC awake for two hours") or until you end it. A small cup in the
  notch shows it and ends it. It stops by itself when the battery is nearly empty.

### Side by side with friends (MoonCall)
- Every conversation and group has a pool: files, notes, links, looks and widgets that stay there for everybody in it. A file comes from
  whoever has it and is nearest, so it is still there when the one who brought it is away. What is put in is signed; nobody can add
  something in another's name, and a file whose content does not match is thrown away.
- Groups are communities now: up to 24 people, and a code that lets anyone who has it in for seven days, without becoming your friend.
- Give a friend the look that is on, or a widget of yours. They see it in the conversation and try it in Settings with one press.
- Focus together: 25, 50 or 90 minutes that end at the same moment for everyone who joins.
- How you are, for friends to see: a sign and a line, for an hour, today, or until you clear it. The song you are listening to and that you
  are focusing show only when you switch that on.
- Small pushes: nudge, wave, a heart, a coffee, a laugh. They come down in the notch and are given back with one press.
- The notch has a tab for friends: their moons, what they are up to, a word or a call from there. Drag a file over the notch and let go on
  somebody's moon, and it goes to them; for one who is away it waits until they come.
  From the shelf, files, text and links go to a friend with a button: choose what goes, then press their moon.
- What a friend wrote is read in the notch, on that tab, and answered there: in words, or with one of the short answers that fit it. MoonCall need not be
  opened, and a message counts as read only after it stood there for a moment. A file they offer is taken there too, by holding on.
  What was put into your pool since you last looked stands there as well: get it, open it or copy it on the spot.
  The card that comes down when a file is offered, or something is put into a pool, has the same buttons.
  When a file on its way breaks off, the notch says it waits again; when the disk is full, that is said there and in MoonCall.
- Discover and Widgets have a "send to a friend" button.
- Listen together: a friend's song plays on your PC too, at the same second (within a tenth of one when tried). Each PC plays it itself, in
  FoolMoon's own player, so nothing is streamed between you; a song from Spotify or anywhere else is looked up on YouTube by name and length.
  Their pauses, jumps and next songs come along. Pause or pick something else yourself and you are on your own again.
- Send the song you hear as a card with a play button.
- Friends are in the search box: `@elif on my way` and Enter sends it, `@` alone lists everybody with what they are up to, and from a
  friend's row you call, wave or listen along.
- A FoolMoon card dropped on the notch's shelf is recognised: its name, its colours and a button to try it.
- Friends are known to MoonAgent by name: "call Elif", "tell Elif I'm running late" (it asks before it sends), "listen with Elif", "what is
  Elif listening to". This is done at once, without a model.
- Point at things on a screen a friend shares: a click makes a ripple, a drag draws a line in your colour. They see it on their real screen,
  over whatever they are doing; it fades by itself, takes no click from them, and one switch in the call turns it off.
- Needs no account. Friends, messages and this PC's key are always encrypted on disk, also when encrypting private files is switched off in
  Settings; so are the names in what waits for a friend.

### Looks and widgets as cards
- Your desktop or a widget of yours becomes a picture to send: a small view of it, its name and a QR code. The picture carries the look
  itself; whoever gets it drops it on Settings, or pastes it there, and tries it. A chat that shrinks the picture does not spoil it.
- Your own wallpaper is on the card only when you ask for it.
- The community shelf takes widgets too. A card goes on it from the card's own window, through an issue on GitHub that is looked at first.

### Drawing on the screen
- Win+Shift+D lays a clear sheet over the live screen: pen, marker, arrow, box, circle, and a light that goes out by itself. A line held still
  for a moment becomes the straight line, circle or box it was meant to be; Shift keeps it straight, the wheel changes its width.
- In a call or a film those who watch see the drawing. Space leaves it standing while you go on working under it, the other mouse button rubs
  out what it is on, Ctrl+Z takes back, Ctrl+C takes a screenshot with the drawing, Esc puts it all away.
- While you share a screen in MoonCall, the pen under the call lays the sheet over the screen you share.
- A screen whose brightness is turned down in software no longer comes out dark on screenshots: how much is missing is measured, and put back.

### The screen as a film
- Win+Shift+R records a window, a part of the screen or all of it, with what is heard and, if you like, the microphone. A small strip pauses
  and stops it; it is not on the film, and a red outline shows what is. The film is an MP4 in Videos ▸ Screen Recordings.
- The notch shows that it is recording and for how long; a click on it ends it.
- The graphics card does the work, so a game or a call beside it goes on as before. No other program is needed.
- The card afterwards plays it, copies it, makes a GIF of it for a chat, or throws it away.

### Files as something else
- Files on the notch's shelf turn into others with one press: pictures into JPG, PNG or one PDF, a film into a GIF, only its sound or a
  smaller film, sound into MP3, M4A, WAV or FLAC, a PDF into pictures. The new file lies beside the original, which stays as it was.
- It is done on this PC with what Windows has. MoonAgent uses the same and no longer needs ffmpeg for it.

### Simpler
- Settings opens on Home: your desktop as it is, eight ready looks one press away, and the ten switches used most.
- Light, Balanced or Full: one choice for how much of this PC FoolMoon may take, with what it uses right now beside it. Listening for a wake
  word is never switched on by it.

### Steadier
- Scroll bars look the same in every window; Windows no longer draws its own with arrows. Long names of microphones and cameras are cut to what
  tells them apart.
- Settings ▸ Windows looks up what there is to install when it is opened, and says when GitHub cannot be reached.
- FoolMoon comes back by itself after a crash, and without its effects when it happens again at once.
- Two parts of FoolMoon reading the clipboard at the same moment could end it. They take turns now.

## 0.9.0-beta.14

### The Windows key
- Win no longer opens the Start menu while the launcher, Settings or another window of FoolMoon is in front. Windows was not showing FoolMoon
  its keys there.
- When Windows drops the keyboard hook after a freeze, a second one takes that very press. Before, Start opened until something else was typed.
- Nothing looks at the keyboard a hundred times a second any more to find that out.

### The launcher's edge
- One edge instead of two: the bar has the corners of your look, and a soft shadow. Windows drew another, tighter corner behind it, and what was
  in between showed through as a bright gap. Clear stone keeps Windows' own corners, inside and out.

### The notch
- Opens as soon as the pointer is on it. It was looked for only nine times a second, and each look waited for whatever else FoolMoon was doing.
  A pointer that only passes by no longer opens it.
- From tab to tab nothing is stretched any more. The notch grows and shrinks around what is in it, and the row of tabs rides on its edge;
  before, everything in it was pulled along and shoved back into shape at the end.
- A tab opens at its full size with what it knew last, and brings itself up to date. It used to open empty and grow a moment later.
- With the tabs on top, they are on top on every tab.
- No longer an empty card in Alt+Tab, and it is there on every virtual desktop. The pet and the widgets too.

### While you were away
- Back at the PC after ten minutes or more, the notch says in one card who called and wrote, what MoonAgent finished, which timers rang and
  what was downloaded. It is kept in memory only, waits for the end of a focus session, and comes back with "What Happened While I Was Away?"
  in the launcher. Settings ▸ Notch switches it off.

### Day and night
- One look by day and another by night, changing over with the sun or by the clock (Settings ▸ Appearance). What you change belongs to the one
  that is on. Windows' own light and dark can go along.

### Undo in Settings
- Ctrl+Z takes back what was changed: the look, the theme, any switch, the dock. Ctrl+Y does it again. A slider pulled along is one step, and
  undoing goes to the page it was changed on.

### Where the sound comes out
- Moved from the notch's System tab, from the launcher (type the device's name, or "headphones") or by asking MoonAgent.

### Easier
- ↓ on the empty launcher shows what you probably want. Enter there used to run the first of those out of sight; now it shows them first.
- An answer can be read from its first words, while the voice still gets ready.
- Every page of Settings is in view in a low window, down to the last.
- "Search Snippets" is offered only to those who have some.
- Lighter: the neural voice is no longer loaded at every start just to be let go again; it loads when you turn to MoonAgent.

### MoonCall
- Laid out the way you know from other places to talk: groups down the edge, friends and rooms beside them, the conversation, and who is in it.
  A group has a place to write and a voice room to walk into. The call that goes on, your microphone and what you hear are at the foot of the list.
- Adding a friend is a page of its own, and the first one you see: make a code, or paste one.
- The window is no longer see-through. Its page was never painted, so whatever lay behind it showed.
- A call no longer keeps the processor busy redrawing the window.
- Friends, in a window of their own: messages, files, voice and video calls and screen sharing, straight from your PC to theirs.
  No account and no phone number: a friend is added with a code that works once, for one person, within a day.
- Everything between two PCs is encrypted from end to end. A message to somebody who is away waits on your PC and goes out when you are both on.
- A file is taken by holding its button down, so nothing arrives by a stray click. Programs are pointed out, nothing opens by itself,
  and one that broke off goes on where it stopped.
- Calls ring in the notch and are answered there. Groups of up to eight. Friends can be muted and blocked, and a number both read out
  shows that nobody stands between them.
- Off until you turn it on in Settings ▸ MoonCall; until then it connects to nothing. How two PCs find each other is yours to choose there.

### Notch and Dock workshops
- The previews are places to play: pull the notch's sides, corner and grip, carry the light nearer for more glow, throw materials, paints,
  patterns, edges, typefaces and habits at it from the box of pieces. A paint dropped on another mixes a new one; a good shake takes it all off.
- The dock's preview the same way: carry it to the right edge, push its islands together into a bar, pull the bar apart, push it under the
  edge to hide by itself, then pull the star to send it to the desktop.
- 24 ready looks for the notch and 24 for the dock, and any look made by hand can be kept beside them. All of it is also in the plain settings below.
- New for the notch: patterns, edges, glow, typeface, motion, width at rest. New for the dock: its own colour, any size, and nineteen more switches.

### Slingshot
- The notch in the way? Pull it down and let go: it flies off and every click goes to what was under it. Rest the pointer at the top middle
  and pull the grip that comes out to have it back.

### One character
- The Moon Pet, the first run and the logo are the same new moon. The line in its bar is its voice, and in the first run how far you have come.
- The installers have the site's look, from the first page to the last.

### First run
- It opens with a strike: the mark is hammered out of the dark, and the colour of the theme you pick runs over the window from under the pointer.
- On the last page the moon sleeps; hold it and it wakes, and FoolMoon opens. The button beside it does the same.

### Icons
- Every app of the family, and every installer, wears the new marks. `scripts/kit.mjs` paints them from the drawings in the shared core.

### Fixed
- The notch no longer shifts or leaves a drop beside it while opening at a size other than 100 %.
- Settings at its narrowest: nothing hangs over an edge or lies on something else.
- The tail of a g or y is no longer cut on widgets.

### Screenshots
- **Hide private info** in the drawing window (or S): passwords, card and account numbers, identity and phone numbers, e-mail addresses and
  keys are found on the picture and covered for good. Worked out on this PC; each part can be taken back.

### MoonWidgets
- Clocks, dates, weather, what the PC is doing, music, tasks and the moon as cards on the desktop: 30 ready-made ones, 15 themes,
  8 whole layouts. Settings > Widgets shows the desktop in small; whatever is moved there moves on the real one.
- A workshop to make one: put parts on a card, drag them, choose what they show. A widget is a line of text to share, and holds
  only words, numbers and colours, so one from somebody else cannot run anything.
- Under every window and cut to the cards' outlines, so clicks between them reach the desktop. While a window covers them, meters
  and seconds wait.

### Account
- Accounts open in a later version. Until then Settings has no Account page, and FoolMoon needs none for anything.

### Community shelf
- The list of shared looks lives in this repository (`market/`).

### One look
- **Moonstone**: every window is drawn from one engine. A material (moonstone, ceramic, paper, titanium, obsidian,
  velvet or glass), a stone and where the light falls are worked out into all the colours and shadows, and whatever is picked,
  words stay readable: the engine moves the ink until they are.
- **New icons**: a white shape in black stone that says what the app does, and one red part in it. The icons inside the
  windows follow the same rule.
- The other FoolMoon apps get the finished colours and shadows, not a guess at them, and follow a change at once.

### Apps page
- Type "uygulamalar" or "apps" (or use the tray menu): the other FoolMoon apps are installed, updated, opened,
  closed and removed here, with what each really uses in memory. It takes the place of MoonHub, which can be removed.
- An installer runs only when its size, its SHA-256 and its signature all check out. An app is asked to close; it is never ended
  by name.
- A GitHub key for private repositories is kept in Windows' Credential Manager (MoonHub's plain-text one is moved there).
- Ctrl+Shift+Esc can open MoonTask.

### Taking things from the screen
- **Win+Shift+S** and **Print Screen** are FoolMoon's: the screens stand still about 30 ms after the keys, with no web page and no
  other program behind it. Drag a part or click a window; it is copied before the card with it has come up.
- **Win+Shift+T** selects text that cannot be selected, in pictures, videos and locked windows: drag over it like in any document. Windows'
  own recognition reads it on this PC, at three sizes at once, and they vote on every word. No model and nothing sent anywhere.
- **Win+Shift+C** picks a color, **Win+PrtSc** takes the whole screen, **Win+V** opens the clipboard history and **Win+.** the emoji.
  Each has its switch in Settings > Shortcuts; one that is off is Windows' again.
- The card: draw on the picture, copy its text, pin it over everything, or drag it into an app.
- **Screenshots** in the launcher finds pictures by the words on them, whoever took them, as a list or as a wall of pictures.
- Drawing on a picture: arrows, boxes, a pen, text, cutting, and covering that cannot be undone by trying letters.
- Fixed: after text recognition ended, Windows could unload it while FoolMoon still pointed into it, and the next reading crashed.

### Previews
- A folder or an archive shows what is in it, a Word, PowerPoint, Excel or OpenDocument file its words, and a PDF its first page.
- 3D models (STL, OBJ, PLY, OFF, glTF, GLB, 3MF) turn under the pointer, every triangle drawn, a million of them in under 20 ms.

### Lighter
- Endless animations run on one slow clock instead of the screen's refresh, and stop while a window is hidden or
  Windows saves the battery. On a 180 Hz screen: MoonAgent at work from 35 % of one core to 5, music from 24 to 8.
- Windows no longer has its memory emptied to make the number in Task Manager look small; a hidden FoolMoon runs on the frugal cores instead.

## 0.9.0-beta.2 — 2026-12-16

### Ecosystem & Previews
- Live inline preview pane inside the main Alt+Space search results for folders, archives (ZIP/Office/APK/JAR), text/code files, images, and rendered 3D models (OBJ/STL).
- One-key **Peek** (`Ctrl+P`) integration launching MoonFiles' universal instant previewer when installed.
- Named Pipe search bridge (`\\.\pipe\FoolMoon.Files.Search`) for instant queries when MoonFiles is installed.
- Live shared ecosystem theme sync (`%APPDATA%\FoolMoon\shared\theme.json`), Live Notch & Theme Studio, `.moonpack v2` (`foolmoon://pack/...`) sharing, and PNG showcase card export.
- Local, sealed Adaptive Engine (`habits`) for frecency, time-of-day, typo/abbreviation memory, and foreground context.

### Windows Key & Fullscreen Games
- Hardened standalone `Win` key tap guard: preserves all `Win+*` combos (`Win+Tab`, `Win+D`, `Win+E`, `Win+L`, `Win+Shift+S`, `Win+V`, etc.) and ignores `Win+mouse` drags, long holds (> 650 ms), and fullscreen games.
- Blocks accidental notch peek & hover clicks while a fullscreen game is active.
- Registers automatically in `%APPDATA%\FoolMoon\shared\apps.json` and syncs `winKeyReplace` from `shared/system.json` (MoonHub).

## 0.9.0-beta.1 — 2026-12-12

### Voice commands
- Much more is done by voice with no model connected:
  - the time and the date ("saat kaç", "bugün günlerden ne", "yarın ayın kaçı"), and the time in another city
    ("Tokyo'da saat kaç"), with its summer time;
  - the battery ("pil kaç"), the disks, memory and processor ("disk ne kadar dolu", "RAM
    kullanımı"), the local IP address and how long the PC has been on, each in one sentence;
  - the weather where you are, tomorrow's, or in a city ("İzmir'de hava nasıl"). Where you are
    is the city the notch's weather panel shows. A city with no apostrophe ("ankarada hava
    nasıl"), as speech often writes it, works too;
  - sums ("25 kere 4 kaç", "80'in yüzde 15'i kaç"), said back with the right Turkish endings;
  - money and units ("100 dolar kaç TL", "dolar ne kadar", "5 kilometre kaç mil"), with the
    rates and units of the launcher's calculator row. Rates are fetched once a day; offline,
    the last ones are used and their age is said;
  - music and videos ("Tarkan çal", "Spotify'da Duman çal", "YouTube'da kedi videoları aç");
  - searches on Google, YouTube, Wikipedia or the map ("Google'da hava durumu ara");
  - directions and places nearby, opened on the map ("Kadıköy'e nasıl giderim", "en yakın
    eczane nerede", "pharmacies near me");
  - a stopwatch ("kronometre başlat", "kronometre kaç oldu", "kronometreyi durdur");
  - closing an app ("Chrome'u kapat"), which asks first;
  - your Downloads, Documents and other main folders ("indirilenleri aç", "belgeler klasörünü
    aç"), OneDrive or not, and the file you downloaded last ("son indirdiğim dosyayı aç" or
    "… göster"); a program or a script asks before it runs;
  - a coin, dice and a number picked at random ("yazı tura at", "iki zar at", "1 ile 100
    arasında bir sayı seç");
  - window layouts ("pencereyi sola yasla", "tam ekran yap"), the desktop and a screenshot;
  - FoolMoon's and MoonAgent's settings ("FoolMoon ayarlarını aç", "open MoonAgent settings");
  - restarting, shutting down and sleep, which ask first;
  - Windows' Bluetooth, Wi-Fi, Do not disturb, Night light and brightness pages ("bluetooth'u aç");
  - reading your notes, to-dos, reminders, recent notifications and running apps.
- "bilgisayarı yeniden başlat" and "bluetooth'u aç" were taken for the names of apps to open,
  and "Chrome'u yeniden başlat" for a request to open Chrome; restarting an app is left to the
  model.
- MoonAgent could not open Settings ▸ Voice commands: the page was missing from the ones it
  knows, and it said there was no such page. "ses komutlarını göster" opens it with no model.
- A task turned off in Settings ▸ MoonAgent ▸ Permissions is said to be off in plain words, not
  with the note meant for a model.
- "müziği aç" with nothing paused plays your favourite music instead of waiting for a model.
- A window layout is named as the launcher names it ("Pencere: Sol yarı", not "left-half"), and
  its errors are in your language.
- "bunu kapat", "sekmeyi kapat", "her şeyi kapat" and "open a new tab" were taken for apps
  called "bu", "sekme", "her şey" and "a new tab"; they are left to the model.
- "alarm nasıl kurulur" cancelled an alarm ("nasıl" ends with "sil") and "what is a timer"
  listed the timers; a question about alarms and timers goes to the model.
- "weather in London this weekend" looked for a place called "London this weekend", and "hafta
  sonu İstanbul'da hava nasıl" for "hafta sonu İstanbul"; a day further off than tomorrow is left
  to the model. "tonight" is today.
- Settings ▸ Voice commands said "ses komutlarını göster" opens Settings ▸ Shortcuts; each page
  is named as its tab is titled.
- "gece ışığını aç" was taken for an app called "gece ışığı"; it opens Windows' Night light
  settings.
- "her gün 8'de uyandır" set a single alarm called "Her". FoolMoon's alarms ring once, so one
  asked for every day, every Monday or every 10 minutes is left to the model.
- The launcher's calculator row takes "derece" for Celsius: "30 derece kaç fahrenheit".
- A folder a voice command opens can be written the way Windows writes places:
  "%USERPROFILE%\Downloads", "%APPDATA%" or "~\Documents". It was taken for a web address.

### Launcher
- A date or a phone number typed into Alt+Space is no longer worked out as a sum: "2024-01-01"
  showed 2022, and "555-123-4567" and "12/05/2026" a result too.

### File search
- Without Everything, a file is found with or without its Turkish letters: "butce" finds
  "Bütçe 2026.xlsx" and "subat" finds "Şubat raporu.docx", as they already did with Everything.

## 1.8.0 — 2026-12-11

### Voice commands
- Settings ▸ Voice commands lists in one place everything that is done by voice with no model:
  timers and alarms, notes and to-dos, music and the volume, apps and websites, the PC, and
  FoolMoon itself, each with sentences that do it. A click on one, or anything typed into Try,
  says what saying it would do, before it is said.
- Your own voice commands: a phrase, or several ways to say it, that opens an app, a game, a
  website, a folder or another program's link, types a text, runs one of FoolMoon's commands
  (lock, a window layout, Lens and the rest), or does a list of voice commands in turn. Each line
  of a list says whether it works without a model. A command can be turned off, edited or
  removed. One with the same words as a ready command takes its place, which is said when it is
  saved; one with the same words as another of yours is refused.
- With no model, a request that needs one says so and points to Settings ▸ Voice commands.
  Settings opens on the way to a model only the first time, not each time something is asked.
- "vikipediye git", "instagrama gir" open the website with the ending written on, as speech comes
  out, and "önceki şarkıya geç" and "zamanlayıcılar ne durumda" are done without a model.

### Local models
- A long task on FoolMoon's own model no longer stops halfway with an error. Its context is set by
  the graphics card (16K tokens under 6 GB), and a task reading several web pages outgrew it. What
  would not fit is now shortened, oldest first: the turn's earlier results, then the conversation
  before the question. The instructions, the question and the newest result always go whole.
- Clicking into the conversations window's box while LM Studio had to load MoonAgent's model left
  that window stuck on "Thinking", and a message typed there was not sent; the notch showed the
  same never-ending step. Loading ahead of a question is now quiet, and a question asked while it
  runs shows "Loading the model" until the model is ready.
- A text job from the launcher (fix, translate, shorten…) or the reply preview in Settings, run on
  a model LM Studio had let go, loads it once with room enough. LM Studio loaded it with its own
  short context, which the preview's instructions could overflow, and the next question had to
  load it again.
- MoonAgent works with Ollama on any graphics card. Ollama ran it in 4K tokens of context on cards
  with less than 24 GB, where its instructions and tools alone do not fit, and cut the rest without
  a word, so answers made little sense and tools were called wrongly. Every request to Ollama now
  says the context it needs, sized as for LM Studio and kept as it is loaded when it holds the
  request, so Ollama is not made to load the model again for a short job. The context length in
  Settings applies to Ollama too. An error Ollama sends partway through an answer is said as one.
  Ollama's models that only turn text into vectors (bge-m3, all-minilm) are no longer offered as
  MoonAgent's model, nor let go of to make room for it.
- FoolMoon's own model thinks briefly before it answers, unless **Think before answering** is
  turned off. With MoonAgent's instructions and tools, Qwen 3.5 9B picked the right tool for 88–93%
  of everyday commands when it thought first and for 64–72% when it did not, and without thinking it
  often said it had done what it had not. Thinking costs about half a second a turn on a fast
  graphics card. The switch was stored as off for everyone before, so it is on for everyone now.
  It covers LM Studio and Ollama too, which are asked not to think with `reasoning_effort`; a
  server that does not know it gets the request again without it.
- A job on a piece of text from the launcher (fix, shorten, translate, summarise…) and describing
  a screenshot never wait for the model to think. Left to LM Studio, Qwen 3.5 9B thought 22–38 s
  over one sentence to correct or translate; it now takes about half a second, and came out better.
- A model on this PC that thinks far longer than usual with nothing said is cut short and asked
  again not to think. Once in some hundred commands Qwen 3.5 9B thought for four minutes and said
  nothing.
- After a tool's result the model answers or takes the next step without thinking first. Asked to
  think there, Qwen 3.5 9B in LM Studio wrote its answer inside the thinking, so nothing showed, or
  lost the next call: the weather was never told and Notepad's "opened" never said, 0 times in 6,
  while without thinking it was right 6 in 6. A first reply that comes back as thinking only is
  asked for again without it.
- A reply that only says the model is about to act ("Minecraft'ı başlatıyorum.", "I'm opening it
  now") and calls nothing is asked for again with a tool call required, once a turn. After listing
  the games Qwen 3.5 9B ended so two times in six and no game started; asked again it called
  start_game six times in six. A required call that only repeats one already made is taken as words
  about a finished action, and the first reply stands. The command eval asks again the same way.
- MoonAgent tells a reply about an action from one that does it by the verbs of what its tools do
  and the forms Turkish makes of them ("kilitliyorum", "bakayım", "durdurdum"), where it had a short
  list of words: "Bilgisayarı kilitliyorum." or "Müziği durdurdum." with nothing called went by.
  A poem or a sentence reworked in the reply ("yazdım", "değiştirdim", "ekledim") is no longer
  taken for a claim. With thinking off, Qwen 3.5 9B's first step was right for 51 of 65 commands,
  from 48–49.
- With none of the models it knows downloaded, MoonAgent picks one its server says can call tools
  (LM Studio's "tool use", Ollama's "tools") instead of the first in the list. DeepSeek R1 8B,
  which LM Studio lists without tool use, called a tool for 8 of 65 everyday commands.
- A reply made only of calls written out as code, one to a line ("media(action=pause)"), is run
  instead of shown, when each line names one of MoonAgent's tools. Gemma 4 E4B in LM Studio
  answered so once in some hundred commands.
- "panoda ne var" and "geri dönüşüm kutusunu boşalt" ("what's on my clipboard", "empty the recycle
  bin") are done on the spot, like timers, with the same permissions and the bin's own question. A
  9B model took the clipboard for a folder and said it had emptied the bin without doing it.
- The command eval (`FoolMoon.exe --eval`) keeps what the model said, and a failed command shows
  the start of it.
- A downloaded model that could not be deleted (another program holding its file) says why under
  the models; the delete passed over it without a word. A failed move clears with the next try.
- A model download stopped part way shows in Settings with Continue and a button to delete what
  came. Once Settings had been closed it was left on disk unseen, often several GB.
- Settings ▸ Components says how much space downloads stopped part way hold (a Whisper model, a
  voice engine) and deletes them when asked twice; Install still continues them from there.
- A double click on Install (a component, a voice engine) or Get (a model) installs it: the second
  click landed on the Cancel button that took its place and stopped it again, or said the install
  had failed with "busy" while it went on.
- Remove in Settings ▸ Components asks once more before it deletes a download, and says why when
  it could not.
- Removing a pack or a linked service asks once more too; one click removed a pack that only its
  file brings back, or a service with the token typed in for it. A removed pack takes its pet with
  it, so the moon comes back instead of a pet that is gone.
- A shortcut recorded for one command that another command had moves over and Settings says which
  command has none now; it was taken from the other one without a word.
- A backup whose look was spoilt by hand is still restored, keeping the look you had; it stopped
  half way, with the settings on screen no longer the ones saved and nothing said. A backup in the other
  language turns every window to it at once; they stayed in the old one until FoolMoon was started
  again. The agent picked, the Win key and the pet in a backup take effect at once too.
- A model in LM Studio or Ollama that sees is given the screenshots even when its server was still
  starting the first time MoonAgent asked. The guess made from its name then stood until FoolMoon
  was closed. Gemma 4 and GLM-4.6V are known by name as models that see.

### Hosted models
- OpenRouter: a wrong key is said as soon as the service is added. Its model list answers without a
  key, so a wrong one looked fine until the first message was turned down. Every other service
  Settings offers was checked against what it really answers to a wrong key.

### MoonAgent on the web
- The same search made again within ten minutes is answered from the first one instead of being
  sent again: DuckDuckGo turns a PC away after a few searches in a row, and a model repeating its
  searches brought that on sooner. While it does, MoonAgent is told what it can still do (read a
  known page, look something up on Wikipedia) instead of a bare "HTTP 202". A page a site will not
  let programs read says to read another source.
- A web page written in windows-1254, Latin-5 or another code page reads as it should; MoonAgent
  could not read it at all, as it took every page for UTF-8. The charset comes from the response or
  the page's own meta tag.
- Text files saved as "Unicode" in Notepad, or written by Windows PowerShell, are read instead of
  being turned down as not text, and Turkish files saved as ANSI keep their ğ, ş and ı, for
  MoonAgent and in the launcher's file preview.
- Text MoonAgent adds to a file, or changes in it, is written in the file's own encoding and line
  endings. Added to a "Unicode" file as UTF-8 it broke the whole file, and in an ANSI one the new
  ğ, ş and ı came out as "ÄŸ"; changing such a file failed outright.
- When the search service turns searches away for a while, MoonAgent says so and waits a few
  minutes before searching again, instead of passing on a bare "HTTP 202" and asking again at once.

### Speed
- The launcher and Lens, kept loaded so they open at once, give back the memory WebView2 can spare
  while they are hidden (its caches and decoded pictures) and take it again when they open.
- The pet holds still while nobody has been at the PC for ten minutes: its breathing and blinking,
  drawn twelve times a second, stop until someone is back, and FoolMoon looks at the cursor for it
  once a second instead of eight times.
- Well-known websites asked for by name open at once: "youtube'a git", "instagram'a gir", "go to
  reddit". "Netflix'i aç" opens the app, or the website when there is no Netflix app.
- "Bilgisayarı kilitle", "karanlık moda geç", "açık temaya geç", "sessizden çıkar" and their
  English forms are done at once, without waiting for the model.
- An answer coming into a long conversation in the conversations window no longer stutters. Every
  word of it drew the whole conversation again, about 70 ms a word at 400 messages; now only the
  answer is drawn, as fast as in a new conversation. Typing in the box is twice as quick there too.
  The whole conversation on the notch's Moon panel is drawn the same way.
- MoonAgent opens an app or a website asked for by name and nothing more ("hesap makinesini aç",
  "Spotify'ı başlat", "github.com'u aç", "open notepad") at once, without the model, and tells or
  sets the volume ("ses şu an kaç", "sesi yüzde 30 yap") the same way. Only an exact name opens
  that way, so "dosyayı aç" never starts File Explorer; anything else still goes to the model. On
  the command eval the model had sometimes opened calc.exe as a file, typed github.com as an app or
  said it had stopped a video without doing it.
- "Sesi biraz daha aç", "sesi çok kıs", "sesi sonuna kadar aç" and "sesi yarıya indir" change the
  volume at once too. They went to the model before, which took a few seconds for a step.
- "Hey Moon, Spotify'ı aç", "Moon, sesi kıs" or "Moon, geri al", typed or said in a conversation, are done at once
  like the same words without the name; the name was read as part of the app's.
- "Sesini değiştirmek istiyorum" or "change the keyboard shortcuts" opens that page of Settings at
  once; the model used to explain where it was instead.
- Removing a voice engine or a Whisper model, moving a large folder to the Recycle Bin from the
  launcher and importing a skill no longer freeze every window (the notch, the launcher, the pet)
  until they finish: they run off the main thread.
- Pinning, deleting or clearing clipboard history entries no longer stalls the windows for a moment
  each time once the history holds thousands of entries: it is saved off the main thread.
- Listing packs in Settings and putting a pack on the pet read them off the main thread; each is
  checked whole, pictures and all, and the windows stalled meanwhile.
- The Components page reads what is installed off the main thread: its first look at the graphics
  card runs nvidia-smi, a moment every window stalled for.

### Screens
- Every window reads under a Windows contrast theme (Settings ▸ Accessibility ▸ Contrast themes).
  Switches showed no knob and no state, the page, option and row chosen looked like the others,
  every task carried a tick done or not, the letters a search matched showed as a blank box,
  download and update bars did not fill, and buttons read as plain text. They are drawn in the
  theme's own colours now; a colour to pick and a theme's picture keep theirs, and the first
  run's moon, stars and sea are left out.
- With Narrator or another screen reader, the launcher says how many results there are as you
  type and reads the row the arrow keys move to; it said nothing about either. The chat window
  reads MoonAgent's answer out once it is whole. In Settings, the first run and the notch, each
  row of options says which one is chosen, a toggle button whether it is on, the menu which page
  is open and the launcher's menu buttons whether their menu is open. The notch's close buttons
  are read as Close, not as their key.
- The notch goes back to the middle of the main screen when the screens change: a laptop docked or
  undocked, another main screen picked, a new resolution or scale. It stayed where it was, off
  centre or on a screen that was no longer there.
- Window layouts on a screen with another scale (150% to 100%, say) give the size asked for; the
  app resized itself on arrival and was left larger or smaller. A maximized window sent to the next
  display arrives maximized, as with Win+Shift+arrow. A window running as administrator, which
  Windows does not let FoolMoon move, is said so to MoonAgent instead of reported as moved.
- The pet comes back to the taskbar when the screen it was on is taken away; it went on resting
  where nobody could see it. One put on another screen on purpose stays there.

### The launcher
- Holding Space after Alt+Space listens only while Space is down, and what was said is written into
  the search box when it comes up. Once Windows had let a Space key-up slip past FoolMoon, even a
  quick Alt+Space started listening and went on until Esc, which threw the words away. Holding
  Space works with a program run as administrator in front as well, and those programs no longer
  count as the keyboard hook having been dropped.
- The calculator takes a percentage written before its number, as Turkish writes it ("150 + %18" is
  177), a share of a number ("150'nin %20'si", "20% of 150"), square roots (sqrt, karekök, √),
  sin, cos and tan in degrees as Windows' calculator starts, log, ln, abs, π and e, 5! and 1e3.
  All of these showed nothing before. "e" or "pi" typed alone is still a search. The cheat sheet
  shows the new kinds.
- A file name too long for the list is shown whole above the file's details, and under the pointer
  in any list that cuts a name short. It was cut off everywhere, so two long names alike could not
  be told apart.
- On a Turkish Windows an app is also found by its English or file name, as Start finds it: "calc",
  "notepad", "cmd" or "taskmgr" bring up Hesap Makinesi, Not Defteri, Komut İstemi and Görev
  Yöneticisi. Only from the start of a word, and below a match on the name shown. Windows' own apps
  answer to their name in the other language as well ("hesap" finds Calculator on an English
  Windows), and MoonAgent's "open …" finds them the same ways.
- A snippet of several lines, or a long one, is pasted rather than typed, and the clipboard is put
  back after. Typed, an editor's auto-indent changed it line by line (VS Code indented every line
  twice) and a long one came slowly. The text is kept out of the clipboard history and Win+V.
- Copy URL on a quick link copies the address opening it goes to: every {query} and {clipboard}
  filled in, and spotify: or obsidian:// links with the words as typed. It filled only the first
  {query}, left {clipboard} in, and encoded words those apps take plain. Opening a link reads the
  clipboard only when the link asks for it.
- Reminders understand more of how people say them, still without a model. "Pazartesi 9'da
  toplantıyı hatırlat" rings on Monday; it rang at the next 9:00. "Bir buçuk saat sonra" is a
  90-minute timer, not an alarm at 1:30. Also understood: "2 gün sonra", "3 gün sonra saat 9'da",
  "gece yarısı", "öğlen", "yedide", "on birde", "on dakika sonra uyar" and "alarmlarım neler".
  An hour said without morning or evening ("5'te hatırlat") is the sooner of the two, so said at
  two in the afternoon it is 17:00, not five the next morning; "7'de uyandır" stays the morning.
  A reminder's name keeps the capitals it was written with ("İlacımı", not "Ilacımı"), and a
  closing "diye" or the words for the day and time are left out of it.
- An alarm or reminder set before the clocks change for summer or winter time rings at the hour
  asked, not an hour early or late: the time is read with the offset the zone has on that day.
  Read from two clocks, the offset was also a minute off now and then.
- The day after the clocks change, yesterday's conversations and clipboard entries are listed
  under Yesterday again, not among the older ones: that day has 23 or 25 hours, not 24.
- An alarm, reminder or timer the PC slept through by more than an hour is let go, as one is after
  a restart. It rang and was read out the moment the lid was opened, hours after its time.
- An alarm or reminder more than a day off says the day it rings on in the notch and the launcher
  ("Pzt 09:00"), and a week or more off its date. Monday's reminder showed as a bare "09:00" that
  read as today.
- "b64" with a long pasted text (a hundred KB or more) answers again; the card stayed empty.
- The calculator reads thousands grouped with spaces (1 000 000) and the minus sign − copied from
  documents. Two numbers with only a space between them give no answer: "1 000 + 1" came out as 11
  and "4 4+1" as 45.
- AI on Selected Text on a shortcut such as Ctrl+Shift+A, and pasting from the clipboard history with
  Alt+1…9, wait for those keys to be let go before copying or pasting. Sent under them, the copy
  reached the app as Ctrl+Shift+C (Chrome's element picker) and the paste as AltGr+V.
- A clipboard history of thousands of entries, and the emoji picker, open at once and stay quick
  under the arrow keys: the list is drawn a page at a time, more as it is scrolled or walked down.
  Drawn whole, it was slow to open and every key press redrew all of it.
- Clipboard history leaves out text over 4 MB, as Windows' own does, and its preview draws the first
  20,000 characters of a long text while still counting and searching all of it. A whole log
  copied was kept in full and drawn in full, which froze the launcher.
- A large picture pasted right after it was copied lands in the app. Clipboard history turned it
  into a PNG while it held the clipboard, which takes a good part of a second for a big screenshot,
  and the app pasted into could not open the clipboard meanwhile.
- Show in Folder (the launcher's files, MoonAgent) opens the right folder for a file with a comma in
  its name ("Invoice 1,2.pdf"), and reuses an Explorer window already showing it. It opened
  another folder, usually Documents.
- An app installed or removed while FoolMoon runs shows up in the launcher, or goes, a few seconds
  after its installer finishes. It took a restart or Refresh Apps; Windows now tells FoolMoon when
  the Start menu or the Store apps change, with nothing polled.
- Text jobs on the selection (düzelt, kısalt, …) no longer leave their traces in Windows' clipboard
  history (Win+V): the result put on the clipboard only to paste it, and the clipboard put back
  afterwards, are marked the way a password manager marks its copies. Both used to show there as
  new copies.
- A snippet keyword typed half on one line and half on the next, or half in one window and half in
  another, no longer expands: Enter, Tab and Esc break it, and so does typing into another window.
  Expanding it erased the line break or letters that belonged to the other window.
- A snippet whose keyword ends in a capital waits for Shift to be let go before it expands: held,
  it turned the caret steps of {cursor} into a selection and line breaks into Shift+Enter. A snippet
  the user typed on past before it expanded is left alone rather than erasing the wrong letters.
- Typing with a Japanese, Chinese or Korean input method works everywhere: the Enter that picks a
  word no longer opens the first result in the launcher or sends a half-written message in the
  conversations window, and the arrows that move through its choices no longer move the list.
- AI on Selected Text leaves the clipboard exactly as it was: it borrows it to copy the selection
  and to paste the result, and only text was put back, so a copied picture, files copied in
  Explorer or formatted text were lost, and an empty clipboard was left holding the selection.
- Delete in the snippet and quicklink forms asks once more, as Ctrl+X in the list does; one click
  took a snippet with all its text.
- Down pressed in Files, Clipboard History, Emoji or Notes before anything is listed no longer
  leaves the list with nothing picked once it fills: a file name typed and Down pressed before the
  results came showed them with none chosen, and Enter did nothing.
- A double click on FoolMoon's tray icon opens the launcher; its two clicks opened and closed it.
- A timer of an hour or more counts down as 1:30:00 in the notch, not 90:00, and an alarm shows
  when it rings (07:00) instead of the minutes until then ("614:23"). In the launcher an alarm says
  "Rings at 7:00 AM".
- A running timer outlives FoolMoon being closed or restarted for an update, as alarms did; a
  25-minute timer was lost. One that ended meanwhile rings when FoolMoon is back.
- A timer that rings while another one is still shown in the notch keeps its name there for its
  own eight seconds; the first one's end took it away early.
- The words of a dictation, as the notch shows them while you speak, have spaces between them for a
  screen reader and a copy; on screen they were apart but read as one long word.
- A city the weather panel cannot find says so; it went on showing the city before it as if
  nothing had happened. A late answer for a place just changed from no longer puts that place back.
- A snippet copied from the launcher (Ctrl+↵) has its {date}, {clipboard} and the rest filled in,
  as pasting it does; it was copied with the bare placeholders.
- A snippet's {date}, {time} and {day} are written the way the PC's region setting writes them:
  "12/10/2026", "2:05 PM" and "Wednesday" in the US, as before in Turkey. {day} was always
  in Turkish.
- A snippet or quicklink that could not be deleted says why in its form.

### First run
- **Open FoolMoon** pressed twice at the end of the first run (a double click, or Enter and then a
  click) finishes it once: the launcher it opens was opened and closed again, leaving nothing on
  screen.

### Conversations
- A message of several lines sent through WhatsApp, Discord and the like goes as one message: each
  line break was typed as Enter, which sent it line by line. Several lines MoonAgent writes into an
  app, and long dictation, are pasted the way snippets are.
- A link with brackets in its address, as Wikipedia's often have (Mercury_(planet)), opens whole from
  an answer; it ended at the first ")" and opened a page that is not there. Previews and spoken
  answers no longer keep the stray bracket either.
- Cancelling a timer by name cancels that one only. "Çay zamanlayıcısını iptal et" cancelled every
  timer, since it says "zamanlayıcı"; a name that matches none of several now cancels none, and a
  timer called "football" no longer reads as "all".
- An answer still coming when a new conversation is started (Ctrl+N) is saved in the conversation
  it was asked in; it became the first message of the new one. One whose conversation was deleted
  meanwhile is not saved, so the deleted conversation does not come back with it.
- Two conversations begun in the same millisecond (one deleted and a new one started) no longer
  share an id.
- In the conversations window, Delete then Enter deletes a conversation, as in Explorer, and Esc
  takes the question back; Esc did nothing while it was asked. After a rename or a cancelled delete
  the keyboard is back on the list.

### Memory
- "Forget …" can be undone like MoonAgent's other changes: the facts come back where they were.
  The undo list, which holds what the user asked for, remembered facts and clipboard text, is now
  sealed on disk like the chats and the memory; it was plain JSON.
- **Forget them all** in Settings ▸ MoonAgent ▸ Memory forgets what MoonAgent knows about you and
  leaves what it learned on this PC, which is listed apart under Learned with a button for each. It
  cleared both.

### Speech
- Dictation with its language on Automatic lets Whisper hear whether Turkish or English is spoken,
  so both work, and English words in a Turkish sentence stay English. It used to be told the app's
  language: with FoolMoon in English, Turkish speech came out as an English guess, often the same
  few words over and over. What Whisper takes for a third language (short Turkish heard as
  Azerbaijani) is read again in the language the user most likely speaks, which now also counts
  Windows' language and a Turkish keyboard.
- A loop Whisper falls into, writing a word or phrase again and again, is written once, in the
  words shown while speaking and in the text that is kept.
- A recorded voice removed in Settings ▸ Speech is let go by every engine that cloned it, and the
  engine that speaks stays the same; removing one from Moss or Chatterbox made that engine the one
  speaking.
- Chatterbox's default voice is ticked only when Chatterbox is the engine in use.
- A Russian, Arabic or Dutch voice tried out says its sample in its own language, not in English.
- Another microphone picked in Settings ▸ Dictation while one is being tried is tried at once; the
  meter went on showing the first one until its test ran out.

## 1.7.0 — 2026-12-10

### Nothing is Experimental any more
- Computer use and game input, FoolMoon's own music player, a second model for the screen,
  "Hey Moon" and reading and answering messages lose their Experimental mark: each was gone over
  and is offered as finished. What changed in them is below.

### File search and the launcher
- With Everything (voidtools) running, Alt+Space, the Files view and MoonAgent search every file on
  every drive in milliseconds. Settings ▸ File Search installs it, says when it is still building
  its index, and why an install failed.
- Without Everything a keystroke is answered about five times sooner; with it, a single letter in
  the Files view about a third sooner.
- Text jobs: Reply writes an answer to the selected message. AI on Selected Text opens the launcher
  with every job for the selection.

### MoonAgent on the web
- Looking something up never opens your browser: MoonAgent searches and reads pages itself, and
  opens a page, a search or a video there only when you ask to see it (open, show, watch, or a
  browser by name). A question never moves the mouse in your browser either.

### Local models
- LM Studio no longer comes to the front on every request. Only the server MoonAgent uses is
  started, LM Studio as its background service with no window, and Start in Settings starts only
  the server it is next to.

### Lens and Moon Live
- Lens freezes the screen under a dim veil: draw around anything to ask MoonAgent about it, copy
  its text, translate it, search the web for it or copy it as a picture. It opens on the screen
  the pointer is on.
- Moon Live: MoonAgent sees the screen you work on and hears what is said. A green mark on the
  notch says so and stops it in one click; a spoken goodbye ends it too.
- A model that sees gets the picture; one that doesn't gets what the vision model sees in it, or
  its text.

### Hosted models
- Adding a hosted service links to the page where its key is made, picks the newest good model,
  and a refused key, a used-up quota or a lost connection reads as what happened.
- Anthropic, OpenAI's reasoning models, Gemini, Groq, Mistral and xAI are each asked the way they
  expect, and models that take pictures are known by name.
- A vision model on a hosted service no longer needs "Several models at once"; one in FoolMoon's
  engine is not swapped in over MoonAgent's model on every look. Settings says when the one picked
  can't be used.

### Agents
- Claude's adapter is found under its new name, claude-agent-acp, as well as the old one, and
  Settings copies the current install commands for Claude and Codex.
- Gemini CLI is started with `--acp`, or with `--experimental-acp` when its help shows it knows
  only that.

### Speed
- MoonAgent reads ahead: while you speak or type, the model on this PC reads the instructions,
  tools and conversation so far, so the question only adds its own words.
- FoolMoon's own model answers at once again; thinking first is a switch in Settings ▸ MoonAgent.

### Computer use and games
- Computer use works on the screen the app in front is on, also one left of or above the main
  screen, and keys reach that app while the notch holds the keyboard.
- A game is read on the screen it opened on.

### "Hey Moon"
- "Hey Moon, next", "Hey Moon, pause" and "Hey Moon, dur" are carried out at once instead of
  waiting for another sentence.
- The wake word comes back by itself when the microphone is plugged in again or given back by
  another app, and Settings says why it isn't listening meanwhile.

### Messages and the notch
- All notifications can be allowed (Settings ▸ Dictation): MoonAgent then reads every app's, not
  only chat apps'. They come from Windows' own record, so those that came before FoolMoon started
  or during Do Not Disturb are there too, and chat messages no longer depend on the popup.
- A message of several lines keeps all of them and shows them as lines; switching reading off and
  on again no longer leaves two readers running.
- A question card, a message card or the weather panel gives the keyboard back to the app it took
  it from, and only while the notch still has it. The weather panel no longer takes it just
  because no place is set.
- In keyboard mode, typing on the weather asking for a place goes into its box, and changing the
  place no longer ends keyboard mode.

### FoolMoon's player
- A paused song is still known as its own, so the notch reaches it and it closes after ten minutes.
  A YouTube cookie wall is turned down by itself, in any language.

### Under the hood
- Updates are checked with ed25519-dalek 3; a known vulnerability in a crate the Windows build uses
  now stops the build.
- Problems while FoolMoon runs (a shortcut another app holds, the microphone, the tray) go into
  foolmoon.log, and tests no longer write into your own logs or settings.
- Turkish words with ı in what you ask are recognised as you write them ("araştırır mısın",
  "açın"), and Start's Turkish uninstall shortcuts no longer show up as apps.

## 1.6.3 — 2026-12-09

### MoonAgent finds things and shows them
- Asked to find something to buy, MoonAgent looks it up in stores and the notch shows the
  products as cards: photo, price, the old price and discount, rating, store. A card opens the
  store's page; pick two or more and it compares them.
- It searches the web and reads the results itself, and the answer ends with the pages it came
  from and a few things to ask next, one tap each.
- Pictures come as a gallery that opens big (← → to move, Esc to close), a person, place or thing
  as a card with its picture and summary, the video it put on and the file it made as cards too
  (Open, Show in folder, Add to shelf).
- The conversations window shows the same cards, wider, and keeps them with the conversation.
- Card pictures come through the app: only from public addresses, small, and kept on disk. The
  windows themselves still load nothing from the web.

### Speed
- A model is no longer loaded onto a graphics card the voice and Whisper already fill: the idle
  ones give their memory back first, and a voice with no room beside the model speaks from the
  processor. Sharing a full card made answers up to a hundred times slower.
- Connected services' tools go out in the same order every time, so the model server reuses what
  it already read instead of reading thousands of tokens again.
- Downloads and installs no longer make the PC stutter: files are written in Windows' background
  mode, and unpacking and voice installs run below normal priority on half the cores.

### Agents and the notch
- The wake word, a request spoken with the held key and conversation mode go to the agent picked
  for Tab (Hermes, OpenCode or MoonAgent), not always to MoonAgent, and stopping by voice reaches
  the agent that is answering. The conversations window still talks to MoonAgent, which keeps
  its conversations.
- A turn of the wheel from MoonAgent's panel to the shorter shelf no longer closes the notch
  under the pointer, or makes it open and close over and over while an answer runs.
- The player's lyrics open up to every line of the song, larger, with the line being sung kept in
  the middle; a line is clicked to go there.

### Launcher
- An app is found by words out of order, by initials ("vs code") and with a letter left out
  ("spotfy"), ranked below a real match.
- Timers: 1:30:00 is an hour and a half, typed or said.
- With no connection, exchange rates kept from days ago say which day they are from, and weather
  and web lookups say the internet couldn't be reached.
- Turkish endings on names and numbers follow how they are said ("Claude Code’a", "%0,6’sı").

### Messages and your data
- A failed download says what happened in the app's language and that trying again continues it.
- MoonAgent says when the model server has closed and what to open, and suggests a smaller model
  when one took too long.
- One setting in settings.json that no longer reads costs only that setting, and a backup with a
  value this version reads another way still brings the rest back.
- A new version's notes in Settings ▸ About are drawn from their Markdown.
- A screen reader hears Notes and To-do as tabs, and the open note's title.

## 1.6.2 — 2026-12-08

### Voice
- A spoken goodbye ("tamam bu kadar", "teşekkürler", "that's all") ends conversation mode again;
  it had stopped matching. Only a goodbye on its own counts, so "teşekkürler, yarın hava nasıl?"
  carries the conversation on.

### Launcher
- A sum reads its numbers the way the conversions do: 1.000 is a thousand in Turkish, 1,000+1 is
  1001 in English, and 0.125 is an eighth in both.
- A currency conversion names both currencies (ABD doları → Türk lirası) beside where the rate
  comes from.
- A quicklink on a keyword another one already has is refused with a note, and keywords compare
  without case or accents, as the launcher matches them.
- Clipboard history: a search with no hits says nothing matches instead of calling the history
  empty, "1 item" reads right, and a copy, paste, pin or delete that failed says why.
- Copying or pasting waits a moment while another program has the clipboard open instead of
  failing at once.
- With the Windows key and talk keys switched off, the cheat sheet says how to turn them back on
  instead of listing keys that do nothing.

### Settings and first run
- A screen reader names every switch, slider and button by its setting.
- The slider under Launcher tint has its own title, Tint strength. Settings search finds it, and
  every setting the pages' cards draw (packs, task limits, speech speed, wake word, updates).
- A model scan that fails says why and leaves Scan again usable, on the first run too, where the
  last button now finishes even if a choice could not be saved.
- A pack file that could not be opened, kept or saved says which of the three it was.

### Pet
- Its menu closes on a click anywhere off it instead of staying open over the desktop, and hiding
  the pet closes it too.
- With the keyboard hook off it no longer tips you to press Win.

## 1.6.1 — 2026-12-08

### Your data
- A saved file that no longer reads (cut short by a failing disk, a slip while editing it by hand)
  is kept next to where it was as `<name>.broken-<time>` instead of being replaced by an empty
  list on the next save. Notes, to-dos, chats, memory, the clipboard history, snippets, quicklinks,
  settings and alarms are all covered.
- A mistake in a hand-written mcp.json is reported by its line when you add a connection, and the
  file is left as it was. Switching a connection on or off, or removing it, says why when it fails.
- Move to Recycle Bin in Search Files asks first on a drive with no Recycle Bin, where it would
  delete for good. A file that could not be moved stays in the list with a note saying so.
- A file that could not be saved, and a failure in a window that nothing caught, leave a line in
  the logs folder (foolmoon.log, ui.log) instead of no trace.

### Launcher
- Unit conversions name both units (Kilometres → Miles), timers read as a length of time
  ("10 min"), and 2h30m or 4m30s starts one.
- A long answer such as a UUID gets smaller type so it shows whole.
- Create Quicklink and Search Snippets show up when searched for by name again.
- The emoji list leaves out the few that are newer than Windows' emoji font and only showed as
  empty boxes. A search with nothing found says so in the middle, naming the word.
- Search Files says when a name is not found yet because indexing is still going, and searches
  again when it finishes.
- Every view goes back with the same arrow, and "2 gün önce" replaces "evvelsi gün" in Notes.

### Settings
- The Windows page says how to place a window, shows the gap on a small screen and leads to the
  layout shortcuts.
- Every key box on the Shortcuts page lines up, set or not.
- Error notes are red and stay long enough to read.
- The colour swatches say what they are; sizes read "1,5 MB" in Turkish.

### Notch and first run
- Answers in the notch are drawn from their Markdown, like in the chat window, and a click on a
  panel's tab goes to it.
- The first run's little launcher speaks Turkish, and its last page lists the clipboard key.
- Times read "5:20 PM" in English and "09:05" in Turkish everywhere.

## 1.6.0 — 2026-12-08

### Updates
- Updates are signed: FoolMoon checks an Ed25519 signature over the installer's name and SHA-256
  before it runs it and refuses one that fails. The installer itself has no code-signing
  certificate yet, so Windows SmartScreen may still warn on a first download from the release page.
- A beta channel in Settings ▸ About: pre-releases arrive there first. A release can go out to a
  few PCs at a time over a couple of days; Check now gets it at once.
- Every build is tested on a fresh Windows machine by installing the release that is out now and
  letting it update itself to the new one.
- The installer takes the Windows language instead of asking. After a silent install the language
  question used to stop every update, unseen.
- Downloads, installs and the update are one list, each with its progress and its own Cancel, at
  the foot of Settings' sidebar on every page. Components install side by side and several models
  download at once.

### Privacy
- Chats, memory, the clipboard history with its pictures, notes and to-dos are sealed on disk for
  your Windows account with Windows' data protection. Plain files from before are sealed on
  the next save; Settings ▸ About ▸ Advanced keeps them plain instead.
- **Going back to 1.5 or older:** turn off Settings ▸ About ▸ Advanced ▸ Encrypt private files
  first. Older versions cannot read sealed files.

### MoonAgent
- Permissions by tool group, each automatic, ask every time or off, from a preset or one group at
  a time (Settings ▸ MoonAgent), and a limit on steps and minutes for one task.
- Pause, resume, next, previous, volume and what's playing are done on the spot, without the
  model. Stop pauses whatever plays, browser tabs too, and never starts music.

### Music
- Music plays in your own browser by default, signed in as you. FoolMoon's own player is a
  setting; sign in to YouTube there once and it stays. Adverts are no longer muted or skipped, and
  while one plays the song shows behind it.
- A song with no synced lyrics shows its video's subtitles in the notch instead, line by line.
  For videos in the browser this needs yt-dlp, a component in Settings ▸ Components.
- The notch shows the song's name whole again.

### Launcher
- Keep Space down after Alt+Space to dictate into the search box.
- `?` or F1 opens a cheat sheet of every key and things to type, with your own keys; picking an
  example types it into the search.
- Going back to the main list slides in from the left again.

### Keyboard
- The keyboard hook watches itself: when Windows drops it, that is noticed, logged and repaired.
  Ctrl+Alt+Shift+F12, the tray menu or `--no-hook` switch it off, and it steps aside in games with
  anti-cheat. Settings ▸ Shortcuts shows how it is doing.

### Settings
- Options you rarely need are folded under Advanced on each page, and a search unfolds them.
  Features still settling carry an Experimental mark; the README lists what is stable and what is
  not.
- Settings ▸ About shows how much memory and processor FoolMoon, its windows and each engine use,
  with Unload.
- A neural voice unused for ten minutes is stopped, as Whisper and the model server already were;
  one setting picks how long for all three.
- Models ▸ Show all no longer picks up the spacing of the Advanced folds.

### Under the hood
- Every window's words live in `src/i18n`, Turkish and English side by side. Tests check that both
  languages have the same words, that the Rust messages fill in the same values, and that no window
  writes its words inline.
- A test for the style sheets catches a rule written twice and a class name doing two jobs.
- UI tests open every window in Edge with a stand-in for the Rust side (`npm run test:ui`); CI runs
  them and a release waits for them.
- `lib.rs`, `tools.rs` and `moon.rs`, about 2000 lines each, are split by area into `cmd/`,
  `tools/` and `moon/`.
- MoonAgent is scored on a hundred everyday commands: the quick ones in every test run, the rest
  with `--eval` against a running model.

## 1.5.1 — 2026-12-08

### Fixes
- Updating from inside the app works again. The installer ended FoolMoon together with everything
  it had started, itself included, so FoolMoon closed, nothing was installed and it didn't open
  again. Now it ends only FoolMoon. If you are on 1.3 or 1.4, press Update once more; if it still
  stops halfway, run the setup from the release page once and later updates take care of
  themselves.
- A crash in one part of FoolMoon no longer takes the whole app down. It is written to
  `logs\foolmoon.log`, and Settings ▸ About ▸ Logs opens that folder.
- serde_json 1.0.157: very deeply nested JSON from outside can no longer crash FoolMoon
  (RUSTSEC-2026-0649, RUSTSEC-2026-0650).

### MoonAgent
- No made-up clicks or keys while a game's anti-cheat runs (EasyAntiCheat, BattlEye, Vanguard,
  FACEIT and others) or into a window running as administrator. MoonAgent still reads the screen
  and says why it stopped. Settings ▸ MoonAgent ▸ In games with anti-cheat too lifts the first one
  at your own risk.
- Coding tools, switched on when you ask it to work on a project: search the code, read lines,
  make an exact edit (shown as a diff before it writes, and undoable), run the build or the tests,
  look at git status, diff and log, and commit. Edits, builds and commits ask first.

### Engine
- The built-in engine keeps its memory of the chat in 8 bits with flash attention and reuses it
  between turns, so long chats need less video memory and answer sooner. If the card can't, it
  starts without them.

## 1.5.0 — 2026-12-08

### Launcher
- Text jobs on whatever you selected, in any app: select a paragraph, open the launcher and type
  `düzelt` (fix), `kısalt` (shorten), `resmi` (formal), `türkçe`, `ingilizce`, `özetle` or
  `açıkla`. The result shows in a card; Enter writes it over the selection, Ctrl+Enter types it,
  Ctrl+Shift+C copies it. With text after the word (`tr good morning`, `fix this sentense`) it works
  on that text instead. `ai` alone lists every job.
- Your own AI commands: a word and a prompt in Settings ▸ MoonAgent, then `mail meeting moved to
  friday` writes the email. The word alone works on the selection.
- Developer tools right in the search box: `uuid`, `pass 24`, colours (`#e5383b`, `rgb(…)`,
  `hsl(…)`), Unix times (`epoch`, `1733600000`), `b64`/`b64d`, `url`/`urld`, pasted JSON pretty
  printed, and percentages in words (`20% of 150`, `150'nin %20'si`, `30, 120'nin yüzde kaçı`).
- `port 3000` shows which program holds a port, and Ctrl+Shift+K ends it after a second press.
- `focus 25` (or `odak`, `pomodoro 50`) starts a focus timer, optionally with soft brown noise
  that stops when the timer ends.
- The calculator takes a percentage added or taken off as a share of the number before it:
  `150+20%` is 180. Hex numbers work, and `-2^2` is −4.
- Letters a search matched are marked, views slide in from the right and back out to the left,
  the window opens with a fuller motion, and copying an answer turns its arrow into a tick.

### Clipboard
- Copies from password managers (Bitwarden, 1Password, KeePassXC and others) and from programs you
  name are never kept. The history can be paused for 15 minutes (Ctrl+Shift+H), and entries older
  than the days you choose are forgotten.
- Ctrl+T on a copied image reads its text with Windows' OCR and copies it.

### Chat and MoonAgent
- Answer again, edit the last question, save a conversation as Markdown, and see how fast the
  local model answered (tokens a second). A long list of steps folds away to the last two.
- Code blocks show their language, are coloured and have a copy button; tables are drawn as
  tables. An empty conversation offers a few things to try, and a button brings you back to the
  newest line when you scrolled up.

### Notch
- A system panel (switch it on in Settings ▸ Look): processor, memory, graphics load and graphics
  memory, the loaded model, and a button to let go of the model before a game.
- The microphone level is one smooth mirrored wave instead of a row of bars.
- The music card glows in the cover's colour, the cover sinks when paused, lyric lines around the
  current one are softer, and the minimal strip shows what plays.
- A running timer shows a ring that empties as it counts down; questions show their keys.
- Optional soft sounds for dictation starting and ending, a question waiting, a file landing on
  the shelf and a finished answer (Settings ▸ Look ▸ Tactile sounds).

### Pet
- It swings with how fast you carry it, lands with a deeper squash and nods along to music.
- Its dots are painted once instead of redrawn on every breath, which takes most of the load off.

### Look and feel
- Text is set in Segoe UI Variable, Text for reading and Display for titles and numbers.
- Motion follows the material: paper settles without bouncing, glass springs. Surfaces have a thin
  top-edge light and lists fade at their edges instead of cutting rows.
- The pet, pack pets and the tour follow the motion setting as it changes, Windows' own included.
- Paper: the list highlight takes the ink colour and the chat window follows the material.

### Settings
- Ctrl+F searches every setting and takes you to the one picked.
- Backup: settings, snippets, quick links and the look go to one file and come back, without keys
  or this PC's own paths.

### Safety and fixes
- Agents ask before they write or run something nobody agreed to, and before more actions after
  reading something from outside. The read-only PowerShell check is tighter and permission cards
  show the whole command.
- Connected services' tokens are kept in Windows' Credential Manager; keys go over plain http only
  to the home network; downloads refuse archive entries that climb out of their folder; updates are
  hashed while they download and install.ps1 refuses a release without a checksum.
- Restart, shut down and empty bin ask to confirm; closing apps needs a real name match.
- Many smaller fixes: the start-with-Windows entry is no longer dropped when a setting is saved,
  engines leave the graphics card on exit, I/İ/ı/i match as one letter everywhere, time zones
  are right on days the clocks change, notes save before switching, and more.

### Under the hood
- Tests for the launcher's calculator, conversions, tools and text jobs (`npm test`), run in CI
  along with package audits.

## 1.4.1 — 2026-12-08

### Fixes
- Opening the conversations full size no longer freezes FoolMoon. The window opened empty, and
  after it the notch stopped (stuck on “speaking” with no sound), the player stopped answering
  and Quit in the tray did nothing.
- Moon's voice no longer shows up in Windows' media controls, where it paused the music, or the
  music paused it.
- FoolMoon's own player is told apart by its song too, so it is no longer paused as if it were
  another player.
- The player opens inside the notch again, as before.
- The introduction's instruction to the model no longer shows as a conversation's title or as a
  message in it.

## 1.4.0 — 2026-12-08

### Launcher
- `todo buy milk` puts the item straight on the to-do list and opens it, and `note …` starts a
  note with the text. `yapılacak` and `not` work the same way.
- Dictation works with the launcher open: hold the dictation key and the words go into the
  search box, or the note you are writing, and the box shows what it hears while you speak.
- Time zones in Turkish: `15:00 londra tokyo`, `tokyo'da saat kaç`.

### MoonAgent
- Conversations are kept. The full-size button in the notch opens them in a window of their own:
  the list on the left, the whole conversation on the right. Go back to one, start a new one,
  rename or delete one. A conversation left alone for half an hour is put away and the next
  question starts a fresh one, so a small model no longer mixes old topics into new answers.
- Moon no longer recounts the whole day in every answer: earlier turns reach the model as what was
  said, without their steps, and it is told to answer only the latest message.
- Answers that go round in circles are cut at the repetition, the same tool call a third time in
  one task is stopped, and the model runs at the temperature small models need to stay out of loops.
- Moon knows FoolMoon: ask how something works or say you want another voice, and it opens the
  right page of Settings and says what to do there.
- No more long stalls before an answer. The model is loaded with the context the request needs
  (LM Studio used to load it on its own with 8K after an idle hour, and long requests were refused
  or cut), a screenshot no longer counts as 100K tokens, and the model starts loading while you
  are still speaking or typing. Settings ▸ MoonAgent ▸ Context length picks a fixed size instead.
- The conversations window is redone: a quiet list on the left, answers set like a page with
  headings, lists, code and links, a copy button under each answer, and a composer with the
  microphone and conversation mode in it. Hey Moon can be switched on and off from the window too.
- Moon can start a game and get it ready while you are away: “start Fortnite and wait in the
  lobby”. It finds games installed from Epic, Steam and GOG, starts them through their own
  launcher, waits through the loading screens and presses past the prompts until the menu is up,
  then reads what is on screen, so it can go on to look around the shop and tell you what it sees.
  It works with small models too: the whole wait is one step.

### Voice
- “Hey Moon” is a one-off: it answers what you asked and stops listening, unless “Listen again
  after every spoken request” is on or you started a conversation.
- After the wake word it keeps listening until you pause as long as Settings ▸ Dictation says,
  and nothing said in the meantime is lost, so a request with a breath in it is no longer cut in
  half.
- Outside a conversation, talking while Moon answers out loud no longer makes it stop and listen;
  only “stop” or “Hey Moon, …” does. In a conversation you can still just start talking.

### Notch
- Play, pause and the progress bar answer at once instead of after the player's next report.
- Click a lyric line to jump to it, or drag along the progress bar.
- A play, pause or skip in the player itself (Spotify's own button, a browser tab, a media key)
  shows at once instead of up to two seconds later.
- One player at a time: when another player starts, FoolMoon's own pauses, and the other way
  round. FoolMoon's player can be shown (to pick another song there) or closed from the notch,
  and it closes by itself after ten minutes paused so the media keys go to your own players again.
- The notch stays still while a song plays: only the progress bar ticks, and the lyrics move when
  a line is due. The slim player beside MoonAgent shows the song's progress.
- Over apps the notch moves up out of the way and leaves the screen to you; on the desktop it
  always shows. Bring the pointer to the top edge of the screen and it comes back, and it stays
  while the pointer is on it. Full-screen games and videos hide it the same way. Both can be
  turned off in Settings ▸ Appearance.
- On a wide enough screen the player opens beside the notch on hover, instead of inside it, so
  the notch stays small.

### Updates
- FoolMoon updates itself. A new release shows in the notch as soon as it is out; Update
  downloads it, checks it against its SHA-256 and installs it in place, keeping your settings,
  shortcuts and start-up entry, then starts FoolMoon again. Settings ▸ About shows the version and
  what changed in the new one, checks on request and can turn the automatic check off. Updating
  from 1.3.0 still takes one install by hand.

### Look
- A new mark: the blood moon as a red halftone, with two black eyes cut out of its dots.
- Setup is rebuilt around it, and everything but the moon is kept quiet: a few stars that drift
  with the pointer and now and then fall, and a dark sea where the moon lays a path of yakamoz.
  The moon rises dot by dot, still dripping, opens its eyes and watches the pointer; its dots
  swell under the pointer and a click makes it blink and drip. The title fills with liquid and
  drains on Begin as one large drop falls into the sea, and the steps slide the way you go.
- Setup answers back: a click in the sky sends a falling star, the water ripples and sparks under
  the pointer and splashes on a click, and on the dictation step it trembles with your voice.
- In the notch every event moves the way things go: panels slide in from the side you scrolled
  to, dictated text types itself in or flies off to MoonAgent, each agent step has a small motion
  of its own, an answered permission slides off to its side and songs come in from the side they
  were skipped to.
- The Moon Pet is the same halftone moon now, with black eyes, lit as far as tonight's moon is.

### Fixes
- The Back button on setup and the buttons in Settings are readable again in the New Moon theme.
- FoolMoon runs only once. A second copy started by hand had its own notch and kept listening
  after listening was switched off in the first.
- Console windows no longer flash on screen when the launcher, the notch or Settings looks for
  installed agents.
- A question that could not be answered (no model yet, the server gone) stays in the
  conversations window with what went wrong, instead of disappearing.
- Settings in Turkish writes percentages and decimals the Turkish way (%72, 1,2 sn), and a long
  value no longer breaks onto two lines.
- System and window commands in the launcher say Run instead of Open.
- An update check without a connection says so plainly instead of showing a network error.

## 1.3.0 — 2026-12-07

### Install
- One line in PowerShell installs or updates FoolMoon from the latest release, after checking the
  download against its SHA-256:
  `irm https://raw.githubusercontent.com/zaorenn/foolmoon/main/install.ps1 | iex`.
- Works on a fresh Windows with nothing else installed: the Visual C++ runtime that the local
  engines need now comes with FoolMoon.
- Every build is installed, started and removed again on a clean Windows machine before release.

### MoonAgent
- Models on another computer and online services: add LM Studio or Ollama running on another PC
  by its address, or OpenAI, OpenRouter, Groq, Gemini, Anthropic, DeepSeek, Mistral or any
  OpenAI-compatible endpoint with your own key, in Settings ▸ MoonAgent. The connection can be
  tested and the models picked from a list. Keys are kept in Windows Credential Manager.
- Runs with nothing else installed: a model downloaded in Settings runs on a built-in llama.cpp
  engine, with progress, stop and retry, and a folder of your choosing.
- A name, a manner and a reply length of your choosing, and a memory of what you tell it.
- Learns from corrections: when something fails and you explain how it is done on your PC, it keeps
  that as a lesson and gets it right next time. Lessons are listed in Settings ▸ MoonAgent.
- Introduces itself the first time a model is connected and asks a few questions to get to know you.
- Never claims a step worked without checking, and checks that YouTube videos really start. A reply
  that claims work no tool did is taken back and asked for again.
- "Geri al", or Undo in the notch, puts the last task back: moved files return, new ones go to the
  Recycle Bin, deleted ones come back out of it, overwritten files are restored from a copy.
- Waits while you sign in to a site and carries on by itself once you are in.
- Plays music for real: it finds the song and plays it with similar songs after it in a background
  player of its own, and learns which artists you play most. For Spotify it says what is still
  needed (signing in, pressing play) instead of pretending. Ask for your browser and it opens the
  song in a new tab there, behind what you are doing, and makes sure it starts.
- A new request takes over from one that is still running instead of failing with "busy".
- Text it reads from files, pages, mail, messages, the screen or a connected service can't give it
  orders: anything that acts or sends something out after such text asks first.
- MCP servers, skills and other agents: connect GitHub, your mail or any MCP server in
  Settings ▸ Connections, add skill folders, and let it hand a task to Claude Code, Gemini CLI or
  Codex when they are installed. Changes through a connected service ask first.
- The reply language can be fixed (for example English answers to Turkish questions).
- With LM Studio, a model whose context is too short for the conversation is reloaded with room
  to spare instead of cutting the conversation off.
- Reaches for its tools and the terminal first, and looks at the screen only when a task needs it.
- Asks less, and in a few words. Closing an app always asks; PowerShell that only reads just runs.
- Tool calls a model writes out as text are run instead of read aloud.
- One model in memory at a time unless Settings ▸ MoonAgent allows several.

### Voice
- The chosen voice engine is really used: each answer gets a voice of that engine for its language,
  and Settings ▸ Speech tests every engine and says why one fails. Emoji are no longer read out.
- "Hey Moon" listens with whisper, so it works without a Windows speech language, answers to the
  name you gave the assistant or a word of your own, and has a live test in Settings.
- Conversation mode, started from the mic in the notch (or after every spoken request, if that is
  switched on): after a spoken answer it listens again, so a whole task can be talked through.
  Say goodbye, press Esc or the mic button again to end it.
- Talk over a spoken answer and it stops and listens to you; "dur" or "stop" on its own just
  silences it. Its own voice coming back from the speakers is told apart from yours.
- "Hey Moon" switches on and off from the ear in the notch, the tray, the pet's menu or a shortcut,
  keeps quiet while a game fills the screen, and no longer wakes on "hey man".
- The neural voice is loaded ahead of time and given time limits; a sentence that stalls is read on
  in Piper instead of leaving the notch on "Speaking".
- whisper large-v3-turbo is offered, and recommended with its CUDA build on a capable Nvidia card.
- Two more engines in Settings ▸ Speech: Kyutai's Pocket TTS (natural English and six more
  European languages, 27 voices, fast on any CPU) and MOSS-TTS-Nano (Turkish among many languages,
  voice cloning from a dropped recording, on the CPU without PyTorch).

### Notch
- Shows the song that is playing; hover it for a player with the cover, controls and synced lyrics.
  The volume floats over the progress bar while you change it.
- A shelf for files dropped on the notch, to drag out again into a folder, a chat or a mail.
- A weather tab with the next hours and days.
- What it shows at rest, opening on hover and stepping aside in full screen are all options now.
- Three positions: a floating island, attached flush to the top of the screen, or an island just
  above the taskbar that opens upwards.
- The wheel moves between the open notch's panels (now playing, shelf, weather); over the player's
  progress bar it changes the volume. Files dragged onto it still open the shelf.
- The assistant's card expands into the whole conversation, scrolled with the wheel; the song and a
  running timer stay in reach underneath while it works.
- The liquid behind it stays inside its rounded corners, and only flows around a solid notch.
- MoonAgent is a tab of the open notch next to now playing, the shelf and the weather, so they stay
  in reach while it works; a dot on its tab shows it is still busy.
- An empty message box closes when the pointer leaves, and the card no longer shrinks to a long
  black bar.
- The temperature shows next to the clock when nothing is playing.
- Frosted and paper styles, and a colour of your own for the pill.

### Moon Pet
- It can live in the notch instead of on the taskbar: drop it on the notch to dock it there, pull it
  out to send it back. Docked, it comes along to every card: on the song's cover, the shelf, the
  weather, messages and dictation.
- On the taskbar, answers can run above it as subtitles in time with the voice.

### Themes and pets
- Themes and pets come in `.moonpack` files: drop one on Settings to use it, or save your own look
  as one to pass on. Pack pets can be drawn as pictures or frame animations.
- Tinted glass, frosted glass or paper for the launcher and Settings, with paper in any colour.
  Packs can carry these too.

### Dictation
- Pick and test the microphone; Whisper's words show in the notch as they are heard.
- Microphone sensitivity, the pause that ends a hands-free request, and which Whisper model to
  listen with (a missing one is downloaded when picked).
- Voice commands can have a key of their own.
- Says why dictation can't start, or why an install failed, and how to fix it.

### Shortcuts
- Keyboard mode, for using FoolMoon without the mouse: Alt+1…9 runs one of the first nine results
  in the launcher and its lists, Ctrl+M opens the launcher's menu, whatever has the focus is
  clearly ringed, and the notch opens from the keyboard on a shortcut of its own (Win+Alt+N). There
  ← → move between the panels, typing asks MoonAgent, the player answers to Space, Ctrl+← → and
  ↑ ↓, and Esc gives the keyboard back. MoonAgent's questions take the keyboard with the focus on
  Deny.
- Ctrl+Tab moves between the pages of Settings, and Ctrl+P opens the filter of a list.
- Settings ▸ Shortcuts checks that every shortcut really reaches FoolMoon, flags one another program has
  taken, and can try each one; the hold-to-talk keys show when they are heard.

### Launcher
- Letters typed while it is still opening are kept.
- Emoji, spoken timers and MoonAgent can be found right from the search.
- Exchange rates fall back to a second source when the first is down.

### Fixes
- Spoken answers and their captions no longer skip the words before a decimal number such as
  9.4 GB, or before a line break.

## 1.2.0 — 2026-12-05

### Computer use
- MoonAgent can see the screen and work the mouse and keyboard: it reads the front window's
  controls and text (Windows OCR and UI Automation), clicks buttons and text by name, types,
  scrolls, drags and presses shortcuts. It asks once per task before it takes control; moving the
  mouse to the top-left corner stops it at once. Can be turned off in Settings.
- A separate vision model can be picked for computer use, for more precise clicks.

### Models
- Settings and setup suggest the local models that fit this PC's graphics card and memory, for the
  assistant and for computer use, and download them through Ollama with progress.

### Look
- New mark: the blood moon breaking into reflections on dark water, in matte red; new app icon.
- New first-run setup: liquid pours into the mark, the title flows out of it, and the moon stays
  behind the steps, filling to the next phase as you go.
- The notch moves like liquid: drops are pulled in as it opens and a drop falls as it closes.
- The selection in the launcher and in Settings flows from item to item; switches stretch like a drop.


## 1.1.0 — 2026-12-05

### Assistant
- Timers, alarms, reminders, notes and to-dos work by voice straight away, without a model:
  "10 dakika sonra haber ver", "yarın 7:30'a alarm kur", "remind me at 5 pm to call mom",
  "not al: …", "add milk to my to-do list", "alarmı iptal et". Anything else still goes to the model.
- Alarms for a time of day ring with the Windows alarm sound, speak, and survive a restart.
- Optional "Hey Moon" wake word: say it, then the command; recording stops when you stop talking.
- Incoming WhatsApp, Discord, Telegram, Signal, Slack and Teams messages show in the notch and can be
  answered there, by voice ("yanıtla: geliyorum") or through MoonAgent. Every send shows the exact
  text and waits for your OK. Off by default.
- New MoonAgent tools: alarms, listing and cancelling timers, to-dos, reading and sending messages.

### Notes and To-do
- A Notes view and a To-do view in the launcher (search "notes" or "todo", or bind a hotkey), shared
  with MoonAgent, so whatever you dictate shows up there.

### Look
- Moon Pet redrawn as a small obsidian moon with a thin red rim that follows the real moon phase.
- Slimmer dictation pill: a recording dot, a waveform and a timer, live text on a second line.


## 1.0.0 — 2026-12-05

First public release.

### Launcher
- Opens with the Windows key on its own (Win+X combinations still go to Windows), or Alt+Space.
- App search with real icons, file search, calculator, snippets with text expansion, quicklinks.
- Clipboard history with pinning and image previews, emoji picker in Turkish and English.
- 24 window layout commands.
- System commands: lock, sleep, restart, shut down, sign out, empty the recycle bin,
  dark mode, volume and media keys.
- Unit, currency and time zone conversions right in the search box (`5 km to mi`, `100 usd in try`,
  `3pm london in tokyo`).
- Timers (`timer 10m tea`) that count down in the notch and speak when they finish.
- Aliases and global hotkeys for any command.

### Notch
- Shows what an agent is doing step by step, with spoken captions.
- Live waveform and captions while dictating; running timers.
- Pill, glass and minimal styles.

### MoonAgent
- Built-in agent that runs on a local model through LM Studio or Ollama.
- Tools for apps, files, browsers, media downloads and conversion, volume, power, clipboard,
  window layouts, timers and weather. Anything destructive asks first in the notch.
- ACP agents (Hermes, OpenClaw, opencode) are still supported.

### Voices
- Settings ▸ Speech with four engines: Windows, Piper (Turkish voices, low-end friendly), Kokoro
  (54 voices) and Chatterbox Turbo + Multilingual V3 (23 languages, voice cloning by drag and drop).
- Voice previews, a hardware check that suggests an engine, adjustable speed.
- The next sentence is synthesised while the current one plays.
- MoonAgent (local models) is always the default agent.

### Moon Pet
- An animated moon that lives on the taskbar, reacts to dictation, the agent, spoken answers
  and timers, and can be carried around. Hides for fullscreen apps.

### More MoonAgent tools
- See open apps and background processes, focus or close an app (force-close asks first),
  read system info, keep notes.
- End-to-end agent tests run on Windows in CI.

### Dictation
- Hold Right Alt (configurable) and speak; the text is typed into the focused app.
  Hold Shift as well to send it to the agent instead.
- Windows speech recognition, or fully offline whisper.cpp installed from Settings ▸ Components.

### Settings and setup
- Appearance tab: accent, tint, blur, text size, compact rows, launcher width, notch style,
  animation level, film grain.
- First-run setup that walks through the look, the Windows key, the agent and dictation.
- Turkish and English, following Windows or chosen by hand.
