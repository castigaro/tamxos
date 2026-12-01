# M25 – Linux-Partitionen lesen

TamXOs zeigt eine ext2-, ext3- oder ext4-Partition schreibgeschützt
unter `/mnt`, damit sich die Dateien des Systems daneben lesen lassen,
ohne dieses System zu starten (ADR 0036). Sicht der Nutzer: `mount` und
`umount` in [shell.md](../guide/shell.md#mount-partition-name-keep).

## Bausteine

- `kernel/mnt.tmxl` – der Leser: Superblock, Gruppendeskriptoren,
  Inodes mit ihren Prüfsummen, Extent-Bäume und Blocklisten,
  Verzeichnisse, Pfadsuche und Listen. Zustand und Zwischenspeicher
  gehören ihm allein, getrennt von der Prüfung in `kernel/ext4.tmxl`.
- `kernel/vfs.tmxl` – `/mnt` neben `/boot`: `vfs_mnt_rest` findet den
  Teil unter `/mnt`, solange eine Partition eingehängt ist; `boot_kind`,
  `boot_size`, `boot_read` und `boot_list` geben solche Pfade an den
  Leser, und `boot_mkdir`, `boot_remove` und `boot_write_file` lehnen
  sie mit `read-only file system` ab. `vfs_boot` gilt für beide, also
  lehnt jeder Befehl, der nur auf TamFS wirkt, `/mnt` ab wie `/boot`
  und nennt den richtigen Pfad.
- `kernel/shell.tmxl` – `mount [<partition>]` und `umount`; die Liste
  eines Verzeichnisses unter `/mnt` geht Eintrag für Eintrag, so dass
  auch ein großes passt; `ls /` zeigt `mnt/`; `shrink` lehnt eine
  eingehängte Partition ab. Vor jedem Befehl setzt die Shell
  `mnt_allowed` darauf, ob der Nutzer der Sitzung ein Admin ist.
- `kernel/fat.tmxl` – die Fehlercodes `FAT_E_READ_ONLY`,
  `FAT_E_NO_MOUNT`, `FAT_E_DAMAGED`, `FAT_E_UNSUPPORTED` und
  `FAT_E_NOT_FILE` mit ihren Texten, weil die Shell `/mnt` und `/boot`
  gleich meldet.

## Der Leser

- **Einhängen.** Der Superblock bei Byte 1024 der Partition muss die
  Kennung `0xEF53` tragen, eine Blockgröße von 1 bis 64 KiB, eine
  Inode-Größe als Zweierpotenz von 128 bis 1024, eine Deskriptorgröße
  als Zweierpotenz (32 ohne `64bit`) und eine Blockzahl, die in die
  Partition passt. Die inkompatiblen Funktionen Kompression,
  `journal_dev`, `meta_bg` und `dirdata` lehnen ab; `needs_recovery`
  wird genannt. Das Wurzelverzeichnis, Inode 2, muss sich als
  Verzeichnis lesen lassen.
- **Inodes.** Der Deskriptor der Gruppe des Inodes nennt die
  Inode-Tabelle; ein Block Deskriptoren und ein Block der Tabelle
  bleiben zwischengespeichert. Mit `metadata_csum` deckt die Prüfsumme
  den ganzen Inode ab, seine Prüfsummenfelder als null gezählt, gesät
  aus der UUID oder `s_checksum_seed` und aus Nummer und Generation des
  Inodes, wie in der Prüfung.
- **Abbildung.** Mit dem Merkmal `extents` wird der Baum vom Inode bis
  zum Blatt mit dem logischen Block durchlaufen, höchstens fünf Ebenen;
  ein ungeschriebener Extent und eine Lücke lesen sich als Nullen. Der
  zuletzt gefundene Blatt-Extent bleibt gemerkt, so dass eine Datei, der
  Reihe nach gelesen, den Baum einmal je Extent durchläuft. Ohne das
  Merkmal werden die 12 direkten Blöcke und die einfach, doppelt und
  dreifach indirekten Blöcke von ext2 und ext3 verfolgt.
- **Dateien.** Ein Lesen kopiert Block für Block bis zur Größe des
  Inodes. Inline-Daten und das Merkmal für Verschlüsselung antworten
  `not supported`.
- **Verzeichnisse.** Die Einträge jedes Datenblocks werden der Reihe
  nach durchlaufen; Einträge mit Inode 0, `.` und `..` werden
  übersprungen. Das deckt indizierte Verzeichnisse ab, deren Index in
  Einträgen liegt, die der Durchlauf überspringt. Ein Eintrag, dessen
  Länge nicht in seinen Block passt, antwortet `damaged`.
- **Links.** Ein Ziel unter 60 Byte steht im Inode, wo sonst die
  Blockliste stünde; ein längeres wird als Dateiinhalt gelesen. Links
  werden gezeigt, nie verfolgt.

## Tests

- `kernel/tests/mnt_test.tmxl` auf dem ext4-Fixture von M24b
  (`kernel/tests/data/ext4.idx`/`.dat`): Ablehnungen vor und beim
  Einhängen, die Pfadschicht mit und ohne Einhängen, nur Admins, Arten
  und Größen, eine Datei mit einem Block, eine mit 300 Blöcken, gelesen
  am letzten Block, in der Mitte und über eine Blockgrenze, eine dünn
  belegte Datei, deren Lücken sich als Nullen lesen, ein Verzeichnis und
  ein Link, die keine Datei sind, Listen mit Größen, beiden symbolischen
  Links und allen 120 Einträgen des indizierten Verzeichnisses, die
  Ersatzliste von `boot_list`, abgelehnte Schreibversuche, ein
  gekipptes Byte in einem Inode, das seine Prüfsumme findet, `meta_bg`
  abgelehnt, und `/mnt` nach `umount` wieder TamFS.
- `scripts/mount-test.ps1` auf `tamxos-next`: Der Helfer aus
  `docker/dualboot/` baut die Debian-Testplatte als `sd0`; das laufende
  TamXOs hängt `sd0p1` ein und muss `/etc/os-release` zeigen wie
  `debugfs`, die 400 Einträge eines indizierten Verzeichnisses, die
  Größe einer Datei und einen symbolischen Link wie `debugfs` sie nennt,
  und den `MZ`-Kopf des Kernels über `hexdump`; `write` und `cd` unter
  `/mnt` werden abgelehnt, `umount` gibt `/mnt` zurück, und
  `e2fsck -fn` findet das Dateisystem weiter sauber.
