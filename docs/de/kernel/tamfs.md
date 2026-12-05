*Deutsche Fassung von [docs/kernel/tamfs.md](../../kernel/tamfs.md); das englische Original ist maßgeblich.*

# TamFS 3 – das Format auf der Platte

TamFS 3 ist seit M17 das Dateisystem von TamXOs (ADR 0026), umgesetzt in
`kernel/fs.tmxl` mit dem Journal und der Prüfung in `kernel/fsjournal.tmxl`
und den Verzeichnishelfern in `kernel/fsdir.tmxl`. Es ist TamFS 2 aus M16
(ADR 0023) plus ein Metadaten-Journal und wandelt TamFS 2 und das flache
TamFS 1 aus M6a an Ort und Stelle um. Das Dateisystem liegt auf der
unverschlüsselten Platte oder im optionalen verschlüsselten Volume von
`kernel/crypt.tmxl`, dessen Format am [Ende dieser
Seite](#das-verschlüsselte-volume) steht. Diese Seite beschreibt die
Formate und die Regeln, die sie konsistent halten; die Sicht des Nutzers
steht in [docs/de/guide/files.md](../guide/files.md) und
[docs/de/guide/disk.md](../guide/disk.md). Wo diese Seite und der Code
voneinander abweichen, hat der Code recht.

## Plattenlayout

Seit M19 (ADR 0029) ist die Platte eine GPT-Platte, die über ein BIOS
und über UEFI bootet. `kernel/gpt.tmxl` liest und schreibt die
Partitionstabelle; die Einzelheiten stehen in
[m19-design.md](m19-design.md). Seit M20 (ADR 0030) ist „die Platte“ die
Root-Platte, die `kernel/blkdev.tmxl` wählt – die virtio-Platte, eine
SATA- oder eine NVMe-Platte –, und Layout und Formate sind auf jeder
gleich; `install-disk` kopiert sie roh auf eine andere Platte
([m20-design.md](m20-design.md)).

| Sektoren | Inhalt |
| --- | --- |
| 0 | schützender MBR mit Stage 1 |
| 1–33 | primäre GPT: Header, 128 Einträge |
| 34–8191 | BIOS-Boot-Partition: Stage 2, der Kernel, die Installationsmarke in 8191 |
| 8192 – … | TamFS-Partition: das Dateisystem, unverschlüsselt oder im verschlüsselten Volume |
| auf 2048 ausgerichtet | EFI-Systempartition (ESP), FAT32, 73728 Sektoren (36 MiB) |
| letzte 33 | Backup-GPT |

- Die TamFS-Partition hat die Typ-GUID
  `54616D58-4F53-5446-5333-000000000001`. `gpt_window` richtet das
  Dateisystem auf sie aus: `fs_set_base(gpt_fs_start)` und `blk_sectors`
  auf ihr Ende. So sehen Dateisystem und Volume genau ihre Partition, und
  alles davor und dahinter (Boot-Bereich, ESP, Backup-GPT) geht
  unverschlüsselt am Volume vorbei.
- Eine Platte ohne GPT behält das Layout von M16 bis M18: das
  Dateisystem von Sektor 8192 bis zum Ende des Geräts.
- **Neue Platten.** Auf einer leeren Platte mit der Stage 1 von TamXOs in
  Sektor 0 schreibt der erste Start das volle Layout: die ESP am Ende,
  TamFS von 8192 bis zu ihr. Nur die virtio-Platte des Containers wird
  aus dem leeren Zustand eingerichtet; eine leere SATA- oder NVMe-Platte
  wird nie zur Root. Dann wird das Dateisystem wie bisher
  formatiert, und die ESP ebenso (`esp: formatted`).
- **Migration.** Auf einer Platte des alten Layouts mit einem Dateisystem
  oder Volume lässt TamXOs den TamFS-Bereich genau dort, wo er liegt,
  `[8192, Geräteende)`, und schreibt nur eine primäre GPT, die ESP und
  Backup hinter das Ende des Geräts legt (`gpt: written; the disk must
  grow to <n> sectors for the ESP`). Im Container vergrößert
  `run-qemu.sh` die Plattendatei beim nächsten Start passend, und der
  Boot danach schreibt das Backup (`gpt: backup written, esp ready`) und
  formatiert die ESP. Kein Sektor des Dateisystems oder des Volumes
  bewegt sich. Auf echter Hardware kann die Platte nicht wachsen; sie
  behält ihr TamFS ohne ESP.
- TamXOs schreibt eine GPT nur, wenn Sektor 0 seine eigene Stage 1 des
  neuen Layouts enthält (Bytes 0x1BE–0x1FD null). Eine fremde Platte oder
  ein Boot-Bereich, der noch das alte Layout hat, bleibt unberührt.

## Überblick

- Blöcke zu 4 KiB. Das Dateisystem beginnt beim ersten Sektor der
  TamFS-Partition, 8192 (4 MiB) der Root-Platte, Block `n` liegt also
  bei Sektor `8192 + 8n`. `fs_format` gibt ihm den Rest der Partition
  oder die Volume-Blöcke eines verschlüsselten Volumes, höchstens
  2^32 − 1 Blöcke, da Blocknummern als `u32` gespeichert werden.
- Block 0 enthält den Superblock, die Blöcke 1 bis `bitmap_blocks` die
  Block-Bitmap, alles dahinter ist der Datenbereich. Die Inode-Tabelle,
  Verzeichnisse, indirekte Extent-Blöcke, das Journal und Dateidaten werden
  alle über die Bitmap aus dem Datenbereich vergeben.
- Die Inode-Tabelle ist selbst eine Datei, deren Inode im Superblock liegt.
  Inode `n` sind die 128 Bytes ab Byte `n · 128` dieser Datei. Inode 0 ist
  reserviert, Inode 1 ist das Wurzelverzeichnis.
- Eine Datei bildet ihre Blöcke über Extents ab: 8 im Inode, bis zu 341
  weitere in einem indirekten Extent-Block.
- Ein Verzeichnis ist eine Datei aus 64-Byte-Einträgen.
- Alle Ganzzahlen sind Little-Endian. Die Layouts unten sind die Records
  `TamSuper`, `TamInode`, `TamExtent` und `TamDirEntry` aus `kernel/fs.tmxl`,
  `TamJournalHead` aus `kernel/fsjournal.tmxl` sowie `CryptHeader` und
  `CryptEntry` aus `kernel/crypt.tmxl`, die kein Padding haben.

## Superblock

Block 0. Der Rest des Blocks nach Byte 256 ist null.

| Offset | Größe | Feld | Inhalt |
| --- | --- | --- | --- |
| 0 | 8 | `magic` | `TAMFS003` (`TAMFS002` auf einer TamFS-2-Platte) |
| 8 | 8 | `block_count` | Blöcke des Dateisystems, Superblock eingeschlossen |
| 16 | 8 | `bitmap_block` | immer 1 |
| 24 | 8 | `bitmap_blocks` | `ceil(block_count / 32768)`; TamFS 3 kann nach `fs_tail_free` mehr behalten |
| 32 | 8 | `data_block` | erster Block des Datenbereichs, `1 + bitmap_blocks` |
| 40 | 8 | `root` | Inode des Wurzelverzeichnisses, immer 1 |
| 48 | 8 | `generation` | bei jedem Einhängen erhöht und geschrieben |
| 56 | 8 | `journal_start` | erster Block des Journals; 0 bei TamFS 2 |
| 64 | 8 | `journal_blocks` | Länge des Journals in Blöcken, 0 für keines |
| 72 | 8 | `journal_head` | Journal-Block, an dem die Wiederherstellung beginnt |
| 80 | 8 | `journal_seq` | Folgenummer des am Kopf erwarteten Eintrags |
| 88 | 40 | `reserved` | null |
| 128 | 128 | `table` | der Inode der Inode-Tabelle (Art 1, Datei) |

`fs_mount` akzeptiert den Superblock nur, wenn:
- die Magic-Zahl eine der beiden ist und die Blöcke auf das Gerät passen;
- `bitmap_block` und `root` diese Werte haben, `bitmap_blocks`
  `block_count` abdeckt (bei TamFS 2 genau) und `data_block`
  `1 + bitmap_blocks` ist und unter `block_count` liegt;
- der Tabellen-Inode eine Datei ist, deren Größe ein von null verschiedenes
  Vielfaches von 4096 ist und die höchstens 349 Extents hat, und Inode 1
  ein Verzeichnis ist;
- ein Journal mindestens 32 Blöcke hat, im Datenbereich innerhalb des
  Dateisystems liegt und sein Kopf nicht hinter seinem Ende liegt.

Eine Platte, die das nicht besteht, bleibt ausgehängt. `kmain` formatiert
nur einen leeren Bereich ([unten](#format)); alles andere wird als
`kernel: file system unknown` gemeldet, und TamXOs startet ohne
Dateisystem.

## Block-Bitmap

Ein Bit je Block des Dateisystems, gesetzt für einen belegten Block. Block
`b` ist Bit `b mod 8` (niederwertigstes zuerst) von Byte `(b mod 32768) / 8`
in Bitmap-Block `b / 32768`. Der Superblock, die Bitmap-Blöcke und das
Journal sind als belegt markiert und werden nie freigegeben; die Vergabe
gibt nur Blöcke des Datenbereichs heraus.

## Inode

128 Bytes, in der Inode-Tabelle und, für die Tabelle selbst, im Superblock.

| Offset | Größe | Feld | Inhalt |
| --- | --- | --- | --- |
| 0 | 1 | `kind` | 0 frei, 1 Datei, 2 Verzeichnis |
| 1 | 1 | `mode` | Rechte-Bits: Eigentümer Lesen, Schreiben, Durchsuchen in den Bits 5–3, andere in den Bits 2–0 |
| 2 | 2 | `extents` | benutzte Extents, 0 bis 349 |
| 4 | 4 | `owner` | Nutzernummer; 0 ist das System |
| 8 | 8 | `size` | Bytes |
| 16 | 8 | `stamp` | `fs_clock` bei der letzten Änderung des Inhalts |
| 24 | 4 | `parent` | Inode des Verzeichnisses, das den Eintrag enthält; der Elternteil der Wurzel ist 1 |
| 28 | 4 | `indirect` | Block des indirekten Extent-Blocks, 0 für keinen |
| 32 | 96 | `ext` | 8 Extents zu 12 Bytes |

- Ein freier Inode ist ganz null. `fs_ialloc` nimmt den niedrigsten freien
  Slot über 1, nullt ihn und setzt Art, den Standardmodus (`64` für eine
  Datei, `75` für ein Verzeichnis, oktal), die Nutzernummer des Aufrufers
  als Eigentümer, den Stamp und den Elternteil.
- `fs_clock` ist im Kernel `arch_ticks`: Timer-Ticks seit dem Start bei
  100 Hz, keine Uhrzeit.
- `parent` wird beim Anlegen und Verschieben gepflegt; die Pfadauflösung
  behandelt `..` textuell und liest es nicht. Der Tabellen-Inode hat
  Eigentümer 0, Modus 0 und Elternteil 0.

## Extents

| Offset | Größe | Feld | Inhalt |
| --- | --- | --- | --- |
| 0 | 4 | `logical` | erster Dateiblock, den der Extent abbildet |
| 4 | 4 | `start` | erster Geräteblock |
| 8 | 4 | `count` | Zahl der Blöcke |

- Extents sind nach `logical` sortiert und überlappen nicht. Dateiblöcke,
  die kein Extent abdeckt, sind Löcher und lesen sich als Nullen; das
  Vergrößern einer Datei mit `fs_truncate` oder ein Schreiben hinter ihr
  Ende hinterlässt solche Löcher.
- Die Extents 0 bis 7 liegen im Inode. Die Extents 8 bis 348 liegen im
  indirekten Extent-Block, 341 zu 12 Bytes ab Offset 0; seine letzten vier
  Bytes sind ungenutzt. Der indirekte Block wird vergeben, wenn der neunte
  Extent gebraucht wird, und freigegeben, wenn die Extents wieder in den
  Inode passen.
- Wird ein Block angehängt, der den letzten Extent auf dem Gerät fortsetzt,
  wächst der Extent; zwei benachbarte Extents, die einander fortsetzen,
  werden zusammengelegt. Ein Extent umfasst höchstens 2^24 Blöcke.
- Eine Datei hat höchstens 2^24 Blöcke, 64 GiB (`FS_MAX_SIZE`), in
  höchstens 349 Extents. Ein Schreiben, das mehr bräuchte, scheitert mit
  `FS_E_NO_SPACE`.

## Inode-Tabelle

Die Tabelle ist die Datei, die `table` im Superblock beschreibt. Ihre Größe
ist immer ein Vielfaches von 4096, 32 Inodes je Block. Ist kein Inode frei,
hängt `fs_table_grow` genullte Blöcke an: so viele, wie die Tabelle schon
hat, höchstens 64 auf einmal, oder einen, wenn der freie Platz knapp ist.
Die Tabelle schrumpft nie, und freigegebene Inodes werden ab der
niedrigsten Nummer wiederverwendet. Eine frisch formatierte Platte hat
einen Tabellenblock, den ersten Block des Datenbereichs, mit der Wurzel in
Slot 1.

## Verzeichnisse

Ein Verzeichnis ist eine Datei aus 64-Byte-Einträgen, 64 je Block:

| Offset | Größe | Feld | Inhalt |
| --- | --- | --- | --- |
| 0 | 4 | `inode` | Inode des Eintrags; 0 markiert einen freien Slot, der ganz null ist |
| 4 | 1 | `kind` | 1 Datei, 2 Verzeichnis, gleich der des Inodes |
| 5 | 1 | `len` | Länge des Namens, 1 bis 58 |
| 6 | 58 | `name` | der Name, hinter `len` Bytes mit Nullen aufgefüllt |

- Namen dürfen jedes Byte außer `/` und Null enthalten; `.` und `..` können
  keine Namen sein, da die Pfadnormalisierung sie verbraucht. Pfade haben
  höchstens 255 Bytes.
- Es gibt keine Einträge `.` und `..`. Die Größe des Verzeichnisses ist 64
  Bytes mal der Zahl der Slots bis einschließlich des letzten benutzten;
  freie Slots davor bleiben.
- Ein neuer Eintrag nimmt den ersten freien Slot oder einen neuen Slot am
  Ende. Das Freigeben des letzten Slots verkleinert das Verzeichnis über
  alle freien Slots an seinem Ende hinweg und gibt die Blöcke hinter der
  neuen Größe frei.
- Einträge bleiben in Slot-Reihenfolge, und `fs_list` meldet sie in dieser
  Reihenfolge. `fsdir_list`, das SFTP benutzt, stellt die Verzeichnisse
  nach Namen sortiert voran und dann die Dateien in Slot-Reihenfolge.

## Vergabe

`fs_alloc(goal, want)` nimmt in dieser Reihenfolge: den Zielblock, also den
Block, der den Extent der Datei fortsetzen würde, wenn er frei ist; sonst
den Anfang des ersten freien Laufs von `want` Blöcken (höchstens 256)
innerhalb von 65536 Blöcken ab einer Next-Fit-Position; sonst den ersten
gefundenen freien Block. Ein Lauf hält eine Datei, die in einem Zug
geschrieben wird, in einem Extent.

Bevor ein Aufruf etwas ändert, prüft er, dass die Datenblöcke, die neuen
Verzeichnisblöcke, ein möglicher indirekter Block und ein Wachstum der
Inode-Tabelle in die freien Blöcke passen, und scheitert sonst mit
`FS_E_NO_SPACE`, sodass ein Schreiben, das nicht passt, das Dateisystem
unverändert lässt.

## Rechte

`fs_as(uid, admin)` setzt die Berechtigung für jeden folgenden Aufruf, und
`fs_as_system()` kehrt zu Nutzer 0 zurück; die Shell, scp, SFTP und die
Compiler-Befehle setzen sie für ihre Sitzung, bevor sie handeln. Nutzer 0
und Admins bestehen jede Prüfung. Alle anderen werden gegen die
Eigentümer-Bits geprüft, wenn ihnen der Inode gehört, sonst gegen die Bits
der anderen:

- eine Datei lesen braucht Lesen; sie schreiben oder kürzen braucht
  Schreiben;
- einen Eintrag anlegen, löschen oder umbenennen braucht Schreiben auf
  seinem Verzeichnis;
- ein Verzeichnis auflisten braucht Lesen;
- jedes Verzeichnis entlang eines Pfades braucht Durchsuchen;
- `fs_chmod` braucht den Eigentümer oder einen Admin, `fs_chown` einen
  Admin.

`fs_write`, `fs_truncate` und `fs_rename` legen fehlende Verzeichnisse
unterwegs an, im Besitz des Aufrufers mit Standard-Bits, nachdem sie
Schreiben auf dem tiefsten vorhandenen Verzeichnis geprüft haben. `fs_stat`
braucht nur Durchsuchen entlang des Pfades, sodass Größen und Eigentümer
ohne Leserecht sichtbar sind; `fs_size` braucht Lesen. `fs_count` und
`fs_name` durchlaufen nur Verzeichnisse, die der Aufrufer auflisten und
durchsuchen darf.

Fehlschläge hinterlassen einen Code für `fs_error()`: `FS_E_NOT_FOUND`,
`FS_E_DENIED`, `FS_E_EXISTS`, `FS_E_NOT_EMPTY`, `FS_E_NO_SPACE`,
`FS_E_NOT_DIR`, `FS_E_IS_DIR`, `FS_E_NAME`, `FS_E_IO`, deren Texte
`fs_error_text` liefert ("no such file or directory" und so weiter). Eine
Änderung, die mehr Metadatenblöcke braucht, als eine Transaktion fasst,
scheitert ebenfalls mit `FS_E_NO_SPACE`. Die Prozeduren selbst sind in
[m16-design.md](m16-design.md#tamfs-2-agent-f-kernelfstmxl-kernelfsdirtmxl-ihre-tests)
und [m17-design.md](m17-design.md#das-journal-und-tamfs-3-agent-b-kernelfstmxl-eventuell-kernelfsjournaltmxl-tests)
aufgeführt.

## Transaktionen

Jede öffentliche Prozedur beginnt mit `fs_begin` und endet mit `fs_end` oder
`fs_done`. Der Superblock, ein Bitmap-Block, ein Inode-Tabellen-Block und
ein indirekter Extent-Block werden während eines Aufrufs
zwischengespeichert. An seinem Ende übergibt `fs_sync` sie der laufenden
Transaktion, in der Reihenfolge Bitmap, indirekter Block, Tabellenblock,
Superblock, und schreibt sie fest; so liegt jede Änderung auf der Platte,
wenn der Aufruf zurückkehrt. Ein Aufruf ist eine Transaktion: `fs_write`,
`fs_truncate`, `fs_delete`, `fs_rename`, `fs_mkdir`, `fs_rmdir`,
`fs_chmod`, `fs_chown`, das Upgrade auf TamFS 3 und `fs_tail_free`.

- **Metadaten** laufen durch die Transaktion: der Superblock, die Bitmap,
  die Inode-Tabelle, indirekte Extent-Blöcke, Verzeichnisblöcke und das
  genullte Ende des letzten Blocks, den `fs_truncate` behält.
- **Dateidaten** werden sofort an ihren Heimatblock geschrieben, vor dem
  Festschreiben (Ordered Mode). Ein Absturz lässt daher nie Metadaten
  zurück, die auf nie geschriebene Blöcke zeigen. Das Überschreiben
  vorhandener Daten ist nicht atomar: Nach einem Absturz kann die Datei
  teils alten, teils neuen Inhalt haben.
- Ein Datenblock läuft stattdessen durch die Transaktion, wenn ein Absturz
  sonst überschreiben könnte, was festgeschriebene Metadaten noch nennen:
  ein Block, der schon in der Transaktion ist, ein Block, den die
  Transaktion freigegeben hat (32 Läufe freigegebener Blöcke werden gemerkt;
  darüber hinaus geht jedes Datenschreiben der Transaktion ins Journal),
  und ein Block des neuesten Eintrags im Journal.
- Eine Transaktion fasst höchstens 126 Blöcke oder die Länge des Journals
  minus 2. Eine größere Änderung wird dort geteilt, wo das Dateisystem
  zwischen zwei Schritten konsistent ist (`fs_tx_point`):
  - `fs_write` arbeitet in Schritten zu 16 Blöcken;
  - das Freigeben von Blöcken geht in Schritten von höchstens 32768
    Blöcken oder 8 Extents;
  - jedes Verzeichnis, das `fs_create_path` unterwegs anlegt, beendet
    einen Schritt.

  Die Schritte werden festgeschrieben, sobald sie eine halbe Transaktion
  füllen. Ein Absturz behält dann einen Anfang der Änderung: Ein langes
  Schreiben behält seinen ersten Teil, ein Kürzen oder Löschen hört mit
  einer kleineren Datei auf.
- Eine Transaktion aus einem Block, der sich von seiner Heimat in höchstens
  einem Sektor unterscheidet, wird an Ort und Stelle geschrieben, da ein
  Sektorschreiben atomar ist, und braucht keinen Eintrag.

Lesezugriffe laufen über einen Block-Cache, direkt abgebildet nach
Sektor: eine statische Basis aus 256 Blöcken (1 MiB), aus Frames in
Zweierpotenzen bis zu einem Hundertstel des RAMs vergrößert und bei
Gelb auf die Basis zurückgesetzt (ADR 0077); ein Block der laufenden Transaktion wird aus der
Transaktion gelesen. Ein Schreiben an die Heimat geht zuerst an das Gerät
und dann in den Cache; Journal-Schreibvorgänge umgehen den Cache. Nach
einem fehlgeschlagenen Gerätezugriff verwirft der Aufruf jeden
zwischengespeicherten Block und die offene Transaktion, lädt den Zustand
mit Wiederherstellung neu von der Platte und scheitert mit `FS_E_IO`;
scheitert das Neuladen, wird das Dateisystem ausgehängt.

Auf einer TamFS-2-Platte, die kein Journal bekommen hat, werden Metadaten
wie vor M17 an Ort und Stelle geschrieben, und ein Absturz zwischen den
Schreibvorgängen eines Aufrufs kann Bitmap, Inodes und Verzeichnisse aus
dem Takt lassen.

## Journal

Das Journal ist ein Lauf aus `journal_blocks` Blöcken ab `journal_start`.
`fs_journal_size` gibt einem Dateisystem 1/64 seiner Blöcke, mindestens 256
und höchstens 8192, aber nie mehr als 1/8 der Blöcke; unter 32 Blöcken
bekommt es keines. Die 64-MiB-Platte des Containers hat 256.

Ein Eintrag belegt `n + 2` aufeinanderfolgende Journal-Blöcke für eine
Transaktion aus `n` Blöcken, `1 <= n <= 126`:

| Block | Inhalt |
| --- | --- |
| Deskriptor | ein `TamJournalHead` mit der Magic-Zahl `TAMJDESC`, dann die `n` Heimat-Blocknummern als `u64` ab Byte 24; dahinter null |
| `n` Abbilder | die neuen Inhalte der Heimatblöcke, in der Reihenfolge der Liste |
| Commit | ein `TamJournalHead` mit der Magic-Zahl `TAMJCOMT`, demselben `seq` und `count`, dann ab Byte 24 der SHA-256 über die ersten `24 + 8n` Bytes des Deskriptors und die `n` Abbilder; dahinter null |

`TamJournalHead`:

| Offset | Größe | Feld | Inhalt |
| --- | --- | --- | --- |
| 0 | 8 | `magic` | `TAMJDESC` oder `TAMJCOMT` |
| 8 | 8 | `seq` | Folgenummer des Eintrags, eins mehr als die des Eintrags davor |
| 16 | 8 | `count` | `n`, die Zahl der Abbilder |

Ein Festschreiben (`fs_tx_commit`):

1. Passt der Eintrag nicht hinter die aktuelle Position, beginnt das
   Journal von vorn: Der Superblock an seiner Heimat bekommt zuerst den
   Kopf 0 mit der aktuellen Folgenummer, dann beginnt der Eintrag bei
   Block 0 des Journals.
2. Deskriptor, Abbilder und Commit-Block werden geschrieben, 64 Blöcke je
   Geräteanfrage.
3. Die Abbilder werden an ihre Heimat geschrieben, der Superblock zuerst,
   sodass ein Upgrade auf TamFS 3 nie halb umgeschaltet bleibt. Das ist der
   Checkpoint.
4. Die Position rückt hinter den Eintrag, und die Folgenummer wächst um
   eins. Die Heimatblöcke dieses neuesten Eintrags werden gemerkt: Ein
   Schreiben an Ort und Stelle in einen von ihnen rückt zuerst den an der
   Heimat gespeicherten Kopf hinter den Eintrag, sodass die
   Wiederherstellung nie ein älteres Abbild darüber spielt.

Da der Checkpoint sofort auf das Festschreiben folgt, kann nur der neueste
Eintrag seinen Heimatblöcken voraus sein. Die Wiederherstellung
(`fs_j_recover`, bei jedem Einhängen und jedem Neuladen):

1. Der Kette ab `journal_head` folgen: ein Deskriptor mit der erwarteten
   Folgenummer und einer passenden Anzahl und ein Commit-Block mit
   derselben Folgenummer und Anzahl, dann der nächste Eintrag.
2. Den letzten Eintrag der Kette prüfen: seinen SHA-256 und dass jeder
   Heimatblock im Dateisystem und außerhalb des Journals liegt. Ein
   Eintrag, der durchfällt, wird verworfen, und das nächste Festschreiben
   überschreibt ihn.
3. Ist der Eintrag vollständig und weicht einer seiner Heimatblöcke von
   seinem Abbild ab, die Abbilder erneut an ihre Heimat schreiben. Die
   Konsole meldet `fs: journal replayed 1 transaction`, und `disk` zählt
   es.
4. Das Einhängen rückt dann den Kopf hinter die Kette und schreibt ihn mit
   der neuen Generation, was jeden Eintrag erledigt.

## Format

`fs_format`:
1. Schreibt einen genullten Block 0, sodass ein halb geschriebenes
   Dateisystem nie eingehängt wird.
2. Nullt das Journal, das direkt hinter dem ersten Tabellenblock liegt.
3. Schreibt diesen Tabellenblock mit der Wurzel in Slot 1, einem
   Verzeichnis im Besitz von Nutzer 1, `tam`, mit den Bits `75`.
4. Schreibt die Bitmap, in der die Blöcke 0 bis zum Ende des Journals als
   belegt markiert sind.
5. Schreibt den Superblock: Magic-Zahl `TAMFS003`, Generation 0,
   `journal_head` 0 und `journal_seq` 1.
6. Hängt das neue Dateisystem ein.

`kmain` formatiert nur einen leeren Bereich. `fs_area_blank` liest den
ersten und den letzten 4-KiB-Block hinter dem Boot-Bereich am Cache vorbei,
und beide müssen ganz null sein. Auf einem verschlüsselten Volume sind das
der erste und der letzte Block des Volumes, die sich als Nullen lesen, bis
sie geschrieben werden. Jede andere Platte, die sich nicht einhängen lässt,
bleibt unberührt.

## Upgrade von TamFS 2

`fs_mount` hängt eine `TAMFS002`-Platte ein und ruft dann `fs_upgrade3`
auf:

1. Die Länge des Journals mit `fs_journal_size` berechnen und den ersten
   freien Lauf so vieler Blöcke im Datenbereich suchen.
2. Ohne einen solchen Lauf die Platte als TamFS 2 behalten und ohne Journal
   benutzen. Die Konsole meldet `fs: TamFS 2 kept without a journal, no
   free run of N blocks` oder `fs: TamFS 2 kept without a journal, the
   file system is too small for one`. Das nächste Einhängen versucht es
   erneut.
3. Den Lauf nullen, als belegt markieren und im zwischengespeicherten
   Superblock die Magic-Zahl `TAMFS003`, die Journal-Felder, Kopf 0 und
   Folgenummer 1 setzen.
4. Das als erste Transaktion des neuen Journals festschreiben: Der Eintrag
   geht ins Journal, dann der Superblock an seine Heimat, dann die Bitmap.

Absturzsicherheit:
- Ein Absturz, bevor der Eintrag vollständig ist, hinterlässt die
  TamFS-2-Platte; der genullte Lauf war frei.
- Ein Absturz, nachdem der Superblock seine Heimat erreicht hat,
  hinterlässt eine TamFS-3-Platte, deren Wiederherstellung den Eintrag
  wiederholt und so die Bitmap schreibt.
- Ein Gerätefehler endet mit `fs: upgrade of TamFS 2 to 3 failed` und
  einem Neuladen.

Bei Erfolg meldet die Konsole `fs: upgraded TamFS 2 to 3 (journal of N
blocks)`.

## Upgrade von TamFS 1

TamFS 1 (`TAMFS001`, M6a) hat dieselbe Blockgröße, dieselbe
Superblock-Position und dieselbe Bitmap bei Block 1, gefolgt von einer
festen Tabelle aus 256 Inodes in 8 Blöcken; jeder Inode enthält einen Namen
von bis zu 55 Bytes mit Schrägstrichen, 12 direkte Blocknummern und einen
indirekten Block aus 1024 Nummern. Seine Bitmap markiert jeden Block vor
seinem Datenbereich als belegt, die alte Inode-Tabelle eingeschlossen.
`fs_mount` findet die alte Magic-Zahl und ruft `fs_upgrade` auf:

1. Den alten Superblock gegen das TamFS-1-Layout prüfen; eine Abweichung
   gilt als kein Dateisystem.
2. Die Dateien zählen, die Verzeichnisse, die ihre Namen voraussetzen, und
   die Läufe aufeinanderfolgender Blöcke jeder Datei. Eine Datei aus mehr
   als 349 Läufen stoppt das Upgrade mit `fs: cannot upgrade TamFS 1 to 2:
   <name> lies in N pieces, at most 349 fit`.
3. Die Blöcke berechnen, die die neuen Metadaten brauchen – die
   Inode-Tabelle für Dateien, Verzeichnisse und die Wurzel, einen Block je
   Verzeichnis plus Platz für alle Einträge, einen indirekten Block je Datei
   mit mehr als 8 Läufen und einen Reserveblock –, und mit `fs: cannot
   upgrade TamFS 1 to 2: N free blocks needed, M free` stoppen, wenn die
   Bitmap weniger freie hat.
4. Den neuen Superblock nur im Speicher aufbauen, mit der alten Generation
   plus eins. Als Nutzer 1 mit Admin-Rechten die neue Inode-Tabelle
   vergrößern, die Wurzel einrichten und jede alte Datei hinzufügen: ihre
   Verzeichnisse werden gefunden oder angelegt, ihr Inode bekommt Extents, die
   auf die alten Datenblöcke zeigen, Löcher bleiben Löcher, die alte Größe
   und der alte Stamp bleiben. Eine Komponente `.` oder `..` bekommt ein
   führendes `_`; eine Datei, deren Name als Verzeichnis gebraucht wird,
   bekommt `~` angehängt, bis der Name frei ist. Jeder neue Block kommt aus
   der Bitmap, war also in TamFS 1 frei.
5. Die Bitmap, die indirekten Blöcke und die Tabelle ausschreiben, dann den
   neuen Superblock schreiben. Dieser Schreibvorgang ist der Umschalter.
6. Die alten indirekten Blöcke und die 8 Blöcke der alten Inode-Tabelle
   freigeben, die jetzt im Datenbereich liegen, erneut ausschreiben, `fs:
   upgraded TamFS 1 to 2 (N files, M directories)` melden und einhängen.
   Das Einhängen geht dann mit dem [Upgrade auf TamFS 3](#upgrade-von-tamfs-2)
   weiter.

Die Absturzsicherheit folgt aus der Reihenfolge:

- Vor Schritt 5 ist die Platte eine gültige TamFS-1-Platte: Ihr Superblock,
  ihre Inode-Tabelle und ihre Daten sind unberührt, und die neuen Strukturen
  liegen nur in Blöcken, die TamFS 1 nicht benutzte. Der nächste Start
  wandelt erneut um; Blöcke, die der unterbrochene Versuch als belegt
  markiert hat, bleiben belegt, ein Verlust an Platz, aber nicht an Daten.
- Nach Schritt 5 ist die Platte eine gültige TamFS-2-Platte. Ein Absturz,
  bevor Schritt 6 fertig ist, lässt die alte Tabelle und die alten
  indirekten Blöcke als belegt markiert.
- Eine Ablehnung in Schritt 2 oder 3 geschieht vor jedem Schreibvorgang. Ein
  Geräte- oder Vergabefehler in den Schritten 4 und 5 endet mit `fs: upgrade
  of TamFS 1 to 2 failed, the disk is unchanged`.

Nach einer Ablehnung oder einem Fehler scheitert das Einhängen. Der Bereich
ist nicht leer, also formatiert `kmain` ihn nicht (`kernel: file system
unknown`), und auch `fs_format` selbst weigert sich (`fs: not formatting a
TamFS 1 disk that could not be upgraded`). Der Kernel läuft ohne
Dateisystem, und ein Kernel von vor M16 kann die Platte noch lesen.

Ein Kernel von vor M16 kennt `TAMFS002` nicht, einer von vor M17 weder
`TAMFS003` noch das verschlüsselte Volume. Ein solcher Kernel kann die
Platte nicht einhängen und formatiert sie. Ein Deploy darf daher nie ein
älteres Bootstrap-Image auf eine umgewandelte Platte bringen; ein Kernel
von vor M19 kennt keine GPT, und sein Image des alten Layouts würde die
Partitionstabelle einer migrierten Platte überschreiben.

## Das verschlüsselte Volume

`kernel/crypt.tmxl` legt ein optionales verschlüsseltes Volume in den
Bereich hinter dem Boot-Bereich (ADR 0026). Es sitzt hinter den Hooks
`blk_read` und `blk_write` von `kernel/blk.tmxl`, sodass das Dateisystem
darüber ein gewöhnliches, kleineres Gerät sieht. Ein Bereich aus `a`
Blöcken zu 4 KiB (höchstens 2^32 − 1) ist von seinem Ende her rückwärts
aufgeteilt:

| Blöcke | Inhalt |
| --- | --- |
| `0` bis `v − 1` | die Volume-Blöcke; Block `n` liegt bei Sektor `8192 + 8n` |
| `v` bis `v + t − 1` | die Tag-Tabelle, `t = ceil((a − 1) / 65)` Blöcke |
| `a − 1` | der Header in seinem ersten Sektor; der Rest des Blocks ist null |

Das Volume hat `v = a − 1 − t` Blöcke, mindestens 64, und das Dateisystem
darauf hat `v` Blöcke. Die 64-MiB-Platte des Containers hat `a = 15360`,
`t = 237` und `v = 15122`, ein Mehraufwand von 1,6 %.

### Header

Der Record `CryptHeader`, 176 Bytes; der Rest des Sektors ist null.

| Offset | Größe | Feld | Inhalt |
| --- | --- | --- | --- |
| 0 | 8 | `magic` | `TAMCRYPT` |
| 8 | 4 | `version` | 1 |
| 12 | 4 | `cipher` | 1, ChaCha20-Poly1305 |
| 16 | 4 | `kdf` | 1, PBKDF2-HMAC-SHA256 |
| 20 | 4 | `flags` | 0 |
| 24 | 8 | `iterations` | PBKDF2-Iterationen, 160000 für einen neuen Header (etwa 1 s auf dem Heimserver) |
| 32 | 8 | `area_blocks` | `a` |
| 40 | 8 | `volume_blocks` | `v` |
| 48 | 8 | `tag_start` | erster Block der Tag-Tabelle, gleich `v` |
| 56 | 8 | `tag_blocks` | `t` |
| 64 | 16 | `salt` | der PBKDF2-Salt |
| 80 | 12 | `wrap_nonce` | die Nonce des verpackten Hauptschlüssels |
| 92 | 4 | `pad` | 0 |
| 96 | 32 | `wrapped_key` | der Hauptschlüssel, verschlüsselt |
| 128 | 16 | `wrap_tag` | das Tag des verpackten Schlüssels |
| 144 | 8 | `progress` | bisher verschlüsselte Volume-Blöcke; `v`, sobald das Volume vollständig ist |
| 152 | 8 | `seq` | bei jedem Schreiben des Headers erhöht |
| 160 | 16 | `mac` | der MAC des Headers |

- Der Schlüssel zum Verpacken ist PBKDF2-HMAC-SHA256 der Passphrase mit
  `salt` und `iterations`, 32 Bytes. Er versiegelt den Hauptschlüssel unter
  `wrap_nonce`, mit den Bytes 0 bis 79 des Headers (Magic bis Salt) als
  zugeordneten Daten. Jedes Verpacken, auch das von `diskpass`, nimmt einen
  frischen Salt und eine frische Nonce aus dem Zufallspool.
- `mac` ist das Tag eines AEAD-Versiegelns unter dem Hauptschlüssel über
  eine leere Nachricht, mit der Nonce `FF FF FF FF` gefolgt von `seq` als 8
  Bytes und den Bytes 0 bis 159 des Headers als zugeordneten Daten.
  Blocknummern bleiben unter `0xFFFFFFFF`, sodass diese Nonce nie der eines
  Blocks begegnet.
- `crypt_detect` sucht nur nach der Magic-Zahl. Ein Entsperren prüft die
  Felder gegen den Bereich, entpackt den Schlüssel (ein Fehlschlag ist
  `wrong passphrase`) und prüft dann `mac` (ein Fehlschlag ist `volume
  header was changed`).
- Der Header ist ein Sektor, sein Schreiben ist also atomar.

### Tag-Tabelle

64 Einträge zu 64 Bytes je Block, 8 je Sektor; Eintrag `n` gehört zu
Volume-Block `n`. Der Record `CryptEntry`:

| Offset | Größe | Feld | Inhalt |
| --- | --- | --- | --- |
| 0 | 16 | `tag` | das Tag der aktuellen Fassung |
| 16 | 8 | `counter` | der Schreibzähler der aktuellen Fassung |
| 24 | 16 | `prev_tag` | das Tag der Fassung davor |
| 40 | 8 | `prev_counter` | ihr Schreibzähler, 0 für keine |
| 48 | 16 | `reserved` | null |

Zähler 0 mit einem Tag aus lauter Nullen heißt, dass der Block nie
geschrieben wurde; er liest sich als Nullen.

### Blöcke

- Block `n` wird mit dem Hauptschlüssel versiegelt, der Nonce `n` als 4
  Bytes gefolgt vom Schreibzähler als 8 Bytes und `n` als 8 Bytes als
  zugeordneten Daten. Ein an eine andere Nummer verschobener Block fällt
  durch.
- Ein Schreiben erhöht den Zähler. Es schreibt zuerst den Sektor der
  Tag-Tabelle mit dem Eintrag, das neue Tag und den neuen Zähler als
  aktuell und die alten als vorherige, dann den Block.
- Ein Lesen prüft das aktuelle Tag und, wenn das scheitert, das vorherige.
  Ein Absturz zwischen den beiden Schreibvorgängen liest also noch den
  alten Block, und das nächste Schreiben behält diese Fassung als die
  vorherige.
- Ein Block, der an beiden scheitert, ist ein E/A-Fehler, und die Konsole
  meldet `fs: block N failed authentication`.
- Anfragen unterhalb des Bereichs (der Boot-Bereich, die GPT, `install`)
  und dahinter (die ESP, die Backup-GPT) gehen
  unverändert durch. Anfragen darin müssen ganze, ausgerichtete
  4-KiB-Blöcke des Volumes sein. Bis zu 16 Tag-Blöcke werden
  zwischengespeichert; Tag-Schreibvorgänge gehen sofort durch.

### Anlegen und Umwandeln

- `crypt_create` richtet ein Volume auf einem leeren Bereich ein: Es nullt
  die Tag-Tabelle, nimmt einen zufälligen Hauptschlüssel und Salt und
  schreibt den Header mit `progress = v`. `kmain` formatiert dann TamFS 3
  auf dem Volume.
- `crypt_convert_begin` verschlüsselt ein eingehängtes unverschlüsseltes
  Dateisystem an Ort und Stelle. Es braucht die letzten `t + 1` Blöcke des
  Dateisystems frei; `fs_tail_free` prüft das und verkleinert das
  Dateisystem in einer Transaktion um sie. Dann nullt es den Header-Block,
  schreibt den Header mit `progress = 0` und hängt das Volume ein.
- `crypt_convert_step` nimmt jeden unverschlüsselten Block ab `progress`,
  schreibt seinen Eintrag mit Zähler 1 und ohne vorherige Fassung, dann den
  versiegelten Block. Der Header speichert den Fortschritt alle 256 Blöcke
  und am Ende.
- Solange eine Umwandlung nicht fertig ist, werden Blöcke unter dem
  Fortschrittspunkt entschlüsselt, und Blöcke darüber gehen im Klartext
  durch.
- Nach einem Absturz beginnt `crypt_unlock` beim gespeicherten Fortschritt
  und rückt ihn über jeden Block, der sich schon authentifiziert, da ein
  solcher Block nach dem letzten Schreiben des Headers versiegelt wurde.
  `encrypt` in der Shell setzt die Umwandlung dann fort.
- Ein Volume wird nie zurück in Klartext umgewandelt.

## Das Host-Werkzeug

`tools/tamfs` liest dieses Format auf einem anderen Rechner, nur
lesend: die Partition, das verschlüsselte Volume, den neuesten
Journal-Eintrag im Speicher und die Prüfung (ADR 0043, [die
Anleitung](../guide/host-tool.md)). Eine Änderung des Formats ändert
auch das Werkzeug.

## Tests

Die Host-Tests in `kernel/tests/` lassen TamFS gegen eine RAM-Disk hinter
den Hooks von `kernel/blk.tmxl` laufen:
- `fs_test.tmxl` (die Grundaufrufe), `fs_dir_test.tmxl` (Verzeichnisse,
  mehr als 256 Dateien), `fs_big_test.tmxl` (Dateien über 4 MiB, viele
  Extents), `fs_perm_test.tmxl` (jede Rechteregel unter `fs_as` und jeder
  Fehlercode), `fs_upgrade_test.tmxl` (die Upgrades im Test gebauter
  TamFS-1- und TamFS-2-Platten), `fs_base_test.tmxl` (der Offset hinter dem
  Boot-Bereich) und `fsdir_test.tmxl`.
- `fs_crash_test.tmxl` lässt ein Schreiben, ein Schreiben, das seine
  Verzeichnisse anlegt, ein Anhängen, ein Umbenennen über Verzeichnisse
  hinweg, ein `mkdir`, ein Löschen und ein Kürzen nach jeder Zahl von
  Geräteschreibvorgängen abstürzen; der scheiternde Schreibvorgang wird
  verworfen, nach seiner ersten Hälfte abgerissen oder ohne sein mittleres
  Drittel geschrieben (das Gerüst `fs_crash.tmxl`). Nach jedem erneuten
  Einhängen finden `fs_check` und die Abbildprüfung von `fs_check.tmxl`
  keinen Fehler, und die Operation ist ganz oder gar nicht da.
- `fs_journal_test.tmxl` deckt die Anfangsregel für geteilte Änderungen
  ab, Festschreiben an Ort und Stelle nach einem Eintrag, viele Umläufe des
  Journals, die Wiederholungsmeldung, `fs_tail_free`, `fs_area_blank`, jede
  Fehlerart, die `fs_check` zählt, und ein Dateisystem, das für ein Journal
  zu klein ist.
- `aead_test.tmxl` prüft ChaCha20-Poly1305 gegen die Vektoren aus RFC 8439,
  Abschnitte 2.8.2 und A.5.
- `crypt_test.tmxl` deckt das Layout ab, Hin- und Rückwege, das
  Durchreichen des Boot-Bereichs, gekippte Bits in einem Block, einem Tag
  und dem Header, einen Absturz zwischen Tag- und Blockschreiben,
  Passphrasen und ihren Wechsel, das Dateisystem auf einem Volume und eine
  an mehreren Stellen abgestürzte Umwandlung.
- `unlock_test.tmxl` deckt den Zeileneditor der Boot-Abfrage ab, ihren
  Entscheidungsbaum und ihre Darstellung.

`fs_selftest` läuft bei jedem Start und legt eine Datei und ein Verzeichnis
an, liest, überschreibt und löscht sie.
