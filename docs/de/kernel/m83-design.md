# M83 – Finger für Programme (1.4.0)

Ein Programm kann die Finger des Web-Desktops nehmen, jeden Finger für
sich, sodass ein Spiel auf einem Handy einen Daumen-Joystick und Knöpfe
haben kann. Die Entscheidung ist ADR 0117; das Benutzerhandbuch ist
[programs.md](../guide/programs.md). Vorbild ist die rohe Maus von M79
([m79-design.md](m79-design.md)).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/desktop.tmxl` | `touch_raw` des Fensters (angehängt), `desktop_program_touch_raw`, `desk_touch_top`, `desktop_touch_wanted`, `desktop_touch`; `desk_hit` und `desk_program_pointer` für Vollbild-Fenster |
| `kernel/deskcore.tmxl` | `desk_prog_touch_raw`, `desk_remote_touch` in die Domain `desk` |
| `kernel/proc.tmxl` | `PROC_SYS_TOUCH_RAW` 63, `PROC_EV_TOUCH` 14 |
| `kernel/net/remote.tmxl` | `REMOTE_MSG_TOUCH` 0x1F herein, `REMOTE_MSG_TOUCH_WANTED` 0x20 hinaus, `touch` des Viewers (angehängt), `remote_touches`, `remote_touch_sent` |
| `lib/sys.tmxl` | `sys_touch_raw`, `EV_TOUCH`, `TOUCH_DOWN`, `TOUCH_MOVE`, `TOUCH_UP` |
| `clients/web/index.html` | `touchRaw`, `touchSlot`, `sendTouch`, `touchWanted` |
| `programs/fingers.tmxl` | ein Fenster, das Finger nimmt, sie zeichnet und Druck und Loslassen ins Log schreibt |

## Der Weg eines Fingers

- **Die Seite**: Solange `touchWanted` gilt (gesetzt durch
  `TOUCH_WANTED`), rufen die Touch-Handler zuerst `touchRaw` auf und
  kehren zurück: `preventDefault` hält den Browser davon ab, aus der
  Berührung Mausereignisse zu machen, jede geänderte Berührung bekommt
  eine Nummer 0 bis 9 (`touchSlot`, behalten, solange der Finger liegt),
  und `TOUCH` geht mit der Phase und dem Ort in den Pixeln des Desktops
  hinaus, wie `sendMouseAt` ihn rechnet. Bewegungen eines Fingers gehen
  höchstens 60-mal in der Sekunde; Drücken und Loslassen gehen immer.
  Die Leinwand behält `touch-action: none` (die Klasse `drag`), solange
  Finger gewünscht sind.
- **Der Server**: `remote_handle_message` nimmt `TOUCH` mit 7 Bytes von
  einem angemeldeten Viewer, zählt es und ruft `desk_remote_touch` auf.
- **Der Desktop**: `desktop_touch` schickt `EV_TOUCH` an das Programm des
  vorderen Fensters, wenn es um Finger gebeten hat (`desk_touch_top`),
  mit dem Ort relativ zu `desk_body_rect`, sodass ein Vollbild-Fenster
  ab seinem Bild in der Mitte zählt; andere Finger fallen weg.
- **Den Viewern gesagt**: `remote_serve` fragt bei jedem Durchgang
  `desktop_touch_wanted` neben `desktop_captured` und schickt
  `TOUCH_WANTED` 1 oder 0, wenn es sich geändert hat; `v.touch` behält es
  nur, wenn die Nachricht Platz fand. Ein Wechsel des Fokus braucht
  nichts weiter.

## Vollbild

- `desk_hit` antwortet für jeden Punkt eines Vollbild-Fensters
  `DESK_HIT_BODY`, sodass ein Druck ganz oben es nicht mehr verschiebt
  oder schließt, und `desk_program_pointer` zählt ab `desk_body_rect`
  statt ab Rahmen und Titelleiste.

## Tests

- `remote_test` 4e: `TOUCH` von einem angemeldeten Viewer zählt, ein zu
  kurzes nicht; `TOUCH_WANTED` 1 einmal, wenn ein Fenster Finger nimmt,
  0, wenn es sie lässt.
- `desktop_test` 83: Im Vollbild trifft ein Druck ganz oben den Inhalt,
  ein Zeiger-Ereignis und die Finger zählen ab dem Bild; kein `EV_TOUCH`,
  bevor das Fenster darum bat, `EV_TOUCH` mit Nummer und Phase danach,
  keines an ein Fenster unter einem anderen.
- `desktop-test`: `programs/fingers.tmxl`, aus dem Shell-Fenster des
  Viewers gestartet, lässt den Server `TOUCH_WANTED` 1 schicken, drei
  `TOUCH`-Nachrichten erreichen es als Drücken, Bewegen und Loslassen,
  und sein Ende schickt `TOUCH_WANTED` 0; dazu Stufe 1 und die
  Desktop-Gruppe auf `tamxos-next`.

## Später: die Tastenleiste für Programme (1.4.2)

Die Leiste unter dem Bild des Web-Desktops schickte nur Tastenbytes,
und ein Fenster mit Rohtasten bekommt keine, so dass TamX Invaders auf
einem Handy F11 für das Vollbild nicht erreichte. Jede Taste der Leiste
schickt nun vor ihren Bytes `KEYCODE` für Drücken und Loslassen, wie
eine Tastatur (`sendScancode` mit den Namen aus `SCANCODES`,
Umschalt+Einfg innerhalb eines Umschalt), und der Desktop gibt einem
Fenster das eine oder das andere. F11 kommt zu den F-Tasten hinter
`Fn`; F12 bleibt draußen, denn es bleibt beim Desktop (das Boot-Log an
der eigenen Tastatur).

Test: von Hand in der Handy-Emulation von Edge auf `tamxos-next`, F11
der Leiste legt TamX Invaders über den ganzen Bildschirm; Stufe 1 mit
`desktop-test` und `tls-test`.
