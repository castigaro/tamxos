# M36 – Der Editor

Entwurf der dritten Programmrunde von Roadmap 2 (ADR 0051): der Editor
unter `programs/edit/`, die Lexer-Kopie unter `lib/tamxl/`, die
Dienste, mit denen ein Programm ein anderes prüft, startet und
beobachtet und mit einer Shell spricht, die Zeilentabelle des
Generators, die Shell-Ansichten und die Modifikatortasten, die der
Editor braucht.

## Die Teile

| Datei | Enthält |
| --- | --- |
| `kernel/proc.tmxl` | die Dienste `spawn_with`, `check`, `info`, `log`, `shell` und `stay`; den Elternprozess eines Kindes und `EV_CHILD`; die Zeilentabelle eines Debug-Starts und die Zeile des Fehlers im Log |
| `kernel/pterm.tmxl` | die Shell-Ansichten: je ein `Term` und eine `Shell`, die Warteschlange getippter Bytes, `pterm_poll` aus der Hauptschleife |
| `kernel/draw.tmxl` | `draw_to` und `draw_to_screen`: Zeichnen in die Pixel eines Programms statt auf den Bildschirm |
| `kernel/tamxl/gen.tmxl` | die Zeilentabelle: `gen_line_note`, `gen_line_count`, `gen_line_pos`, `gen_line_no`, `gen_line_file` |
| `kernel/keymap.tmxl` | Pfeiltasten mit Umschalt und Strg, Umschalt+Tab |
| `kernel/desktop.tmxl` | das Symbol `Edit`, `desktop_program_stay` |
| `kernel/main.tmxl` | bettet den Editor und die Lexer-Kopie ein, setzt die Haken der Ansichten, ruft `pterm_poll` |
| `lib/sys.tmxl` | die Records und Wrapper der neuen Dienste |
| `lib/ui/keys.tmxl` | `ESC [ Z` als Umschalt+Tab |
| `lib/tamxl/lexer.tmxl` | die Kopie des Compiler-Lexers: `JlTok`, `tl_next`, die Tabellen der Schlüsselwörter und Satzzeichen, `tl_is_type_name` |
| `programs/edit/main.tmxl` | das Fenster, die Aufteilung, die Tabs, Öffnen und Speichern, die Dialoge, das Menü des Baums, die Tasten, die Maus, die Ereignisschleife |
| `programs/edit/text.tmxl` | `EdText`: der Lückenpuffer, Zeilen und asm-Marken, Cursor und Auswahl, Rückgängig und Wiederholen, Einrückung, Suchen und Ersetzen, Klammern |
| `programs/edit/tree.tmxl` | der Baum: Zeilen mit Tiefe, Verzeichnisse an Ort und Stelle geöffnet, gelesen über `dir` |
| `programs/edit/view.tmxl` | die Farben, der Text mit Zeilennummern, Auswahl, Klammerpaar und Unterstreichung des Problems, die Tabs, die Werkzeugleiste, die Statuszeile |
| `programs/edit/panes.tmxl` | die Probleme, die Debug-Konsole und das Terminal; Prüfen, Starten, Testen und Stoppen |
| `programs/files/main.tmxl` | F4 startet den Editor auf dem Eintrag unter dem Cursor |

## Dienste

| n | Aufruf | Argumente | Ergebnis |
| --- | --- | --- | --- |
| 31 | `spawn_with` | `p` `@SpawnReq` (Pfad, Argumente, Flags, `@Diag`) | die ID des Kindes; `SYS_FAIL` mit `SYS_E_COMPILE` und dem Fehler im `Diag`, `SYS_E_DENIED` für `SPAWN_TEST` ohne Admin-Rechte, `SYS_E_BUSY` ohne freien Platz |
| 32 | `check` | `p` `@CheckReq` (Pfad, Flags, `@Diag`) | 0, wenn es besteht, 1 mit dem Fehler im `Diag` |
| 33 | `info` | `p` `@InfoReq` (ID, `@ProcInfo`) | 0; Zustand, Ausgang, Code, Vektor, Adresse, Zeile und Datei des Fehlers, die Summe des Logs |
| 34 | `log` | `p` `@LogReq` (ID, from, Puffer, Kapazität, next) | die kopierten Bytes ab dem laufenden Zähler `from` des Logs; `next` der Zähler danach |
| 35 | `shell` | `p` `@ShellReq` (Operation, ID, Größe, Daten, Pixel, Ort, geändertes Rechteck) | Öffnen: die ID der Ansicht; Eingabe: die übernommenen Bytes; Zeichnen und Blättern: 1, wenn sich Pixel änderten; Schließen: 0 |
| 36 | `stay` | – | 0; das Fenster bleibt nach einem Schließen-Ereignis |

`SPAWN_TEST` (1) übersetzt ohne die Einschränkung, wie `test`, nur für
Admins; `SPAWN_DEBUG` (2) behält die Zeilentabelle. Ein von
`spawn_with` gestartetes Kind hat den Aufrufer als Elternprozess: sein
`sys.write` und sein Ende schicken dem Elternprozess einmal `EV_CHILD`
mit der ID des Kindes, und `info` oder `log` des Elternprozesses dazu
macht das nächste scharf. `info` und `log` antworten für Prozesse des
eigenen Nutzers, einem Admin für jeden. Der laufende Zähler des Logs
zählt weiter, wenn der Ring von 4 KiB alte Bytes verwirft; `log`
beginnt dann beim ältesten noch vorhandenen Byte.

`check` lädt und prüft das Programm wie `start`, als Nutzer des
Aufrufers, mit `check_program(false)`, sodass eine Datei ohne `kmain`
besteht, wenn sie stimmig ist; `CheckReq.flags` mit `SPAWN_TEST` prüft
ohne die Einschränkung. `Diag` hält die Datei, wie der Compiler sie
nennt (von der Wurzel, ohne Schrägstrich), die Zeile und die Meldung,
jedes auf 256 Bytes gekürzt.

## Die Zeilentabelle

`gen_stmt` ruft `gen_line_note(line, false)`, bevor es eine Anweisung
erzeugt, und `gen_proc` ruft `gen_line_note(proc_line, true)` am Beginn
einer Prozedur; ein Eintrag hält den Code-Offset, die Zeile (mit Bit 31
am ersten Eintrag einer Prozedur) und den Dateiindex, und ein neuer
Eintrag am selben Offset ersetzt den letzten. Die Tabelle wird mit
`gen_program` geleert und endet bei 32768 Einträgen, die der Bau des
Kernels selbst ohne Schaden überschreitet. `proc_start_as` mit
`SPAWN_DEBUG` kopiert sie und die Namen der Dateien der Übersetzung
(höchstens 128, 16 KiB) in die Prozessschicht, markiert mit der ID des
Kindes.

`proc_dbg_entry` findet per binärer Suche den letzten Eintrag an oder
vor einer Adresse in der Region; mit `whole` geht es zum ersten Eintrag
der Prozedur zurück. Eine Ausnahme nennt den Eintrag ihres `rip`. Eine
Bereichsprüfung der Sandbox springt in den Trap-Block ihrer Prozedur,
dessen `call [sys_trap]` die Rücksprungadresse hinter dem Block
hinterlässt; `proc_trap` hält sie in `proc_trap_rip`, und die Suche
nimmt das Byte davor mit `whole`, sodass der Fehler die Zeile der
Prozedur nennt. Die Fehlerzeile im Log bekommt `, at <Datei>:<Zeile>`
oder `, in the procedure at <Datei>:<Zeile>`.

## Shell-Ansichten

`kernel/pterm.tmxl` hält `PTERM_MAX` (2) Ansichten. `pterm_open` prüft
die Größe (2 bis 256 Spalten, 2 bis 128 Zeilen, höchstens
`TERM_CELLS`), richtet das `Term` und eine `Shell` mit `pterm_write_0`
oder `_1` als Ausgabe, dem Nutzer und dem Arbeitsverzeichnis des
Prozesses ein, setzt `shell_set_pumped` und startet sie mit ihrem
Banner. Eingaben kommen in eine Warteschlange von 1 KiB; `pterm_poll`,
in der Hauptschleife nach `proc_poll` gerufen, gibt sie an
`shell_feed` und pumpt einen laufenden Auftrag, sodass ein Befehl wie
in einem Shell-Fenster auf dem Stack des Kernels läuft, und eine Shell,
die endet, startet neu. Ausgaben gehen ins `Term` und melden sich
einmal mit `EV_SHELL` beim Prozess.

Ein Zeichnen setzt das Terminal an `x`, `y` der Pixel des Programms:
`draw_to` richtet `draw_fill`, `draw_glyph` und `draw_pixel` auf sie
(beschnitten auf ihre Breite und Höhe), `term_flush` zeichnet die
geänderten Zellen, oder jede Zelle, wenn die Ansicht neu oder
verschoben ist oder `cols` der Anfrage 1 ist, und `draw_to_screen`
kehrt zurück. Die Antwort trägt das geänderte Rechteck, das das
Programm mit seinem eigenen zeigt. Ein Blättern verschiebt zuerst die
Sicht um `rows` Zeilen in den Verlauf (nach oben mit `cols` 1); eine
getippte Taste holt sie ans Ende zurück. Eine Ansicht schließt mit
ihrem Prozess.

## Tasten

`keymap_translate` schickt die Pfeiltasten mit Umschalt (2), Strg (5)
oder beidem (6) als `ESC [ 1 ; m A` bis `D` und Tab mit Umschalt als
`ESC [ Z`; die Browserseite (`modifierCode`) und der native Viewer
(`arrow_bytes`, `back_tab_bytes`, ein `WM_CHAR` 9 mit Umschalt
verworfen) schicken dasselbe. `lib/ui/keys.tmxl` liest `ESC [ Z` als
`UI_KEY_TAB` mit Umschalt; die Modifikatorform der Pfeile kannte es
schon. Die Shell-Fenster des Desktops halten diese Folgen bis zu ihrem
letzten Byte zurück wie bisher, und die Shell übergeht Folgen mit
Parametern.

## Der Editor

Das Fenster ist 864 × 504 Pixel groß (vor M41 584, was nicht auf einen Desktop in halber Größe passte): eine Werkzeugleiste (Save, Check
F6, Run F5, Stop, Test F7, Find, Undo, Redo und rechts die Wurzel des
Baums), links der Baum (176 Pixel), rechts die Tabs und der Text,
darunter die Ansicht mit den Tabs Problems, Debug console und Terminal,
und die Statuszeile mit Zeile, Spalte, Änderungen, einem laufenden
Programm und der letzten Meldung. F4 gibt die Tasten von Baum zu Text
zu Ansicht weiter, ein Klick ebenso.

`EdText` ist ein Lückenpuffer von `ED_TEXT_CAP` (262144) Bytes;
`ed_lines` baut nach jeder Änderung die Zeilenanfänge (höchstens 16384)
neu und markiert die Zeilen von `asm`-Rümpfen. Seit 0.41.0 (ADR 0080)
sind Puffer, Zeilenanfänge und Marken Blöcke eines `Alloc` über einem
Bereich nach den Pixeln, der über `sys_grow` wächst; ein Text bleibt
unter 4 GiB, und der Index folgt jeder Änderung (`ed_lines_inserted`,
`ed_lines_deleted`, `ed_marks_from`), statt neu gebaut zu werden. Eine Aktion beginnt mit
`ed_begin`; Einfügungen und Löschungen werden mit ihren Bytes
festgehalten (`ED_UNDO_RECS` 1024, `ED_UNDO_BYTES` 32768), die älteste
Aktion geht, wenn eines davon voll ist, und eine Änderung, zu groß für
den Verlauf, leert ihn und setzt `lost`, was die Statuszeile meldet.
Tippen hängt sich an die letzte Einfügung derselben Aktion; ein
Leerzeichen beginnt eine neue Aktion. Enter übernimmt die Einrückung
seiner Zeile bis zum Cursor; Tab fügt Leerzeichen bis zur nächsten
Viererstelle ein oder rückt mit einer Auswahl über Zeilen jede nicht
leere Zeile ein, Umschalt+Tab nimmt bis zu vier Leerzeichen zurück.

Das Zeichnen kopiert jede sichtbare Zeile (bis 1024 Bytes) und färbt
sie mit `tl_next`: Schlüsselwörter orange, `true` und `false` wie
Zahlen, Kommentare grün, Strings und Zeichen gelb, Zahlen blau, die
Typnamen des Prüfers und großgeschriebene Namen mit Kleinbuchstaben
hellblau, ein Name vor `(` hellorange, `sys`, `mem` und `cpu` vor `.`
grau, ein fehlerhaftes Token rot, ein `asm`-Rumpf hellblau mit seinen
Kommentaren grün. Die aktuelle Zeile hat ein dunkles Band und eine
orange Nummer, die Auswahl die Auswahlfarbe des Themas, die Klammer an
oder vor dem Cursor und ihr Partner einen orangen Rahmen, und die Zeile
eines Problems eine rote Marke im Rand und eine rote Unterstreichung.
Nur die Teile, die sich änderten, werden neu gezeichnet
(`edit_need`).

Run und Test speichern die geänderten Tabs und starten die `main.tmxl`
des Verzeichnisses der aktiven Datei, wenn es eine gibt, sonst die
Datei, mit `SPAWN_DEBUG` (und `SPAWN_TEST`); die Konsole zeigt `run
<Pfad>`, das Log des Kindes, wie es kommt, und wie es endete; ein
Fehler fügt ein Problem an seiner Zeile hinzu und öffnet es. Check
speichert und prüft dasselbe Ziel. Das eigene Log des Editors hält
`saved <Pfad>`, `check: ok` oder `check: <Datei>:<Zeile>: <Meldung>`,
`run: process <ID>` und `run: ended with code <n>` fest, was `log <ID>`
zeigt und der Test liest.

## Tests

`kernel/tests/edit_test.tmxl` vergleicht die Lexer-Kopie mit dem Lexer
des Compilers an den Quellen des Editors und `kernel/shell.tmxl` und
deckt `EdText` ab: CR LF, Tippen mit Rückgängig und Wiederholen, eine
neue Änderung nach einem Rückgängig, Rücktaste und Entf, eine ersetzte
Auswahl, die Einrückung von Enter, Tab und Umschalt+Tab mit und ohne
Auswahl, Suchen in beide Richtungen, Alles ersetzen als eine Aktion,
Klammern, `asm`-Marken, Bewegen nach Wörtern und Zeilen, Pos1, einen
vollen Verlauf und einen, den eine große Änderung leert, einen vollen
Text. `kernel/tests/proc_test.tmxl` bekommt einen Elternprozess, der
mit und ohne Einschränkung prüft, `spawn_with` einen Übersetzungsfehler
ablehnen sieht und ein Debug-Kind bis zu seinem Ende mit der Prozedur
des Fehlers hört; die Suchen der Zeilentabelle; und eine
Shell-Ansicht, die ein Programm öffnet, `pterm_poll` füttert und in
seine Pixel zeichnet, frisch und erzwungen.
`kernel/tests/keymap_test.tmxl` und `kernel/tests/ui_test.tmxl` decken
die neuen Folgen ab. `scripts/edit-test.ps1` (`tamxos-next`, QMP): ein
Wegwerf-Nutzer startet den Editor auf einem Programm in seinem Home,
tippt eine kaputte Zeile, speichert, prüft (Zeile 7 im Log des
Editors), nimmt sie zurück, prüft erneut, ersetzt über die Suche,
startet (die Ausgabe des Kindes, `done 3`, das Ende im Log des
Editors), schreibt eine Datei aus der Terminal-Ansicht und beendet.

## Offene Punkte

- Die Prüfung endet beim ersten Fehler, wie der Compiler.
- Ein Bereichsfehler nennt seine Prozedur, nicht seine Zeile.
- Ein Fenster je Programm; das Fenster des Editors ändert seine Größe
  nicht.
- Mehrere Debug-Prozesse zugleich bräuchten je eine Zeilentabelle.

## Hinweise aus späteren Runden

- Die Verbindung zum Elternprozess liegt in `Process.parent`, `told` und
  `log_total`; ein Debug-Start kopiert die Zeilentabelle nach
  `proc_dbg_*`, ein Debug-Prozess zur Zeit. Die Zeilentabelle lässt die
  erzeugten Bytes unverändert.
- Regel: `lib/tamxl/lexer.tmxl` ist der Lexer des Compilers mit
  `tl_`-Namen, und `edit_test` hält ihn im Gleichschritt mit
  `kernel/tamxl/lexer.tmxl`; eine Änderung an Schlüsselwörtern,
  Satzzeichen oder Literalen des Compilers ändert beide.
- Eine Shell nimmt Esc als Beginn einer Sequenz, daher drücken QMP-Tests
  Enter zwischen Esc und einem Befehl.
- Seit 0.41.0 (ADR 0080) kommen die Blöcke des Textes aus `edit_heap`
  (`lib/alloc.tmxl`), der Index hält die Marken 0 bis 3, ein
  geschlossener Tab ruft `ed_free`, der Text hat eine Bildlaufleiste
  (`EDIT_BAR_W`), und die Zwischenablage fasst 1 MiB (`PROC_CLIP_CAP` im
  Kernel, `EDIT_CLIP_CAP` im Editor).
