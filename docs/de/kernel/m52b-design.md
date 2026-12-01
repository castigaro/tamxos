*Deutsche Fassung von [docs/kernel/m52b-design.md](../../kernel/m52b-design.md); das englische Original ist maßgeblich.*

# M52b – Der Live-Stick

ADR 0068 legt die Form fest; diese Seite enthält die Einzelheiten. Version 0.29.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `seed/src/stick.rs` | `MODE_LBA` 8190, `MODE_LIVE`, `MODE_PERSISTENT`, `Stick::set_persistent`, die Option `--persistent` |
| `kernel/live.tmxl` | `live_read_mode`, `live_write_mode`, die RAM-Disk (`live_attach`, `live_use`, `live_read`, `live_write`, `live_raw_read`, `live_raw_write`), `live_persist`, das Löschen (`live_wipe_start`, `live_wipe_poll`) |
| `kernel/setupblock.tmxl` | der Einrichtungsblock: `setupblock_set`, `setupblock_build`, `setupblock_take`, `setupblock_parse`, `setupblock_apply` |
| `kernel/shrinklog.tmxl` | das rohe Rückgängig-Protokoll eines Live-Sticks: `shrinklog_use_raw`, `shrinklog_raw_put`, `_get`, `_reset`, `_busy`, `shrinklog_found` |
| `kernel/users.tmxl` | `users_first` (der erste Admin einer Installation), `users_rename_admin` |
| `kernel/unlock.tmxl` | `unlock_choice`: `UNLOCK_CHOICE_ASK`, `NEVER`, `WANTED` |
| `kernel/console.tmxl` | `console_free`, `console_start_free`, `CONSOLE_FREE_HINT` |
| `kernel/shellstick.tmxl` | `install-user`, `stick`, der Dialog (`shell_owner_*`), `shell_owner_needed` |
| `kernel/parts.tmxl`, `kernel/setup.tmxl` | `partinst_setup`; `setup_fresh`, `setup_fresh_area` |
| `kernel/main.tmxl` | `kernel_stick_mode`, der Einrichtungsblock vor `unlock_boot`, `setupblock_apply` nach `fs_format`, `live_wipe_poll` in der Hauptschleife |
| `kernel/tests/live_test.tmxl` | der Host-Test |
| `scripts/stick-test.ps1` | der Test auf `tamxos-next` |

## Der Modus-Sektor

Sektor 8190, der vor der Installationsmarke `TAMXOS-SELF`, hält eine der
Markierungen `TAMXOS-STICK live`, `TAMXOS-STICK persistent` oder
`TAMXOS-STICK live wipe`, mit Nullen aufgefüllt. `kernel_stick_mode` liest
sie direkt nach `gpt_window`, wenn die Wurzel eine USB-Platte mit GPT und
keine Partition ist. `install-part` auf einer MBR-Platte kopiert den
Boot-Bereich des Sticks und überschreibt die Markierung danach mit
Nullen; `install-disk` vom Stick tut das in `setup_fresh_area`.

## Die RAM-Disk

```
blk_read / blk_write ──► live_read / live_write
                           Sektor in [lo, hi): Frame des Blocks (s - lo) / 8,
                                               0 liest sich als Nullen, ein Schreiben nimmt einen
                           sonst:              live_dev_read / live_dev_write
                                               (die Hooks der Wurzel darunter)
```

`[lo, hi)` ist das TamFS-Fenster (`fs_base_sector()` bis `blk_sectors`).
Die Blocktabelle hat ein Wort je 4-KiB-Block, aus Frames am Stück; die
Blöcke kommen aus `live_frame`, das einen Frame nur nimmt, solange
`pmm_nfree` über der Reserve der Admins bleibt. Die Frames gehören
`PMM_OWN_PROGRAM`, damit die Spitze des Kernels nicht steigt.
`live_raw_*` gehen an der RAM-Disk vorbei, für das Rückgängig-Protokoll
und `stick persist`.

`live_persist` schreibt jeden Block mit Frame auf den Stick, setzt dann
die Hooks der Wurzel zurück, gibt die Frames frei und löscht `live_on`;
das Dateisystem arbeitet weiter, ohne es zu bemerken.

`live_wipe_poll` schreibt je Runde der Hauptschleife `LIVE_WIPE_STEP`
(512) Sektoren mit Nullen; die Schleife schläft so lange nicht. Am Ende
markiert es den Stick als live.

## Das rohe Rückgängig-Protokoll

```
lo         Kopf: "TAMXOS-SHRINKLOG", Namenslänge bei 16, Name bei 24, Länge bei 40
lo + 8 ... die Bytes des Protokolls
```

`shrinklog_use` richtet die Hooks von `shrink.tmxl` auf die rohen
Funktionen, solange `shrinklog_raw` gesetzt ist; `shrinklog_boot` liest
den Kopf, statt `/var/shrink` aufzulisten. Jedes Schreiben leert den
Cache des Sticks.

## Der Einrichtungsblock

Bei Sektor 8 des neuen TamFS-Bereichs, 4 KiB Text:

```
TAMXOS-SETUP 1
user testuser
hash pbkdf2-sha256$40000$<salt>$<hash>
encrypt no
access 1
file /etc/keymap 3
de
file /etc/timezone 14
Europe/Berlin
```

`install-part` schreibt ihn, nachdem es die ersten 4 KiB der Partition
genullt hat (`partinst_setup`), `install-disk` vom Stick in
`setup_fresh_area` nach der Tabelle. Beim Start liest `setupblock_take`
ihn roh vor `unlock_boot`, überschreibt ihn mit Nullen und setzt
`unlock_choice`; nach `fs_format` ruft der Start `setupblock_apply` (die
Dateien und `users_first`) und `access_store`; `users_init` legt dann
`/etc/users` mit dem Namen an. Die Wahl „unverschlüsselt“ gilt auch, wenn
fw_cfg eine Passphrase liefert.

## Die Konsole und der Dialog

`console_free` ist `kernel_stick_free`: ein Stick, dessen Admin kein
Passwort hat. In der Ruhezeile führt Enter zur Tastaturbelegung und dann
zu `console_start_free`, das den Desktop als `USERS_TAM` betritt.

Der Dialog der Shell benutzt `SHELL_ASK_OWNER`, `SHELL_ASK_ENCRYPT`,
`SHELL_ASK_ACCESS` und die verdeckte Eingabe `SHELL_SECRET_OWNER`. Eine
Installation, die ihren Besitzer braucht, hält ihre Befehlszeile in
`Shell.owner_cmd` und führt sie am Ende erneut aus; eine
Einzelbefehl-Shell lehnt ab und nennt `install-user`.

## Tests

- `kernel/tests/live_test.tmxl`: der Modus-Sektor; die RAM-Disk mit
  Schreiben innerhalb und außerhalb des Fensters, einer Übertragung über
  sein Ende und dem rohen Weg; kein Frame mehr frei; das rohe
  Rückgängig-Protokoll; `live_persist`; das Löschen in vier Runden; der
  Einrichtungsblock, gebaut, zurückgelesen und gelöscht.
- `kernel/tests/parts_test.tmxl`: der kopierte Boot-Bereich ohne
  Modus-Sektor. `kernel/tests/shell_test.tmxl`: die Hilfezeilen.
- `scripts/stick-test.ps1` auf `tamxos-next`, mit einem Stick von 200 MiB,
  damit `install-disk` auf die NVMe-Testplatte passt: der Live-Start ohne
  Passwort an der Konsole, eine Datei, nach einem Neustart weg, `stick
  persist`, das eine Datei behält, und die Anmeldung an der Konsole mit
  seinem Passwort, `stick live erase` und das Löschen, und
  `install-user` mit `install-disk nvme0 erase`, wonach nvme0 mit testuser
  als Admin Nummer 1 startet, ohne Stick-Modus und ohne Frage nach
  Verschlüsselung, und testuser sich über SSH anmeldet.

## Hinweise aus späteren Runden

- Kein Stick fragt nach einem Passwort oder bietet Verschlüsselung an:
  `kernel_stick_console` setzt `unlock_choice` auf
  `UNLOCK_CHOICE_NEVER` und `console_needs_password` auf
  `console_never`, daher erscheint der erste Start aus M23 (`set a
  password for tam`) auf einem Stick nicht mehr; im Container öffnen die
  Schlüssel der `.env` weiterhin SSH. Eine für eine Installation gewählte
  Verschlüsselung wird im Setup-Block nur vermerkt; nach ihrer Passphrase
  fragt der erste Start des installierten Systems.
- Das rohe Undo-Log hält ein Log zur Zeit.
- `stick` kennt `persist`, `user` (nur ein persistenter Stick behält
  einen Benutzer) und `live erase` (der nächste Live-Start löscht).
- Der erste Admin einer Installation hat die Nummer 1 (`USERS_TAM`),
  wie auch immer er heißt.
- Seit 0.53.0 (ADR 0093) lässt `install-disk` von einem Stick dessen
  TamFS-Partition weg (`setup_fresh`) und teilt das Ziel für seine ganze
  Größe auf: Die TamFS-Partition behält ihren Anfang und endet auf 1 MiB
  ausgerichtet unter der ESP, die ans Ende der Disk rückt
  (`setup_grown_esp`, `setup_esp_shift`, `setup_fs_new_hi` in
  `kernel/setup.tmxl`). Ein Ziel von der Größe des Sticks behält dessen
  Aufteilung; die Kopie eines laufenden Systems bleibt unverändert.
