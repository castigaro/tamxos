# ADR 0108 – Raw keys

Status: accepted (0.71.0)

## Context

A program gets its keys as bytes on a press, with the console's repeat:
what a terminal needs. A game, an emulator or anything that reacts to a
key being held needs more: the press and the release of every key, and
Ctrl, Shift and Alt alone, which yield no byte at all. The bytes cannot
carry that, and the viewers sent only presses as well.

## Decision

- **Scan codes for a window that asks.** The service 59 `keys_raw`
  turns them on for the caller's window. The console hands every scan
  code of set 1, with 0x100 for an E0 prefix, together with its press or
  release to the program window on top that asked, as the event
  `EV_KEYCODE` 12 (`a` the code, `b` 1 for a press, 0 for a release).
  USB keyboards reach the same path, since their reports become scan
  codes of set 1.
- **Codes instead of bytes.** Such a window gets no key bytes, so its 32
  events are not filled twice and a program reads one kind of key
  event.
- **The kernel keeps its chords.** F12, Ctrl+Alt+Delete, Alt+Tab,
  Alt+F4 and Ctrl+Alt+F9 are taken before the hand-off, as for every
  window.
- **The focus decides releases.** A window that loses the focus gets
  `EV_FOCUS` 0 as before and lets its held keys go itself; the kernel
  sends no made-up releases.
- **The viewers send codes too.** The message `KEYCODE` 0x1C carries the
  code as a big-endian u16 and a byte for press or release; the page
  sends it from `keydown` and `keyup` by `event.code`, the native viewer
  from the scan code of `WM_KEYDOWN`, `WM_KEYUP` and their `SYS` forms.
  Both still send the bytes, which windows without raw keys need.

## Consequences

- Games and other programs can be played with held keys, locally and
  over both viewers; `programs/keys.tmxl` logs what a program receives.
- The codes are positions on the keyboard, not characters: a program
  that wants text keeps using the bytes.
- A native viewer from before 0.71.0 sends no codes, so a window with
  raw keys hears no key from it.
