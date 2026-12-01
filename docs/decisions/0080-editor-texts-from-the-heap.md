# ADR 0080 – The editor's texts from the heap

Status: accepted (0.41.0)

## Context

Edit (M36, ADR 0051) kept each tab's text in a fixed gap buffer of
256 KiB with a line index of 16384 lines, since programs could not ask
for memory then. M50 gave them `sys_reserve` and `sys_grow`, M54 pages
on demand, and files beyond 256 KiB (logs, generated sources, data)
were refused. A long file was also tiring to move through with the
wheel alone, and the clipboard of 4 KiB cut a larger selection.

## Decision

- **Texts come from the heap.** The editor reserves an area after its
  pixels, the program's last, and divides it with `lib/alloc.tmxl`,
  growing it through `sys_grow`. A text's buffer, its line starts and
  its `asm` marks are blocks of it; a fuller buffer moves into a block
  about twice its size, a closed tab gives its blocks back. A file the
  memory refuses is not opened.
- **Below 4 GiB.** Line starts stay 32 bits, four bytes a line, so a
  text stays below 4 GiB.
- **The index follows changes.** An insert or a deletion moves the
  later line starts and adds or removes the lines its line feeds make,
  and the `asm` marks are worked out again from the changed line until a
  line keeps its mark (0 outside, 1 body, 2 the closing `end`, 3 the
  `asm` line), so typing in a long file costs no rebuild.
- **A scroll bar.** Ten pixels at the text's right edge; a click above
  or below the thumb pages, a dragged thumb sets the first line.
- **The clipboard holds 1 MiB**, one static buffer in the kernel as
  before (ADR 0049) and in the editor.
- **Line endings stay** (0.41.1): a file read with CR LF is shown with
  LF but counts as unchanged, and a save writes CR LF again, so opening
  a file from Windows no longer asks to save it.
- **Dialogs redraw on changes only** (0.41.1): a dialog or menu was
  drawn again with the whole window on every pointer move, which made
  the pointer flicker over a maximized editor and flushed megabytes a
  move.

## Consequences

- The undo history keeps its 32 KiB per tab; a larger change still
  clears it and says so.
- The heap grows but is not given back while the editor runs; closing
  tabs frees blocks for the next ones.
- `kernel/tests/edit_test.tmxl` checks growth, a heap that refuses, the
  index against a rebuild after random edits and blocks given back;
  `scripts/edit-test.ps1` opens a file beyond 256 KiB, doubles it
  through the clipboard, drags the thumb and saves.
