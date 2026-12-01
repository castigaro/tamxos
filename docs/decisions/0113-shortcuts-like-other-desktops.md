# ADR 0113 – Shortcuts like on other desktops

Status: accepted (1.1.0)

## Context

Until 1.0.1 the desktop's shortcuts were made only in a shell
(`shortcut add`), eight at most, each a box with its first letter, and
the icons stood fixed in rows. The user wants shortcuts as every other
desktop has them: made from the desktop, any picture, icons that can be
moved, shortcuts deleted on the desktop. A game was to bring its own
picture; it stays a program on the disk and is no part of the kernel.

## Decision

- **Pictures:** a shortcut can show a PPM picture of up to 30 × 30
  pixels instead of its letter, chosen freely (`shortcut icon`, the
  desktop's form); nothing is picked by itself.
- **Made on the desktop:** the right button on free space offers a new
  shortcut, on a shortcut `edit...` and `delete`; a form takes name,
  command and picture, and the new icon sits where the button was
  pressed. The shell's `shortcut` stays and writes the same file.
- **Moved:** every icon, the fixed ones too, can be dragged to a cell of
  a grid; dropped on another icon the two change places. The places are
  kept per user in `~/.desktop`.
- **Deleted:** from the right button's menu, or Delete on a chosen
  shortcut, always after a question that has `cancel` chosen. A click
  on an icon gives the keyboard to the desktop, as elsewhere.
- **32 shortcuts** instead of eight; `~/.shortcuts` may be 32 KiB.
- **One file code for both:** `kernel/shortcuts.tmxl` serves the shell
  and the desktop's first core, so both write the file the same way.

## Consequences

- A line of `~/.shortcuts` has a third part, the picture's path; older
  lines stay valid.
- The form is drawn by the desktop itself, since the dialog's fields
  hold 16 bytes and `Window` may only grow at its end.
- The first core gets three jobs, `DESK_DO_SC_SAVE`, `DESK_DO_SC_DELETE`
  and `DESK_DO_LAYOUT`; the desktop's statics grow for 32 pictures.
