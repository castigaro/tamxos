# M27 – NTFS schreiben

Entwurf von `kernel/ntfsw.tmxl`, dem NTFS-Schreiber neben dem Leser aus
M26 (ADR 0042). Die Pfadschicht ruft ihn für jede Änderung unter einem
NTFS-Mount auf, dessen Schreibschutz-Code `NTW_OK` ist.

## Wann er schreibt

`ntfsw_probe` läuft beim Einhängen und liefert `NTW_OK` oder einen
Grund:

- `NTW_RO_HIBER` – `hiberfil.sys` beginnt mit `hibr` oder `wake`.
- `NTW_RO_DIRTY` – das Dirty-Flag von `$Volume`, oder ein `$LogFile`,
  dessen erste Restart-Seite weder ganz aus `0xFF` besteht noch in
  ihrer Restart-Area eine leere Client-Liste oder das Clean-Flag
  (`0x0002`) hat.
- `NTW_RO_FORMAT` – NTFS außer 3.1, Cluster über 4 KiB oder über der
  Größe eines Indexblocks, `$MFT` mit Attributliste oder residentem
  `$BITMAP`, `$Bitmap` oder `$LogFile` resident, `$UpCase` nicht
  128 KiB groß.

`ntw_maps` bildet einmal je Mount (`ntfs_gen`) die Runs von `$Bitmap`,
der Bitmap von `$MFT` und von `$LogFile` ab und liest `$UpCase`.

## Eine Änderung

`ntw_begin` leert bei der ersten Änderung eines Mounts `$LogFile` mit
`0xFF` und setzt das Dirty-Flag von `$Volume` (Eintrag 3, auch nach
`$MFTMirr` geschrieben). `ntw_end` schreibt die beiden Bitmap-Caches
hinaus, lässt den Leser seine zwischengespeicherte Suche und Daten
vergessen, löscht das Dirty-Flag, wenn die Platte nicht versagt hat,
und leert den Schreibcache der Platte.

- **Cluster.** `ntw_alloc` nimmt die Cluster direkt hinter dem letzten
  Run eines Streams, wenn sie frei sind, sonst einen freien Run, der
  einmal um das Volume herum ab einem Hinweis gesucht wird, sonst bis
  zu 256 Runs; `ntw_runs_append` verlängert den letzten Run, wenn der
  neue auf ihn folgt.
- **Einträge der MFT.** `ntw_mft_alloc` nimmt den ersten freien Eintrag
  ab 24, dessen Eintrag nicht belegt ist, mit seiner alten
  Folgenummer; fehlt einer, fügt `ntw_mft_grow` 64 Einträge hinzu, als
  freie formatiert, vergrößert die Bitmap von `$MFT` in ihren Clustern
  oder um einen und schreibt beide Attribute in Eintrag 0 und seinem
  Spiegel neu. Ein Eintrag wird mit einer neuen Update-Sequenznummer
  geschrieben (`ntw_protect`).
- **Attribute.** `ntw_attr_cut` und `ntw_attr_put` ändern einen Eintrag
  im Speicher, Letzteres in der Reihenfolge der Typen mit der nächsten
  Instanznummer; `ntw_res_attr` und `ntw_nonres_attr` bauen Attribute,
  die Runliste mit den wenigsten vorzeichenbehafteten Bytes kodiert.

## Verzeichnisse

`ntw_collect` liest jeden Eintrag eines Verzeichnisses, aus seiner Root
und jedem Block, den seine `$I30`-Bitmap als belegt markiert, ohne
Kindzeiger, und sortiert sie (Mergesort über Offsets) nach den Namen in
Großbuchstaben über `$UpCase` und dann exakt. Eine Änderung entfernt
die Einträge eines Eintrags der MFT (`ntw_drop`, auch seinen DOS-Namen)
und fügt einen hinzu (`ntw_add`).

`ntw_dir_write` schreibt die Liste zurück. Ein Verzeichnis ohne Blöcke
behält seine Einträge in der Root, solange sie in den Eintrag passen.
Sonst baut `ntw_tree` den B-Baum von den Blättern her: `ntw_pack` füllt
Blöcke, jeder Eintrag, der nicht mehr passt, geht eine Ebene hinauf mit
dem Block davor als Kind, und der letzte Block einer Ebene behält
mindestens einen Eintrag; die Ebenen wiederholen sich, bis ein Block
übrig ist, auf den der Endeintrag der Root zeigt. Ein Probelauf zählt
die Blöcke; fehlende werden hinter dem letzten Run von
`$INDEX_ALLOCATION` belegt, die Attribute und die Index-Root ändern sich
zuerst im Eintrag, dann werden die Blöcke geschrieben, dann der
Eintrag.

## Operationen

`ntfsw_mkdir`, `ntfsw_remove` (ein leeres Verzeichnis oder eine Datei
mit einem Namen und ohne Attributliste; Einträge unter 24 werden
abgelehnt), `ntfsw_stream_begin`/`put`/`end` (die Cluster werden am
Anfang belegt, der Eintrag und der Verzeichniseintrag am Ende, eine
Datei gleichen Namens geht dann), `ntfsw_write_file` und `ntfsw_rename`
(der Eintrag verliert seine Namen und bekommt einen POSIX-Namen, dessen Zeiten, Größen und Flags aus seinem
`$STANDARD_INFORMATION` und `$DATA` kommen, der
Verzeichniseintrag verlässt das alte Verzeichnis und kommt ins neue,
eine Datei des neuen Namens geht; ein Verzeichnis kann nicht unter sich
selbst wandern). Namen prüft `ntw_set_name`. Neue Einträge
übernehmen die Security-ID eines Geschwisters derselben Art
(`ntw_sec_pick`). Ein entfernter Eintrag mit Reparse-Punkt oder
Objekt-ID verlässt auch `$R` oder `$O`: `ntw_view_drop` schreibt diesen
View-Index mit demselben Schreiber neu (`ntw_ix`), die Schlüssel als
Folgen von 32-Bit-Zahlen verglichen.

## Tests

- `kernel/tests/ntfsw_test.tmxl` auf dem Fixture aus M26 mit geleertem
  `hiberfil.sys`: die Ablehnung im Ruhezustand, Verzeichnisse, Dateien
  im Ganzen und in Stücken, eine ersetzte Datei und ihre Cluster, eine
  abgebrochene Kopie, Namen, die Windows ablehnt, und einer mit
  Umlauten, 800 Namen in einem Verzeichnis in ihrer Reihenfolge
  zurückgelesen, die gewachsene MFT, Verschieben, eine Änderung der
  Schreibung, ein ersetztes Ziel, ein Verzeichnis, das nicht unter sich
  selbst kann, und am Ende jeder Cluster und Eintrag zurückgegeben bis
  auf das, was die MFT und die Indexblöcke des Fixtures behalten.
- `scripts/ntfsw-test.ps1` (`tamxos-next`): eine Platte von ntfs-3g, von
  TamXOs beschrieben (`mkdir`, `write`, ein `cp` von 12 MB, `cp -r` von
  500 Dateien in beide Richtungen, `mv`, `rm`, `rmdir`), von ntfs-3g mit
  jeder Prüfsumme zurückgelesen, `ntfsfix` sauber, und nach einem
  Neustart wieder zum Schreiben eingehängt.
- `scripts/chkdsk-test.ps1` (Administrator-PowerShell auf dem
  Entwicklerrechner): Windows formatiert eine VHD und schreibt einen
  komprimierten Ordner, CompactOS-Dateien in LZX, XPRESS 4K und 16K und
  1000 Dateien; TamXOs liest sie mit ihren Prüfsummen und schreibt,
  kopiert, verschiebt und löscht; Windows' `chkdsk` findet keine
  Probleme, und Windows liest jede Datei.

## Hinweise aus späteren Runden

- `vfs_nt_change` in der Pfadschicht leitet die Änderungen an den
  Schreiber.
- Regel: Jede Änderung schreibt die Indizes, die sie berührt, aus der
  sortierten Liste neu (`ntw_collect`, `ntw_dir_write`); Indexblöcke nie
  an Ort und Stelle teilen oder zusammenlegen.
- Datensätze mit harten Links oder einer Attributliste werden nie
  geändert.
- Neue Namen sind POSIX-Namen, da `chkdsk` neben jedem Win32-Namen einen
  DOS-Namen verlangt; ein umbenannter Datensatz nimmt seine Größen aus
  dem Datensatz (`ntw_dup`).
- `scripts/ntfsw-test.ps1` bekommt seine Platte von `make-disk.sh
  ntfs-tree`; bei `scripts/chkdsk-test.ps1` bestätigt der Nutzer die
  UAC-Abfrage.
