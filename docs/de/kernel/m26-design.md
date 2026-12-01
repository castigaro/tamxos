# M26 – NTFS lesen

Eine Windows-Partition erscheint schreibgeschützt unter `/mnt/<name>`
(ADR 0039). Sicht des Nutzers: `mount` in
[shell.md](../guide/shell.md#mount-partition-name-keep).

## Teile

- `kernel/ntfs.tmxl` – der Leser: Bootsektor, MFT-Einträge, Runs,
  Attributlisten, Verzeichnisindizes, Namen, Links und die Aufrufe der
  Pfadschicht.
- `kernel/mounts.tmxl` – NTFS-Kandidaten am OEM-Namen `NTFS    ` des
  Bootsektors, mit der Seriennummer als Kennung und dem Label aus
  `$Volume`; die Art `ntfs` in `/etc/mounts`; der Grund für
  schreibgeschützt seit M27 von `ntfsw_probe`
  (`docs/kernel/m27-design.md`).
- `kernel/vfs.tmxl` – `vfs_rd_*` schicken Pfade eines ext- oder
  NTFS-Mounts an seinen Leser; Änderungen auf NTFS werden abgelehnt.
- `kernel/shell.tmxl` – Listen gehen über `vfs_rd_*`; `mount` warnt vor
  einem Volume im Ruhezustand oder mit Dirty-Flag.

## Das Volume

- **Bootsektor.** Bytes je Sektor (512 bis 4096), Sektoren je Cluster
  (eine Zweierpotenz, oder 2 hoch dem negierten Wert über 0x80), die
  Sektoren insgesamt, der erste Cluster der MFT und die Größen eines
  Eintrags und eines Indexblocks aus ihren Größencodes (Cluster, wenn
  positiv, sonst 2 hoch dem negierten Wert).
- **MFT.** Die ersten Einträge werden über einen Run von 16 Einträgen am
  Cluster der MFT gelesen; Eintrag 0, `$MFT`, liefert dann die Runs der
  ganzen Tabelle. Jeder Eintrag und jeder Indexblock bekommt seine
  Update-Sequenz angewandt: Die letzten zwei Bytes jedes 512-Byte-Sektors
  müssen die Sequenznummer tragen und bekommen ihre gesicherten Bytes
  zurück.
- **Attribute.** Ein residenter Wert wird kopiert, ein nicht residenter
  liefert seine Run-Liste: je Run eine Länge und ein vorzeichenbehafteter
  Abstand zum letzten Cluster, ein Abstand von null Bytes bedeutet ein
  Loch. Datengröße und initialisierte Größe kommen aus dem Stück, das bei
  VCN 0 beginnt; Bytes hinter der initialisierten Größe lesen sich als
  Nullen.
- **Attributlisten.** Hat ein Eintrag `$ATTRIBUTE_LIST`, kommen die
  Stücke eines Streams aus jedem Eintrag, den sie nennt, in
  VCN-Reihenfolge; der Index-Root eines großen Verzeichnisses kann so in
  einem anderen Eintrag liegen.
- **Zustand.** Das Dirty-Flag in den Informationen von `$Volume` und die
  ersten vier Bytes von `hiberfil.sys` (`hibr` oder `wake`, ohne Groß-
  und Kleinschreibung) setzen `ntfs_dirty` und `ntfs_hibernated` für die
  Warnung von `mount`.

## Verzeichnisse

- **Durchlauf.** `ntfs_dir_start` nimmt den Index-Root von `$I30` und,
  wenn die Wurzel Kinder hat, die Runs der Index-Allocation;
  `ntfs_dir_step` durchläuft den B-Baum der Reihe nach mit einem Stapel
  von bis zu acht Ebenen: Ein Eintrag mit Kind wird zuerst betreten, der
  letzte Eintrag eines Knotens führt nur zu seinem Kind. Indexblöcke
  liegen bei VCN mal Clustergröße, oder mal 512, wenn ein Block kleiner
  als ein Cluster ist.
- **Einträge.** Jeder Schlüssel ist ein `$FILE_NAME`: die Nummer des
  Eintrags in den unteren 48 Bit der Referenz, der Name in UTF-16 und
  sein Namensraum. Listen lassen DOS-Namen (Namensraum 2) und Einträge
  unter 24 weg; eine Suche nimmt jeden Namen und vergleicht
  ASCII-Buchstaben ohne Groß- und Kleinschreibung.
- **Zeilen.** Wie der ext-Leser sie schreibt: `name größe` mit der Größe
  aus dem eigenen `$DATA` des Eintrags, `name/` und `name -> ziel` für
  einen symbolischen Link (Tag `0xA000000C`) oder eine Junction
  (`0xA0000003`), das Ziel ist der Anzeigename.

## Dateien

`ntfs_data_open` ordnet das unbenannte `$DATA` eines Eintrags einmal für
Lesen in Stücken zu. Ein anderer Reparse-Punkt als ein Link oder CompactOS
und Verschlüsselung antworten `not supported`; komprimierte und
CompactOS-Dateien werden gelesen, wie M26f es beschreibt
(`docs/kernel/m26f-design.md`). Ganze Cluster in Folge
werden mit einem Aufruf gelesen; Löcher und der Teil hinter der
initialisierten Größe sind Nullen.

## Tests

- `kernel/tests/ntfs_test.tmxl` auf dem Fixture aus
  `docker/dualboot/make-ntfs-fixture.sh` (mkntfs und ntfs-3g): der Scan
  mit Label und Seriennummer, das Einhängen und der Ruhezustand, eine
  residente Datei über ihren Namen in anderer Schreibung, ein harter Link,
  Umlaute, Dateien mit 300 und 320 Clustern in 126 Stücken, ein Loch, ein
  Verzeichnis mit 300 Namen, dessen Index-Root über eine Attributliste in
  einem anderen Eintrag liegt, ein symbolischer Link, wie Windows ihn
  anlegt, die ausgelassenen Systemdateien, komprimierte und
  CompactOS-Dateien (M26f), abgelehnte Änderungen und das Admin-Recht.
- `scripts/ntfs-test.ps1` (`tamxos-next`): eine NTFS-Platte von ntfs-3g
  als `nvme0` mit einem Windows im Ruhezustand; `mount` mit Label und
  Warnung, ein Name ohne Groß- und Kleinschreibung, 500 Einträge,
  Umlaute, eine Kopie von 12 MB nach TamFS mit der Prüfsumme von
  `ntfscat`, abgelehnte Änderungen und das danach unveränderte Volume.

## Hinweise aus späteren Runden

- Ein NTFS-Mount ist die Art `MOUNTS_KIND_NTFS` von
  `kernel/mounts.tmxl`.
- Die Fixture ist `kernel/tests/data/ntfs.idx` und `ntfs.dat`;
  `scripts/ntfs-test.ps1` bekommt seine Platte von `make-disk.sh
  ntfs-build` in `docker/dualboot/`. Beide starten den Helfer mit FUSE
  für ntfs-3g: `--device /dev/fuse --cap-add SYS_ADMIN --security-opt
  apparmor=unconfined`.
