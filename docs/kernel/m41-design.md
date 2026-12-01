# M41 – Umlauts

ADR 0056 decides the shape; this page holds the details. Version 0.18.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/utf8.tmxl` | `utf8_want`, `utf8_len_at`, `utf8_len_before`, `utf8_count`, `utf8_skip`, `utf8_cell`, `utf8_put`, the stream decoder `utf8_feed` |
| `lib/ui/utf8.tmxl` | the same for programs, with `ui_utf8_` names; the kernel embeds and serves it like the other libraries |
| `kernel/font.tmxl` | 224 glyphs for 32 to 255 (128 to 159 blank), `FONT_ASCII_BYTES`, `font_glyph` |
| `kernel/fb.tmxl` | `FB_SCALE_FROM`, `fb_scale`, `fb_phys_width`, `fb_phys_height`; `fb_pixel` writes 2×2 at scale 2 |
| `kernel/term.tmxl` | `Term.utf_buf` and `utf_n`: bytes from 0x80 become one cell per character |
| `kernel/shell.tmxl` | `Shell.utf_buf`, `utf_n`, `shell_insert`, `shell_erase_back`, `shell_cols_behind`; `cat` passes UTF-8; `screen` names the scale |
| `kernel/keymap.tmxl` | the German tables with Latin-1 bytes, sent as UTF-8 |
| `kernel/proc.tmxl` | `font` gives 1792 or 768 bytes |
| `lib/ui/ui.tmxl`, `keys.tmxl`, `widgets.tmxl` | `ui_text` and `ui_text_cols` decode, `UiKeys` gathers a character, `UiField` edits by character |
| `programs/edit/` | `ed_prev`, `ed_next`, columns by character, `ed_type` puts UTF-8, the view's cells |
| `programs/files/main.tmxl` | the filter takes UTF-8 |
| `clients/web/index.html`, `clients/native` | U+00A0 to U+00FF go out as UTF-8 (`char_to_keys`) |
| `kernel/tests/utf8_test.tmxl` | lengths, cells, the decoder, the font, the terminal |

## Cells

`utf8_cell` takes the bytes of one character: ASCII stays, a two-byte
character from U+00A0 to U+00FF becomes its Latin-1 byte, anything else
`?`. `utf8_len_at` counts a broken byte (a lead without its continuation
bytes, a stray continuation byte, 0xC0, 0xC1, 0xF5 and above) as one,
which `utf8_cell` then draws as `?`.

`utf8_feed(buf, n, c)` gathers a character from a stream: it returns
the length once the last byte came, 0 while it waits, and drops a stray
continuation byte; a new lead or an ASCII byte forgets a character left
incomplete. The terminal feeds every byte from 0x80 through it and puts
the cell; an ASCII byte or an escape clears what was pending.

## The font

The glyphs 160 to 255 were made from the ASCII ones: a lowercase body
stays in rows 2 to 6 with the accent in rows 0 and 1 (the dot of `i`
goes); a capital keeps 5 of its 7 rows below the accent. ß, Æ, æ, Ð, ð,
Þ, þ, Ø, ø and the signs 161 to 191, × and ÷ are drawn by hand. 128 to
159 are blank; `font_glyph` shows them, like the bytes below 32, as `?`.

## Typing

| Key | `de` | Shift | AltGr |
| --- | --- | --- | --- |
| 0x0C (right of 0) | ß | ? | \ |
| 0x1A (right of P) | ü | Ü | |
| 0x27 (right of L) | ö | Ö | |
| 0x28 | ä | Ä | |
| 0x29 (left of 1) | ^ | ° | |
| 0x04 (3) | 3 | § | ³ |
| 0x03 (2) | 2 | " | ² |
| 0x32 (M) | m | M | µ |

The shell's line editor gathers the bytes of a character with
`utf8_feed` and inserts it whole; Backspace removes the character before
the cursor (`utf8_len_before`), Delete the one under it, the arrows move
by one and the terminal by one column. A password and a passphrase keep
taking printable ASCII alone.

## The scale

`fb_init_raw` sets `fb_scale` to 2 when the device is at least
`FB_SCALE_FROM` (1600) pixels wide, and `fb_width` and `fb_height` to
half the device's. `fb_pixel(x, y)` writes the four device pixels at
`2 × (y × stride + x)`, the RAM copy and the dirty tiles keep the
smaller size, and `fb_read` reads the copy or the device's top left
pixel of the four. The desktop, the windows, the terminal, the unlock
prompt, the boot log on the screen and the remote protocol all see the
smaller screen. A window then has at most 958×510 pixels on the
Lenovo's 960×540, so the editor shrinks to 864×504 (`EDIT_H`, its pane
and status line 80 pixels higher); the file manager's 760×500 fits.

## Tests

- `utf8_test`: lengths before and after, columns, cells for every
  Latin-1 byte both ways, the decoder with stray and cut bytes, the
  font's 224 glyphs, the terminal.
- `shell_test` 21: an umlaut typed, Backspace, the left arrow with an
  insert, Delete, a stray byte, Ctrl-A and Ctrl-E; 30: `cat` of UTF-8
  and broken bytes.
- `keymap_test` 21 to 25: the German keys with Shift, AltGr and Caps
  Lock.
- `ui_test` 15 and `edit_test` 17: the key decoder, the field and the
  editor's moves, typing, deleting, undo and columns.
- `desktop_test` 27 and 28: 1920×1200 drawn at 960×600 with 2×2 pixels.
- `console-test` types `mkdir` and `rmdir` with ä, ö, ü and ß on the
  German layout through QMP; `edit-test` types a comment with umlauts,
  takes one back with Left and Backspace, saves it and reads it over
  SSH.

## Notes from later rounds

- Rule: `kernel/utf8.tmxl` and its copy `lib/ui/utf8.tmxl` stay alike;
  the terminal, the line editor, `UiKeys`, `UiField` and the editor
  keep byte offsets at a character's start.
- Rule: only `fb_pixel` and `fb_read` touch `fb_base`, and since M82
  `fb_row`, which writes a run exactly as `fb_pixel` would. The release
  of the screen to a guest (M63), the phone mode (M66) and the desktop
  in RAM for viewers (M69) rely on it.
- The boot line `kernel: framebuffer <W>x<H>` names the size drawn,
  which the tests scale the tablet to. `keymap_translate` sends the
  German tables' Latin-1 bytes as UTF-8.
