# M53d – Der Desktop und seine Eingabe

ADR 0072 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.33.0. M53d ist die letzte von vier Runden von „der Kernel auf allen
Kernen“: Nach dem Compiler (M53), dem Dateisystem (M53b) und dem Netz
(M53c) werden der Bildschirm, der Desktop, die Konsole und die Eingabe
die Domain `desk`. Der erste Kern behält die Shells, die Prozesse, die
Stromversorgung und die Teile, die noch keine Domain haben.

## Die Domain

```
domain desk after mem, usb, fs      der Bildschirm, die Fenster, die Konsole, die Eingabe
```

| Datei | In `desk` |
| --- | --- |
| `kernel/fb.tmxl` | jede Static; `fb_init`, `fb_info_in` |
| `kernel/draw.tmxl` | das Zeichenziel von `draw_to` |
| `kernel/desktop.tmxl` | die Fenster, der Zeiger, die Leiste, der Startbildschirm, der Login-Dialog, die Warteschlange der `DeskDo`-Aufträge |
| `kernel/console.tmxl` | der Zustandsautomat des Logins, die Tastenkombinationen, die Mäuse |
| `kernel/keymap.tmxl` | die Belegung, die Umschalttasten, der Maus-Decoder |
| `kernel/bootlog.tmxl` | der Text auf dem Bildschirm; das Log selbst bleibt beim ersten Kern |
| `kernel/deskpump.tmxl` | `desk_core_poll`, der Hook, den ein Kern ausführt |

Außerhalb der Domain: `kernel/deskcore.tmxl` (die Seite des ersten
Kerns), `kernel/pterm.tmxl` (Shell-Bereiche von Programmen, die in
`desk` zeichnen), `kernel/net/remote.tmxl` (die Betrachter),
`kernel/unlock.tmxl` (die Passphrase-Abfrage, die in `desk` zeichnet),
`kernel/arch/x86/ps2.tmxl` (die Ringe, jetzt geteilt). `kernel/term.tmxl` und
`kernel/dialog.tmxl` haben keine Statics: Was sie zeichnen, erreicht
`desk`, also werden sie darin aufgerufen.

## Aufträge an den ersten Kern

```
record DeskDo: kind, win, gen, a, b, c
```

| Art | Gestellt von | Der erste Kern |
| --- | --- | --- |
| `DESK_DO_SHELL_OPEN` (win, gen, uid) | einem neuen Shell-Fenster | `shell_new`, der Benutzer, das Verzeichnis, das ein Programm verlangt hat, `shell_start` |
| `DESK_DO_SHELL_KEY` (win, gen, byte) | einer Taste für ein Shell-Fenster | `shell_feed`; bei exit `desk_close_if(win, gen)`, bei logout `desktop_end_session` |
| `DESK_DO_SHELL_CLOSE` (win, gen) | einem geschlossenen Fenster, dem Ende der Sitzung | `shell_reset`, `shell_logout` |
| `DESK_DO_PASTE` (win, gen) | Umschalt+Einfg | die Zwischenablage als getippte Bytes |
| `DESK_DO_EVENT` (pid, kind, a, b, c) | Fokus, Tasten, Zeiger, Rad, Größe, Schließen | `proc_event` |
| `DESK_DO_KILL` (pid) | der Schonfrist beim Schließen, dem Ende der Sitzung | `proc_kill` |
| `DESK_DO_START` (icon, uid) | einem Icon | `proc_start` im Home des Benutzers |
| `DESK_DO_POWER` (what, uid) | dem Power-Menü | die Logzeile, `power_request_reboot`/`off` |
| `DESK_DO_ENDED` | dem Ende der Sitzung | `remote_session_ended` der Betrachter |
| `DESK_DO_ACCESS` (mask) | dem ersten Start | `access_set` |
| `DESK_DO_OVERLAY` (on) | F12 | `desktop_hide`, `bootlog_screen` oder zurück; `console_overlay_failed` ohne Bildschirm |

- Die Warteschlange fasst 256 Aufträge; eine volle verwirft den neuesten
  und zählt ihn (`desk_do_lost`).
- `desktop_poll` nimmt sie einzeln, jeden in einem eigenen `enter
  desk`, da das Ausführen eines Auftrags die Domain wieder betreten kann
  (die Ausgabe einer Shell, ein geschlossenes Fenster).
- Das `gen` eines Fensters zählt seine Öffnungen; der erste Kern merkt
  sich die Generation, für die seine Shell läuft (`desk_shell_gens`),
  und ein Auftrag für eine andere Generation wird verworfen.

## Wer in der Domain arbeitet

```
erster Kern, Hauptschleife: desktop_pump
  einmal pro Sekunde: sock_ip, host_name_changes, clock_local
  enter desk: console_poll, desktop_tick(now, ip, host, local)
  desktop_poll: die Aufträge, Shells, die top zeigen
eine Nachricht eines Betrachters: desk_remote_key/mouse/wheel/join/leave, dann desktop_poll
sys_flush eines Programms
  auf dem ersten Kern: proc_win_flush -> desk_prog_flush (enter desk)
  auf einem Kern: proc_core_flush_service: core_flush (cr3), enter desk, proc_core_flush
eine Taste oder die Maus (Handler auf dem ersten Kern): ps2_kick <- 1, desk_wake_idle weckt einen schlafenden Kern
ein Kern, in core_loop und nach jedem Slice: core_desk_pump
  ps2_kick gesetzt und niemand sonst liest (desk_pumping): enter desk, desk_core_poll
  Aufträge warten: IPI 51 an den ersten Kern
```

- `cores` zählt auf `cpu0` die Flushes, die der erste Kern gezeichnet
  hat (`desk N`), auf jedem anderen Kern die Flushes und die Lesevorgänge
  der Eingabe, die er erledigt hat.
- USB-Tastaturen und -Zeiger werden weiter auf dem ersten Kern abgefragt
  (`input_poll`); ihre Ereignisse warten in der Domain `usb`, bis die
  Konsole sie liest.

## Außerhalb der Domain

- `fb_info(out)` kopiert Größe, Skalierung und Modi in ein `FbInfo` für
  `screen`, die Bootzeilen, `input_init` und die Betrachter.
- Die Betrachter lesen die Generation einer Kachel und kodieren sie in
  der Domain (`remote_encode_tile` ist eine `desk`-Prozedur, die in den
  Puffer des Betrachters schreibt).
- `bootlog_put` spiegelt ein Byte über `enter desk` auf den Bildschirm,
  solange `bootlog_mirroring` gesetzt ist; `bootlog_screen(true)` reicht
  das Log in Stücken von 1 KiB hinüber.
- `keymap_load`, der Shell-Befehl `keymap` und die Passphrase-Abfrage
  betreten die Domain für die Belegung.

## Gemessen auf tamxos-next

| | |
| --- | --- |
| Builds währenddessen, jeder schreibt sein Image | 20 |
| scp-Hin-und-Zurück von 4 MiB währenddessen, alle unverändert | 17 |
| `desktop-test`, `console-test` während Builds und Übertragungen | bestanden |
| `apps-test` während der Übertragungen | bestanden |
| Fenster, die die Kerne gezeichnet, und Eingaben, die sie gelesen haben | 907 |

Bevor die Kerne die Eingabe lasen, wartete die Hauptschleife unter
dieser Last bis zu 0,94 s auf eine Taste, und `console-test` verlor in
zwei von vier Läufen die Zeigerbewegung beim Ziehen eines Fensters.

## Grenzen

- Das Echo eines Shell-Fensters kommt von seiner Shell auf dem ersten
  Kern.
- Ein Build lehnt jedes andere Kompilieren des ersten Kerns ab, also
  starten Programme nur zwischen Builds; `desk-load-test` führt
  `apps-test` nach den Builds aus.
- USB-Eingaben werden auf dem ersten Kern abgefragt.
- Die Passwortprüfung der Konsole hält `desk` und `fs` für ihre 290 ms.

## Tests

- `desktop_test` läuft in `enter desk` und spielt den ersten Kern über
  die Warteschlange (`t_fake`: eine Shell mit Echo, exit und logout,
  Ereignisse, Kills, die Stromversorgung).
- `deskcore_test` treibt echte Shells und ein Programmfenster über die
  Einstiegspunkte: Enter, Tippen, exit, logout, Umschalt+Einfg, ein
  Shell-Fenster im Verzeichnis eines Programms, Fokus- und
  Tastenereignisse, ein Flush, der Kill am Ende der Sitzung.
- `console_test`, `keymap_test` und `fb_gen_test` laufen in `enter
  desk`; `bootlog_test`, `hid_test`, `unlock_test`, `shell_test` und die
  Tests der Betrachter erreichen die Domain über kleine Helfer oder
  `kernel/tests/desk_outside.tmxl`.
- `scripts/desk-load-test.ps1` auf `tamxos-next`: Builds und
  scp-Hin-und-Zurück von 4 MiB laufen, während `desktop-test` und
  `console-test` laufen, die Übertragungen allein, während `apps-test`
  läuft, und `cores` zeigt Arbeit der Domain auf den Kernen.

## Hinweise aus späteren Runden

- Die Shells der Shell-Fenster leben auf dem ersten Kern in
  `desk_shells` neben `desk_shell_gens`; ein `Window` behält sein
  Terminal und seine `gen`.
- Hooks: Die Fenster-Hooks von proc zeigen auf `desk_prog_*`,
  `proc_shell_open` auf `desk_open_shell_at`, dessen Verzeichnis in
  `desk_shell_cwd` auf die Shell wartet; die PS/2-Handler setzen
  `ps2_kick` (seit M85c über `arch_input_kicked` gelesen) und rufen `ps2_irq_wake` (seit M85c über `arch_input_wake` gesetzt) (→ `desk_wake_idle`);
  `desk_core_poll` ruft `desk_input_poll`.
- `desktop_pump` fragt `sock_ip`, den Hostnamen und `clock_local` nur
  einmal pro Sekunde, da `clock_local` die RTC liest.
- Die PS/2-Ringe sind `shared` mit atomaren Köpfen und Enden;
  `ps2_state` veröffentlicht, was `ps2_init` gefunden hat.
- Regel: Der Dienst `font` kopiert Byte für Byte, damit `font8x8` ein
  eingefrorener Static bleibt; Code außerhalb der Domain liest den
  Bildschirm nur über `fb_info` (`FbInfo`).
- `desktop_test` spielt den ersten Kern über die Warteschlange mit `t_fake`;
  `kernel/tests/desk_outside.tmxl` bedient Tests außerhalb der Domain.
