# Roadmap 7 – installing and guests from the stick

[roadmap6.md](roadmap6.md) ends with M75. TamXOs installs from its
live stick, runs guests with a real graphics card, a language model and
videos, and forwards a guest's service to the LAN. What it lacks is a
way in for someone who did not write it: today an install from the
stick takes shell commands from the guides, and a guest set is built
with Docker and copied over SSH. This roadmap makes the stick the whole
package: an icon on its desktop that installs TamXOs on the PC in front
of it, and guest sets on the stick that the installed system takes over.

## M76a – A guided install from the stick, version 0.69.0 (reached)

An icon "Install" on the live stick's desktop starts a small program
that leads through the install without the docs:

- the language (German or English) and the keyboard;
- a look at this PC: UEFI or BIOS, cores and memory, whether VT-x is
  ready or off in the firmware, whether VT-d is on, the graphics card,
  each with the BIOS setting to turn on where one is missing; TamXOs
  installs either way, since the hypervisor is part of the kernel;
- the disk, with its size, its model and what is on it (empty, Windows,
  Linux, TamXOs);
- the whole disk, or beside Windows or Linux on a UEFI PC: a free gap,
  else the largest NTFS or ext partition made smaller by as much as the
  user chooses; BitLocker, Windows' fast startup and a hibernated Linux
  are named in plain words, a BIOS PC beside Linux points to the guide;
- the owner with a password, the encryption and SSH;
- a summary with a box to tick, then the progress and a restart.

The program drives the stick's own shell commands in a hidden shell
pane. An install from the stick copies only TamXOs' partitions, so a
partition of guest sets stays on the stick.

Test: `setup_test`, `parts_test`, `shell_test`, `proc_test`,
`desktop_test` and `apps_test` on the host; `installer-test` on
`tamxos-next` installs from the emulated stick onto the NVMe test disk
through QMP; then the Lenovo is set up anew from a real stick.

Reached on 2026-11-15 (ADR 0106, `docs/kernel/m76-design.md`, PR
#189): `installer-test` walks the installer's pages with QMP's keys
onto the NVMe test disk, which boots with the owner as admin; the way
beside another system was left untested live, as no PC with Windows or
Linux is at hand, and is the guides' commands.

## M76b – Guests from the stick, version 0.70.0 (reached)

The stick carries ready guest sets on an exFAT partition `TAMXGUEST`
that `write-stick.ps1 -GuestsFrom <folder>` makes in the stick's free
room. A second program, "Take guests", on the installed system finds
the stick, lists its sets with a short description from a file `about`
in each, checks the graphics card a set needs against this PC's, and
copies the chosen sets into `/vm/<name>/` with the start words filled
in for this PC's devices. A set whose card does not fit points to the
guide that tells how to build one on another PC for the card at hand.

Test: `installer-test` with a partition of guest sets holding the
small linux set, which the installed system takes over and starts.

Reached on 2026-11-15 (ADR 0107, the second half of
`docs/kernel/m76-design.md`): the stick image gets a `TAMXGUEST`
partition with the linux set, nvme0 installed from it boots, QMP plugs
the stick in, Guests copies the set into `/vm/linux` with `vm default
linux 512`, and the guest boots to its init.

## M77 – Raw keys, version 0.71.0 (reached)

A round from the user's wishes beside the roadmap: programs get keys as
bytes on a press, which a game or anything else that reacts to a held
key cannot use. A program window that asks now gets every key's scan
code with its press and release, Ctrl, Shift and Alt alone included,
from the local keyboard and from both viewers.

Test: `keymap_test`, `desktop_test` and `remote_test` on the host and
the native viewer's unit test; `apps-test` holds keys through QMP for
the sample program `keys.tmxl`.

Reached on 2026-11-29 (ADR 0108, `docs/kernel/m77-design.md`): a game
with held keys played on the Lenovo at its own keyboard.

## M78 – A sound kit for programs, version 0.72.0 (reached)

A round from the user's wishes: `lib/audio` gives programs what a game
or a music player needs besides `sys_audio_put`. `mix.tmxl` mixes up to
16 voices of 8-bit or 16-bit samples with their own gains and pitch
into 48 kHz stereo, kept ahead of the clock; `opl.tmxl` is an FM
synthesizer in the manner of the OPL2 chip, nine channels of two
operators driven through its registers, so that music and instrument
banks written for that chip play. `programs/fm.tmxl` plays it from the
keyboard.

Test: `audio_test` on the host; `apps-test` plays notes on `fm.tmxl`
through QMP.

Reached on 2026-11-29 (ADR 0109, `docs/kernel/m78-design.md`).

## M79 – The raw mouse, version 0.73.0 (reached)

A round from the user's wishes: the mouse for a program as M77 gave it
the keys. A program window that takes the mouse gets its travel and
buttons while it is on top, unbounded by the screen, and the desktop's
pointer hides; another window on top gives the pointer back. The web
page locks the browser's pointer for it, the native viewer keeps its
cursor in its window.

Test: `desktop_test` and `remote_test` on the host and the native
viewer's unit test; `apps-test` moves and clicks the mouse for
`mouse.tmxl` through QMP.

Reached on 2026-11-29 (ADR 0110, `docs/kernel/m79-design.md`).

## M80 – Floating point, version 0.74.0 (reached)

A round from the user's wishes, complete in one go: `f64` and `f32` as
in C and Rust, with named floating-point types, decimal and hexadecimal
literals, IEEE arithmetic and comparisons, saturating conversions,
constants that fold alike in both compilers, the flags and rounding mode
of MXCSR, and `lib/math.tmxl` at the level of C99's `math.h`. The kernel
itself stays without floating point; it switches SSE on and keeps an
FXSAVE area per process and thread. It prepares TamXInvader, a 3D game
planned next.

Test: `cargo test`, the compilers' tests with the seed's bytes, the soft
float against vectors from the hardware, `math_test`, `proc_test` for the
areas; on `tamxos-next` `programs/floats.tmxl` in `threads-test` and
beside a guest in `guest-test`, and the whole suite.

Reached on 2026-11-29 (ADR 0111, `docs/kernel/m80-design.md`).

## The names TamXOs, TamXL and TamFS, version 1.0.0 (reached)

Before the first public release the system, its language and its file
system take the names they keep, and every identifier on disks, in
firmware and in memory changes with them; a kernel of this version reads
no disk of an earlier build, and machines are set up again from a new
stick. The version becomes 1.0.0.

Test: every test of tiers 1 to 3 on a fresh disk of `tamxos-next`, a
SeaBIOS boot, `uefi-test`, and the Lenovo set up again from the stick.

Reached on 2026-11-29 (ADR 0112).

## Longer names for shortcuts, version 1.0.1 (reached)

A fix: a shortcut's name was held to eight letters, digits, `-` or `_`,
a limit nobody asked for. A name now has up to 32 characters with
spaces in double quotes, `~/.shortcuts` separates name and command by a
tab, and the icon's label takes two lines of eight characters, so a
game can ship as "TamX Invaders".

Test: `shell_test` 263, `desktop_test` 63, `deskcore_test` 10; on
`tamxos-next` tier 1 with `desktop-test`, `console-test`, `files-test`,
`edit-test` and `apps-test`.

Reached on 2026-11-29 (ADR 0095, amended).

## M81 – Shortcuts like on other desktops, version 1.1.0 (reached)

The desktop's shortcuts as other desktops have them: a picture of up to
30 × 30 pixels instead of the letter, made, changed and deleted with the
right button and a form, every icon dragged to a cell of a grid whose
places stay in `~/.desktop`, Delete on a chosen shortcut after a
question, and 32 shortcuts instead of eight. The shell and the desktop
share the code of the file.

Test: shell_test 263, desktop_test 63e and 67; on `tamxos-next` tier 1,
`desktop-test`, `console-test`, `files-test`, `edit-test`, `apps-test`,
`native-test`, `usb-test` and `desk-load-test`.

Reached on 2026-11-29 (ADR 0113, `docs/kernel/m81-design.md`).

## Only what an operating system needs, version 1.2.0 (reached)

TamXOs ships only its base functions. The graphics card's guest set
with Ollama and ffmpeg, the chat with `llm.tmxl`, the video player and
the video list move to the repository `tamxos-apps` as packages, each
with a page that says what it needs and how to install it.
`docker/guest/` builds only the small Linux guest `linux`, which stays
as the other half of the connector and the guest of the tests; the
importer Guests stays. `snd-test` plays the new `programs/tone.tmxl`
through the mixer instead of a video, and the hypervisor stays
compatible with the guests that exist.

Test: `apps_test`, `shell_test` 263, `desktop_test` 63; on
`tamxos-next` tier 1 with `guest-test`, `vm-linux-test`, `pass-test`,
`snd-test`, `apps-test`, `desktop-test`, `console-test` and
`installer-test`.

Reached on 2026-11-30 (ADR 0114).

## The logo of the login page, version 1.2.1 (reached)

A fix: the web desktop's login page still drew a J as the first letter
of its logo, since the renaming of 1.0.0 changed only its label. The
inline copy in `clients/web/index.html` now holds the same pixels as
`docs/assets/logo.svg`.

Test: tier 1 on `tamxos-next` with `desktop-test` and `tls-test`.

Reached on 2026-12-01 (ADR 0048).

## M82 – Full screen, a row copy and where the session is shown, version 1.3.0 (reached)

For TamX Invaders (tamxos-apps): a resizable program window can cover
the whole screen without frame and status bar (`SYS_FULLSCREEN`, the
game asks on F11), the desktop copies a window's pixels a row at a
time through the new `fb_row`, and `SYS_PLACE` tells a program whether
the session is on the machine's own screen, with viewers or in phone
mode, so it can send its sound there.

Test: `fb_row_test`, `desktop_test` 64, 65 and 82; on `tamxos-next`
tier 1 with `desktop-test`, `console-test`, `files-test`, `edit-test`,
`apps-test`, `native-test`, `usb-test`, `desk-load-test` and
`pass-test`.

Reached on 2026-12-01 (ADR 0116, `docs/kernel/m82-design.md`).

## M83 – Fingers for programs, version 1.4.0 (reached)

So that TamX Invaders can be played on a phone: a program takes the
web desktop's fingers with `SYS_TOUCH_RAW` and gets `EV_TOUCH` for each
finger, the page sends `TOUCH` while the server says `TOUCH_WANTED`,
and in full screen presses and pointer events count from the picture
instead of a title bar the window no longer has.

Test: `desktop_test` 83, `remote_test` 4e; on `tamxos-next` tier 1
with `desktop-test` (with `programs/fingers.tmxl`), `console-test`,
`files-test`, `edit-test`, `apps-test`, `native-test`, `tls-test` and
`pass-test`.

Reached on 2026-12-01 (ADR 0117, `docs/kernel/m83-design.md`).

## Tiles in bundles for the web desktop, version 1.4.1 (reached)

A fix: on a phone the web desktop fell behind the fingers by up to a
second, since every changed tile came as a message of its own and the
browser handles each message as a task. The server now sends a
WebSocket viewer a round's tiles in one `TILES` message, and the page
draws once per animation frame.

Test: `remote_test` 17; on `tamxos-next` tier 1 with `desktop-test`,
`tls-test` and `native-test`.

Reached on 2026-12-01 (ADR 0118, `docs/kernel/m67-design.md`).

## The key bar for programs with raw keys, version 1.4.2 (reached)

A fix: the keys of the web desktop's bar sent only key bytes, so a game
with raw keys got none of them, and TamX Invaders on a phone could not
reach F11 for full screen. Each key now sends its key code too, and F11
joins the F keys.

Test: by hand in Edge's phone emulation; on `tamxos-next` tier 1 with
`desktop-test` and `tls-test`.

Reached on 2026-12-01 (`docs/kernel/m83-design.md`).

## How the rounds run

As in roadmap 6: one milestone is one round and one pull request, with
the ADR and the design page first, the host tests and the scripts on
`tamxos-next`, the tests of the round's tier, the docs in both
languages, then the merge and the Lenovo. The order is the user's.

[roadmap8.md](roadmap8.md) goes on from M84: TamXOs on the Raspberry
Pi 400.
