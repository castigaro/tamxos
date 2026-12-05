# M25c – ext4 schreiben

Ein ext4-Mount unter `/mnt/<name>` nimmt `write`, `mkdir`, `rmdir`, `rm`
und `cp`. Jeder Befehl ist eine Transaktion über das eigene Journal des
Dateisystems (ADR 0038). Sicht des Nutzers: `mount` und `cp` in
[shell.md](../guide/shell.md#mount-partition-name-keep).

## Teile

- `kernel/ext4w.tmxl` – der Schreiber: eine Änderung öffnen, die
  Transaktion und ihr Journal, das Wiedereinspielen, Belegung,
  Extent-Bäume, Verzeichniseinträge mit den Verzeichnis-Hashes und die
  Änderungen selbst.
- `kernel/ext4.tmxl` – der Prüfer aus M24b leiht seine Geometrie, seine
  Deskriptoren im Speicher, seinen Arbeitsspeicher und seine
  Prüfsummen.
- `kernel/mnt.tmxl` – der Leser sucht Pfade; `mnt_forget` verwirft, was
  er zwischengespeichert hat, sobald eine Änderung an ihrem Platz ist.
- `kernel/vfs.tmxl` – Änderungen unter einem ext-Mount gehen an den
  Schreiber.
- `kernel/mounts.tmxl` – Wiedereinspielen und die Prüfung, ob ein Mount
  beschrieben wird, geschehen bei `mount`; die Tabelle behält den Grund
  als `ro_code`.
- `kernel/arch/x86/rtc.tmxl` – die CMOS-Uhr als Sekunden seit 1970, als UTC
  gelesen.

## Eine Änderung

- **Öffnen.** `e4w_begin` nimmt den Zustand des Prüfers für das
  Volume, das der Leser benutzt: Superblock und Geometrie aus
  `e4_open_geometry`, die Deskriptoren aus `e4_open_gdt`, 2 MiB für die
  Transaktion und das Journal. Es lehnt ab, mit dem Grund als Text von
  `read-only file system`: einen Superblock ohne Sauber-Flag oder mit
  `needs_recovery`, Fehlern oder Waisen, und ein Journal, das nicht leer
  ist. Es ist nur eine Änderung zugleich offen; `ext4 info` und
  `shrink` warten auf sie und sie auf diese.
- **Lesen.** `e4w_get` liest einen Block so, wie die Änderung ihn
  bisher hinterlassen hat, aus der Transaktion oder von der Platte;
  Inodes, Bitmaps und Verzeichnisblöcke gehen alle darüber.
- **Belegung.** Blöcke kommen in Läufen ab der Gruppe des
  Elternverzeichnisses, Inodes aus seiner Gruppe; eine Gruppe, deren
  Block-Bitmap nie angelegt wurde, bekommt eine aus den Deskriptoren,
  geprüft gegen ihren Freizähler, und eine Gruppe, die ihren ersten
  Inode bekommt, erhält ihre Block-Bitmap auch, wie der Kernel es macht.
  Zähler, Flags und `itable_unused` des Deskriptors ändern sich mit.
- **Versiegeln.** Die Prüfsummen der Bitmaps gehen in die Deskriptoren,
  jeder geänderte Deskriptorblock und der Superblock mit den aus den
  Deskriptoren summierten Freizählern in die Transaktion.
- **Commit.** In dieser Reihenfolge, nach jedem ein Flush: die
  Datenblöcke neuer Dateien; der Superblock auf der Platte mit
  `needs_recovery` und seinen alten Zählern; der Journal-Superblock mit
  dem Anfang des Logs; ein Deskriptorblock mit einem Tag je Block (ein
  Block, der mit dem Magic des Journals beginnt, wird maskiert) und die
  Kopien; der Commit-Block. Dann kommen die Blöcke an ihren Platz, der
  Journal-Superblock bekommt Anfang 0 und die nächste Folgenummer, und
  `needs_recovery` geht aus. Tags, Deskriptoren und Commit tragen
  CRC-32C-Prüfsummen v3 mit der UUID des Journals als Startwert.
- **Absturztest.** Eine Datei `/var/ext4/crash-next` auf TamFS lässt die
  nächste Änderung nach ihrem Commit-Block anhalten und hält weitere
  Änderungen auf dieser Partition zurück, bis sie neu eingehängt wird.

## Wiedereinspielen

Beim Einhängen bekommt ein Superblock mit `needs_recovery` und
Sauber-Flag – das, was ein Absturz von TamXOs hinterlässt, denn Linux
löscht das Flag, solange es das Dateisystem eingehängt hat – sein
Journal wieder eingespielt: Ein erster Durchgang findet die letzte ganze
Transaktion und prüft dabei die Prüfsumme jedes Deskriptors und Commits,
ein zweiter schreibt jeden Block mit Tag an seinen Platz, nachdem er
dessen eigene geprüft hat; ein Revoke-Block, den nur Linux schreibt,
überlässt das Journal Linux. Danach wird das Journal geleert, und das
Flag geht aus.

## Dateien und Verzeichnisse

- **Neue Inodes** bekommen die Bits 644 oder 755, Besitzer und Gruppe
  des Verzeichnisses, die Zeiten der Uhr, eine zufällige Generation, eine
  Zusatzgröße von 32 und einen leeren Extent-Baum.
- **Schreiben in Stücken.** `e4w_stream_begin` nimmt alle Datenblöcke
  der Datei auf einmal; `e4w_stream_put` schreibt die Stücke hinein;
  `e4w_stream_end` baut den Extent-Baum (bis zu vier Extents im Inode,
  sonst bis zu vier Blätter mit 340), legt dann den Inode und seinen
  Eintrag an oder setzt den neuen Baum in den alten Inode und gibt die
  alten Blöcke frei, in einer Transaktion. Eine halb abgebrochene Datei
  hinterlässt nichts.
- **Verzeichnisse.** `e4w_dir_find` und `e4w_dir_unlink` gehen durch
  jeden Blattblock; der Eintrag vor einem entfernten übernimmt dessen
  Platz. Ohne Index geht ein neuer Eintrag dorthin, wo hinter einem
  Eintrag Platz ist, sonst in einen neuen Block am Ende. Mit Index führt
  der Hash der Version der Wurzel (und die vorzeichenlose Variante, die
  der Superblock verlangt) über eine oder zwei Stufen zum Blatt; ein
  volles Blatt teilt sich nach Hash in einen neuen Block, seine Einträge
  sortiert, der Schnitt auf einen Wechsel des Hashs geschoben, und der
  Indexknoten nimmt das neue Blatt hinter dem alten auf.
- **Extent-Bäume** wachsen an ihrem rechten Ende: Der letzte Extent
  wächst, ein freier Platz nimmt einen neuen auf, eine volle Wurzel
  verschiebt ihre vier Extents in ein Blatt, und ein volles Blatt
  bekommt ein Geschwister, solange sein Elternknoten Platz hat.
- **Entfernen** gibt die Daten- und Knotenblöcke des Baums frei, gibt
  den Attributblock zurück oder senkt seinen Zähler, leert den Inode mit
  seiner Löschzeit und gibt ihn frei; eine Datei mit zweitem Namen
  verliert nur einen. Ein Verzeichnis darf nichts als `.` und `..`
  enthalten, und sein Elternverzeichnis verliert einen Link.

## Tests

- `kernel/tests/ext4w_test.tmxl` auf dem ext4-Fixture aus M24b: Jeder
  Name seines indizierten Verzeichnisses liegt in dem Blatt, zu dem der
  Hash führt; ein Verzeichnis, eine Datei, Verzeichnisse auf dem Weg
  eines Pfads, eine gestreamte Datei von 3 MiB, 250 Einträge, die die
  Blätter des indizierten Verzeichnisses teilen, ersetzte Dateien,
  entfernte Dateien, Links und Verzeichnisse; nach jedem die volle
  Prüfung von `ext4.tmxl`. Dann eine Änderung, nach jedem ihrer
  Schreibzugriffe der Reihe nach abgeschnitten: Das nächste Einhängen
  findet die Datei ganz oder gar nicht, und die Prüfung besteht; und der
  eigene Halt des Absturztests mit dem Wiedereinspielen beim nächsten
  Einhängen.
- `scripts/mount-test.ps1` (`tamxos-next`) beschreibt die
  Debian-Testplatte aus einer Sitzung: ein Verzeichnis, Dateien, eine
  Kopie von 12 MB darin, eine ersetzte Datei, 300 Einträge in einem
  indizierten Verzeichnis mit 400, Entfernen; ein Absturz nach einem
  Commit, den `e2fsck -E journal_only` auf einer Kopie einspielt und
  TamXOs beim nächsten Einhängen; danach `e2fsck -fn` sauber, debugfs
  liest die Dateien, und die neuen gehören uid und gid 1000 wie
  `/home/user`.

## Hinweise aus späteren Runden

- Geschrieben wird nur ein ext4 mit Blöcken von 4096 Byte, Extents,
  `metadata_csum`, einem Journal und einem sauberen Superblock;
  `e4w_probe` liefert den Grundcode, den der Mount in `Mount.ro_code`
  behält und `mount` anzeigt (`e4w_ro_text`).
- Der Schreiber borgt sich den Zustand des Prüfers (`e4_open_*`,
  `e4_take`), daher schließen er und `ext4 info` oder `shrink` einander
  aus: `e4w_busy` sagt es dem Prüfer, der Hook `e4w_others` dem
  Schreiber.
- Namen, die ein Entwickler sucht: `e4w_dirhash` (die Verzeichnis-Hashes
  aller Versionen), `e4w_recover` (das Nachspielen), das
  `mounts_attach` beim Einhängen aufruft.
