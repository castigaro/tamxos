# M25b – Mounts unter /mnt und cp

Bis zu vier Partitionen anderer Systeme erscheinen unter `/mnt/<name>`:
ext2, ext3 und ext4 schreibgeschützt über den Leser von M25, FAT32 zum
Lesen und Schreiben über den FAT-Code von `/boot`. `cp` kopiert Dateien
zwischen TamFS, `/boot` und `/mnt` (ADR 0037). Sicht der Nutzer:
`mount`, `umount` und `cp` in
[shell.md](../guide/shell.md#mount-partition-name-keep).

## Bausteine

- `kernel/mounts.tmxl` – die Tabelle der Mounts, die Suche nach
  Partitionen mit einem Dateisystem, das ein Mount zeigen kann, die
  Wechsel der FAT-Volumes, `/etc/mounts` und das Einhängen beim Start und
  beim Einstecken.
- `kernel/mnt.tmxl` – der ext-Leser von M25 ohne eigenen Namen:
  `mnt_mount` nimmt ein Volume, `mnt_use` nimmt es wieder, wenn
  zwischendurch ein anderer ext-Mount benutzt wurde, und der zuletzt
  gesuchte Pfad bleibt gemerkt, so dass eine stückweise gelesene Datei
  einmal gesucht wird.
- `kernel/fat.tmxl` – `fat_save` und `fat_restore` geben den Zustand
  eines eingehängten Volumes weiter; `fat_stream_begin`,
  `fat_stream_put` und `fat_stream_end` schreiben eine Datei in Stücken.
- `kernel/vfs.tmxl` – `/mnt` listet die Mounts, `/mnt/<name>/…` geht an
  den Leser des Mounts; `boot_stream_begin`, `boot_stream_put` und
  `boot_stream_end` schreiben eine Datei stückweise unter `/boot` oder
  auf einen FAT-Mount.
- `kernel/blkdev.tmxl` – `blkdev_add_plugged` hängt USB-Platten an, die
  nach dem Start kamen, `blkdev_gone` erkennt eine abgezogene.
- `kernel/shell.tmxl` – `mount` mit seiner Liste und seinem Dialog,
  `umount` und `cp` als schrittweiser Auftrag.

## Mounts

- **Kandidaten.** `mounts_scan` geht jede Platte durch: die Einträge
  einer GPT, die primären und logischen Partitionen eines MBR oder die
  ganze Platte ohne Tabelle. Die ersten 4 KiB jeder Partition zeigen ext
  (`0xEF53` bei 1080, mit UUID und Label) oder FAT32 (`FAT32   ` bei 82,
  mit Seriennummer und Label). Die ESP, die `/boot` zeigt, ist kein
  Kandidat.
- **Namen.** 1 bis 24 Buchstaben, Ziffern, `-`, `_` und `.`, nicht `.`
  oder `..`. Der Vorschlag ist das Label in Kleinbuchstaben mit anderen
  Zeichen als Bindestrich, sonst der Name der Partition, mit einer
  Ziffer, wenn er vergeben ist.
- **Pfade.** `vfs_mnt_rest` teilt `/mnt/<name>/<rest>`; `/mnt` allein
  ist die Liste der Mounts, ein Name ohne Mount antwortet `no such file
  or directory`. Solange nichts eingehängt ist, ist `/mnt` ein
  gewöhnlicher Pfad in TamFS, wie in M25.
- **FAT-Wechsel.** Kontext 4 ist die ESP, 0 bis 3 sind die Mounts. Bevor
  ein anderes Volume benutzt wird, wird das benutzte synchronisiert,
  seine Platte geleert und sein Zustand gesichert; dann kommt der
  Zustand des anderen zurück, mit den Hooks seiner Platte
  (`mounts_fat_rd`, `mounts_fat_wr` über `blkdev`) oder dem rohen
  Root-Gerät für die ESP. `install-part` gibt das benutzte Volume frei,
  bevor es die ESP der Zielplatte selbst einhängt, und lehnt diese ESP
  ab, solange sie unter `/mnt` hängt.
- **`/etc/mounts`.** Zeilen `<name> <ext|fat> <hex-id>`, im Besitz des
  Systems mit den Bits 64; Zeilen, die es nicht versteht, fallen weg.
  `mount … keep` fügt eine Zeile hinzu oder ersetzt sie, `umount`
  streicht sie, und mit der letzten Zeile verschwindet die Datei. Beim
  Start hängt `mounts_boot` jeden Eintrag ein, dessen Art und Id ein
  Kandidat hat; `mounts_poll` in der Hauptschleife nimmt die Mounts
  abgezogener USB-Platten weg und versucht die fehlenden Einträge
  erneut, sobald eine Platte eingesteckt wurde.

## Schreiben in Stücken

- **FAT.** `fat_stream_begin` prüft das Elternverzeichnis und den freien
  Platz und belegt die ganze Kette; jedes Stück außer dem letzten ist
  eine ganze Zahl von Clustern. `fat_stream_end` sucht das Verzeichnis
  erneut, weil das Volume zwischendurch benutzt worden sein kann, lässt
  dann den Eintrag auf die neue Kette zeigen und gibt die alte frei; bei
  einem Fehler gibt es die neue Kette frei, und die alte Datei bleibt.
- **cp.** Die Quelle wird in Stücken von 64 KiB gelesen und das Ziel
  geschrieben, ein Stück je Schritt der Pumpe der Shell, für TamFS mit
  den Rechten des Nutzers der Sitzung. Ein Ziel auf TamFS wird zuerst
  gekürzt; ein Verzeichnis als Ziel nimmt den letzten Namen der Quelle.
  Es läuft eine Kopie zugleich; eine Sitzung, die geht, beendet ihre
  Kopie, und ein Ziel auf FAT behält dann seinen alten Inhalt.

## Tests

- `kernel/tests/mnt_test.tmxl` auf dem ext4-Fixture von M24b: Die Suche
  findet die ext4-Partition mit ihrer UUID, ein Mount unter `/mnt/x`,
  abgelehnte Namen, ein zweiter Mount derselben Partition abgelehnt,
  `/mnt` mit der Liste der Mounts, alles von M25 unter `/mnt/x`, und ein
  abgelehntes Volume, das `damaged` antwortet, bis es wieder heil ist.
- `kernel/tests/mounts_test.tmxl` auf zwei FAT32-Partitionen einer
  RAM-Disk und einer TamFS-RAM-Disk: Namen, der Vorschlag, Dateien auf
  beiden Volumes, gelesen, während sie wechseln, eine Datei in Stücken
  mit Lesezugriffen auf das andere Volume dazwischen, die freien
  Cluster, ein abgebrochenes Schreiben in Stücken, ein Stück, das keine
  ganze Zahl von Clustern ist, die Dateien nach `umount` und neuem
  `mount`, und `/etc/mounts` mit Besitzer und Bits, erneutes Einhängen
  über die Seriennummer, verworfene Zeilen und die mit dem letzten
  Eintrag entfernte Datei.
- `scripts/mount-test.ps1` auf `tamxos-next`: Der Helfer baut die
  Debian-Testplatte als `sd0` und einen FAT32-Stick (`mkfs.vfat`, eine
  Datei von `mcopy`) als `nvme0`; das laufende TamXOs listet beide,
  hängt ext4 unter `/mnt/debian` ein und vergleicht mit `debugfs`, hängt
  den Stick mit `keep` ein, schreibt und kopiert Debians Kernel-Kopie
  darauf und Dateien zurück nach TamFS, lehnt ein ext-Ziel, ein
  Verzeichnis und dieselbe Datei ab, hängt den Stick nach einem Neustart
  wieder ein, hängt ihn über den Dialog in einer interaktiven Sitzung
  ein und hinterlässt `e2fsck -fn` und `fsck.fat -n` sauber, mit der
  Prüfsumme der Kopie gleich der von Debians Datei.

## Hinweise aus späteren Runden

- Regel: `fat_mount` nie neben dem Wechsel der FAT-Volumes aufrufen,
  ohne vorher `mounts_fat_release`, wie `install-part` es tut; sonst geht
  der gesicherte Zustand des benutzten Volumes verloren.
- Der Dialog eines interaktiven `mount` ist der Eingabemodus
  `SHELL_INPUT_ASK`; `cp` ist der Shell-Job `SHELL_JOB_COPY`.
