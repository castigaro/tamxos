# M41 – Umlaute

ADR 0056 legt die Form fest; diese Seite hält die Einzelheiten. Version 0.18.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/utf8.tmxl` | `utf8_want`, `utf8_len_at`, `utf8_len_before`, `utf8_count`, `utf8_skip`, `utf8_cell`, `utf8_put`, der Strom-Decoder `utf8_feed` |
| `lib/ui/utf8.tmxl` | dasselbe für Programme, mit `ui_utf8_`-Namen; der Kernel bettet es ein und liefert es wie die anderen Bibliotheken |
| `kernel/font.tmxl` | 224 Glyphen für 32 bis 255 (128 bis 159 leer), `FONT_ASCII_BYTES`, `font_glyph` |
| `kernel/fb.tmxl` | `FB_SCALE_FROM`, `fb_scale`, `fb_phys_width`, `fb_phys_height`; `fb_pixel` schreibt bei Skala 2 je 2×2 |
| `kernel/term.tmxl` | `Term.utf_buf` und `utf_n`: Bytes ab 0x80 werden eine Zelle je Zeichen |
| `kernel/shell.tmxl` | `Shell.utf_buf`, `utf_n`, `shell_insert`, `shell_erase_back`, `shell_cols_behind`; `cat` reicht UTF-8 durch; `screen` nennt die Skala |
| `kernel/keymap.tmxl` | die deutschen Tabellen mit Latin-1-Bytes, gesendet als UTF-8 |
| `kernel/proc.tmxl` | `font` gibt 1792 oder 768 Bytes |
| `lib/ui/ui.tmxl`, `keys.tmxl`, `widgets.tmxl` | `ui_text` und `ui_text_cols` decodieren, `UiKeys` sammelt ein Zeichen, `UiField` bearbeitet zeichenweise |
| `programs/edit/` | `ed_prev`, `ed_next`, Spalten nach Zeichen, `ed_type` setzt UTF-8, die Zellen der Ansicht |
| `programs/files/main.tmxl` | der Filter nimmt UTF-8 |
| `clients/web/index.html`, `clients/native` | U+00A0 bis U+00FF gehen als UTF-8 hinaus (`char_to_keys`) |
| `kernel/tests/utf8_test.tmxl` | Längen, Zellen, der Decoder, der Font, das Terminal |

## Zellen

`utf8_cell` nimmt die Bytes eines Zeichens: ASCII bleibt, ein
Zwei-Byte-Zeichen von U+00A0 bis U+00FF wird sein Latin-1-Byte, alles
andere `?`. `utf8_len_at` zählt ein kaputtes Byte (ein Startbyte ohne
seine Folgebytes, ein verirrtes Folgebyte, 0xC0, 0xC1, 0xF5 und darüber)
als eines, das `utf8_cell` dann als `?` zeichnet.

`utf8_feed(buf, n, c)` sammelt ein Zeichen aus einem Strom: es gibt die
Länge zurück, sobald das letzte Byte kam, 0 solange es wartet, und
verwirft ein verirrtes Folgebyte; ein neues Startbyte oder ein
ASCII-Byte vergisst ein unvollständiges Zeichen. Das Terminal führt
jedes Byte ab 0x80 hindurch und setzt die Zelle; ein ASCII-Byte oder ein
Escape löscht, was noch offen war.

## Der Font

Die Glyphen 160 bis 255 entstanden aus den ASCII-Glyphen: ein
Kleinbuchstabe bleibt in den Zeilen 2 bis 6 mit dem Akzent in den Zeilen
0 und 1 (der Punkt des `i` entfällt); ein Großbuchstabe behält 5 seiner
7 Zeilen unter dem Akzent. ß, Æ, æ, Ð, ð, Þ, þ, Ø, ø und die Zeichen 161
bis 191, × und ÷ sind von Hand gezeichnet. 128 bis 159 sind leer;
`font_glyph` zeigt sie wie die Bytes unter 32 als `?`.

## Tippen

| Taste | `de` | Umschalt | AltGr |
| --- | --- | --- | --- |
| 0x0C (rechts der 0) | ß | ? | \ |
| 0x1A (rechts des P) | ü | Ü | |
| 0x27 (rechts des L) | ö | Ö | |
| 0x28 | ä | Ä | |
| 0x29 (links der 1) | ^ | ° | |
| 0x04 (3) | 3 | § | ³ |
| 0x03 (2) | 2 | " | ² |
| 0x32 (M) | m | M | µ |

Der Zeileneditor der Shell sammelt die Bytes eines Zeichens mit
`utf8_feed` und fügt es ganz ein; Rücktaste entfernt das Zeichen vor dem
Cursor (`utf8_len_before`), Entf das darunter, die Pfeile gehen um eines
und das Terminal um eine Spalte. Ein Passwort und eine Passphrase nehmen
weiter nur druckbares ASCII.

## Die Skala

`fb_init_raw` setzt `fb_scale` auf 2, wenn das Gerät mindestens
`FB_SCALE_FROM` (1600) Pixel breit ist, und `fb_width` und `fb_height`
auf die Hälfte des Geräts. `fb_pixel(x, y)` schreibt die vier
Gerätepixel ab `2 × (y × stride + x)`, die RAM-Kopie und die schmutzigen
Kacheln behalten die kleinere Größe, und `fb_read` liest die Kopie oder
das linke obere Gerätepixel der vier. Desktop, Fenster, Terminal,
Entsperr-Abfrage, das Boot-Log auf dem Bildschirm und das
Fernprotokoll sehen alle den kleineren Bildschirm. Ein Fenster hat dann auf den 960×540 des Lenovo
höchstens 958×510 Pixel, der Editor schrumpft also auf 864×504
(`EDIT_H`, Bereich und Statuszeile 80 Pixel höher); die 760×500 des
Dateimanagers passen.

## Tests

- `utf8_test`: Längen davor und danach, Spalten, Zellen für jedes
  Latin-1-Byte in beide Richtungen, der Decoder mit verirrten und
  abgeschnittenen Bytes, die 224 Glyphen des Fonts, das Terminal.
- `shell_test` 21: ein getippter Umlaut, Rücktaste, Pfeil links mit
  Einfügen, Entf, ein verirrtes Byte, Strg-A und Strg-E; 30: `cat` von
  UTF-8 und kaputten Bytes.
- `keymap_test` 21 bis 25: die deutschen Tasten mit Umschalt, AltGr und
  Feststelltaste.
- `ui_test` 15 und `edit_test` 17: der Tasten-Decoder, das Feld und im
  Editor Bewegen, Tippen, Löschen, Rückgängig und Spalten.
- `desktop_test` 27 und 28: 1920×1200 gezeichnet auf 960×600 mit
  2×2-Pixeln.
- `console-test` tippt `mkdir` und `rmdir` mit ä, ö, ü und ß in der
  deutschen Belegung über QMP; `edit-test` tippt einen Kommentar mit
  Umlauten, nimmt einen mit Links und Rücktaste zurück, speichert ihn
  und liest ihn über SSH.

## Hinweise aus späteren Runden

- Regel: `kernel/utf8.tmxl` und seine Kopie `lib/ui/utf8.tmxl` bleiben
  gleich; das Terminal, der Zeileneditor, `UiKeys`, `UiField` und der
  Editor halten Byte-Offsets am Beginn eines Zeichens.
- Regel: Nur `fb_pixel` und `fb_read` greifen auf `fb_base` zu, seit
  M82 auch `fb_row`, das einen Lauf genau so schreibt wie `fb_pixel`.
  Die Abgabe des Bildschirms an einen Gast (M63), der Telefonmodus (M66)
  und der Desktop im RAM für Viewer (M69) beruhen darauf.
- Die Boot-Zeile `kernel: framebuffer <W>x<H>` nennt die gezeichnete
  Größe, auf die die Tests das Tablet skalieren. `keymap_translate`
  sendet die Latin-1-Bytes der deutschen Tabellen als UTF-8.
