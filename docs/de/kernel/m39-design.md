*Deutsche Fassung von [docs/kernel/m39-design.md](../../kernel/m39-design.md); das englische Original ist maßgeblich.*

# M39 – Der Bildschirm von der Firmware

ADR 0054 legt die Form fest; diese Seite enthält die Einzelheiten.
Version 0.16.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `boot/stage2.asm` | `vbe_check` ohne Vorliebe für 1024×768, `vbe_note` listet den Modus und behält den besten, `screen_tag`/`screen_pref_h`/`screen_pref_w` |
| `boot/uefi.asm` | `setup_gop` geht jeden Modus einmal durch, listet, hält den besten in `r14d` und `[rsp + 32]`, setzt ihn; `screen_tag`/`screen_pref` |
| `kernel/boot_info.tmxl` | `mode_count`, `mode_pad`, `modes` |
| `kernel/fb.tmxl` | `fb_modes`, `fb_mode_count`, in `fb_init` kopiert |
| `kernel/install.tmxl` | `screen_parse`, `screen_pref_read`, `screen_pref_store`, `screen_patch`, `screen_apply`, das Eintragen in `install_image` und `install_copy_efi` |
| `kernel/shell.tmxl` | `screen`, `screen <B>x<H>`, `screen auto` |
| `seed/src/asm/tests.rs` | die Wahl des Loaders gegen nachgebildete GOP-Modi, mit und ohne Vorgabe |
| `kernel/tests/screen_test.tmxl` | der Text von `/etc/screen` und das Eintragen |

## Die Wahl

Ein Modus kommt in Frage mit 32 Bit je Pixel (VBE: Attribute 0x91, ein
linearer Framebuffer; GOP: BGRX) und einer Größe von 640×480 bis
1920×1200. Sein Wert ist Breite << 16 | Höhe, sodass ein einziger
vorzeichenloser Vergleich nach Breite, dann Höhe ordnet. Gleicht der Wert
dem vorgegebenen, wird dieser Modus genommen und der beste Wert auf lauter
Einsen gesetzt, sodass ihn nichts mehr ersetzt; sonst ersetzt ein größerer
Wert den besten. Unter UEFI läuft `SetMode` nur für einen anderen als den
aktuellen Modus; scheitert es oder kommt keiner in Frage, bleibt der
aktuelle, wenn er selbst in Frage kommt.

## Der vorgegebene Modus

Das Feld ist ein Dword nach den vier Bytes `TXSM`: in Stage 2 bei
`screen_tag + 4` (Höhe, dann Breite, als Words), im Loader bei
`screen_pref`. `screen_patch` findet die erste Markierung in einem Puffer
und schreibt das Dword. Der Kernel enthält die Markierung ebenfalls als
Zeichenkette, deshalb bleiben die Suchen in den ersten 42 Sektoren des
Abbilds (Stage 1 und Stage 2) und den ersten 64 KiB der Loader-Datei.
`screen_apply` trägt in die Sektoren 34 bis 41 des Fensters der Wurzel ein
(Stage 2 auf einer GPT-Platte und in einer TamXOs-Partition; nicht auf einer
geteilten Platte) und in den Loader `install_efi_target` auf der ESP.

## Tests

Der Seed führt `setup_gop` des Loaders gegen nachgebildete GOP-Modi aus:
Der aktuelle Modus bleibt, wenn er der größte ist, der breiteste gewinnt,
dann der höchste, Modi über 1920×1200 oder ohne BGRX bleiben außen vor, der
vorgegebene Modus gewinnt gegen größere, und ein nicht angebotener lässt
den größten; die Liste in der BootInfo wird ebenfalls geprüft. Auf
`tamxos-next`: 1920×1200 unter OVMF und SeaBIOS, `screen 1280x720` und
`1600x900` nach einem Neustart, die Wahl über ein neues Install hinweg und
unter SeaBIOS, `screen auto` zurück.

## Offene Punkte

- Die 8×8-Glyphen sind bei 1920×1200 klein; M41 zeichnet sie größer.
- Modi über 1920×1200 werden nicht benutzt, weil der Schatten des
  Bildschirms so groß ist.

## Hinweise aus späteren Runden

- In der BootInfo liegt `mode_count` bei Offset 848 und `modes` (32
  Einträge, je Breite << 16 | Höhe) bei 856; beide Loader schreiben sie.
- `screen <B>x<H>` und `screen auto` sind Admins vorbehalten.
- Seit 0.34.0 umfasst der Loader zwei Seiten ([bootmenu-design.md](bootmenu-design.md)).
  Seit 0.39.0 nehmen beide Loader Modi bis 4096×2400
  ([m56b-design.md](m56b-design.md)).
- Eine Änderung an `boot/stage2.asm` oder `boot/uefi.asm` ändert
  `kernel/tamxl/tests/asm_test.tmxl` (Bytes, Länge, FNV-1a, Symbole) und
  `UEFI_LOADER_FNV` in `seed/src/asm/tests.rs`.
