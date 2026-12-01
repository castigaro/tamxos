# M30 – NTFS verkleinern

Entwurf von `kernel/ntfs_shrink.tmxl`, dem Verkleinern einer
NTFS-Partition vom Live-Stick (ADR 0045), neben dem ext4-Verkleinern
aus M24b. Das `shrink` der Shell wählt es, wenn der erste Sektor der
Partition ein NTFS-Bootsektor ist; `ntfs info <partition>` führt seine
Prüfung allein aus.

## Ausgangspunkt

Die Platte eines Windows-PCs ist GPT mit einer EFI-Systempartition,
einer Microsoft-reservierten Partition, dem Windows-Volume und einer
Wiederherstellungspartition; eine ältere ist MBR mit einer
systemreservierten Partition und dem Volume. Das Volume ist NTFS 3.1
mit 4-KiB-Clustern und 1-KiB-Records, seine `$MFT` nahe 3 GiB, seine
`$MFTMirr` in Cluster 2; ein Volume von ntfs-3g hat den Spiegel in der
Mitte des Volumes.

Das Verkleinern nutzt, was M26 und M27 wissen: die MFT des Lesers mit
Fixups, Run-Listen und Attributlisten, und vom Schreiber `ntw_maps` (die
Runs von `$Bitmap`, der Bitmap der `$MFT` und von `$LogFile`),
`ntw_log_clean`, `ntw_protect` und `ntw_runs_encode`. Von M24 nimmt es
das Undo-Log (`sh_record_at`, `shrink_log_put`, `shrink_undo`,
`shrinklog.tmxl`), die Stufen-Konstanten, das Kürzen des
Partitionseintrags `sh_shorten` und die Meldungen in `e4_why`.

## Wann es ablehnt

`ns_open` hängt das Volume mit dem Leser ein und hält es (`ntfs_hold`:
kein anderes NTFS-Volume nimmt im Leser seinen Platz, bis das
Verkleinern fertig ist). Es lehnt vor der Prüfung ab:

- einen ersten Sektor, der nicht NTFS gehört (ein BitLocker-Volume
  zeigt dort `-FVE-FS-`, was `parts` benennt);
- eine `hiberfil.sys`, die sagt, dass Windows im Ruhezustand ist oder
  mit Schnellstart angehalten wurde, das Dirty-Flag von `$Volume`, ein
  `$LogFile`, das nicht sauber ist, oder ein Layout, das `ntw_maps`
  nicht nimmt.

`ntfs info` prüft in diesen Fällen trotzdem weiter und nennt den Grund
unter `shrink: refused`.

## Die Prüfung

`ns_walk_record` liest jeden Record der MFT der Reihe nach (256 pro
Schritt der Shell-Pumpe) und für jeden benutzten die Run-Liste jedes
nicht-residenten Attributs. Jeder Cluster eines Runs wird ein Bit in
der Besitzerkarte `ns_own` (ein Bit pro Cluster, aus `e4_take`); ein
Cluster mit zwei Besitzern, ein Run über das Volume hinaus, ein
benutzter Record ohne `FILE`, ein falsches Fixup oder eine beschädigte
Run-Liste beenden die Prüfung. Der Durchlauf zählt die benutzten
Cluster und Records. Dann vergleicht `ns_bitmap_check` `$Bitmap` Byte
für Byte mit der Besitzerkarte, die Bits hinter dem letzten Cluster
ausgeblendet: der erste Cluster, in dem sie sich unterscheiden, wird
genannt, mit dem Rat, Windows das Volume prüfen zu lassen.

Erweiterungs-Records einer Datei mit Attributliste werden wie
Basis-Records durchlaufen: jeder hält sein eigenes Stück Run-Liste mit
eigener erster VCN, so dass ein Umzug immer eine Änderung an einem
Attribut in einem Record ist.

## Der Plan

Ein Verkleinern auf eine neue Größe rundet sie auf ganze MiB ab; das
Volume hat dann `(sektoren - 1) / spc` Cluster, wie Windows es anlegt,
mit dem Backup-Bootsektor im letzten Sektor der Partition.

Während des Durchlaufs ergibt ein Run, der über das neue Ende reicht,
einen *Umzug*: Record, Attribut-Offset, erste VCN, alte LCN und Länge
des Teils hinter dem Ende. Zwei Attribute werden davor gekürzt: die
Daten von `$Bitmap` auf die Bytes der kleineren Bitmap
(`align8(ceil(cluster / 8))`) und `$BadClus:$Bad` auf das neue Volume;
was `$Bitmap` abgibt, wird nach dem Vergleich freigegeben, und ein
defekter Cluster hinter dem neuen Ende lehnt das Verkleinern ab. Es
gibt höchstens 32768 Umzüge.

`ns_plan` sucht für jeden Umzug einen neuen Platz unter dem neuen Ende
in der Besitzerkarte: einen freien Run der ganzen Länge ab einem
wandernden Hinweis, sonst Stücke ab dem ersten freien Run, jedes Stück
ein eigener Umzug. Die MFT (Record 0) und `$MFTMirr` (Record 1) nehmen
nur ein Stück. Eine Länge, für die es keinen ganzen Run gab, wird
gemerkt, so dass für längere nicht noch einmal gesucht wird. Ohne Platz
lehnt das Verkleinern mit der kleinsten Größe ab, die es bräuchte, den
benutzten Clustern und einem Zwanzigstel mehr.

`ns_fit` baut dann jeden geänderten Record im Speicher neu
(`ns_rebuild`): ein Record, in den seine neuen Run-Listen nicht passen,
wird abgelehnt mit dem Rat, die Datei zuerst in Windows zu
defragmentieren. Bis hierher wird nichts geschrieben.

## Das Kopieren

`ns_copy_step` kopiert die Cluster jedes Umzugs an ihren neuen Platz,
bis zu 256 KiB auf einmal, liest sie zurück und vergleicht. Die neuen
Plätze sind im alten Volume frei, darum braucht das Kopieren keinen
Undo-Eintrag.

## Das Neuschreiben

`ns_write_step` schreibt den Log-Kopf `WRITING` und dann:

1. `ns_new_places`: die Runs von `$MFT` und `$Bitmap` mit den Umzügen
   (`ns_apply_lcn`), die neuen Plätze des ersten MFT-Clusters und des
   Spiegels. Ab hier werden Records von dort gelesen, wo das
   Neuschreiben sie hinlegt (`ns_mapped`), denn das Kopieren hat sie
   dort abgelegt.
2. Das Dirty-Flag von `$Volume` gesetzt.
3. Jeder geänderte Record neu gebaut (`ns_rebuild`): jedes Attribut
   wie es war, die mit Umzügen oder einer Kürzung mit dekodierter
   Run-Liste, den Umzügen (`ns_apply` teilt den Run mit dem alten Platz
   um das umgezogene Stück), den Runs gekürzt und zusammengefügt
   (`ns_cut`, `ns_merge`) und neu kodiert; `$Bitmap` und `$Bad`
   bekommen ihre neue höchste VCN und ihre Größen. Der Record bekommt
   die nächste Update-Sequenznummer und wird geschrieben; die Records 0
   bis 3 auch in den Spiegel.
4. Der Inhalt von `$Bitmap`: Stück für Stück (ein Cluster, oder 4 KiB
   eines größeren) die Bytes, die die Besitzerkarte unter dem neuen
   Ende ergibt, Einsen dahinter; nur Stücke, die sich unterscheiden,
   werden geschrieben.
5. Der Bootsektor mit der neuen Sektorzahl, dem Platz der MFT und des
   Spiegels, am Anfang und als Backup im neuen letzten Sektor; das
   Dirty-Flag gelöscht.

Jedes Schreiben geht durch eine Warteschlange von 16: ein Schreiben,
das Sektoren ersetzt, die das alte Volume nutzt (alter und neuer Platz
sind gleich), bekommt zuerst einen Undo-Eintrag mit dem alten Inhalt,
alle Einträge eines Stapels in einem Schreiben ins Log; ein Schreiben
an den neuen Platz eines umgezogenen Clusters braucht keinen. Der
Stapelzähler bedient `/var/shrink/stop-after` wie in M24.

## Die Prüfung des Ergebnisses

Das Volume wird in seiner neuen Größe wieder eingehängt (`ns_remount`):
es muss einhängen, die geplante Clusterzahl haben, nicht dirty sein,
sich abbilden lassen und ein sauberes Log haben. Durchlauf und
Bitmap-Vergleich laufen noch einmal, und der Spiegel muss den Records 0
bis 3 gleichen. Ein Fehlschlag macht alles aus dem Log sofort rückgängig
(`shrink_after_bad_check`). Dann kürzt `sh_shorten` den Eintrag der
Partition in Sektor 0 oder in beiden GPT-Kopien, und das Log sagt
`COMPLETE`.

## `ntfs info`

```
tamxos:/# ntfs info nvme0p1
ntfs: reading every record and the bitmap; nothing is written
ntfs: checking the records, 50 %
ntfs nvme0p1: label "WINDOWS", 4096-byte clusters, 1024-byte records
  size 254 MiB, used 103 MiB, 60 of 128 records in use
  state: clean
  check: every cluster has one owner and $Bitmap agrees
  smallest size: 109 MiB, in whole MiB
  shrink: possible
```

## Tests

- `kernel/tests/ntfs_shrink_test.tmxl` läuft auf dem Host und auf
  TamXOs über das NTFS-Fixture aus M26 mit gelöschter `hiberfil.sys`:
  60 Dateien von abwechselnd 74 und 49 Clustern werden durch den
  Schreiber geschrieben und die kleineren entfernt, so dass Dateien
  hinter dem neuen Ende liegen und die Umzüge in Stücken in die Löcher
  gehen. Über die Run-Listen wird ein Digest jedes Streams jedes
  Records ab 16 genommen; das Verkleinern auf 16 MiB muss ihn erhalten,
  den Spiegel verschieben, Besitzerkarte und `$Bitmap` einig lassen,
  nichts hinter das neue Ende schreiben und Sektor 0 bis auf den
  Eintrag bewahren. Dann ein Absturz nach jedem Stapel und an neun
  Stellen innerhalb, jeweils gefolgt von `shrink undo`, dem Digest und
  der Prüfung in der alten Größe, und ein Verkleinern, das dann
  gelingt. Ablehnungen: eine nicht kleinere Größe, eine zu kleine, eine,
  in die die Daten nicht passen (nichts geschrieben), ein Volume im
  Ruhezustand und eine Partition, die nicht NTFS ist.
- `scripts/ntfs-shrink-test.ps1` (`tamxos-next`): der Helfer baut mit
  ntfs-3g eine 256-MiB-NTFS-Platte, deren Dateien hinter 120 MiB liegen
  mit Löchern darunter; vom Stick `parts`, `ntfs info`, der Plan, ein
  nach zwei Stapeln angehaltenes Verkleinern mit der Warnung beim
  nächsten Start und `shrink undo`, das Verkleinern auf 120 MiB,
  `install-part nvme0 rest` als Plan in die Lücke; `ntfsfix -n`,
  `ntfsresize --info` und die Prüfsumme jeder Datei durch ntfs-3g nach
  dem Undo und nach dem Verkleinern.
- `scripts/chkdsk-shrink-test.ps1` aus einer Administrator-PowerShell:
  Windows legt eine GPT-VHD mit einer EFI-Systempartition wie auf der
  Platte eines PCs an, füllt ihr Volume so, dass Dateien hinter dem
  neuen Ende liegen, TamXOs auf dem Stick verkleinert es und plant
  `install-part` in die Lücke, und Windows hängt die Platte wieder ein:
  `chkdsk` darf nichts finden, das Volume darf nicht dirty sein, jede
  Datei muss mit ihrer Prüfsumme lesbar sein, Windows muss die kleinere
  Partition und die Lücke sehen und das Volume wieder in die Lücke
  vergrößern, mit erneut sauberem `chkdsk`.

## Offene Punkte

- Ein Volume, dessen `$MFT` oder `$MFTMirr` in Stücken hinter dem neuen
  Ende liegt, wird abgelehnt; sie in Stücken zu verschieben bräuchte
  den geteilten ersten Run der MFT, und der Bootsektor nennt mit
  `mft_lcn` nur ihren ersten Cluster.
- Ein Record, der für eine längere Run-Liste zu voll ist, wird
  abgelehnt; ein Attribut in eine Attributliste aufzuteilen geschieht
  nicht.
- Die Besitzerkarte braucht zusammenhängenden Speicher von einem Bit
  pro Cluster.

## Hinweise aus späteren Runden

- `parts` nennt ein BitLocker-Volume (`-FVE-FS-` in seinem ersten
  Sektor, `parts_bitlocker`); seit M76a lehnt `shrink` eines ab.
- `scripts/ntfs-shrink-test.ps1` nutzt `make-disk.sh ntfs-shrink-build`
  und `ntfs-shrunk-check` aus `docker/dualboot/`; bei
  `scripts/chkdsk-shrink-test.ps1` bestätigt der Nutzer die
  UAC-Abfrage.
