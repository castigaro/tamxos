# M77 – Rohtasten (0.71.0)

Jede Taste mit Drücken und Loslassen für ein Programmfenster, das danach
fragt: Die Entscheidung ist ADR 0108; diese Seite beschreibt, wie es
gebaut ist.

## Der Kernel

- **Der Code einer Taste.** `keymap_feed` (`kernel/keymap.tmxl`) hält
  das Byte, das es bekam, in `keymap_raw` (`in desk`), mit 0x100, wenn
  ein E0-Präfix davor kam, und dem Loslass-Bit 0x80, wie die Tastatur
  es schickte; Präfixe und die Bytes nach E1 lassen es 0.
  `keymap_last_raw` liest es. USB-Tastaturen kommen an dieselbe Stelle,
  denn `kernel/usb/hid.tmxl` macht aus ihren Berichten Scancodes von
  Satz 1.
- **Die Übergabe.** `console_scan` (`kernel/console.tmxl`) prüft zuerst
  F12, Strg+Alt+Entf, die Akkorde Alt+Tab, Alt+F4 und Strg+Alt+F9 und
  die Überlagerung, die damit beim Kernel bleiben; dann ruft es,
  solange die Konsole angemeldet ist (`CONSOLE_IN`),
  `desktop_key_raw(raw & 0x17F, raw & 0x80 == 0)` auf, bevor es die
  Bytes wie bisher weitergibt.
- **Das Fenster, das fragte.** `Window.raw_keys` (angehängt, gelöscht in
  `desktop_program_open`) setzt `desktop_program_keys_raw(i, on)`.
  `desktop_key_raw` (`kernel/desktop.tmxl`) schickt `PROC_EV_KEYCODE` 12
  mit dem Code in `a` und 1 für Drücken oder 0 für Loslassen in `b` an
  das oberste Fenster, nur wenn es ein Programmfenster mit `raw_keys`
  ist. `desk_program_byte` gibt einem solchen Fenster keine
  `PROC_EV_KEY`-Bytes, weder aus einem einzelnen Byte noch aus einer
  gehaltenen Escape-Folge, damit seine 32 Ereignisse 16 Tastendrücke
  mit ihrem Loslassen fassen.
- **Der Dienst.** `PROC_SYS_KEYS_RAW` 59 (`SYS_KEYS_RAW` und
  `sys_keys_raw(on) -> bool` in `lib/sys.tmxl`, `EV_KEYCODE` 12)
  braucht ein Fenster (`PROC_E_STATE` ohne) und ruft den Hook
  `proc_win_keys_raw`, den `desktop_init` auf `desk_prog_keys_raw`
  setzt (`kernel/deskcore.tmxl`, in `enter desk`). Verliert das Fenster
  den Fokus, bekommt das Programm wie bisher `EV_FOCUS` 0 und lässt
  seine gehaltenen Tasten selbst los.
- **Die Viewer.** `REMOTE_MSG_KEYCODE` 0x1C (`kernel/net/remote.tmxl`)
  trägt den Code als u16 in Big Endian und ein Byte 1 oder 0; die
  Nachricht eines angemeldeten Viewers mit mindestens 4 Bytes geht an
  `desk_remote_keycode` (`in thread`) und zählt in `remote_keycodes`.

## Die Viewer

- **Die Seite.** `clients/web/index.html` bildet `event.code` auf
  Satz 1 ab (`SCANCODES`, E0-Tasten mit 0x100) und schickt
  `MSG_KEYCODE` aus ihren Listenern für `keydown` und `keyup` neben den
  Tastenbytes.
- **Der native Viewer.** `clients/native` schickt
  `protocol::keycode(scan_code(lparam), down)` für `WM_KEYDOWN`,
  `WM_KEYUP`, `WM_SYSKEYDOWN` und `WM_SYSKEYUP`, den Scancode aus den
  Bits 16 bis 23 von `lParam` und 0x100 aus dessen Erweiterungsbit 24.
  Ein nativer Viewer von vor 0.71.0 schickt keine Codes.

## Benutzung

Ein Programm ruft nach `sys_window` `sys_keys_raw(true)` auf und liest
`EV_KEYCODE`; `programs/keys.tmxl` schreibt jeden Code als `keys:
<Code> down|up` ins Log und endet, wenn Esc losgelassen wird. Die Codes
sind Lagen auf einer Tastatur, keine Zeichen.

## Tests

- Host: `keymap_test` 21 (der Code mit und ohne E0 und losgelassen, Präfixe geben
  keinen), `desktop_test` 67 (Codes erst, nachdem das Fenster fragte,
  dann keine Bytes, auch nicht aus einer Escape-Folge), `remote_test` 3
  und 4c (keine Codes vor der Anmeldung, eine zu kurze Nachricht ist
  keiner), der Test `scan_codes_carry_the_extended_bit` des nativen
  Viewers.
- Live: `apps-test` Abschnitt 7 startet `keys.tmxl` als Wegwerf-Nutzer,
  hält über QMPs `input-send-event` A, Strg und den Pfeil nach oben,
  drückt Esc und findet 30, 29, 328 und 1 mit Drücken und Loslassen in
  dieser Reihenfolge und kein Tastenbyte.
- Eine Falle von PowerShell, die dort auffiel: Gibt eine Funktion ein
  Array mit einem Element zurück, wird es entrollt, also wird eine
  QMP-Schrittliste, die mit einer Hilfe für einen Schritt beginnt, zu
  einer einzelnen Zeichenkette, und bash schickt nichts. `Pause` von
  `apps-test` gibt dafür `,@(…)` zurück; `files-test` und `edit-test`
  haben noch die alte Hilfe und beginnen nie eine Liste damit.
