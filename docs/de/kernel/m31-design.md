*Deutsche Fassung von [docs/kernel/m31-design.md](../../kernel/m31-design.md); das englische Original ist maßgeblich.*

# M31 – Shell und Statusleiste

Design der ersten Runde von Roadmap 2 (ADR 0046): der Prompt mit dem
Arbeitsverzeichnis, die Uhr in der Statusleiste mit `date` und
`timezone`, die Uptime in Worten und das Zurückblättern des Terminals
mit seinen Tasten und dem Mausrad.

## Der Prompt

`shell_prompt` schreibt `tamxos:`, dann das Arbeitsverzeichnis und `# `
oder `$ `. Der Record `Shell` hält neben `cwd` auch `home` und
`home_len`, von `shell_set_user` über `path_resolve` aufgelöst wie das
Arbeitsverzeichnis, sodass der Vergleich Byte für Byte geht: Beginnt
`cwd` mit `home` und endet dort oder geht mit `/` weiter, schreibt der
Prompt `~` und den Rest; sonst `/` und den ganzen Pfad. Eine
abgemeldete Shell hat kein Home und druckt `tamxos:/$ `. tams Home ist
die Wurzel, ein Admin in der Wurzel sieht also `tamxos:/# `.

Der Prompt erreicht SSH-Sitzungen und den Desktop über denselben
`write`-Hook, deshalb änderten sich Tests und Skripte mit ihm:
`kernel/tests/shell_test.tmxl` und `setup_test.tmxl` erwarten
`tamxos:/# `, `tamxos:~$ ` für bob und dan und `tamxos:/$ ` nach einem
Logout; die Skripte, die die Ausgabe einer Sitzung an Prompt-Zeilen
teilen, matchen `^tamxos:\S*[$#] `, `ssh-test.ps1` erwartet
`tamxos:/# `, und `help <befehl>` druckt `docs/guide/shell.md`, dessen
Mitschriften den neuen Prompt zeigen.

## Die Uhr

`kernel/clock.tmxl` baut auf `rtc.tmxl` und dem Dateisystem auf:

- `clock_source` ist ein Hook mit `arch_clock_read` als Vorgabe; Host-Tests
  setzen einen Ersatz ein, weil Port-I/O auf dem Host einen Fehler
  auslöst. `clock_local` addiert den Versatz aus `/etc/timezone` und
  antwortet 0, solange die RTC kein Datum zeigt oder der Versatz unter
  1970 führen würde.
- `clock_civil` macht aus Sekunden seit 1970 Jahr, Monat, Tag, Stunde,
  Minute und Sekunde mit der Umkehrung von `civil_days` (dem Algorithmus
  civil-from-days); `clock_format_hm` und `clock_format_date` drucken
  `HH:MM` und `YYYY-MM-DD HH:MM:SS`, `clock_format_tz` den Versatz.
- `clock_format_uptime` druckt `up 37 s`, `up 12 min`, `up 3 h 12 min`
  oder `up 2 d 3 h`, höchstens 14 Zeichen, sodass das Feld der Leiste
  mit 16 Zeichen es fasst.
- `/etc/timezone` hält `+HH:MM` und ein Zeilenende, als System mit den
  Bits 64 geschrieben wie `/etc/keymap`; `clock_tz_parse` nimmt
  `+HH:MM`, `-HH:MM` und `utc` bis 14 Stunden in beide Richtungen und
  antwortet mit den Minuten und dem Bit `CLOCK_TZ_WEST` für Westen.
  `clock_load` läuft nach `keymap_load` und loggt `clock: timezone
  +02:00 from /etc/timezone` oder `clock: utc`, dann das Datum.

`uptime -h`, `date` und `timezone` der Shell nutzen das; `timezone` mit
Argument verlangt einen Admin und schreibt die Datei über
`clock_tz_set`. Der Desktop zeichnet die Uptime mit
`clock_format_uptime` und die Uhr rechts davon: Das mittlere Feld der
Leiste ist `DESKTOP_MID_CHARS` = 16 + 1 + 5 Zeichen breit und
zentriert, und `desk_draw_clock` zeichnet einmal je Sekunde die
Zeichen neu, die sich änderten, `--:--` ohne Datum.

## Das Zurückblättern

`term_scroll` kopiert die Zeile, die oben hinausläuft, nach
`term_hist`, einen Ring aus `TERM_HIST_LINES` = 1000 Zeilen zu
`TERM_MAX_COLS` = 256 Bytes (256 KiB, statisch wie die anderen großen
Arenen), mit `term_hist_n` gehaltenen Zeilen und `term_hist_head` als
nächstem Platz. `term_view` ist die Zahl der Verlaufszeilen, die über
dem Raster gezeigt werden, 0 für die Live-Ansicht.

`term_flush` setzt jede Zelle über `term_view_char` zusammen: Die
ersten `term_view` Zeilen kommen aus dem Verlauf, vom Kopf zurück
gezählt, der Rest aus dem nach unten verschobenen Raster; der Cursor
wird nur in der Live-Ansicht gezeichnet. `term_draw_marker` malt die
ein Pixel breite Lücke zwischen Raster und rechtem Rand: schwarz in
der Live-Ansicht, sonst einen orangen Griff, dessen Lage und Höhe der
Position der Ansicht in Verlauf plus Raster folgen, mindestens eine
Zeile hoch. `term_scroll_view` bewegt die Ansicht um eine Zahl von
Zeilen und begrenzt sie auf den Verlauf; eine Größenänderung, neue
Ausgabe (`desktop_term_write`) und eine Taste für die Shell
(`desk_key_shell`) setzen die Ansicht auf 0 zurück, und das Ende einer
Sitzung (`desktop_term_clear`) vergisst den Verlauf, sodass der nächste
Nutzer ihn nie sieht.

## Tasten und Rad

`keymap_feed` liefert bis zu 8 Bytes. `keymap_extended` kennt Bild auf
(E0 49) und Bild ab (E0 51) und markiert Pos1, Ende und beide Bild-Tasten
mit dem xterm-Modifikator-Code der gehaltenen Umschalt- und Strg-Tasten:
`ESC [ 1 ; m H`, `ESC [ 5 ; m ~` und so weiter, ohne Modifikator schlicht
`ESC [ H` und `ESC [ 5 ~`. Die Pfeile bleiben schlicht, da die Shell sie
nutzt.

`desktop_key` sammelt eine Escape-Sequenz in `desk_key_seq`, statt
ihre Bytes sofort weiterzureichen: ESC wartet auf das nächste Byte, ESC
und alles außer `[` gehen zusammen an die Shell, und eine CSI-Sequenz
wird bis zu ihrem letzten Byte (0x40 bis 0x7E) oder acht Bytes
gehalten. `desk_scroll_key` handelt bei `ESC[5;2~` (eine Seite hoch),
`ESC[6;2~` (eine Seite runter), `ESC[1;5H` (die älteste Zeile) und
`ESC[1;5F` (das Ende); jede andere Sequenz geht in ihrer Reihenfolge an
die Shell, sodass Pfeile, Pos1, Ende und Entf wie bisher wirken und ein
schlichtes Bild auf von der Shell verschluckt wird wie zuvor.

Das Rad sind vorzeichenbehaftete Rasten, positiv zum Nutzer hin:

- `ps2_init` (seit M85c `arch_input_init`) schickt nach den Voreinstellungen die IntelliMouse-Probe:
  die Abtastraten 200, 100 und 80, dann die ID; 3 bedeutet
  Vier-Byte-Pakete. `ps2_mouse_wheel` sagt es `console_init`, das
  `mouse_set_wheel` ruft, und `mouse_feed` liest das vierte Byte als
  vorzeichenbehafteten Weg des Rads.
- `hid_parse_pointer` merkt sich die Rad-Usage (0x38) im Report eines
  relativen Zeigers in `HidLayout.wheel_off`, `wheel_size` und
  `wheel_min`, und `hid_pointer_report` liest sie mit gedrehtem
  Vorzeichen, da HID Rasten vom Nutzer weg zählt; `hid_mouse_report`
  nimmt das vierte Byte eines Boot-Reports ebenso. `InputPointer`
  trägt das Rad zu `console_mice`.
- `console_mice` schickt eine Raste über `console_wheel_out`, nach dem
  bis dahin gesammelten Weg; `desktop_wheel` bewegt die Ansicht um drei
  Zeilen je Raste.
- Das Desktop-Protokoll bekommt `WHEEL` (0x15) mit einem
  vorzeichenbehafteten Byte. Der Browser schickt es aus dem Ereignis
  `wheel` (eine Raste je 100 Pixel, oder je drei Zeilen oder eine Seite
  in den anderen Delta-Modi, höchstens acht) und die Tasten mit ihren
  Modifikatoren; der native Viewer schickt `WM_MOUSEWHEEL` als Rasten
  zu 120 und die Navigationstasten mit `GetKeyState` für Umschalt und
  Strg.

## Tests

- `kernel/tests/clock_test.tmxl`: der Kalender gegen `civil_days` an der
  Epoche, an Schalttagen und am Jahrhundert, die Formate, die Worte der
  Uptime, die Versätze, die der Parser nimmt und ablehnt, die Ortszeit
  aus einer Ersatzuhr und `/etc/timezone` auf einer RAM-Platte.
- `kernel/tests/shell_test.tmxl`: der Prompt in der Wurzel, unter dem
  Home und nach einem Logout, `uptime -h`, `date` und `timezone` mit
  einer Ersatzuhr, die Ablehnung für einen Nutzer.
- `kernel/tests/desktop_test.tmxl`: die Worte der Uptime und die Uhr in
  der Leiste sowie das Zurückblättern: dreißig Zeilen, die Tasten, das
  Rad, die Marke, die Rückkehr bei Ausgabe und Tasten und der
  vergessene Verlauf.
- `kernel/tests/keymap_test.tmxl`: die Bild-Tasten und die
  Modifikatoren, die Vier-Byte-Mauspakete;
  `kernel/tests/hid_test.tmxl`: das Rad in drei Deskriptoren und in
  Reports; `kernel/net/tests/remote_test.tmxl`: die Nachricht `WHEEL`.
- `scripts/ssh-test.ps1` führt `uptime -h`, `date` und `timezone` aus;
  `scripts/console-test.ps1` erwartet `ps2: keyboard ok, mouse ok,
  wheel` von QEMUs Maus.

## Offene Punkte

- Der Verlauf des Desktops wird nicht mit einer SSH-Sitzung geteilt,
  die im Emulator ihres Clients blättert.
- Sommerzeitregeln werden nicht gespeichert; der Versatz wird von Hand
  gesetzt.
