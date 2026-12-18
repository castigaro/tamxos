# ADR 0095 – The phone's keyboard and the user's shortcuts

Status: accepted (0.55.0), amended (1.0.1); a shortcut that is a start runs without a shell window since ADR 0152

Amendment (1.0.1): the limit of eight letters, digits, `-` or `_` was
never asked for and is lifted. A name has up to 32 characters,
printable ASCII or Latin-1, with spaces in double quotes; a new line of
`~/.shortcuts` separates name and command by a tab, and an old line
without one stays valid. The icon's label takes two lines of eight
characters and ends in `..` when the name is longer still.

## Context

The second half of the comfort round M65 (ADR 0094 holds the first).
On a phone the desktop page showed the picture but took no typing: the
page listened for key events on the canvas, and a phone opens its
keyboard only for an editable element. And the desktop's six icons
were fixed in the code, while the user starts the same commands every
day, the gpu guest and the chat among them.

## Decision

- **The page types through a hidden text field.** A `textarea` off the
  screen takes the focus whenever the picture is touched or clicked,
  so a phone opens its keyboard; what it inserts arrives as
  `beforeinput` events, which the page turns into the same key bytes
  the key events give (text, Enter, Backspace, Delete), composition
  ending in the text it composed; the field holds one sentinel space,
  so deleting at the start still reports a Backspace. Key events are
  taken from the document for the canvas and the field alike, so a
  desktop browser works as before, and a key the phone reports as
  unidentified is left to the field. A bar of buttons below the picture
  gives the keys a phone keyboard lacks: Esc, Tab, a sticky Ctrl for
  the next letter, the arrows, Home, End, PageUp, PageDown, Delete,
  Shift+Insert and F1 to F10; it shows by itself where the pointer is
  coarse and toggles with `keys` in the status bar. Touches move the
  pointer and press the left button, so a tap clicks and a drag
  selects or moves a window.
- **The user's shortcuts are the file `~/.shortcuts`,** one line each,
  `<name> <command>`, at most eight, a name of up to eight letters,
  digits, `-` or `_`. The shell's `shortcut add <name> <command>`,
  `shortcut rm <name>` and `shortcut` write, remove and list them, the
  command keeping the double quotes the line had. The desktop reads the
  file when a session starts and again after every change through the
  shell, with the user's rights on the first core, and shows the
  shortcuts as icons after the six fixed ones, a box with the first
  letter of the name and the name below, as many as the screen is wide
  enough for; the keyboard reaches them like the others. Opening one
  opens a new shell window of the user whose shell types the command
  and runs it, so the output is there to read and the window closes
  with `exit`, as the user chose over a silent start.

## Consequences

- The page sends nothing new: the phone's text becomes the same key
  messages, so the server and the protocol stay as they were, and the
  native viewer is untouched.
- A shortcut is a shell line, so anything the shell takes works, `vm
  start gpu` as well as `start /programs/chat/main.tmxl`; a program
  started that way leaves the shell window that started it open.
- The desktop gained two request kinds, `DESK_DO_SHORTCUTS` and
  `DESK_DO_SHORTCUT`, and the shell a hook, `shell_shortcuts_changed`,
  that the desktop's side on the first core sets, since the shell
  stands below the desktop in the module order.
- Every user may have shortcuts; another user's file is never read,
  and `logout` forgets the icons with the session.
