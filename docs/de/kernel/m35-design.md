# M35 – Das Toolkit und der Dateimanager

Entwurf der zweiten Programmrunde von Roadmap 2 (ADR 0050): die
Dienste, die jedes Volume braucht, das Toolkit unter `lib/ui/`, der
Dateimanager unter `programs/files/`, die Funktionstasten und das
zweite Symbol des Desktops.

## Die Teile

| Datei | Enthält |
| --- | --- |
| `kernel/proc.tmxl` | die Dienste `font`, `dir`, `stream_begin/put/end`, `space`, `chmod`, `chown`, `open_shell`, `cwd`; `read`, `stat`, `mkdir`, `remove` und `rename` auf `/boot` und `/mnt` |
| `kernel/keymap.tmxl` | F1 bis F11 als xterm-Sequenzen |
| `kernel/desktop.tmxl` | das Symbol `Files`, `desktop_start_program`, `desktop_open_shell_at` |
| `kernel/main.tmxl` | bettet das Toolkit und den Dateimanager ein |
| `lib/sys.tmxl` | die Hüllen und Records der neuen Dienste |
| `lib/ui/ui.tmxl` | der Record `Ui`, die Farben, das geclippte Zeichnen von Rechtecken, Glyphen und Text |
| `lib/ui/keys.tmxl` | der Tastendecoder: Bytes der Tastenereignisse zu `UI_KEY_*`-Codes mit Umschalt und Strg |
| `lib/ui/widgets.tmxl` | `UiPanel`, `UiList`, `UiField`, `UiButton`, `UiMenu`, `UiDialog`, `UiTabs`, `UiText` |
| `programs/files/main.tmxl` | das Fenster, die zwei Fenster, die Tasten, die Maus, die Dialoge und das Menü |
| `programs/files/pane.tmxl` | ein Fenster: sein Pfad, die über `dir` gelesenen Einträge, Sortierung, Filter, Marken, die Ansicht |
| `programs/files/ops.tmxl` | Kopieren, Verschieben und Löschen als schrittweise Aufträge mit Fortschritt |

## Dienste

Die Nummern setzen `lib/sys.tmxl` (`SYS_*`) und `PROC_SYS_*` fort:

| n | Aufruf | Argumente | Ergebnis |
| --- | --- | --- | --- |
| 21 | `font` | `p` Puffer von 1792 Bytes seit M41 (ein Puffer von 768 bekommt den ASCII-Teil), `b` seine Größe | die kopierten Bytes |
| 22 | `dir` | `p` `@DirReq` (Pfad, Puffer, Kapazität) | die Bytes der Liste, `SYS_FAIL` mit errno |
| 23 | `stream_begin` | `p` Pfad, `b` Länge, `c` die kommende Größe | 0 oder `SYS_FAIL` |
| 24 | `stream_put` | `p` Bytes, `b` Länge | 0 oder `SYS_FAIL` |
| 25 | `stream_end` | `b` 1 behält die Datei, 0 verwirft sie | 0 oder `SYS_FAIL` |
| 26 | `space` | `p` `@SpaceReq` (Pfad, `@SysSpace`) | 0 oder `SYS_FAIL`; gesamt und frei in KiB, 0 wo das Volume nichts sagt |
| 27 | `chmod` | `p` Pfad, `b` Länge, `c` Rechte | 0 oder `SYS_FAIL` |
| 28 | `chown` | `p` Pfad, `b` Länge, `c` uid | 0 oder `SYS_FAIL` |
| 29 | `open_shell` | `p` Pfad, `b` Länge | 1, wenn ein Shell-Fenster aufging |
| 30 | `cwd` | `p` Puffer, `b` Kapazität | das Arbeitsverzeichnis ohne führenden Schrägstrich |

Eine Liste ist eine Zeile je Eintrag, `<art> <größe> <stempel> <name>`
mit der Art `f`, `d`, `l` (ein Link) oder `?`, der Größe in Bytes, dem
Stempel von TamFS (0 sonst) und dem Namen bis zum Zeilenende; die
Wurzel listet `boot` und `mnt` als Verzeichnisse, wenn es sie gibt,
`/mnt` listet die Mounts. Der Kernel liest ein Verzeichnis unter
`/boot` oder `/mnt` mit `boot_list` in seinen eigenen Puffer von 16 KiB
und formt die Zeilen der Lister (`name größe`, `name/`, `name ->
ziel`, `name ?`) in diese Form um. Eine vom Puffer des Programms
abgeschnittene Liste setzt errno `SYS_E_NO_SPACE`.

Pfade werden wie bisher gegen das Arbeitsverzeichnis des Prozesses
aufgelöst; `vfs_boot` sagt, ob einer unter `/boot` oder `/mnt` liegt,
und `mnt_allowed` nimmt bei jedem solchen Aufruf das Admin-Flag des
Prozesses, wie die Shell es je Befehl setzt. Die FAT-Fehler werden auf
die `SYS_E_*`-Codes abgebildet, `SYS_E_READ_ONLY`, `SYS_E_BUSY` und
`SYS_E_CROSS` sind neu.

Ein Stream gehört dem Prozess: `stream_begin` legt die Datei auf TamFS
an oder kürzt sie, die Puts schreiben an wachsenden Offsets; sonst sind
es `boot_stream_begin`, `boot_stream_put` und `boot_stream_end`, die im
Kernel einen Stream zur Zeit erlauben, und deren Stücke bis auf das
letzte ganze Cluster sind, weshalb Programme Stücke von 32 KiB
schreiben. `proc_end` beendet einen offenen Stream, ohne die Datei zu
behalten; ein verworfener Stream auf der ESP lässt die alte Datei
stehen.

## Tasten

`keymap_translate` sendet F1 bis F11 als `ESC [ n ~`, n = 11, 12, 13,
14, 15, 17, 18, 19, 20, 21, 23, mit `; m` vor der `~` für Umschalt
(2), Strg (5) oder beides (6); F12 bleibt der Konsole. Die
Browserseite und der native Viewer senden dieselben Bytes für `F1` bis
`F11` (`F9` mit Strg+Alt bleibt der Notfall-Akkord).
`lib/ui/keys.tmxl` decodiert `ESC [ n ~`, `ESC [ n ; m ~`, `ESC [ A`
bis `D`, `ESC [ H`/`F`, `ESC O P` bis `S`, Enter, Tab, Rücktaste,
Escape (allein, durch `ui_keys_flush`, wenn kein Byte folgte) und
einfache Bytes in `UiKey` (Code, Modifier, das Byte).

## Das Toolkit

`Ui`: die Pixel und ihre Größe, die Schrift (768 Bytes aus `font`, 1792 seit M41),
die Farben (die Palette des Desktops: Hintergrund `0x1B2A41`, Fläche
`0x2A3A55`, Rand `0x4A5F80`, Text `0xE0E0E0`, gedämpfter Text
`0x9AA8BC`, Akzent `0xFF8800`, Auswahl `0x3A5A8A`, Schwarz für
Textansichten) und ein Schmutzrechteck, das `ui_flush` an `sys_flush`
gibt. Zeichnen: `ui_fill`, `ui_frame`, `ui_glyph`, `ui_text` (Bytes,
auf eine Breite geclippt), `ui_text_cols`, `ui_dec`, `ui_dec_right`.

Widgets, jedes ein Record, der dem Programm gehört, mit `x`, `y`, `w`,
`h`:

- `UiPanel`: ein Rahmen mit Titel.
- `UiList`: `count`, `top`, `cursor`, die Zeilen; der Text des Eintrags
  i über `items: proc(u64, u64, @u8, u64) -> u64` (Listen-Id, Index,
  Puffer, Kapazität) und eine Marke über `marked: proc(u64, u64) ->
  bool`; `ui_list_draw`, `ui_list_key` (Pfeile, Bild auf/ab, Pos1, Ende
  bewegen; Enter antwortet `UI_ACT_OPEN`), `ui_list_click` (ein Klick
  wählt, ein zweiter binnen 400 ms auf derselben Zeile antwortet
  `UI_ACT_OPEN`), `ui_list_wheel`.
- `UiField`: ein Text von bis zu 255 Bytes mit Cursor; `ui_field_key`
  bearbeitet (Links, Rechts, Pos1, Ende, Rücktaste, Entf, Bytes), Enter
  antwortet `UI_ACT_OK`, Escape `UI_ACT_CANCEL`.
- `UiButton`: eine Beschriftung, `ui_button_hit`.
- `UiMenu`: bis zu 16 Einträge mit je einem Tastenhinweis, `open`,
  `selected`; `ui_menu_key` und `ui_menu_click` antworten den Eintrag.
- `UiDialog`: ein Titel, bis zu 4 Textzeilen, ein optionales `UiField`,
  bis zu 3 Knöpfe, `selected`; zentriert gezeichnet; Tasten Tab, Links,
  Rechts, Enter und Escape; `ui_dialog_click`.
- `UiTabs`: Namen und der aktuelle.
- `UiText`: ein Textpuffer des Programms, Zeile für Zeile ab `top`
  gezeigt, mit `ui_text_key` zum Rollen, als Text oder Hex.

## Der Dateimanager

`FmPane` (zwei Statics): der Pfad von der Wurzel mit führendem
Schrägstrich, die rohe Liste aus `dir` (ein Puffer von 64 KiB), eine
Tabelle von bis zu 1024 Einträgen (Offset, Namenslänge, Art, Größe,
Stempel, Marke), die Sortierung (Name, Größe, Datum; Verzeichnisse
zuerst), der bisher getippte Filter, die Maske, das Listen-Widget, die
freien und gesamten KiB aus `space`. `fm_pane_read` füllt die Tabelle
und sortiert sie durch Einfügen nach dem gewählten Schlüssel.

Das Fenster ist 760×500 Pixel groß: eine Titelzeile, die zwei Fenster
nebeneinander mit Pfadzeile und `frei / gesamt` darüber, eine
Tastenleiste unten (`F3 View  F4 Edit  F5 Copy  F6 Move  F7 Mkdir  F8
Delete  F10 Quit`) und eine Statuszeile für Filter und Meldungen.
Tasten: Tab wechselt das Fenster, Pfeile, Bild auf/ab, Pos1 und Ende
bewegen, Enter öffnet ein Verzeichnis oder zeigt eine Datei, die
Rücktaste geht hoch, Einfg und Leertaste schalten die Marke um und
gehen weiter, F3 zeigt (Text, `h` wechselt zu Hex, Escape kehrt
zurück), F4 antwortet `no editor yet` (M36), F5 kopiert die markierten
Einträge oder den unter dem Cursor nach einer Rückfrage ins andere
Fenster, F6 verschiebt sie (ein Umbenennen, wenn das andere Fenster
dasselbe Verzeichnis zeigt, über ein Feld mit dem neuen Namen), F7
fragt einen Namen und legt ein Verzeichnis an, F8 fragt und löscht,
F10 beendet, Strg+R liest beide Fenster neu, Strg+S wechselt die
Sortierung, Strg+M fragt eine Maske, Strg+P zeigt die Eigenschaften
(Größe, Eigentümer, Rechte und Stempel auf TamFS; `chmod` und `chown`
als Felder), Strg+D vergleicht die Fenster und markiert die Einträge,
die sich in Name oder Größe unterscheiden, Strg+B öffnet die
Lesezeichen (`/`, `/boot`, das Home, jeder Mount), Strg+O öffnet eine
Shell im Verzeichnis des Fensters. Getippte Buchstaben filtern die
Liste auf die Namen, die damit beginnen; Escape löscht den Filter. Die
Maus: ein Klick gibt dem Fenster die Tastatur und wählt, ein Doppelklick
öffnet, ein Ziehen von einem Fenster ins andere kopiert den gezogenen
Eintrag, die rechte Taste öffnet das Menü mit denselben Befehlen.

Kopieren, Verschieben und Löschen sind schrittweise Aufträge in
`ops.tmxl`: Ein Auftrag geht die markierten Einträge durch,
Verzeichnisse rekursiv über `dir` mit einem eigenen Stapel von Pfaden,
und kopiert eine Datei in Stücken von 32 KiB über `read` und
`stream_put`, zeichnet den Fortschritt (Dateiname und Bytes) und
prüft zwischen den Stücken auf Escape; ein Verschieben ist ein
Kopieren mit anschließendem Löschen, außer einem Umbenennen auf
demselben Volume; ein Löschen entfernt Dateien und leere Verzeichnisse
von den Blättern her. Fehler halten den Auftrag mit der Meldung in der
Statuszeile an.

## Der Desktop

Das Symbol `Files` steht rechts von `Shell`; ein Doppelklick startet
`/programs/files/main.tmxl` über `desktop_start_program` als Nutzer
der Sitzung mit dem Home als Arbeitsverzeichnis. Der Hook
`proc_shell_open` der Prozessschicht zeigt auf
`desktop_open_shell_at`, das ein Shell-Fenster öffnet und sein
Arbeitsverzeichnis auf den Pfad setzt, wenn der Nutzer des Prozesses
der Nutzer der Sitzung oder ein Admin ist.

## Tests

`kernel/tests/ui_test.tmxl` zeichnet jedes Widget in einen RAM-Puffer
von 320×200 und prüft Pixel und die Antworten von Tasten und Klicks
sowie den Tastendecoder mit jeder Sequenz. `kernel/tests/proc_test.tmxl`
gewinnt die neuen Dienste auf TamFS und auf einer ESP im RAM: `dir` an
der Wurzel und unter `/boot`, ein Stream auf beide, `space`, `chmod`
und `chown`, die Schrift, das Arbeitsverzeichnis, mkdir, rename und
remove unter `/boot`, die Shell über den Hook.
`scripts/files-test.ps1` (`tamxos-next`, QMP): Ein Wegwerfnutzer meldet
sich an der Konsole an und startet den Dateimanager, das Skript tippt
F7, F5, F6, F8 mit Namen und liest die Ergebnisse über SSH.

## Offene Punkte

- Der Editor (M36) übernimmt F4 über `spawn`.
- Daten und Eigentümer für die Einträge anderer Volumes.
- Ein Terminal-Widget für die Shell-Ansicht des Editors (M36).

## Hinweise aus späteren Runden

- Dienst 30 ist `cwd` (`sys_cwd`): das Arbeitsverzeichnis, in dem das
  Programm gestartet wurde, ohne führenden Schrägstrich und leer für die
  Wurzel.
- Namen: `proc_on_boot` leitet `read`, `stat`, `mkdir`, `remove` und
  `rename` unter `/boot` und `/mnt` über `boot_*`, mit `mnt_allowed` vom
  Prozess gesetzt; `proc_dir_convert` wandelt die Zeilen der FAT- und
  Mount-Lister in die Form von `dir`; ein Stream lebt in
  `Process.stream_*`. Die F-Tasten der Tastaturbelegung kommen aus
  `keymap_fn_number` und `keymap_csi_fn`; die Icons des Desktops sind
  `DESK_ICONS`, platziert von `desk_icon_rect_at`.
- Stücke eines FAT-Streams sind ganze Cluster außer dem letzten, daher
  schreiben Programme Stücke von 32 KiB; ein verworfener Stream auf der
  ESP lässt die alte Datei stehen.
- `lib/ui/` ist ein Toolkit aus Records, die das Programm besitzt,
  ohne Widget-Baum und ohne Allokation. Ein Anfrage-Record darf keinen
  Zeiger auf eine lokale Variable halten, daher halten Programme
  Anfragepuffer in Statics.
- Die VS-Code-Erweiterung startet `tamxlc` aus der Wurzel des Workspace
  (`rootFor`), damit `use "/lib/..."` aufgelöst wird.
