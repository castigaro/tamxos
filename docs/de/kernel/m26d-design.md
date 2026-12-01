# M26d – exFAT

Eine exFAT-Partition, meist ein USB-Stick, erscheint unter
`/mnt/<name>` zum Lesen und Schreiben (ADR 0040). Sicht des Nutzers:
`mount` in [shell.md](../guide/shell.md#mount-partition-name-keep).

## Teile

- `kernel/exfat.tmxl` – Bootsektor, FAT, Belegungs-Bitmap,
  Großschreibtabelle, Eintragsmengen, Streams und die Aufrufe der
  Pfadschicht.
- `kernel/mounts.tmxl` – exFAT-Kandidaten am OEM-Namen `EXFAT   `, mit
  der Seriennummer bei 0x64 als Kennung und dem Label aus dem
  Label-Eintrag der Wurzel; die Art `exfat` in `/etc/mounts`.
- `kernel/vfs.tmxl` – `vfs_mnt_exfat` schickt Lesen, Listen und
  Änderungen an das Modul; `vfs_rd_*` behandeln es wie die ext- und
  NTFS-Leser für Listen Zeile für Zeile.

## Das Volume

- **Bootsektor.** Bytes je Sektor und Sektoren je Cluster als
  Zweierpotenzen, die FAT, der Cluster-Heap, die Zahl der Cluster und
  der erste Cluster der Wurzel; alle Positionen werden in 512-Byte-
  Sektoren der Partition gehalten.
- **Wurzel.** Die Wurzel ist eine Kette ab dem Bootsektor; ihre Einträge
  nennen die Belegungs-Bitmap (Typ 0x81) und die Großschreibtabelle
  (0x82). Die Tabelle wird in 65536 Einheiten entpackt: Eine Einheit
  0xFFFF und eine Zahl überspringen so viele unveränderte Einheiten.
- **Bitmap.** Ein Bit je Cluster ab Cluster 2, sektorweise gelesen und
  geschrieben; die Zahl der freien Cluster wird beim Einhängen ermittelt
  und mitgeführt.
- **Streams.** Ein Stream mit `NoFatChain` liegt in einem Lauf ab seinem
  ersten Cluster, jeder andere folgt der FAT; die letzte Position einer
  Kette wird gemerkt, so dass eine der Reihe nach gelesene Datei ihre
  Kette einmal durchläuft. Bytes hinter der gültigen Datenlänge lesen
  sich als Nullen.

## Eintragsmengen

- **Lesen.** Ein Dateieintrag (0x85) nennt die Zahl der Einträge danach,
  seine Prüfsumme über die ganze Menge ohne ihre eigenen zwei Bytes und
  die Attribute; die Stream-Erweiterung (0xC0) die Flags, Länge und Hash
  des Namens, gültige und Datenlänge und den ersten Cluster; die
  Namenseinträge (0xC1) je 15 Einheiten. Eine Menge, deren Prüfsumme
  nicht passt, wird übersprungen.
- **Namen.** Pfade kommen als UTF-8 und werden zu UTF-16; eine Suche
  vergleicht beide Namen Einheit für Einheit über die
  Großschreibtabelle. Ein Name darf enthalten, was ein langer FAT-Name
  darf.
- **Schreiben.** Eine neue Menge nimmt den ersten Lauf freier Einträge
  (Typ unter 0x80) des Verzeichnisses; gibt es keinen, wächst das
  Verzeichnis um einen genullten Cluster, ein Lauf wird zur Kette, wenn
  der Cluster nicht anschließt, und sein eigener Stream-Eintrag im
  Elternverzeichnis bekommt die neue Größe. Zeiten sind die CMOS-Uhr als
  UTC, mit als gültig markiertem Versatz.
- **Änderungen.** `mkdir` legt ein Verzeichnis aus einem genullten
  Cluster an; `rm` markiert die Einträge einer Menge als unbenutzt und
  gibt ihre Cluster frei; Ersetzen schreibt die Stream-Erweiterung der
  Menge mit neuer Prüfsumme und gibt danach die alten Cluster frei; `mv`
  schreibt eine Menge mit Zeiten und Stream der alten unter dem neuen
  Namen und markiert danach die alte als unbenutzt. Jede Änderung setzt
  zuerst das Dirty-Flag im Bootsektor und löscht es, nachdem die
  Zwischenspeicher geschrieben sind.

## Tests

- `kernel/tests/exfat_test.tmxl` auf dem Fixture aus
  `docker/dualboot/make-exfat-fixture.sh` (mkfs.exfat und der Treiber
  von Linux): der Scan mit Label und Seriennummer, Namen ohne Groß- und
  Kleinschreibung und mit Umlauten, ein Lauf und eine Kette, 300 lange
  Namen; danach Verzeichnisse, ganze und gestreamte Dateien, Ersetzen,
  Umbenennen, Entfernen und ein wachsendes Verzeichnis; nach jedem eine
  Prüfung, dass jeder Cluster einen Besitzer hat, Bitmap und Zahl der
  freien Cluster passen, Prüfsumme und Hash jeder Menge stimmen und das
  Dirty-Flag gelöscht ist.
- `scripts/exfat-test.ps1` (`tamxos-next`): ein exFAT-Stick von Linux
  als `nvme0`; `mount` mit dem Label, Lesen, eine Kopie von 12 MB nach
  TamFS mit der Prüfsumme, die Linux liest, `write`, `mkdir`, `mv`,
  `cp`, `cp -r` in beide Richtungen, `rm` und `rmdir`; danach
  `fsck.exfat -n` sauber und Linux liest, was TamXOs geschrieben hat.

## Hinweise aus späteren Runden

- Die Mount-Art ist `MOUNTS_KIND_EXFAT` (4). Das Modul hält ein Volume
  zur Zeit: `exfat_use` hängt ein anderes an seiner Stelle ein und
  lehnt mit `FAT_E_BUSY` ab, solange ein Stream offen ist.
- Eintragsmengen nehmen ihre Zeiten vom Haken `ex_clock` (vorgegeben
  `fs_unix`); Host-Tests ersetzen ihn, da CMOS-Port-I/O dort einen
  Fehler auslöst.
- Das Fixture liegt in `kernel/tests/data/exfat.idx` und `.dat`; neu
  gebaut wird es mit `make-exfat-fixture.sh`. `exfat-test` legt seinen
  Stick mit `make-disk.sh exfat-build` an und prüft ihn mit
  `exfat-check`; der Helfer-Container braucht für exFAT `--privileged`,
  da der Treiber von Linux auf einem Loop-Gerät läuft.
- FAT32 bekam lange Namen in der Runde davor (M26c, 0.1.0, ohne eigene
  Entwurfsseite), was die Regel von M19 ablöst, nur 8.3-Namen zu
  schreiben: `fat_find_comp` findet eine Komponente über ihren langen
  Namen oder ihren 8.3-Alias ohne Groß- und Kleinschreibung,
  `fat_insert_leaf` schreibt lange Einträge vor einen eindeutigen Alias
  wie `LONGNA~1.TXT`, und ein 8.3-Name in Kleinbuchstaben bleibt ein
  Eintrag mit den NT-Fallflags in Byte 12 (`FAT_CASE_BASE` 0x08,
  `FAT_CASE_EXT` 0x10). `mv` und `cp -r` behalten lange Namen.
