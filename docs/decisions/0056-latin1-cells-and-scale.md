# ADR 0056 – UTF-8 in Latin-1 cells, and pixels twice as large

Status: accepted (M41)

## Context

The font had ASCII 32 to 126 alone. The German layout gave nothing for
ä, ö, ü, ß, § or °, and a file name or a line with an umlaut showed as
`?` or `.` wherever TamXOs drew it: the terminal, the windows, the file
manager and the editor. On the Lenovo's 1920×1080 the 8×8 glyphs are
tiny. The user wants both: umlauts that can be typed and seen, and
larger text on large screens.

## Decision

- **The text stays UTF-8.** Files, names, the shell's line, the editor's
  buffer and the bytes between the console, the viewers, SSH and the
  shell are UTF-8. Nothing is converted on the disk or on the wire.
- **A cell holds a Latin-1 byte.** Where TamXOs draws text – the
  terminal's cells, the toolkit's text, the editor's lines – one
  character up to U+00FF is one cell with its Latin-1 byte; a character
  beyond, a C1 control (U+0080 to U+009F) and a broken byte show as `?`.
  The font has glyphs for 32 to 126 and 160 to 255 (224 glyphs, 1792
  bytes); the accented letters carry the accent in rows 0 and 1 above a
  body in rows 2 to 6. Latin-1 covers German and the other western
  languages and fits the cells, which stay one byte each; a wider set of
  glyphs would need wider cells and a larger font, for nothing the user
  needs now.
- **One decoder, twice.** `kernel/utf8.tmxl` holds the lengths, the
  columns, the cells and a stream decoder; `lib/ui/utf8.tmxl` is its copy
  for the programs, since programs do not compile kernel files. The
  terminal, the shell's line editor, the toolkit's key decoder and its
  field gather a character from its bytes; positions stay byte offsets at
  a character's start, and the arrows, Backspace and Delete take a whole
  character.
- **Typing.** The German layout's tables hold the Latin-1 byte of ä, ö,
  ü, Ä, Ö, Ü, ß, §, °, ², ³ and µ, and the keymap sends it as UTF-8;
  Caps Lock works on the umlauts. The euro sign and the acute accent stay
  unsent (no Latin-1 byte, a dead key). Both viewers send the UTF-8 of a
  character from U+00A0 to U+00FF.
- **Programs.** The service `font` gives 1792 bytes to a buffer that
  holds them and the 768 bytes of ASCII to one that holds only those, so
  programs built before M41 still start.
- **Twice as large from 1600 on.** On a screen at least 1600 pixels wide
  `fb.tmxl` draws every pixel as 2×2, and everything above it works on
  half the size (1920×1080 becomes 960×540): `fb_pixel` and `fb_read`
  are the only procedures that touch the device, so the rest of the
  kernel, the viewers and the mouse see the smaller screen. The glyphs
  become 16×16 and the terminal's rows 20 pixels, without a second font.
  `screen` names the device's mode and the scale; the boot log's
  framebuffer line names the size drawn first, then the scale and the
  device's mode.

## Consequences

- Umlauts and ß can be typed on the local keyboard and in both viewers,
  are kept as UTF-8 and show in the terminal, `ls`, `cat`, the file
  manager and the editor.
- Characters beyond Latin-1 – the euro sign, Greek, emoji – are kept but
  show as `?`.
- The viewers show the screen at the size drawn, 960×540 for the Lenovo.
- There is no setting for the scale; a later round may add one.
- A program's window must fit 960×540 less the status bar and the title:
  the editor shrinks from 864×584 to 864×504.
