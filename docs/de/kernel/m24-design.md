# M24-Entwurf – neben Debian

M24 bringt TamXOs vom Live-Stick auf die interne Platte eines PCs, auf
dem schon Debian läuft, danach ohne Stick und ohne fremdes
Partitionswerkzeug. Vom Stick gestartet listet TamXOs die Platten,
verkleinert Debians ext4-Partition, legt in der Lücke seine eigene
Partition an und installiert dort seinen Boot-Code; Debians GRUB bietet
es danach an. Die Entscheidungen stehen in ADR 0035.

Das Ziel ist die Platte des Lenovo, wie Debian sie meldet:

```
sda    223,6G  MBR, Debian startet über das BIOS
├─sda1 222,6G  ext4  0x83  /       (17 GB belegt)
├─sda2     1K        0x5           erweitert
└─sda5   975M  swap  0x82  [SWAP]
```

M24 hat drei Runden, jede wird für sich gemergt:
- **M24a – in eine Lücke installieren:** `parts`, MBR im Kernel, der
  Bootbereich der Partition mit einer Basis in Stage 1 und Stage 2,
  `install-part`, der GRUB-Eintrag und der Start von der internen
  Platte. Getestet an einer Platte, deren Lücke der Test vorher anlegt.
- **M24b – die Lücke schaffen:** `ext4 info`, `shrink` und `shrink undo`.
- **M24c – UEFI und GPT:** dasselbe für den üblichen modernen PC, dessen
  System über UEFI von einer GPT-Platte startet: `install-part` auf GPT,
  der Loader auf der geteilten ESP, ein Boot-Eintrag der Firmware und
  der Eintrag für ein UEFI-GRUB. Getestet im Container mit OVMF.

Das NTFS von Windows verkleinert TamXOs nicht: Windows schafft selbst
Platz („Volume verkleinern“ in seiner Datenträgerverwaltung), danach
füllt `install-part` die Lücke. btrfs, LVM und verschlüsselte Platten
werden abgelehnt.

## Ausgangslage

- Der Kernel liest eine GPT (`kernel/gpt.tmxl`), findet seine
  TamFS-Partition am Typ und legt das Dateisystem darauf; ohne GPT nimmt
  er das Fenster von Sektor 8192 bis zum Ende. MBR-Partitionen kennt er
  noch nicht.
- Stage 1 liest Stage 2 ab Sektor 34, Stage 2 den Kernel danach und die
  Markierung in Sektor 8191, alles vom Anfang der Platte. Stage 2
  übergibt die GPT-Platten-GUID (ADR 0031); `kernel/blkdev.tmxl` macht
  diese Platte zum Root.
- `install <image>` schreibt die Sektoren 34–8191 des Roots und
  `install-disk` klont eine ganze TamXOs-Platte auf eine leere. Beide
  bleiben; `install-part` ist neu und fasst nichts außerhalb seiner
  Lücke und der Partitionstabelle in Sektor 0 an.
- Die Blocktreiber (AHCI, NVMe, USB, virtio) haben ein Flush.

## M24a – in eine Lücke installieren

### `parts`

Jeder Nutzer. Für jede Platte: Name, Größe, Partitionstabelle (`mbr`,
`gpt`, `hybrid`, `none`) und die MBR-Signatur oder GPT-Platten-GUID; je
Partition ihr Name, wie TamXOs sie nennt (`sd0p1`, `sd0p5` für die erste
logische), erster und letzter Sektor, Größe, Typ (MBR-Kennung oder
GPT-GUID mit Kurzname: `linux`, `swap`, `extended`, `esp`, `lvm`,
`raid`, `tamxos`, `ntfs`, …), das Boot-Flag und was in den ersten
Sektoren steht (`ext4` mit Label und UUID, `vfat` mit seiner
Seriennummer, `swap` mit `hibernated`, wenn die Signatur `S1SUSPEND`
ist, `luks`, `lvm`, `btrfs`, `xfs`, `ntfs`, `tamxos`, `unknown`).
Danach die freien Lücken ab 1 MiB, auf 1 MiB ausgerichtet, und auf
einer MBR-Platte die noch freien primären Plätze. Nur lesend, und das
erste Werkzeug, das der Lenovo ausführt.

### Der Bootbereich der Partition

Eine TamXOs-Partition ist aufgebaut wie die ersten 8192 Sektoren einer
ganzen TamXOs-Platte, relativ zu ihrem ersten Sektor *base*:

| Versatz | Inhalt |
|---|---|
| 0 | Stage 1 als Bootsektor der Partition |
| 1–33 | null |
| 34 – | Stage 2, dann der Kernel |
| 8191 | die Install-Markierung |
| 8192 – Ende | TamFS |

Stage 1 bekommt ein Feld `part_base` (8 Bytes vor `kernel_sectors`),
0 auf einer ganzen Platte. Stage 1 liest Stage 2 ab `base + 34`;
Stage 2 liest den Kernel ab `base + 34 + stage2_sectors`, hält die
Grenze bei `base + 8191` und übergibt, wenn `base` nicht 0 ist,
`boot_match = 3`, die MBR-Signatur aus Sektor 0 des Boot-Laufwerks und
`base` in `boot_guid`. Der Kernel nimmt dann die Platte mit dieser
Signatur und einer TamXOs-Partition bei `base` als Root und legt TamFS
auf `base + 8192` bis zum Ende der Partition. Stage 1 verlässt sich
nicht darauf, was GRUB in `DS:SI` übergibt; die Basis steht in ihr.

`install <image>` schreibt auf einem solchen Root die Sektoren 34–8191
des Images ab `base + 34` und setzt `part_base` in die Stage 1 des
Images, bevor es `base + 0` schreibt.

### `install-part <platte> <größe>|rest`

Admins, nur solange der Root der Stick ist (`ub0` …) und `<platte>`
nicht der Root ist. Die Platte braucht einen MBR (GPT-Platten: siehe M24c)
mit einem freien primären Platz und eine Lücke von mindestens
der Größe plus 4 MiB. Es:

1. zeigt den Plan (Lücke, neue Partition und ihr Platz, Größe) und hört
   dort auf, wenn nicht der Name der neuen Partition das letzte Wort des
   Befehls ist – die Bestätigung geht so auch über `ssh host "<befehl>"`;
2. schreibt den Bootbereich – das Image des laufenden Kernels mit
   eingesetztem `part_base` – und nullt die ersten und letzten 4 KiB des
   TamFS-Teils, damit der erste Start ihn formatiert (die Regel aus
   M17), und liest beides zurück;
3. schreibt den neuen Eintrag, Typ `0x7F`, nicht aktiv, auf 1 MiB
   ausgerichtet, in den freien Platz von Sektor 0 und ändert sonst
   nichts in diesem Sektor;
4. zeigt den GRUB-Eintrag (unten).

Das TamFS des Sticks wird nicht geklont: Die neue Installation macht
ihren eigenen Host-Schlüssel und ihr Zertifikat, und ihr erster Start
fragt nach dem Tastaturlayout und tams Passwort, wie auf dem Stick.

### Der GRUB-Eintrag

```
menuentry "TamXOs" {
    insmod part_msdos
    insmod chain
    set root=(hd0,msdos3)
    chainloader +1
}
```

mit eingesetzter Partitionsnummer. Der Nutzer trägt ihn in Debian als
root (`su -`) in `/etc/grub.d/40_custom` ein und ruft `update-grub`
auf; GRUBs Menü zeigt dann Debian zuerst und TamXOs darunter.

### Auf einer geteilten Platte

Eine Platte ist **geteilt**, wenn sie Partitionen enthält, die TamXOs
nicht angelegt hat. Auf einem geteilten Root:
- geht das Boot-Protokoll nach `/var/log/BOOTLOG.TXT` im TamFS, weil es
  keine ESP gibt;
- schreibt `install <image>` nur den Bootbereich der Partition;
- schreibt kein Befehl außerhalb der TamXOs-Partition; Sektor 0 ändert
  sich nur in seiner Partitionstabelle und nur durch `install-part` und
  `shrink`; die Sektoren 1 bis zur ersten Partition, in denen GRUB
  liegt, werden nie geschrieben;
- lehnt `install-disk` die Platte als Ziel ab.

## M24b – die Lücke schaffen

`kernel/ext4.tmxl` liest und prüft, `kernel/shrink.tmxl` plant und
schreibt neu, `kernel/shrinklog.tmxl` hält das Undo-Log in TamFS auf dem
Stick. Beide laufen als schrittweise Aufträge aus der Pumpe der Shell,
so dass die Hauptschleife weiter Netz und Konsole bedient; ein
Verkleinern, dessen SSH-Sitzung wegfällt, läuft aus der Hauptschleife
weiter.

### `ext4 info <partition>`

Jeder Nutzer, nur lesend. Die Prüfung liest den Superblock, jeden
Gruppendeskriptor, jede Bitmap einer benutzten Gruppe, jeden je
eingerichteten Inode-Platz mit seinem Extent-Baum oder seinen
Blockverweisen, jeden Attributblock, jeden Verzeichnisblock (Blätter und
Htree-Knoten), den Superblock des Journals und die Orphan-Datei, und hält
beim ersten Fehler an:

- jede Prüfsumme: Superblock, Deskriptoren, Bitmaps, Inodes,
  Extent-Blöcke, Enden der Verzeichnisblätter, Enden der Htree-Knoten,
  Attributblöcke und Orphan-Blöcke, alle CRC-32C (`kernel/crc32c.tmxl`)
  mit dem Startwert aus der UUID oder aus `metadata_csum_seed`;
- jeder Block genau einmal beansprucht, von den Metadaten einer Gruppe
  oder von einem Inode, und keine Daten in einer Gruppe mit
  `BLOCK_UNINIT`; die Ansprüche müssen Bit für Bit jeder Block-Bitmap
  gleichen, und die Frei-Zähler jeder Gruppe müssen stimmen;
- jeder benutzte Inode-Platz in seiner Bitmap und mit Links, kein Inode
  mit Links außerhalb, die Verzeichniszahl je Gruppe, die
  Referenzzähler der Attributblöcke, der Resize-Inode genau auf den
  reservierten Deskriptorblöcken und die Kopie des Journals im
  Superblock;
- jeder Verzeichniseintrag nennt einen benutzten Inode.

Sie braucht Blöcke von 4096 Bytes, `metadata_csum`, `extent` und
`filetype` und liest `has_journal`, `ext_attr`, `resize_inode`,
`dir_index`, `orphan_file`, `64bit`, `flex_bg`, `metadata_csum_seed`,
`sparse_super`, `large_file`, `huge_file`, `dir_nlink` und
`extra_isize`; jedes andere Merkmal beendet die Prüfung. Ein Superblock,
der nicht sauber ist, Fehler vermerkt, eine Wiederherstellung braucht
oder Orphans führt, beendet sie vor dem Beginn: zuerst muss Linux
aufräumen. Ein nicht leeres Journal lehnt nur das Verkleinern ab.

Die kleinste Größe sind die wenigsten ganzen Flex-Gruppen, deren Blöcke
die Metadaten so vieler Gruppen und die benutzten Datenblöcke mit einem
Zehntel Reserve fassen, deren Inodes die benutzten Inodes mit einem
Zehntel Reserve fassen und deren Bitmaps und Inode-Tabellen in ihnen
liegen.

### `shrink <partition> <größe> [<partition>]`

Admins, nur vom Stick, nur eine primäre MBR-Partition, nie auf der
Root-Platte, nicht solange ein Swap auf der Platte ein Ruhezustandsabbild
hält oder ein unfertiges Log die Platte nennt. Die Größe ist die neue
Größe der Partition; sie wird auf ganze Flex-Gruppen abgerundet, damit
die Bitmaps und Inode-Tabellen der behaltenen Gruppen bleiben, wo sie
sind. Die Bestätigung ist der Name der Partition als letztes Wort. Die
Schritte:

1. **Prüfen und planen**, wie `ext4 info`, mit dem neuen Ende im Blick.
   Jeder benutzte Inode einer entfernten Gruppe bekommt einen freien
   Platz in einer behaltenen Gruppe: zuerst unter den eingerichteten
   Plätzen, dann dahinter (die Plätze dazwischen werden später genullt),
   dann in nie benutzten Gruppen. Jedes Extent, jeder Baumknoten und
   jeder Attributblock, der über das Ende reicht, bekommt freie Blöcke
   davor: ein Extent in einem Stück, wenn es eines gibt, sonst in
   Teilen, solange sein Blatt Platz für weitere Einträge hat. Blöcke vor
   dem Ende, die ein verschobenes Extent räumt, werden danach frei.
   Verschiebungen sind Läufe aus altem Block, neuem Block und Länge,
   nach dem alten Block sortiert.
2. **Kopieren.** Die verschobenen Blöcke werden an ihre neuen, freien
   Plätze kopiert und zurückgelesen. Das alte Dateisystem ist noch
   unverändert.
3. **Neu schreiben, protokolliert.** Zuerst die Verzeichnisse (Einträge
   umnummeriert, Prüfsummen von Blättern und Htree-Knoten für die neue
   Nummer des Verzeichnisses), dann die Inodes mit Blöcken hinter dem
   Ende und die verschobenen Inodes (Extent-Blätter mit neuen Plätzen und
   Teilen, Baumknoten mit Prüfsummen für die neue Nummer, Attributblöcke
   mit Prüfsummen für ihren neuen Platz, Orphan-Blöcke ebenso, die Kopie
   des Journals im Superblock), die Plätze, die in Gebrauch kommen,
   vorher genullt. Dann die Bitmaps der geänderten Gruppen, die
   Deskriptoren mit neuen Zählern, Flags und Prüfsummen in jede
   behaltene Kopie, der Resize-Inode neu für die neue Zahl der
   Deskriptorblöcke (die Reserve wächst um die frei gewordenen, wie bei
   resize2fs) und die Kopien des Superblocks, der primäre zuletzt.
4. **Noch einmal prüfen**, von Grund auf in der neuen Größe. Scheitert
   das, holt das Undo-Log sofort das alte Dateisystem zurück.
5. **Die Partition kürzen**: die Sektorzahl ihres Eintrags in Sektor 0,
   ebenfalls protokolliert. Das Log wird als fertig markiert und
   behalten.

Auf dem Lenovo liegt die Lücke zwischen dem neuen Ende von `sda1` und
der erweiterten Partition `sda2`, die mit dem Swap bleibt, wo sie ist.

### Das Undo-Log

`/var/shrink/<partition>.log` im TamFS des Sticks. Ein Kopf von 512
Bytes (`JXSHRINK`, Version, Phase, MBR-Signatur, Partitionsnummer,
erster Sektor, alte und neue Sektorzahl, alte und neue Blockzahl,
CRC-32) wird vor Schritt 1 mit der Phase `planned` geschrieben, so dass
ein Stick, der das Log nicht fassen kann, das Verkleinern beendet, bevor
etwas geschieht, und vor Schritt 3 mit `writing`. Ab Offset 4096 folgen
die Einträge: `TXUR`, die Sektorzahl, der erste Sektor der Platte, die
CRC-32 des alten Inhalts, die CRC-32 des Kopfes und der alte Inhalt.
Schreibvorgänge sammeln sich in Stapeln von 64 Blöcken; bevor ein Stapel
die Platte erreicht, kommt der alte Inhalt jedes gesammelten Blocks, den
das alte Dateisystem benutzte, in einem Schreiben ins Log, das der
Speicher durchschreibt. Blöcke aus Schritt 2 und verschobene Blöcke aus
Schritt 3 werden nicht protokolliert, weil sie frei waren.

Bei jedem Start meldet jedes Log in `writing` `shrink: unfinished on
<partition>, run shrink undo <partition>`, und `shrink` und
`install-part` lehnen diese Platte ab. `shrink undo` liest die gültigen
Einträge vom Anfang, hält beim ersten beschädigten an, der zu einem
Stapel gehört, der die Platte nie erreichte, schreibt sie vom neuesten an
zurück, schreibt durch und markiert das Log als `undone`.

Eine Datei `/var/shrink/stop-after` mit einer Zahl lässt das nächste
Verkleinern die Maschine nach so vielen Stapeln anhalten, ohne ein
weiteres Schreiben; der Dual-Boot-Test bricht damit ein Verkleinern
mittendrin ab.

## M24c – UEFI und GPT

### `install-part` auf einer GPT-Platte

Derselbe Befehl, auf einer Platte, deren primäre und Sicherungs-GPT
beide gültig sind, dieselbe Tabelle beschreiben und ihre Eintragsfelder
außerhalb des nutzbaren Bereichs haben, mit genau einer ESP mit FAT32
und noch keiner TamFS-Partition. Er braucht den Loader
`/boot/EFI/BOOT/BOOTX64.EFI` des Sticks und nimmt den ersten freien
Eintrag und die erste auf 1 MiB ausgerichtete Lücke der Größe. Er:

1. zeigt den Plan und verlangt den Namen der neuen Partition noch
   einmal;
2. kopiert den Loader des Sticks mit dem Kernel nach
   `\EFI\TamXOs\TAMXOS.EFI` auf die ESP der Platte, legt die
   Verzeichnisse an und liest ihn zurück; die FAT-Schicht zeigt dafür
   über die Hooks `fat_dev_read` und `fat_dev_write` auf die andere
   Platte, und die ESP des Sticks wird danach wieder eingehängt;
3. nullt die ersten und letzten 4 KiB der neuen Partition;
4. liest beide GPT-Kopien noch einmal, fügt den Eintrag „TamXOs“ vom
   TamFS-Typ mit einer neuen Partitions-GUID hinzu und schreibt zuerst
   Feld und Kopf der Sicherung, dann die primären, jedes zurückgelesen,
   mit neuen CRCs;
5. legt den Boot-Eintrag der Firmware an (unten), wenn TamXOs über UEFI
   gestartet ist;
6. gibt den Eintrag für ein UEFI-GRUB aus:

```
menuentry "TamXOs" {
    insmod part_gpt
    insmod fat
    search --no-floppy --fs-uuid --set=root XXXX-XXXX
    chainloader /EFI/TamXOs/TAMXOS.EFI
}
```

mit der Volume-Seriennummer der ESP. Die Partition hat keinen
Bootbereich; der Kernel steckt im Loader. Der Loader kommt zuerst, weil
er allein für das andere System nichts ändert, während ein
Tabelleneintrag ohne Loader eine Partition hinterließe, die nichts
startet.

### `shrink` auf einer GPT-Platte

`parts_resolve` nimmt eine GPT-Partition als primäre und benennt die
Platte über die CRC-32 ihrer Platten-GUID statt der MBR-Signatur, für
das Undo-Log und die Prüfung beim Start. Der letzte Schritt kürzt den
Eintrag zuerst in Feld und Kopf der Sicherung, dann in den primären,
jeder Sektor protokolliert, bevor er geschrieben wird, so dass
`shrink undo` beide Kopien zurückholt. Nach einem Swap im Ruhezustand
wird auch unter den Partitionen der GPT gesucht.

### Start von der geteilten ESP

Der Loader startet aus `\EFI\TamXOs\TAMXOS.EFI` und übergibt die
Partitions-GUID der ESP; der Kernel nimmt diese Platte als Root und
findet die TamFS-Partition über ihren Typ, wie auf seinen eigenen
GPT-Platten. `gpt_init` nennt die Platte geteilt, wenn ihr Sektor 0 nicht
TamXOs' Stage 1 enthält (`gpt_shared`). Auf einer solchen Platte:

- formatiert TamXOs die ESP nie und lässt `write`, `mkdir`, `rmdir` und
  `rm` nur unter `/boot/EFI/TamXOs` wirken, für jeden Nutzer;
- schreibt es das Boot-Protokoll nach `/boot/EFI/TamXOs/BOOTLOG.TXT`;
- kopiert `install <image>` nur die `.efi` neben dem Image nach
  `/boot/EFI/TamXOs/TAMXOS.EFI`, nie die Bootsektoren, die Markierung in
  Sektor 8191 oder `\EFI\BOOT\BOOTX64.EFI`;
- lehnt es `install-disk` ab, dessen Quelle die Bootsektoren des
  anderen Systems wären.

### Der Boot-Eintrag der Firmware

Der Loader übergibt die UEFI-Systemtabelle in der BootInfo
(`efi_system` bei Offset 840; Stage 2 lässt das Feld aus, und der Kernel
liest es nur unter UEFI). `efirt_set` kopiert sie und die reservierten
Bereiche oberhalb von 4 GiB, bevor pmm die Seite der BootInfo
wiederverwenden darf; `efirt_init` bildet diese Bereiche ab, prüft die
Signaturen der System- und der Laufzeittabelle und meldet `kernel: uefi
runtime services at …`. Der Speicher der Laufzeitdienste (Typen 5 und
6) bleibt wie bisher reserviert, und die 4 GiB darunter sind identisch
abgebildet. `kernel/arch/x86/efirt.tmxl` ruft `GetVariable` und `SetVariable` im
physischen Modus auf – TamXOs ruft nie `SetVirtualAddressMap` – über die
`asm proc` `efirt_call` mit der Microsoft-x64-Konvention: Interrupts
aus, SSE in CR0 und CR4 für den Aufruf erlaubt und danach
zurückgesetzt, ein auf 16 Byte ausgerichteter Stack mit 32 Byte
Schattenbereich und dem fünften Argument darüber.

`install-part` schreibt `Boot####` als den Eintrag, dessen Beschreibung
„TamXOs“ ist, sonst als erste freie Nummer: `EFI_LOAD_OPTION` mit
`LOAD_OPTION_ACTIVE`, der Beschreibung „TamXOs“ und einem Gerätepfad aus
einem Festplattenknoten (Partitionsnummer der ESP, erster Sektor, Größe,
Partitions-GUID, GPT-Signatur) und einem Dateiknoten
`\EFI\TamXOs\TAMXOS.EFI`. Er hängt die Nummer an `BootOrder` an, wenn
sie dort fehlt, so dass das System, das bisher zuerst startete, es
weiter tut, und das Boot-Menü der Firmware bietet TamXOs an. `bootnext`
listet `BootOrder`, `BootNext` und die Einträge; `bootnext <eintrag>`
(Admins) setzt `BootNext` für einen Neustart, für den Test und um einmal
zum anderen System zurückzukehren.

## Tests

- Host-Tests für den MBR und seine logischen Partitionen, den
  Bootbereich der Partition und die Basis in Stage 1 und Stage 2 (der
  Assembler-Port Byte für Byte verglichen, wie bisher).
- `kernel/tests/ext4_test.tmxl` auf dem Fixture
  `kernel/tests/data/ext4.idx` und `ext4.dat` (seine Sektoren, die nicht
  null sind), das `docker/dualboot/make-fixture.sh` mit `mkfs.ext4` und
  `debugfs` macht: 32 MiB in 8 Gruppen zu 1024 Blöcken, Flex-Gruppen zu
  2, 64 Inodes je Gruppe, die Debian-Merkmale, Dateien, Verzeichnisse,
  ein Htree-Verzeichnis, harte und symbolische Links, Attribute im Inode
  und in Blöcken, Geräte, Löcher, eine vorbelegte und eine zerstückelte
  Datei, das Journal in der Mitte und Inodes und Blöcke in den Gruppen,
  die ein Verkleinern auf 16 MiB entfernt. Der Test prüft es,
  verkleinert es, prüft das Ergebnis und vergleicht eine Prüfsumme über
  den Inhalt jedes Inodes und jeden Verzeichniseintrag; er lehnt ein
  gekipptes Byte, ein Journal, das eine Wiederherstellung braucht, und
  eine Größe unter der kleinsten ab, ohne zu schreiben; er bricht das
  Verkleinern nach jedem Stapel und an acht Stellen seiner
  Schreibvorgänge ab und prüft, dass `shrink undo` jeden benutzten
  Block zurückbringt und ein neues Verkleinern danach gelingt.
- `scripts/dualboot-test.ps1` auf `tamxos-next`, für den Test auf
  SeaBIOS umgestellt: Ein Hilfscontainer auf dem Server (Debian mit
  `e2fsprogs`, `fdisk` und GRUB, nur Testwerkzeug) macht eine
  4-GiB-Testplatte wie die des Lenovo – MBR, GRUB, eine ext4-Root bis zur
  erweiterten Partition mit Swap, mit den Dateien eines
  Debian-Containers und, über einen Füller und `debugfs seti`, Dateien
  mit Inodes und Blöcken hinter 2 GiB – und behält eine Prüfsumme jeder
  Datei. TamXOs, vom Stick-Image gestartet, führt `parts` und
  `ext4 info` aus; ein nach drei Stapeln angehaltenes Verkleinern muss
  beim nächsten Start genannt werden, `shrink` und `install-part`
  sperren und mit `shrink undo` zu einer Platte werden, die
  `e2fsck -fn`, die Prüfsumme jeder Datei und die Prüfsummen von Sektor
  0, GRUBs Sektoren und dem Swap unverändert finden. `shrink sd0p1
  2048M` schafft dann die Lücke, mit denselben Prüfungen und Eintrag 1
  bei 4194304 Sektoren, `install-part` füllt sie, und die Instanz
  startet von der Testplatte: GRUBs Eintrag, aus dem verkleinerten ext4
  gelesen, muss TamXOs mit seinem Root dort starten, und der
  Standardeintrag muss weiter Debians Kernel erreichen.

- `kernel/tests/partgpt_test.tmxl` auf dünn belegten RAM-Platten: die
  GPT-Platte eines PCs mit einer FAT32-ESP und ein Stick, eingerichtet
  wie beim Start. Er prüft den Plan und seine Ablehnungen (eine
  beschädigte Sicherung, zwei ESPs oder keine, eine ESP ohne FAT32, eine
  zu kleine oder zu große Größe), dann `install-part`: beide GPT-Kopien
  mit dem neuen Eintrag und den alten unverändert, Sektor 0 erhalten,
  die Enden der Partition genullt, den Loader auf der ESP der Platte
  neben Debians Dateien, die ESP des Sticks wieder eingehängt,
  `Boot0001` Byte für Byte hinter Debians `Boot0000` in `BootOrder` über
  einen Variablenspeicher im RAM, `BootNext` und die Liste. Er kürzt
  einen GPT-Eintrag wie das Verkleinern und macht es auf dieselben Bytes
  rückgängig, findet einen Swap im Ruhezustand und startet die Platte
  als geteilte: das Root-Fenster, die Sperre auf der ESP und eine ESP,
  die nie formatiert wird.
- `scripts/dualboot-test.ps1 -Uefi` läuft unter OVMF mit einer
  GPT-Testplatte – eine ESP mit GRUB für UEFI, ein ext4-Root, Swap – und
  prüft `parts`, `ext4 info`, das Verkleinern von `sd0p2` mit `e2fsck`,
  jeder Datei und `sgdisk -v`, `install-part` mit
  `\EFI\TamXOs\TAMXOS.EFI` gleich dem Loader des Sticks, `fsck.fat` und
  einen unberührten Rest der ESP, den neuen `Boot####` und `BootNext` in
  `/data/ovmf-vars.fd` über `virt-fw-vars`, einen Neustart über
  `BootNext` ohne Stick mit geteilter ESP und die Starts über GRUBs
  Einträge für TamXOs und Debian. Die Variablen der Firmware werden am
  Ende zurückgelegt.

## Auf dem Lenovo

1. Debians Daten sichern.
2. Den Stick starten, `parts` ausführen und die Ausgabe schicken.
3. `ext4 info sd0p1`, `shrink sd0p1 <größe>`, dann `install-part`
   ([dualboot.md](../guide/dualboot.md)).
4. In Debian als root: den GRUB-Eintrag ergänzen, `update-grub`.
5. Den Stick abziehen und TamXOs in GRUBs Menü wählen.

## Offene Punkte

- Ein UEFI-Weg für eine MBR-Platte (eine ESP vom Typ `0xEF` im letzten
  primären Platz) ist nicht geplant; M24c deckt UEFI auf GPT-Platten ab.
- M24c wird nur im Container getestet, bis ein UEFI-PC mit Linux darauf
  zur Hand ist.
- Ein ext4 in LVM oder LUKS wird abgelehnt.

## Hinweise aus späteren Runden

- `kernel/mbr.tmxl` liest MBR-Tabellen mit logischen Partitionen und
  Lücken; `kernel/parts.tmxl` hält `parts` und `install-part`.
- Stufe 1 trägt die Marke `TXPB` bei `0x1A4` und direkt danach
  `part_base` bei `0x1A8`; die Marke sagt `install` und `install-part`,
  dass diese Stufe 1 `part_base` liest. Stufe 2 übergibt `boot_match` 3
  (`BOOT_MATCH_MBR`, `BLKDEV_BOOT_MBR` in `kernel/blkdev.tmxl`).
- Ein Shrink, dessen Shell weg ist, läuft aus `shell_shrink_poll` weiter.
- Eine Datei `/data/firmware` mit `bios` oder `uefi` wählt die Firmware
  des Containers für einen Start; der Dualboot-Test schaltet so auf
  SeaBIOS um.
- Die ext4-Fixture wird nach einer Änderung mit
  `docker/dualboot/make-fixture.sh` neu gebaut, nie von Hand.
