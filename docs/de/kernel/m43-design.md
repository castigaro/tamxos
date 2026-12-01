# M43 – Die Platte über SSH entsperren

ADR 0058 legt die Form fest; diese Seite hält die Einzelheiten. Version 0.20.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/unlock.tmxl` | `UNLOCK_REMOTE` (9), der Hook `unlock_ssh_keys` und `unlock_ssh_keys_present` (die `.env` kam über fw_cfg und gab mindestens einen Schlüssel) |
| `kernel/shell.tmxl` | `shell_disk_locked`, `shell_unlock_done`, der Hook `shell_crypt_unlock`, `SHELL_SECRET_UNLOCK`, `shell_cmd_unlock`, `shell_unlock_line`, die Ablehnung in `shell_execute`, die Zeile in `shell_start` |
| `kernel/main.tmxl` | `shell_disk_locked`, gesetzt nach `kernel: file system locked`, `kernel_after_unlock`, sein Aufruf am Anfang der Hauptschleife |
| `kernel/tests/unlock_test.tmxl` | 40 bis 42: der Zweig über SSH, zuerst die Passphrase der `.env`, eine abgelehnte zur Tastatur |
| `kernel/tests/shell_test.tmxl` | 220 bis 224: die gesperrte Shell, eine falsche und eine richtige Passphrase, die Flags |
| `scripts/unlock-test.ps1` | ein Start von `tamxos-next` ohne die Passphrase, über SSH entsperrt, und die `.env` zurück |

## Die Reihenfolge der Entscheidung

`unlock_locked` nimmt, in dieser Reihenfolge:

1. die Passphrase der `.env`: `disk: unlocked from fw_cfg`, oder `disk:
   TAMXOS_DISK_PASSPHRASE rejected` und weiter;
2. keine Passphrase in der `.env`, aber ihre Schlüssel: `disk: locked,
   unlock it over SSH with unlock`, `UNLOCK_REMOTE`, keine Abfrage;
3. ein Bildschirm und eine Tastatur: die Abfrage;
4. sonst `disk: locked, no passphrase`.

Eine abgelehnte Passphrase der `.env` geht zur Abfrage, nicht zu SSH: Wer
sie dort hinterlegt hat, erwartet, dass die Platte beim Start aufgeht.

## Solange gesperrt

`kmain` setzt `shell_disk_locked`, wann immer die Platte nach
`unlock_boot` noch gesperrt ist, auch nach Esc an der Abfrage.
`users_init` findet dann kein Dateisystem (`users: no file system, tam is
the only user`) und behält tam mit Passwort und Schlüsseln der `.env`;
`access_start` öffnet SSH, da `/etc/access` nicht lesbar ist.
`shell_execute` lehnt jeden Befehl außer `unlock`, `poweroff`, `help` und
`version` ab (sowie `exit` und `logout`, die davor kommen).

`unlock` setzt `SHELL_INPUT_OLD` mit `SHELL_SECRET_UNLOCK`; die nächste
Zeile geht an `shell_unlock_line`, die `crypt_unlock` mit höchstens 128
Bytes aufruft, die Zeile löscht und bei Erfolg `shell_disk_locked` löscht
und `shell_unlock_done` setzt. In einer Einmal-Sitzung (`ssh host unlock`)
ist die Passphrase die nächste Zeile der Eingabe.

## Nach dem Entsperren

Die Hauptschleife prüft in jeder Runde zuerst `shell_unlock_done` und ruft
`kernel_after_unlock` (`in boot`):

```
disk: unlocked over a shell
kernel: file system mounted with N files
(Shrink-Log, Schlüssel, Nutzer, TLS-Schlüssel, Belegung, Zeitzone, Mounts, Zugang)
kernel: boot finished after the unlock
```

`keys_load`, `users_init`, `tls_keys_init` und `access_start` wurden für
den Start geschrieben, laufen aber ohne Schaden ein zweites Mal: Sie lesen
die Platte und ersetzen, was sie hielten.

## Tests

- `unlock_test` 40 bis 42, `shell_test` 220 bis 224.
- `scripts/unlock-test.ps1` (`tamxos-next`, dessen Platte `crypt-test`
  verschlüsselt hat): Die ausgerollte `.env` verliert
  `TAMXOS_DISK_PASSPHRASE` an Ort und Stelle (sie ist eine eingebundene
  Datei), der Container startet neu und bleibt gesperrt; `version`
  antwortet, `ls` wird abgelehnt, eine falsche Passphrase lässt die Platte
  gesperrt, die richtige beendet den Start (`users: N users in
  /etc/users`), `ls /etc` geht, `unlock` sagt, die Platte sei nicht
  gesperrt; die `.env` kommt zurück, und der nächste Start entsperrt aus
  fw_cfg.

## Hinweise aus späteren Runden

- Regel: Alles, was `kernel_after_unlock` ausführt (`fs_mount`, das
  Shrink-Log, Schlüssel, Benutzer, TLS-Schlüssel, Tastaturbelegung, Uhr,
  Mounts, Zugang), muss zweimal aufrufbar bleiben, einmal beim Boot und
  einmal nach dem Entsperren.
- Ein PC ohne `.env` behält die lokale Abfrage; SSH-Schlüssel außerhalb
  der verschlüsselten Platte wurden nach Wahl des Nutzers weggelassen.
- `unlock-test` schreibt die deployte `.env` an Ort und Stelle um, da
  eine per Bind-Mount eingehängte Datei nur so ihren Inode behält.
