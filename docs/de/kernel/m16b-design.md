*Deutsche Fassung von [docs/kernel/m16b-design.md](../../kernel/m16b-design.md); das englische Original ist maßgeblich.*

# M16b-Entwurf – Lokaler Bildschirm und Eingabe

M16b kommt vor M17. Es fügt einen Befehl `reboot` hinzu, ein Terminalfenster,
das sich verschieben und in der Größe ändern lässt, und die PS/2-Tastatur
und -Maus mit einer lokalen Anmeldung, sodass sich der Desktop auf dem
eigenen Bildschirm der Maschine benutzen lässt (ADR 0025). QEMU zeigt diesen
Bildschirm über sein VNC-Display. Drei Agenten arbeiten parallel: A (PS/2,
Tastenbelegungen, lokale Konsole), B (Fenster und Desktop-Sitzung) und C
(Reboot, Shell-Befehle, Container, Skripte). Der Lead verdrahtet
`kernel/main.tmxl`, setzt auf `tamxos-next` ein, lässt die Suite laufen und
schreibt die Dokumentation. Diese Seite ist ihr Vertrag.

Gemeinsame Regeln: Die Sprache bekommt kein neues Merkmal, und der Seed und
die Portierung bleiben, wie sie sind. Tests sind Host-Tests (`proc
kmain(u: u64) -> u64 in boot`, 0 heißt bestanden, `cd seed && cargo run
--release -- run ../kernel/tests/<name>_test.tmxl`). Jeder Test in einem
Verzeichnis `tests/` läuft auch auf TamXOs selbst über `test`, und dort
läuft er im laufenden Kernel. **Ein Test berührt daher nie einen Port oder
den PS/2-Controller**; er ruft die Dekoder und Zustandsautomaten direkt auf.

## PS/2, Tastenbelegungen und die lokale Konsole (Agent A)

### `kernel/arch/x86/ps2.tmxl` – der i8042-Controller

- `ps2_init() -> bool in boot` (seit M85c `arch_input_init`) richtet den Controller mit begrenzten
  Wartezeiten ein (keine Schleife darf den Boot aufhalten, wenn der
  Controller oder ein Gerät fehlt):
  1. Beide Ports abschalten.
  2. Den Ausgabepuffer leeren.
  3. Das Konfigurationsbyte setzen (die Scancode-Übersetzung behalten,
     damit die Tastatur Satz 1 liefert), den Selbsttest des Controllers
     ausführen und den zweiten Port einschalten.
  4. Tastatur und Maus zurücksetzen; die Maus bekommt ihre Voreinstellungen
     und den Streaming-Modus und wird ohne Rad versucht.
  5. Die Interrupts beider Ports einschalten.
  - Die serielle Konsole meldet `ps2: keyboard ok, mouse ok`, `ps2:
    keyboard ok, no mouse` oder `ps2: no controller`.
- Die Handler auf Vektor 33 (IRQ 1) und 44 (IRQ 12) lesen Port 0x60 in einen
  Ring von 256 Bytes je Gerät und senden das Interrupt-Ende. IRQ 12 braucht
  die Kaskadenleitung (`pic_enable` kümmert sich darum). `irq_default_33`
  und `irq_default_44` aus `kernel/arch/x86/irq_defaults.tmxl` entfernen.
- `ps2_key_byte(out: @u8) -> bool` (seit M85c `arch_kbd_byte`) und `ps2_mouse_byte(out: @u8) -> bool` (seit M85c `arch_mouse_byte`)
  holen Bytes im Thread-Kontext aus den Ringen. Zähler für verworfene Bytes
  sind in Ordnung.

### `kernel/keymap.tmxl` – Scancodes zu Bytes

- Ein Dekoder für Scancode-Satz 1, der Byte für Byte gefüttert wird:
  `E0`-Präfixe, Make- und Break-Codes und der Zustand von Shift, Strg, Alt,
  AltGr (rechtes Alt, `E0 38`) und Feststelltaste (ohne LEDs). Er liefert
  Terminal-Bytes:
  - druckbares ASCII;
  - Enter 13, Backspace 127, Tab 9, Esc 27;
  - Strg+Buchstabe 1 bis 26;
  - die Pfeile als `ESC [ A/B/C/D`, Pos1 und Ende als `ESC [ H/F`, Entf
    als `ESC [ 3 ~`.
  - Tasten ohne ASCII-Ergebnis liefern nichts: Funktionstasten, Umlaute,
    `ß`, `§`, `°`, `€`, `µ` und dergleichen (der Zeichensatz hat nur ASCII
    32 bis 126). Tote Tasten gibt es nicht: `^` und die Akzenttaste geben
    ihr Zeichen sofort.
- Zwei Belegungen: `us` und `de` (deutsches QWERTZ, mit AltGr für `@ { [ ]
  } \ ~ |`). `de` darf sich nur in der Tabelle von `us` unterscheiden.
- `keymap_load() in boot` liest `/etc/keymap` (eine Zeile, `us` oder `de`).
  Ohne die Datei ist die Belegung `us`.
- `keymap_current() -> str` liefert `us` oder `de`.
- `keymap_set(name: @u8, len: u64) -> bool` schaltet die Belegung um und
  schreibt `/etc/keymap` (Eigentümer 0, Bits `64`). Es liefert false bei
  einem unbekannten Namen oder einem fehlgeschlagenen Schreiben. Das
  Admin-Recht prüft der Aufrufer.
- `keymap_feed(code: u8, out: @u8, cap: u64) -> u64` füttert ein Byte und
  schreibt die entstehenden Bytes (höchstens 4).
- Ein Dekoder für Mauspakete: `mouse_feed(b: u8, out: @MouseEvent) -> bool`,
  Pakete zu drei Bytes. Er synchronisiert sich auf Bit 3 des ersten Bytes
  und verwirft Pakete mit Überlauf-Bits. Er liefert `dx` und `dy` als `i64`
  in Bildschirmrichtung (nach unten ist positiv) und die Tasten (Bit 0
  links, Bit 1 rechts, Bit 2 Mitte, wie das Desktop-Protokoll sie benutzt).
- Test `kernel/tests/keymap_test.tmxl`: beide Belegungen, Shift,
  Feststelltaste, AltGr, Strg, die `E0`-Tasten und Break-Codes, dazu der
  Maus-Dekoder (Vorzeichen, Wiedergewinnen der Synchronisation, Überlauf).

### `kernel/console.tmxl` – die lokale Konsole

- Zustände: `off` (kein Controller), `locked`, `in` (als Nutzer angemeldet).
- `console_init() in boot` nach `ps2_init` und `desktop_init`.
- `console_poll() in thread` holt die Ringe, dekodiert sie und handelt:
  - **locked**: Die Tasten steuern eine Anmeldezeile im Statusleistenfeld
    des Desktops (`desktop_status_field`, Agent B). `login: ` mit Echo für
    den Namen, `password: ` ohne Echo, Enter bestätigt, Backspace
    korrigiert, Esc bricht ab. Das Passwort wird mit
    `users_check_password` geprüft. Ein unbekannter Name kostet dieselbe
    PBKDF2-Zeit wie ein falsches Passwort und scheitert mit derselben
    Meldung, `login incorrect`, die zwei Sekunden stehen bleibt, bevor die
    Zeile zurückgesetzt wird; die Schleife blockiert dabei nicht. Bei Erfolg
    tritt die Konsole mit `desktop_join(uid)` der Desktop-Sitzung bei
    (Agent B). `BUSY` antwortet `desktop in use`, `OK` setzt die Konsole auf
    `in` und leert das Feld. Mauspakete werden dekodiert, aber ignoriert,
    solange gesperrt ist: Der Zeiger bewegt sich nicht.
  - **in**: Tasten gehen an `desktop_key`, Mauspakete an
    `desktop_mouse_move` (Agent B).
  - Die serielle Konsole meldet `console: local login <name>`,
    `console: local login failed` und `console: local logout`.
- `console_session_ended() in thread`: Der Desktop ruft es über einen Hook
  auf, wenn die Sitzung endet. Die Konsole geht zurück auf `locked`, ohne
  `desktop_leave` aufzurufen.
- Solange gesperrt und das Feld untätig ist, zeigt das Feld `press Enter to
  log in`.
- Test `kernel/tests/console_test.tmxl`: der Zustandsautomat der
  Anmeldezeile mit einer Attrappe für die Passwortprüfung und für den
  Beitritt, gefüttert über die Prozedur, die `console_poll` für jedes
  dekodierte Byte benutzt.

## Fenster und Desktop-Sitzung (Agent B: `kernel/desktop.tmxl`, `kernel/net/remote.tmxl`, `clients/`)

### Verschieben und Größe ändern

- Fenstergeometrie:
  - Äußeres Rechteck `x`, `y`, `w = cols * 8 + 4`, `h = rows * 10 + 22`.
    Darin, von oben: ein Rahmen von 1 px, die Titelleiste (12 px), 1 px
    Abstand, das Raster, 1 px Abstand, eine untere Leiste (6 px, in der
    Titelfarbe, mit einem sichtbaren Griff in der Akzentfarbe an ihrem
    rechten Ende) und ein Rahmen von 1 px.
  - Rasterursprung `x + 2`, `y + 14`.
  - Voreinstellung bleibt 80×24 bei `16,32`.
- Drücken der linken Taste:
  - auf der Titelleiste (`y + 1 .. y + 12`, `x + 1 .. x + w - 2`) beginnt
    ein Verschieben;
  - auf der unteren Leiste (`y + h - 7 .. y + h - 2`, derselbe x-Bereich)
    beginnt eine Größenänderung.
  - Loslassen der Taste beendet beides.
- Verschieben: Die neue Ecke ist die Startecke plus der Weg des Zeigers,
  begrenzt, sodass das Fenster ganz auf dem Bildschirm und unterhalb der
  Statusleiste bleibt.
- Größe ändern: Die linke obere Ecke bleibt, `cols` ändert sich um den
  horizontalen Weg geteilt durch 8 und `rows` um den vertikalen Weg geteilt
  durch 10, beide gegen null gerundet. Die Größe bleibt zwischen 20×5 und
  dem, was auf den Bildschirm passt.
- Rasterpuffer für 256×128 Zellen. Ändert sich das Raster, bleibt der Text
  links oben verankert, und Zeilen werden abgeschnitten, nicht neu
  umbrochen. Schrumpfen die Zeilen, fallen die obersten weg, sodass die
  Cursorzeile höchstens die letzte sichtbare Zeile bleibt. Der Cursor wird
  begrenzt.
- Neuzeichnen: Die Fläche, die das Fenster verlässt, wird zum Hintergrund,
  dann wird das Fenster gezeichnet. Ein Ziehen zeichnet höchstens 25-mal
  pro Sekunde neu, und die endgültige Geometrie wird immer gezeichnet.
- Am Ende eines Verschiebens oder einer Größenänderung meldet die serielle
  Konsole `desktop: window at X,Y size CxR`.
- Die Geometrie bleibt bis zum nächsten Boot, über Anmeldungen hinweg.
- Zeiger:
  - `desktop_mouse(x, y, buttons)` bleibt der absolute Eingang (Browser,
    nativer Viewer).
  - Neu `desktop_mouse_move(dx: i64, dy: i64, buttons: u8) in thread`
    addiert den Weg ohne Beschleunigung, auf den Bildschirm begrenzt.
  - Beide füttern dieselbe Logik für Drücken und Loslassen.
- Test: `kernel/tests/desktop_test.tmxl` erweitern um Verschieben, die
  Begrenzungen, Größenänderung mit erhaltenem Text, den wiederhergestellten
  Hintergrund und beide Eingänge.

### Sitzung, geteilt von entfernten Betrachtern und der lokalen Konsole

- Der Desktop besitzt die Sitzung statt `remote.tmxl`:
  - `desktop_join(uid: u32) -> u64` liefert `DESKTOP_JOIN_OK` oder
    `DESKTOP_JOIN_BUSY`. Der erste Beitritt besitzt die Sitzung und startet
    sie (das heutige `desktop_login`); spätere müssen der Besitzer oder ein
    Admin sein.
  - `desktop_leave() in thread` wird je erfolgreichem Beitritt einmal
    aufgerufen. Das letzte Verlassen beendet die Sitzung (das heutige
    `desktop_logout`).
  - `desktop_session_user() -> u32`.
  - `desktop_end_session() in thread` beendet sie sofort für alle: Es setzt
    den Zähler zurück, meldet die Shell ab, leert das Terminal und ruft die
    Hooks `desktop_ended_remote` und `desktop_ended_console` auf (statische
    Prozedurzeiger, die `remote_init` und `console_init` setzen).
- Die Hooks:
  - `remote_session_ended() in thread` schließt jeden angemeldeten
    Betrachter, ohne `desktop_leave` aufzurufen.
  - `console_session_ended` gehört Agent A.
- `remote.tmxl` benutzt `desktop_join` und `desktop_leave` statt
  `remote_owner`. Die LOGIN_FAIL-Gründe bleiben.
- `logout` (Agent C setzt ein Flag an der Shell): Beendet sich die
  Desktop-Shell und ist `shell_logout_requested(&desktop_shell)` wahr, ruft
  der Desktop `desktop_end_session()` auf. Ein einfaches `exit` startet die
  Shell wie heute neu.
- Statusleistenfeld: `desktop_status_field(text: @u8, len: u64) in any`
  zeichnet bis zu 40 Zeichen ab der Spalte nach dem Versionstext und leert
  den Rest des Feldes. `desktop_status_field_cols()` liefert seine Breite.
  Die Betriebszeit und die IP bleiben, wo sie sind; bei kleineren Breiten
  schrumpft das Feld.
- Schließt der Server einen Betrachter nach `logout`, zeigt der
  Browser-Client sein Anmeldeformular wieder, und der native Viewer ebenso.
  Prüfen, was sie heute tun, und nur ändern, was nötig ist.
  - Ergebnis: Bevor er sie schließt, sendet der Server jedem angemeldeten
    Betrachter LOGIN_FAIL mit dem neuen Grund 3 (`REMOTE_LOGIN_ENDED`).
  - Der Browser vergisst dann den Hash und zeigt sein Formular mit `logout
    ended the session`.
  - Der native Viewer zeigt `(logged out)` und hält an.
- Test: die Regeln für Beitreten und Verlassen, `desktop_end_session`, das
  beide Hooks aufruft, und `logout` gegen `exit`, in `desktop_test.tmxl` mit
  Attrappen für die Hooks.

## Reboot, Shell-Befehle, Container und Skripte (Agent C)

- `kernel/power.tmxl` (der Reset seit M85c in `kernel/arch/x86/reset.tmxl`):
  - `power_request_reboot(ticks: u64) in any` plant einen Neustart, der so
    viele Timer-Ticks später erfolgt.
  - `power_poll() in thread` (Hauptschleife) tut bis dahin nichts, führt
    dann `fs_sync()` aus, meldet `kernel: rebooting` und ruft
    `power_reset()` auf.
  - `power_reset() in any` (seit M85c `arch_reset`) sperrt Interrupts und versucht der Reihe nach:
    1. das Reset-Steuerregister (Port 0xCF9: 0x02, dann 0x06);
    2. den 8042-Impuls (auf einen leeren Eingabepuffer warten, 0xFE an Port
       0x64 schreiben);
    3. einen Triple Fault (eine leere IDT und `int3`).
  - Der Test ersetzt den Reset durch einen Hook, prüft also das Timing ohne
    Reset.
  - QEMU läuft mit `-no-reboot`: Ein Reset beendet QEMU, der Container
    endet, und Docker startet ihn neu (`restart: unless-stopped`).
- Shell (`kernel/shell.tmxl`):
  - `reboot` (Admins): gibt `rebooting` aus, meldet `kernel: reboot
    requested by <name>` und ruft `power_request_reboot(50)` auf. Die halbe
    Sekunde lässt die Antwort SSH und den Desktop erreichen.
  - `keymap` gibt die Belegung aus; `keymap <us|de>` (Admins) ruft
    `keymap_set` auf.
  - `logout`: wie `exit`, dazu `Shell.logout : bool`, das
    `shell_logout_requested(s) -> bool` liest und `shell_reset` löscht.
    Über SSH beendet es die Sitzung genau wie `exit`.
  - Hilfezeilen für alle drei.
  - `kernel/tests/shell_test.tmxl` erweitern: die Admin-Prüfungen, das
    `logout`-Flag, die Ausgabe von `keymap` und die Ablehnung.
- Container:
  - `docker/run-qemu.sh` startet das VNC-Display von QEMU immer auf `:10`
    (Port 5910 im Container) und ersetzt damit den ungenutzten Schalter
    `TAMXOS_DEBUG_VNC`, dazu einen QMP-Socket auf
    `tcp:127.0.0.1:4444,server=on,wait=off` im Container für die Tests.
  - `docker/compose.yml` veröffentlicht das Display nur auf dem Loopback des
    Servers: `127.0.0.1:${TAMXOS_SCREEN_PORT:-5910}:5910`;
    `docker/instance-next.env` setzt `TAMXOS_SCREEN_PORT=5911`.
  - `TAMXOS_DEBUG_VNC` aus der Compose-Datei entfernen.
  - Den Bildschirm ansehen: `ssh -L 5911:127.0.0.1:5911 <server>`, dann ein
    VNC-Viewer auf `localhost:5911`.
- Skripte (jedes nimmt `-Instance next`, wie die anderen; nichts gegen den
  Server laufen lassen, das macht der Lead):
  - `scripts/reboot-test.ps1`:
    1. Als `tam` antwortet `ssh … reboot` mit `rebooting`.
    2. Der Neustartzähler des Containers steigt, und `docker logs --since`
       zeigt innerhalb von 90 s wieder `booted`.
    3. SSH antwortet wieder, mit einer Betriebszeit unter 60 s.
  - `scripts/console-test.ps1` steuert die PS/2-Geräte über QMP
    (`docker exec -i <container> bash -s`, `/dev/tcp` der Bash zu
    127.0.0.1:4444, `qmp_capabilities`, `send-key` mit Qcodes,
    `input-send-event` mit `rel`- und `btn`-Ereignissen):
    1. `ps2: keyboard ok, mouse ok` im Boot-Log prüfen.
    2. Die Belegung merken und als `tam` `us` setzen.
    3. Einen Wegwerf-Nutzer mit einem lokal berechneten PBKDF2-Hash und
       einem Passwort aus `a-z0-9` anlegen, wie es `scripts/users-test.ps1`
       tut.
    4. Ein falsches Passwort ergibt `console: local login failed`.
    5. Das richtige ergibt `console: local login <name>`.
    6. `mkdir consoletest` tippen und es über SSH im Home des Nutzers
       prüfen.
    7. Den Zeiger mit großen negativen Bewegungen auf 0,0 bringen, dann auf
       die Titelleiste, um +40,+30 ziehen und `desktop: window at 56,62 size
       80x24` erwarten.
    8. Die untere Leiste um -80,-50 ziehen und `size 70x19` erwarten.
    9. 16,32 und 80×24 wiederherstellen.
    10. `logout` tippen und `console: local logout` erwarten.
    11. Den Nutzer entfernen und die Belegung wiederherstellen.
  - `scripts/desktop-test.ps1` bekommt dasselbe Verschieben und Ändern der
    Größe über die MOUSE-Nachrichten des Browser-Protokolls nach der
    Anmeldung, mit der Log-Zeile als Beleg und der am Ende
    wiederhergestellten Geometrie.

## Lead

- Verdrahtet `kernel/main.tmxl`:
  - `keymap_load()` nach `users_init()`;
  - `ps2_init()` und `console_init()` nach `desktop_init()`;
  - `console_poll()` und `power_poll()` in der Schleife.
- Setzt auf `tamxos-next` ein und lässt dort die ganze Suite laufen.
  Schreibt dann ADR 0025, den Roadmap-Eintrag (PS/2 verlässt M18), die
  Handbuchseiten (das Fenster, die lokale Anmeldung, `reboot`, `keymap`,
  `logout`, der Bildschirm über einen SSH-Tunnel), `CONTRIBUTING.md` und die
  deutschen Seiten. Aktualisiert `tamxos` erst nach dem Merge.
