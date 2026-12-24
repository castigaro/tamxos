# The desktop

The desktop is a screen of the size the firmware's mode gives (M39, up
to 4096×2400 since 0.39.0; from a width of 1600 pixels every pixel is
drawn twice as large, so 1920×1080 becomes a desktop of 960×540 and a 4K
screen of 3840×2160 one of 1920×1080, with glyphs of 16×16, M41) with a status bar at the top and windows below it: shell windows, each running a shell of its own,
and dialogs. It is shown in three places:
in the browser, in the native viewer, and on the machine's own screen.
All three see the same picture. [login.md](login.md) explains how the
browser and the native viewer log in. This page covers the window, the
local screen, and how all of them share one session.

## The status bar

From left to right the status bar shows:
- the version;
- the field of the local login (see below);
- the time since boot in hours and minutes, as `uptime -h` prints it;
- the time of day, `HH:MM` in the local time of `timezone`
  ([shell.md](shell.md#timezone-zoneoffset-l--admins)), or `--:--` while the
  machine's clock shows no date;
- the buttons of the minimized windows ([Windows](#windows));
- the machine's name ([shell.md](shell.md#hostname-name--admins)) and its IP address;
- the volume's button, a speaker, crossed out while the sound is muted
  (1.20.0, [The volume](#the-volume));
- the task list's button, three bars (M66, [The task list](#the-task-list));
- the power button ([Dialogs and the power button](#dialogs-and-the-power-button)).

On a phone ([On a phone](#on-a-phone)) the bar shows only the time of
day at the left and the three buttons at the right.

A minimized window's button whose title does not fit between the time
and the address shows the title cut short (1.20.0).

## Windows

A session begins with an empty desktop: the icons `Shell`, `Files`,
`Edit`, `View`, `Calc` and `Clock` at the top left and nothing else. Enter, or a double click on the
first icon, opens a shell window in the middle of the screen; every
further one opens a little further right and down, up to one window per 256 MiB of RAM at a time,
8 to 32 (M56a). Each shell
window has a shell of its own, running as the session's user. A double
click on `Files` starts the file manager
([filemanager.md](filemanager.md)), one on `Edit` the editor
([editor.md](editor.md)), and those on `View`, `Calc` and `Clock` the
viewer, the calculator and the clock ([programs.md](programs.md)), each
as the session's user. On a board with a Bluetooth chip, the Raspberry
Pi, and on a PC with a USB Bluetooth adapter plugged in at its start,
the icon `Blue-tooth` follows and starts the program Bluetooth
([pi.md](pi.md#bluetooth-devices), M125). Your own shortcuts follow them (M65b): `shortcut
add Hello start /programs/hello.tmxl` in a shell puts an icon `Hello`
with an `H` on the desktop, and a double click on it starts the
program as the fixed icons do. Any other command, and a start that
fails, opens a new shell window that runs it, so its output is there to
read and `exit` closes it; `shortcut add GPU vm start gpu` is the other
one the Lenovo wants. A name may be up to 32 characters long, with spaces in
double quotes: `shortcut add "TamX Invaders" ...` labels its icon in
two lines, `TamX` and `Invaders`; a line holds eight characters, and a
name too long for two ends in `..`. A shortcut may show a picture of
up to 30 × 30 pixels instead of its letter, `shortcut icon <name>
<file>`. Up to 32, kept in `.shortcuts` in your home, listed with
`shortcut`, removed with `shortcut rm <name>`
([shell.md](shell.md#shortcut-add-name-command--icon-name-file--rm-name));
the icons change at once, as many as the screen is wide enough for.

The desktop itself makes, changes and deletes shortcuts, as other
desktops do (1.1.0). The right button on free space opens a menu with
`new shortcut...`: a form asks for the name, the command and, if you
like, a picture (a path from your home or from the root); Tab goes
from field to field, and Enter on the picture or `OK` saves it, and
the new icon sits where the right button was pressed. The right button
on an icon offers `open` and, for a shortcut, `edit...` with the same
form and `delete`. A click on an icon gives the keyboard to the
desktop until a window is clicked: Delete then asks whether the chosen
shortcut should go, Enter opens the icon. Every icon can be dragged
with the mouse to another cell of the grid; dropped on another icon,
the two change places. The places stay in `.desktop` in your home, a
line per icon, so the desktop looks the same at the next login.

The empty desktop also answers the keyboard, as on other systems: Tab
goes to the power button in the status bar, then on through the icons,
Shift+Tab back; the arrow keys move between the icons; Enter or Space
opens what is chosen, and Esc lets go of it. A chosen icon has an
orange border, a chosen power button shows inverted. Enter with nothing
chosen opens a shell window.

- **The title bar** shows the name and three buttons at its right end:
  minimize, maximize and close. The window with the keyboard has the
  brighter title bar; a click anywhere in a window brings it to the
  front and gives it the keyboard.
- **Move it**: drag the title bar with the left mouse button. The
  window stays fully on the screen and below the status bar.
- **Resize it**: drag the bar below the text, the one with the orange
  handle at its right end. The top left corner stays where it is:
  every 8 pixels of horizontal travel add or remove a column, every 10
  pixels of vertical travel a row, from 20×5 to what fits the screen.
  Maximize fills the screen below the status bar; the button again
  puts the window back.
- **Text when the size changes**: the text stays where it was. A
  narrower window cuts long lines; it does not rewrap them. A lower
  window drops rows at the top, so the line with the cursor stays
  visible.
- **Minimize** takes the window off the desktop and puts a button with
  its name into the status bar; a click on that button brings it back.
- **Close**, or `exit` in its shell, ends that shell and closes the
  window; the session goes on, even without a window.
- **Keys**: Alt+Tab brings the window at the bottom to the front, one
  after another; Alt+F4 closes the window in front. Ctrl+Alt+F9 opens
  a new shell window on top of everything, even when a dialog holds
  the keyboard or every window is closed. Ctrl+Alt+Delete (the Delete
  key or the keypad's) opens the power menu
  ([Dialogs and the power button](#dialogs-and-the-power-button)). The
  browser and the native viewer send Ctrl+Alt+F9 too; Alt+Tab and Alt+F4
  stay with the host there, the mouse serves instead.
- **Scrolling back**: each terminal keeps the last 1000 lines that
  left the top. Shift+PageUp and Shift+PageDown move through them by a
  page, Ctrl+Home goes to the oldest line and Ctrl+End back to the
  end; the mouse wheel moves three lines per notch. While the view is
  scrolled up, a thin orange marker in the window's right edge shows
  where it stands, and the cursor is not shown. New output or a typed
  key brings the view back to the end. The lines go with the window.
- **Copy and paste** (M65): drag with the left mouse button over the
  text of a shell window to select it; the selected cells show
  inverted, and letting go copies them into the clipboard, the rows
  without their trailing spaces and with a line break between them.
  The next key, new output or a click ends the selection.
  Shift+Insert types the clipboard into the shell window; programs
  read it on Shift+Insert too and fill it through `sys_clip_put`
  ([shell.md](shell.md#programs)), the editor with Ctrl+C. In the
  browser the clipboard is shared with your machine's: what you copy
  on the desktop or in the editor lands in the browser's clipboard
  (over plain HTTP, or when the browser asks for a click first, a
  `copy` button appears in the bar, and one click does it), and Ctrl+V
  or the browser's paste puts your machine's clipboard into the window
  on top, up to 4 KiB at a time. The native viewer takes no part in it
  yet.

### Program windows

A program started with `start` may open one window of its own
([shell.md](shell.md#programs)): its pixels, drawn by the program, under
a title bar with two buttons, minimize and close. The window opens on
top, a little further right and down than the last one, and is moved by
its title bar like a shell window. A program that can lay itself out
anew, such as Files and Edit, also has the maximize button: it fills
the screen below the status bar, however large the screen is (M56b),
and a second click puts it back (M46). Since 0.58.0 every program of
the system can (M66), in the shape the screen has: a program may take
any size whose area its pixels hold. Since 1.3.0 such a program may also take the whole screen without frame and status bar, as TamX Invaders does on F11 (M82); Alt+Tab or another window on top ends it. Other programs keep the size of their pixels. The keys of the window in front, the mouse
in its body (presses, motion, releases and the wheel) and the change of
focus reach the program as events. The close button and Alt+F4 send it
the close event; a program that does not end on its own is ended a
second later. When the program ends, by itself or through `kill`, its
window goes. The window belongs to the session: a program of another
user opens none unless that user is an admin, and `logout` ends the
programs that had windows.

## The task list

The button with three bars left of the power button (M66) lists the
windows of the session, minimized ones too, up to six, then `desktop`
and `cancel`. Choosing a window asks what to do with it: `switch to`
brings it to the front, also out of the bar of minimized windows;
`end` ends it at once, a program as `kill` does without asking it
first, a shell window as `exit` does; `cancel` leaves it. `desktop`
minimizes every window, so the icons show.

## On a phone

A phone that logs in to the browser desktop (M66, [login.md](login.md))
makes the desktop the phone's shape: the screen moves into memory with
the phone's width and height divided by a scale of 1.5, so text and
symbols are about as large as in other apps, and the picture fills the
phone without zooming or panning. Then:

- every window fills the screen below the bar: a shell window opens
  maximized and stays so, a program takes the whole room at once;
- an icon opens with one tap; icons that do not fit a row go on the
  next;
- the task list's button switches between the windows and ends them;
- turning the phone or opening its keyboard gives the screen the new
  shape, and every window follows;
- the monitor shows the login screen, since the desktop is at one
  place at a time (0.67.0, [One place at a time](#one-place-at-a-time)),
  and a browser on a PC sees the phone's desktop.

The desktop stays the phone's until the phone logs out (0.67.0), a
browser with a mouse logs in or an admin types `screen phone off`
([shell.md](shell.md#screen-wxhautophone-wxhoff)); then every window goes back
to the size it had. The programs lay themselves out for the narrow
screen: Files shows one pane and Edit the tree or the text at a time,
Calc's buttons grow.

## The volume

The speaker in the status bar opens the dialog "volume": the level from
0 to 100, `muted` behind it while the sound is off, and the buttons
louder, quieter, mute (unmute while muted) and close. Louder and quieter
move the level by ten, louder also ends the mute, and the dialog comes
back with the new level until close. The volume holds for everything
the machine's speakers play, through HD Audio or a USB sound card, and
stays across restarts, as the shell's `volume` sets it too
([shell.md](shell.md#volume-0-100updownmuteunmute)). In the web desktop
and the native viewer the browser's or the computer's own volume
applies; the speaker sets the machine's (1.20.0).

## Dialogs and the power button

The power button at the right end of the status bar opens a menu: log
out, restart, shut down, cancel. In a session, restart and shut down
are for admins and ask once more in a second dialog; log out ends the
session like `logout`. On the start screen, with nobody logged in, the
button works too: anybody at the machine may restart it or shut it
down, again after a second question, and log out is greyed out. The
boot log then says `kernel: reboot requested by the start screen` or
`kernel: power off requested by the start screen`.

Ctrl+Alt+Delete on the machine's own keyboard, with the Delete key or
the keypad's, opens the same menu everywhere – on the start screen and
in a session – so a machine without a working mouse can still be shut
down cleanly. While the menu is open on the start screen, it takes the
keys instead of the login.

A dialog holds the keyboard and the mouse until it is
answered: Up, Down and Tab move between its buttons, Enter chooses,
Escape cancels, and a click on a button chooses it.

## The local screen

On a PC the desktop appears on the attached monitor, and a PS/2 or USB
keyboard and mouse work it ([shell.md](shell.md#usb-devices)). In the
container, QEMU's display stands in for the monitor, and QEMU's emulated
PS/2 keyboard and mouse stand in for the real ones. The display is
reachable only from the server itself, so you reach it through an SSH
tunnel:

```
ssh -L 5910:127.0.0.1:5910 <server>
```

While the tunnel is open, point any VNC viewer at `localhost:5910`.
`tamxos-next` uses 5911 instead of 5910 in both places. The display has
no password of its own; the tunnel is what protects it.

**F12** on the local keyboard lays the boot log over the desktop at any
time, logged in or not, with new lines as they come; F12 again or Esc
brings the desktop back. While the log is up, other keys and the local
mouse do nothing.

When a guest takes the graphics card TamXOs draws on (`vm start … pci`
in [shell.md](shell.md)), as on a PC whose only card goes to the guest,
TamXOs releases its screen (0.50.0): the desktop goes on in memory with
its windows and session, reached through the browser and the native
viewer, and since M69 the guest's daemon puts that picture back onto
the monitor (`screen` says `released to a guest, shown by guest <id>`),
so the local keyboard and mouse work it as before. After the guest ends
the monitor stays dark until the next boot.

### One place at a time

Since 0.67.0 the desktop is at the place that logged in last. While a
browser or the native viewer has it, the monitor shows the login screen
(the bar, the logo and the login dialog; `screen` says `the login
screen shows while 1 viewer has the desktop`), and a video opened in
the browser neither shows nor sounds there. Logging in at the monitor
takes the desktop over: every viewer is logged out (its page says `the
local screen took the desktop`), and the session with its windows goes
on at the monitor. The other way round, a browser logging in while
someone is logged in at the monitor locks the monitor, which shows the
login screen again, and the session goes on in the browser. When the
last viewer logs out, the monitor shows the desktop again. Keys typed at
the monitor go to its login dialog meanwhile; the mouse rests.

### Logging in at the local screen

While nobody is logged in, the screen shows the start screen: the
TamXOs logo, the version, the machine's address at the bottom, and the
login dialog in the middle, with the machine's name beside the
address. On a stick whose admin has no password there is no dialog:
the session opens by itself as soon as the desktop is up, and again
after `logout` ([stick.md](stick.md#the-first-start)). Keys typed at the local screen go to the login until someone
logs in there, also while a session is open in a browser, whose desktop
the monitor does not show (0.67.0); the mouse works on the login dialog
of the start screen.

1. Press Enter. The `user` field of the dialog takes the keyboard.
2. Type the user name and press Tab or Enter.
3. The `password` field shows an asterisk per character typed. Press
   Enter, or click `log in`.
4. The start screen gives way to the desktop, and the keys go to it:
   Enter opens a shell window ([Windows](#windows)).

Tab moves between the name and the password, a click on a field moves
there too. The layout is the one `keymap` stored
([The keyboard layout](#the-keyboard-layout)); the login does not
change it. Esc cancels and Backspace corrects. A wrong name or password shows `login incorrect` in the
dialog for two seconds; keys typed during that time are dropped. A user
without a password cannot log in at the local screen. When someone else
holds the desktop, the dialog says `desktop in use` (see the rules
below).

While a session opened from a browser or the native viewer runs, the
screen shows that desktop, and the local login goes through the status
bar field instead: Enter, `login: `, the name, `password: `, the
password.

### The keyboard layout

TamXOs turns the keys into characters with a layout: `de` (German, the
default since 0.29.1) or `us`. An admin sets it with `keymap us`
([shell.md](shell.md#keymap-usde)). On `de`, the umlauts, `ß`, `§`,
`°`, and with AltGr `²`, `³` and `µ`, go to the shell and the programs
as UTF-8 (M41); AltGr also gives `@ { [ ] } \ ~ |`. The font has the
Latin-1 characters besides ASCII, so text in UTF-8 shows with its
umlauts and accents; a character beyond Latin-1, such as `€`, is kept
but shows as `?`, and the key for `€` gives nothing. Some VNC viewers send
keys rather than characters, others characters; if the characters come
out wrong, try the other layout.

## The session

There is one desktop session. It belongs to the user who logged in
first, from a browser, a native viewer or the local screen.

- Everybody else who logs in must be the same user or an admin. An admin
  who joins types into the owner's terminal with the owner's rights.
- The session ends when the last browser or native viewer leaves while
  nobody is logged in at the local screen. The terminal is cleared then.
- A login at the local screen lasts until `logout`.
- `logout` in the terminal ends the session at once for everybody:
  - the terminal is cleared;
  - browsers show their login form with `logout ended the session`;
  - the native viewer shows `(logged out)` in its title and stops;
  - the local screen is locked.
- `exit` in the terminal only starts a fresh shell for the same user.

Since all three places show the same picture, someone standing at the
machine sees a session that was opened from a browser. They cannot type
into it without logging in.
