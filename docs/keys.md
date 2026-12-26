[← FoolMoon](../README.md)

# Keys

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

## Keyboard mode

For using FoolMoon without touching the mouse. Turn it on in Settings ▸ Shortcuts or from the
launcher's menu (Ctrl+M).

<p align="center">
  <img src="keyboard.webp" width="640" alt="The launcher in keyboard mode, with Alt+1 to Alt+8 next to the rows">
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

## The keyboard hook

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
