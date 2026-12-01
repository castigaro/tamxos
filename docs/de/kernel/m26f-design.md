# M26f – Komprimierte NTFS-Dateien und CompactOS

Entwurf des Lesens von Dateien, die mit LZNT1 komprimiert sind, und von
Dateien, die CompactOS mit XPRESS oder LZX gepackt hat (ADR 0041). Er
erweitert den NTFS-Leser aus M26 (`docs/kernel/m26-design.md`).

## Dekoder

`kernel/ntfs_lz.tmxl` hat drei Prozeduren, jede für einen Puffer:

- `lznt1(src, n, dst, cap)` – Chunks bis 4 KiB, jeder mit einem
  16-Bit-Kopf (Bit 15: gepackt; die unteren 12 Bit: seine Länge minus
  3); ein gepackter Chunk hält Flag-Bytes für je acht Token, ein
  Rückverweis teilt seine 16 Bit nach der Position im Chunk. Ein Kopf 0
  beendet den Strom. Sie liefert die geschriebenen Bytes oder `LZ_NONE`.
- `xpress_huff(src, n, dst, out)` – Blöcke von 64 KiB, jeder beginnt mit
  256 Bytes 4-Bit-Codelängen für 512 Symbole, dekodiert über eine
  Tabelle von 15 Bit; Symbole über 255 sind Treffer mit einem
  optionalen Längenbyte und -wort. Wahr, wenn genau `out` Bytes
  herauskamen.
- `lzx(src, n, dst, out)` – ein Chunk, wie WIM und WOF ihn packen:
  Verbatim-, Aligned- und gespeicherte Blöcke, ein Hauptbaum mit 496
  Symbolen (30 Offset-Slots für ein Fenster von 32 KiB), ein Längenbaum,
  der Vorbaum für die Längen, die drei wiederholten Offsets und die
  E8-Übersetzung, die am Ende rückgängig gemacht wird. Ein gespeicherter
  Block beginnt am nächsten 16-Bit-Wort.

## Lesepfad

`ntfs_data_open` setzt `ntfs_store`:

- `NTFS_STORE_PLAIN` – wie in M26.
- `NTFS_STORE_LZNT1` – ein nicht residentes `$DATA` mit Flag `0x0001`;
  die Einheit ist `cluster << cu` Bytes groß (`cu` von Offset `0x22`,
  höchstens 64 KiB). `ntfs_lznt1_unit` zählt die Cluster, die am Anfang
  der Einheit vorhanden sind: alle heißen gespeichert, keiner heißt
  Nullen, ein Teil heißt LZNT1 aus diesen Clustern. Der Teil hinter der
  initialisierten Größe liest sich als Nullen.
- `NTFS_STORE_WOF` – Reparse-Tag `0x80000017` mit WOF-Version 1,
  Provider 2 und File-Provider-Version 1; die Algorithmen 0, 1, 2, 3
  sind XPRESS 4K, LZX 32K, XPRESS 8K, XPRESS 16K. `ntfs_data` bildet dann
  den Stream `WofCompressedData` ab; `ntfs_data_size` ist die Größe des
  unbenannten Streams. `ntfs_wof_chunk` liest die beiden
  Tabelleneinträge um den Chunk, nimmt einen Chunk, der so lang wie
  seine Daten ist, als gespeichert und entpackt die anderen.

`ntfs_read` kopiert aus `ntfs_unit`, das die Einheit oder den Chunk mit
der Nummer `ntfs_unit_no` hält; ein gescheitertes Entpacken löscht die
Nummer. Attributnamen werden als ASCII-Zeichenketten verglichen
(`ntfs_attr_named`, auch in der Attributliste), so nehmen `$I30` und
`WofCompressedData` denselben Weg.

## Tests

- `kernel/tests/ntfs_lz_test.tmxl`: Text, Rauschen und gemischte Daten,
  die Windows' `RtlCompressBuffer` als LZNT1 und XPRESS gepackt hat, und
  zwei WIM-Ressourcen von wimlib in LZX (eigener Maschinencode über fünf
  Chunks mit E8-Aufrufen, der Anfang von `tamxos.efi`, den
  `make-ntfs-fixture.sh lzx` nimmt, und Text), alle Byte für Byte; kaputte Daten
  und ein zu kleines Ziel werden abgelehnt.
- `kernel/tests/ntfs_test.tmxl` auf dem Fixture von
  `docker/dualboot/make-ntfs-fixture.sh`: eine komprimierte Datei aus
  Einheiten, die sich packen lassen, und Einheiten, die ganz gespeichert
  sind, und CompactOS-Dateien in XPRESS 4K, LZX 32K und XPRESS 16K, die
  `wof_file` aus einer wimlib-Ressource baut (`attr` schreibt den
  benannten Stream, `setfattr` den Reparse-Punkt), stückweise gegen
  `ntfs-*.raw` gelesen.
- `scripts/ntfs-test.ps1` (`tamxos-next`): eine komprimierte Datei von
  6 MB und zwei CompactOS-Dateien, von der NTFS-Platte auf TamFS und
  zurück kopiert, mit den Prüfsummen ihrer Originale.
