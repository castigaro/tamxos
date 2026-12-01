# M46 – Feinschliff vor den Grenzen

ADR 0061 legt die Form fest; diese Seite hält die Einzelheiten. Version 0.22.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/proc.tmxl` | `PROC_SYS_RESIZABLE` (37), `PROC_SYS_RESIZE` (38), `PROC_EV_RESIZE` (10), `Process.win_pixels`, die Hooks `proc_win_resizable` und `proc_win_resize` |
| `lib/sys.tmxl` | `SYS_RESIZABLE`, `SYS_RESIZE`, `EV_RESIZE`, `sys_resizable`, `sys_resize` |
| `kernel/desktop.tmxl` | `Window.max_pw`, `max_ph`, `goal_x`, `goal_y`; `desk_program_maximize`, `desktop_program_resizable`, `desktop_program_resize`; der Login-Knopf und `desktop_login_click`; `desk_focus`, `desk_key_desktop`, `desk_key_final`, `desk_focus_set`, `desk_icon_open`; der Hostname neben der Adresse |
| `kernel/dialog.tmxl` | `dialog_row_at`: die Zeile unter dem Punkt, Felder eingeschlossen |
| `kernel/console.tmxl` | Tab zwischen Name und Passwort, `console_login_click` |
| `kernel/net/config.tmxl` | `host_name`, `host_name_valid`, `host_name_take`, `host_name_bytes`, `host_name_size` |
| `kernel/hostname.tmxl` | `/etc/hostname`: `hostname_read`, `hostname_load`, `hostname_set` |
| `kernel/net/dhcp.tmxl` | Option 12 aus dem Hostnamen |
| `kernel/shell.tmxl` | die Eingabeaufforderung aus dem Hostnamen; `hostname`, `edit`, `view` |
| `kernel/usb/usb.tmxl` | `UsbFunc.rest_until`, `rest`, `rests`; `usb_failed_transfer` lässt eine Eingabeschnittstelle ruhen |
| `programs/files/` | `fm_layout`, `fm_resize`, `fm_pane_place`, `fm_redraw` |
| `programs/edit/` | `edit_size`, `edit_resize`, `ep_place` |

## Ein Programmfenster in der Größe ändern

```
Programm                    Kernel und Desktop
sys_window(760 x 500)   ->  Fenster, Pixel für 760 x 500 geprüft
sys_resizable(1024, 768) -> Pixel für 1024 x 768 geprüft, max_pw/max_ph, Maximieren-Knopf
                        <-  Klick auf Maximieren: EV_RESIZE a = Breite, b = Höhe
anordnen, Zeilen von a zeichnen
sys_resize(a, b)        ->  pw, ph = a, b; das Fenster bei goal_x, goal_y; Schaden neu gezeichnet
```

Maximieren bittet um den Bildschirm unter der Leiste, `fb_width - 2` mal
`fb_height - DESKTOP_STATUS_H - DESKTOP_TITLE_H - 2`, auf `max_pw` und
`max_ph` gekürzt, mit dem Ziel 0, `DESKTOP_STATUS_H`; es merkt sich alten
Ort und alte Größe in `norm_x`, `norm_y`, `norm_cols`, `norm_rows`. Der
zweite Klick bittet um diese zurück. `desktop_program_resize` lehnt eine
Größe jenseits der Pixel oder des Bildschirms ab; eine Größe, die den
Bildschirm verließe, schiebt das Fenster hinein.

Files ordnet sich nach seiner Größe an: die Fenster `(w − 12) / 2` breit
und `h − 66` hoch, die Tastenleiste bei `h − 46`, der Status bei
`h − 28`, die Hinweise bei `h − 14`; `fm_pane_place` verschiebt ein
Fenster und seine Liste, ohne das Verzeichnis neu zu lesen. Edit behält
den Bereich der Ansichten mit 148 Pixeln unten und die Statuszeile
darunter und gibt dem Text den Rest; `ep_place` verschiebt
Problemliste und Konsole, die Terminal-Ansicht zeichnet in die neue
Breite.

## Der Login und die Tasten des Desktops

| Taste am Login | Tut |
| --- | --- |
| Tab | vom Namen zum Passwort, sobald ein Name getippt ist, vom Passwort zurück zum Namen; an einem ruhenden Login beginnt sie ihn wie Enter |
| Enter | vom Namen zum Passwort, vom Passwort die Anmeldung |
| Klick auf Name oder Passwort | wechselt dorthin |
| Klick auf `log in` | wie Enter |

| Taste auf dem leeren Desktop | Tut |
| --- | --- |
| Tab, Umschalt+Tab | Ausschaltknopf, Symbole 0 bis 5, wieder Ausschaltknopf; rückwärts |
| Links, Hoch, Rechts, Runter | das Symbol davor oder danach; von nichts oder dem Ausschaltknopf zum ersten Symbol |
| Enter, Leertaste | öffnet das Ausschaltmenü oder das Programm des Symbols; Enter ohne Auswahl öffnet ein Shell-Fenster |
| Esc | keine Auswahl, nach `DESK_KEY_HOLD_TICKS` ohne folgendes Byte |

Ein ausgewähltes Symbol hat den orangen Rand eines angeklickten, der
Ausschaltknopf erscheint invertiert. Ein Klick irgendwohin lässt zuerst
los.

0.22.1 behebt drei Dinge, die der Nutzer am Lenovo fand: `console_mice`
gibt die Maus auch am Login des Startbildschirms an den Desktop (nicht,
solange eine entfernte Sitzung zu sehen ist), was der Host-Test
übersehen hatte, weil er `desktop_mouse` direkt rief; `desk_dialog_act`
zeichnet einen Dialog nach einer Taste neu, die nur seine Auswahl
verschob, sodass Tab und die Pfeile im Ausschaltmenü sichtbar sind; und
der Knopf des Logins ist so breit wie seine Beschriftung und steht unter
den Feldern (`Dialog.narrow`), ohne den Ruhe-Hinweis daneben.

## Die Maus, die aufhört

`usb_failed_transfer` zählt Fehler in Folge. Bis `USB_RETRIES` (3) sendet
es sofort neu. Danach ruht eine Tastatur-, Maus-, Tablet- oder
Hub-Schnittstelle: `rest_until` liegt `USB_REST_FIRST` (100 Ticks, eine
Sekunde) in der Zukunft, mit jeder weiteren Pause verdoppelt bis
`USB_REST_MAX` (800 Ticks); `usb_poll` sendet neu, sobald die Pause
vorbei ist. Die erste Pause schreibt `usb: <Art> … resting after
errors` ins Log, der erste Bericht danach `running again`; `usb` zeigt
dazu `<Art> rested N` und, während sie ruht, `resting`. Eine
Speicher-Schnittstelle hört weiterhin auf.

## Der Hostname

`host_name_valid` nimmt 1 bis 63 Buchstaben, Ziffern und Bindestriche,
nicht mit einem Bindestrich am Anfang oder Ende. `hostname_read` nimmt
`/etc/hostname` bis zum ersten Leerraum; `hostname_load` läuft in `kmain`
und in `kernel_after_unlock` neben `keymap_load` und schreibt `hostname:
<Name>` ins Log. `hostname <Name>` schreibt die Datei als System mit den
Bits 64 und übernimmt den Namen sofort; die Statusleiste zeichnet neu,
wenn sich `host_name_changes` bewegt, DHCP sendet ihn mit der nächsten
Anfrage.

## Tests

- `desktop_test` 50 bis 52: die Knopfzeile des Logins und die Klicks auf
  die Felder und den Knopf; 59: die Tasten des Desktops; 60: ein
  größenveränderliches Programmfenster über Maximieren, eine abgelehnte
  Größe, die Antwort und zurück.
- `console_test` 48: Tab zwischen Name und Passwort bei unveränderter
  Belegung, `console_login_click`.
- `shell_test` 6: 76 Hilfezeilen; 225: `hostname`.
- `usb_test` 44 bis 47: ein Tablet ruht nach vier Fehlern, wird nach der
  Pause erneut versucht und läuft wieder; 100: eine Maus-Schnittstelle
  ruht.
- Auf `tamxos-next`: die ganze Testreihe.

## Hinweise aus späteren Runden

- Regel: Programme zeichnen nur bei Ereignissen neu, die etwas ändern,
  nie bei einem bloßen `EV_MOVE`. Files und Edit halten Pixel für
  1024 × 768.
- Der Fokus des Desktops ist `desk_focus` (`DESK_FOCUS_POWER` oder ein
  Icon); ein einzelnes Esc wird über `desk_key_timeout` von einer
  Sequenz unterschieden.
- Der Hostname (Vorgabe `tamxos`) beginnt den Prompt, daher brauchen
  Skripte, die auf `^tamxos:` prüfen, den vorgegebenen Namen.
- Host-Code darf `serial_*` nicht aufrufen, da Port-I/O auf dem Host
  abstürzt: `hostname_read` ist der testbare Teil von `hostname_load`.
- Seit M66 prüft `desktop_program_resize` die Fläche `pw * ph` gegen
  `max_pw * max_ph`, nicht jede Seite (siehe den M66-Entwurf).
