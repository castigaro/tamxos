*Deutsche Fassung von [docs/kernel/m40-design.md](../../kernel/m40-design.md); das englische Original ist maßgeblich.*

# M40 – Fernzugang nach Wahl

ADR 0055 legt die Form fest; diese Seite enthält die Einzelheiten.
Version 0.17.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/access.tmxl` | die Zugänge und ihre Bits, `access_parse`, `access_format`, `access_apply`, `access_store`, `access_read`, `access_set`, `access_start`, der Hook `access_out` |
| `kernel/net/tcp.tmxl` | `tcp_unlisten`; der Selbsttest auf `TCP_SELFTEST_PORT` (65000) |
| `kernel/net/udp.tmxl` | `udp_echo_on` |
| `kernel/ssh/ssh.tmxl`, `kernel/net/remote.tmxl` | kein eigenes Lauschen mehr; `Shell.over_ssh` für SSH-Shells gesetzt |
| `kernel/main.tmxl` | `access_start` nach `remote_init` |
| `kernel/console.tmxl` | der Schritt `CONSOLE_LINE_ACCESS` nach dem Passwort von tam, der Hook `console_access_set` |
| `kernel/desktop.tmxl` | `DESK_LOGIN_ACCESS` (7; `DESK_LOGIN_OFF` wurde 8) und sein Dialog |
| `kernel/shell.tmxl` | `access` |
| `kernel/tests/access_test.tmxl` | Namen, Text, Listener, die Datei auf einer RAM-Platte und die Regel ohne sie |
| `kernel/tests/console_test.tmxl` | der Zugangsschritt: die Buchstaben, Enter allein, ein gescheitertes Speichern |
| `scripts/access.ps1` | öffnet oder schließt einen Zugang über SSH und gibt seinen vorigen Zustand aus |

## Die Zugänge

| Zugang | Bit | Lauscht auf |
| --- | --- | --- |
| `ssh` | 1 | TCP 22 |
| `web` | 2 | TCP 80, und TCP 443, sobald die TLS-Schlüssel bereit sind |
| `viewer` | 4 | TCP 5900 |
| `echo` | 8 | TCP 7 und das UDP-Echo auf 7 |

`/etc/access` enthält die Namen durch Leerzeichen getrennt oder `none` und
ein Zeilenende. `access_parse` nimmt Leerzeichen, Kommas, Tabulatoren und
Zeilenenden zwischen den Wörtern und lehnt ein unbekanntes Wort ab
(`ACCESS_BAD`), was `access_start` wie eine fehlende Datei behandelt.

## Der Start

`access_start` läuft nach `ssh_init` und `remote_init`: Es liest die Datei;
ohne eine (oder mit einem unbekannten Wort) nimmt es nur SSH, wenn
`keys_from_fwcfg()` oder `users_has_password(USERS_TAM)` gilt, sonst nichts,
und schreibt das sofort. Dann öffnet `access_apply` die Listener, und das
Log sagt `access: ssh`.

## Der erste Start

Die Schritte der Konsole waren Layout, neues Passwort, Wiederholung; ein
gesetztes Passwort führt jetzt zu `CONSOLE_LINE_ACCESS` statt zur Meldung.
Das Feld nimmt nur `s`, `w`, `v` (groß oder klein) und Leerzeichen; Enter
macht daraus eine Maske (`console_access_mask`) und ruft `access_set`, zeigt
dann zwei Sekunden lang `remote access ssh` (oder die gewählten Zugänge oder
`none`), und die Anmeldung folgt; `remote access not set`, wenn die Datei
nicht geschrieben werden kann. Esc verlässt den Schritt mit der Datei, wie
sie ist.

## Run-Bereich

Der Run-Bereich wächst von 192 auf 224 MiB (`RUN_FRAMES`), da `proc_test`
nicht mehr in die 144 MiB des Run-Puffers passte; der Puffer hält nun
176 MiB neben den acht Prozessregionen.

## Offene Punkte

- Das Schließen eines Zugangs lässt seine offenen Verbindungen laufen.
- Das Echo wird beim ersten Start nicht angeboten.

## Hinweise aus späteren Runden

- Der Shell-Befehl ist `access [<way> on|off]`; eine SSH-Sitzung, die
  SSH schließt, braucht das Wort `force` (`Shell.over_ssh`).
- `tamxos-next` behält nur SSH: Ein Test, der den Web-Desktop, den
  Viewer oder das Echo braucht, öffnet seinen Weg mit
  `scripts/access.ps1` (das den Zustand vorher zum Wiederherstellen
  schreibt) und schließt ihn wieder. Host-Tests, die das UDP-Echo
  brauchen, rufen `udp_echo_on`.
- Der TCP-Selbsttest lauscht kurz auf 65000.
