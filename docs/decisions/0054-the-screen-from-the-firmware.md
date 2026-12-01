# ADR 0054 – The screen from the firmware

Status: accepted (M39)

## Context

Stage 2 and the UEFI loader took 1024×768 whenever the firmware offered
it and another mode only without it, so every PC got 1024×768. The
kernel already worked with any size up to 1920×1200 – its shadow of the
screen has that many pixels – and the browser and the native viewer
learn the size from the first message. A PC with a larger monitor showed
a small picture.

## Decision

- **The largest mode wins.** Both loaders walk every mode the firmware
  offers (VBE's list in stage 2, GOP's `QueryMode` in the loader), keep
  those with 32-bit pixels (BGRX under UEFI) from 640×480 to 1920×1200,
  list up to 32 of them in the BootInfo (`mode_count` at 848, `modes` at
  856, each width << 16 | height), and set the widest, then the
  tallest. Under UEFI the current mode stays when nothing else fits.
- **The user may choose.** With 8×8 glyphs the text is small at
  1920×1200, so a mode can be chosen for the next boot: `screen
  <W>x<H>` (admins) keeps it in `/etc/screen` and writes it into a dword
  after the tag `TXSM` in stage 2 in the boot area and in the loader on
  the ESP; a loader that finds the mode takes it over the largest.
  Every `install` patches the new image the same way, so updates keep
  the choice. `screen auto` writes 0, the largest again. The loaders
  cannot read TamFS, so the choice lives in their own bytes.
- **`screen`** names the mode, lists the modes offered and the mode of
  the next boot.
- Larger glyphs on large screens follow in M41 with the new font.

## Consequences

- QEMU now boots at 1920×1200 under both firmwares; the remote desktop
  sends four times the pixels of 1024×768 for a full repaint.
- A change to stage 2 or the loader changes the byte-for-byte checks of
  the assembler in both compilers, as before.
- The loader must stay below one page; its mode choice keeps its state
  in registers and on the stack for that.
