# M79 – Die Rohmaus (0.73.0)

Weg und Tasten der Maus für ein Programmfenster, das die Maus nimmt:
Die Entscheidung ist ADR 0110; diese Seite beschreibt, wie es gebaut
ist.

## Der Kernel

- **Der Dienst.** `PROC_SYS_MOUSE_RAW` 60 (`SYS_MOUSE_RAW` und
  `sys_mouse_raw(on) -> bool` in `lib/sys.tmxl`, `EV_MOUSERAW` 13)
  braucht ein Fenster (`PROC_E_STATE` ohne) und ruft den Hook
  `proc_win_mouse_raw`, den `desktop_init` auf `desk_prog_mouse_raw`
  setzt (`kernel/deskcore.tmxl`, in `enter desk`), der
  `desktop_program_mouse_raw(i, on)` aufruft: Es setzt das angehängte
  `Window.mouse_raw`, das `desktop_program_open` löscht.
- **Wer die Maus hat.** `desk_capture_top` (`kernel/desktop.tmxl`) ist
  das oberste Fenster, wenn es ein Programmfenster mit `mouse_raw` ist,
  sonst `DESK_NONE`; `desktop_captured` sagt, ob es eines gibt. Sonst
  wird nichts gespeichert: Ein Wechsel des obersten Fensters ändert die
  Antwort sofort.
- **Der Zeiger.** `desk_capture_sync` vergleicht die Antwort mit
  `desk_captured_was` und versteckt den Zeiger, wenn ein Programm die
  Maus nahm, oder zeigt ihn, wenn keines sie hat; `desktop_pointer_show`
  zeichnet nichts, solange `desk_captured_was` gesetzt ist, damit
  Neuzeichnen ihn versteckt lässt. Die beiden Mauseingänge und
  `desktop_tick` rufen es auf.
- **Der Weg.** `desktop_mouse_move(dx, dy, buttons)`, der Eingang der
  Mäuse, und `desktop_mouse(x, y, buttons)`, der Eingang der Viewer und
  Tablets, rufen `desk_capture_send(i, dx, dy, buttons)`, solange ein
  Programm die Maus hat; es reiht `PROC_EV_MOUSERAW` mit dem Weg als
  Zweierkomplement-Wörter und den Tasten ein, nichts, wenn sich keines
  änderte, und hält `desktop_buttons` aktuell, damit der Desktop danach
  keinen veralteten Druck sieht. `desktop_mouse` hält immer die letzte
  absolute Stellung in `desk_abs_x`, `desk_abs_y` (`desk_abs_ok`) und
  nimmt den Weg von dort.
- **Die Viewer.** `REMOTE_MSG_MOUSE_REL` 0x1D
  (`kernel/net/remote.tmxl`) trägt dx und dy als i16 in Big Endian und
  die Tasten; die Nachricht eines angemeldeten Viewers mit 6 Bytes geht
  an `desk_remote_mouse_rel` (`in thread`, `desktop_mouse_move`) und
  zählt in `remote_mouse_rels`. `remote_serve` liest `desktop_captured`
  im selben `enter desk` wie `fb_geom` und schickt, wenn es vom
  angehängten `RemoteViewer.capture` abweicht (falsch beim Anmelden),
  `REMOTE_MSG_CAPTURE` 0x1E mit 1 oder 0 und zählt es in
  `remote_captures_sent`.

## Die Viewer

- **Die Seite.** `clients/web/index.html` hält `captureWanted` aus
  `MSG_CAPTURE`, verlangt bei einem Druck, solange es gesetzt ist,
  `canvas.requestPointerLock()` und gibt die Sperre frei, wenn es
  gelöscht wird. Solange die Leinwand die Sperre hält, addiert
  `mousemove` `movementX`/`movementY` umgerechnet in Desktop-Pixel zu
  `relX`/`relY`, und `sendRel` schickt den ganzen Teil höchstens 60-mal
  in der Sekunde, bei einem Tastenwechsel sofort, und behält den Rest.
- **Der native Viewer.** `clients/native` liest `Capture(bool)` und
  schickt `WM_APP_CAPTURE`; `App::clip` versteckt den Cursor, sperrt ihn
  in den Fensterinhalt (`ClipCursor`) und setzt ihn in die Mitte
  (`SetCursorPos` über `ClientToScreen`); `on_locked_move` schickt den
  Weg von der Mitte, umgerechnet in Desktop-Pixel, mit seinem Rest in
  `rel_rest` und setzt den Cursor zurück; eine Taste schickt
  `mouse_rel(0, 0, buttons)`. `WM_KILLFOCUS` gibt den Cursor frei,
  `WM_SETFOCUS` nimmt ihn wieder, solange der Fang gewünscht ist,
  `WM_MOVE` und `WM_SIZE` sperren neu.

## Benutzung

Ein Programm ruft nach `sys_window` `sys_mouse_raw(true)` auf und liest
`EV_MOUSERAW` mit `ev.a as i64` und `ev.b as i64`;
`programs/mouse.tmxl` bewegt ein Kreuz um den Weg, schreibt bei jedem
Tastenwechsel `mouse: <x> <y> buttons <b>` ins Log und `mouse: total
…`, wenn Esc losgelassen wird.

## Tests

- Host: `desktop_test` 68 (der Weg geht erst ans Programm, nachdem es
  fragte, von den Mäusen und aus Stellungen, Tasten allein zählen, der
  Zeiger bleibt versteckt und an seinem Platz, Alt+Tab gibt ihn zurück
  und nimmt ihn wieder, Loslassen zeigt ihn), `remote_test` 4d (ein
  relativer Weg zählt nach der Anmeldung, ein zu kurzer nicht,
  `CAPTURE` 1 einmal, wenn ein Programm die Maus nimmt, und 0, wenn es
  sie freigibt; seine Hilfen `desk_test_capture` und `desk_test_close`
  in `kernel/tests/desk_outside.tmxl` markieren den Desktop um das
  Fenster herum als bereit und danach wieder als nicht bereit), der Test
  `relative_travel_and_capture` des nativen Viewers.
- Live: `apps-test` Abschnitt 9 startet `mouse.tmxl`, bewegt die
  PS/2-Maus über QMP um 60, 20, klickt, bewegt um -10, 5 und drückt Esc
  und findet `mouse: 60 20 buttons 1`, `mouse: 60 20 buttons 0` und
  `mouse: total 50 25 buttons 0`.
