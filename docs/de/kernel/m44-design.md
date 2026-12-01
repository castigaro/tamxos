# M44 – Ein Betrachter, ein Rechner und eine Uhr

ADR 0059 legt die Form fest; diese Seite hält die Einzelheiten. Version 0.21.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `programs/view/image.tmxl` | `VwImage`, `vi_sniff`, `vi_parse` (BMP und PNM), `vi_pixel`, `vi_error_text` |
| `programs/view/main.tmxl` | das Fenster von 800×480: das Pfadfeld, die Textansicht, das Bild mit Zoom und Lage |
| `programs/calc/num.tmxl` | `CalcNum` (Vorzeichen und Millionstel), `cn_add`, `cn_mul`, `cn_div`, `cn_format`, `cn_parse` |
| `programs/calc/calc.tmxl` | `Calc`, die Tasten `calc_key`, die Texte der Anzeige, die Anordnung der Knöpfe und `calc_button_at` |
| `programs/calc/main.tmxl` | das Fenster von 336×346: die Anzeige und zwanzig Knöpfe |
| `programs/clock/civil.tmxl` | `cv_date` (Tage zum Kalenderdatum und Wochentag), die Namen, `cv_time`, `cv_watch`, `cv_offset` |
| `programs/clock/main.tmxl` | das Fenster von 464×304: die Zeit in Stufe 6, das Datum, die Zone, die Stoppuhr mit drei Knöpfen und die Runden |
| `lib/ui/ui.tmxl` | `ui_glyph_big` und `ui_text_big`: Zeichen, in denen jedes Pixel der Schrift ein Quadrat ist |
| `lib/ui/widgets.tmxl` | `ui_text_draw` zeigt UTF-8; nur Steuerbytes werden zu Punkten |
| `programs/files/main.tmxl` | `fm_start_on_cursor`: F3, Enter und ein Doppelklick starten den Betrachter, F4 den Editor |
| `kernel/proc.tmxl` | `proc_name_of`, genutzt von `spawn`, `spawn_with` und `start` der Shell |
| `kernel/main.tmxl`, `kernel/desktop.tmxl` | die sieben Dateien eingebettet, sechs Symbole |
| `kernel/tests/apps_test.tmxl` | der Host-Test |
| `scripts/apps-test.ps1` | der QMP-Test auf `tamxos-next` |

## Der Betrachter

`view_read` fragt den Pfad ab, lehnt ein Verzeichnis ab und liest bis zu
`VIEW_MAX` (2,5 MiB) in Stücken von `VIEW_PIECE` (256 KiB) nach
`view_buf`. `vi_sniff` sieht auf die ersten beiden Bytes:

| Bytes | Art | Angenommen |
| --- | --- | --- |
| `BM` | BMP | Kopf von 40 Bytes oder mehr; 1, 4 und 8 Bit mit einer Palette von bis zu 2^bpp Einträgen; 24 Bit; 32 Bit schlicht oder mit Bitfeldern von acht gesetzten Bits je Kanal; eine negative Höhe für Zeilen von oben |
| `P5`, `P6` | PGM, PPM | binär, ein größter Wert bis 255, Kommentare mit `#` |
| `P2`, `P3` | PGM, PPM | Text; die Werte werden an Ort und Stelle zu je einem Byte gepackt, hinter dem Lesen |

Eine BMP-Zeile ist auf vier Bytes aufgefüllt. `vi_pixel` gibt `0xRRGGBB`
für einen Punkt, gezählt von oben links; ein Paletten-Index jenseits der
Palette ist schwarz, ein PNM-Wert wird auf 255 skaliert.

Auf dem Bildschirm hat das Bild `view_num / view_den` seiner Größe.
Einpassen nimmt den größeren von `800 / Breite` und `456 / Höhe`, der es
ganz zeigt, oder 1 für ein Bild, das passt; die Stufen sind 1/16, 1/8,
1/4, 1/2, 1, 2, 4 und 8. Eine Stufe hält den Punkt des Bildes in der
Mitte des Fensters fest. `view_draw_image` rechnet die Quellspalte jeder
Bildschirmspalte einmal je Zeichnen aus, die Quellzeile je Zeile;
außerhalb des Bildes ist das Fenster `UI_PANEL_DIM`. Eine bloße Bewegung
des Zeigers zeichnet nicht neu.

Die Statuszeile nennt die Datei, ihre Größe und Art und den Zoom, oder
die Zeilen und Bytes eines Textes, oder eine Meldung: `not shown as a
picture: …` mit `vi_error_text`, `too large for the viewer, which reads
2.5 MiB`, `the first 2.5 MiB are shown`.

| Taste | Bild | Text |
| --- | --- | --- |
| `+`, `=`, `-` | Zoomstufe | |
| `f`, `1` | einpassen, tatsächliche Größe | |
| Pfeile, Bild auf, Bild ab, Pos1 | um 48 px, um ein Fenster, nach oben links verschieben | blättern |
| Ziehen mit der linken Taste, Rad | verschieben | das Rad blättert |
| `h` | | Text oder Hex |
| `o`, Strg+O | das Pfadfeld, beginnend im Verzeichnis der Datei | dasselbe |
| F10, Esc, `q` | beenden | beenden |

Ohne Argumente öffnet der Betrachter mit dem Pfadfeld im
Arbeitsverzeichnis; Enter öffnet, Esc beendet. Ein relativer Pfad
beginnt im Arbeitsverzeichnis.

## Der Rechner

`CalcNum` hält `neg` und `mag`, den Wert mal 10^6, mit `mag < 10^18`.
`cn_mul` teilt beide in `h = mag / 10^6` und `l = mag % 10^6`:

```
a × b / 10^6 = ah·bh·10^6 + ah·bl + al·bh + al·bl / 10^6
```

wobei zuerst `ah·bh < 10^12` geprüft wird, damit kein Glied 64 Bit
verlässt; `cn_div` nimmt den ganzen Teil, dann sechs Stellen schriftlicher
Division und eine siebte zum Runden. Beide runden ab der Hälfte auf.

`Calc` hält die Eingabe (bis zu 20 Bytes, höchstens zwölf Stellen vor dem
Punkt und sechs danach), den gezeigten Wert, die linke Seite `acc` und
die offene Rechenart. Eine Rechentaste führt die offene aus, wenn seitdem
ein Operand kam, und ersetzt sie sonst nur; `=` ohne neuen Operanden
wiederholt die linke Seite (`5 + =` ist 10). `%` teilt durch 100 und nimmt
nach `+` oder `-` diesen Anteil der linken Seite (`200 + 10 % =` ist
220). Die Tasten der Zustandsmaschine sind Bytes: Ziffern, `.`,
`+ - * /`, `=`, `%` und `s` (Vorzeichen), `b` (zurück), `c` (alles
löschen), `e` (Eingabe löschen).

| Taste | Tut |
| --- | --- |
| `0`–`9`, `.` oder `,` | die Eingabe |
| `+`, `-`, `*` oder `x`, `/` | eine Rechenart |
| `=` oder Enter | das Ergebnis |
| `%` | Prozent |
| Rücktaste | das letzte Zeichen der Eingabe |
| Entf | löscht die Eingabe (CE) |
| Esc | löscht alles (C) |
| F9 oder `n` | wechselt das Vorzeichen |
| Strg+C, Strg+V | kopiert die Anzeige, fügt eine Zahl ein |
| F10, `q` | beendet |

## Die Uhr

`cv_date` ist H. Hinnants `civil_from_days` auf vorzeichenlosen Zahlen ab
1970; der Wochentag ist `(days + 4) % 7` mit 0 für Sonntag. Die
Hauptschleife nimmt die Ereignisse ohne zu warten, zeichnet die Zeit neu,
wenn die lokale Sekunde wechselte, und die Stoppuhr, wenn ihr Zehntel
wechselte, liest `/etc/timezone` alle 10 s neu und schläft 50 ms. Der
Versatz `cv_offset_minutes(local, utc)` wird auf ganze Minuten gerundet,
da die beiden Ablesungen über eine Sekundengrenze fallen können.

Die Stoppuhr hält `clock_banked_ms` und, solange sie läuft,
`clock_started_ms` aus `sys_uptime_ms`; eine Runde speichert die Ablesung
(bis zu 99, die letzten sechs werden mit der Zeit seit der Runde davor
gezeigt). Leertaste oder Enter startet und stoppt, `l` nimmt eine Runde,
`r` setzt zurück; die drei Knöpfe tun dasselbe mit der Maus.

## Die Logs

| Programm | Zeilen |
| --- | --- |
| calc | `calc: ready`, `calc: = <Anzeige>` nach jedem Ergebnis, `calc: error` |
| clock | `clock: <jjjj-mm-tt hh:mm:ss> <Zone> UTC±hh:mm` beim Start, `clock: started`, `clock: lap <Ablesung>`, `clock: stopped <Ablesung>`, `clock: reset` |
| view | `view: image <Name> <B>x<H> <Art> fit <n>%`, `view: text <Name> <n> lines`, `view: zoom <n>%`, `view: zoom fit`, `view: not a picture <Name>` |

## Tests

- `kernel/tests/apps_test.tmxl`: die Zahlen (Ausgabe, Einlesen, Summen,
  Produkte, Quotienten, Runden, die Grenzen), die Tasten des Rechners in
  Folgen, seine Knöpfe unter der Maus, der Kalender am Anfang 1970, an
  einem Schalttag, am Ende von 2000 und am 25. Oktober 2026, die Texte,
  ein 24-Bit-BMP von unten und von oben, Paletten mit 8 und 1 Bit, 32 Bit
  mit Bitfeldern, die Ablehnungen, PPM und PGM binär und als Text.
- `kernel/tests/ui_test.tmxl` 16: große Zeichen und UTF-8-Text in einer
  Stufe.
- `scripts/apps-test.ps1` (nur `tamxos-next`, nicht neben
  `console-test`, `desktop-test`, `files-test` oder `edit-test`): ein
  Wegwerf-Nutzer an der Konsole tippt sechs Rechnungen und prüft das Log;
  das Datum der Uhr gegen `date` der Shell und ihre Zone gegen
  `/etc/timezone`, eine Stoppuhr mit einer Runde; der Betrachter auf
  einem per `scp` gesendeten BMP, `+`, ein PPM und ein Text über `o`; der
  Dateimanager auf das BMP gefiltert mit F3; jedes Programm endet mit 0.
