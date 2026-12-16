*Deutsche Fassung von [docs/kernel/m6a-design.md](../../kernel/m6a-design.md); das englische Original ist maßgeblich.*

# M6a-Entwurf – Speicher

Der erste Schritt zum Selbst-Hosting: ein Blockgerät, ein Dateisystem, ein Weg,
Dateien hinein- und herauszubekommen, und Shell-Befehle. Es gelten die
Grundregeln aus `docs/de/kernel/m1-design.md` (Englisch, keine Ausgabe
außerhalb von `_print`-Prozeduren, Host-Tests, statische Puffer). Host-Tests
laufen mit `cargo run --release -- run <test.tmxl>` aus `seed/`.

## Umgebung

Der Container hält ein rohes Disk-Image im Docker-Volume `tamxos-data`
(`/data/tamxos-disk.img`, 64 MiB, von `run-qemu.sh` angelegt, wenn es fehlt)
und bindet es als virtio-blk-Gerät ein (`-drive ...,if=virtio`, PCI
1af4:1001). Dateien überstehen Container-Neubauten. `scp file tam@<host>:name`
und `scp tam@<host>:name file` funktionieren mit dem Standard-Client über die
Exec-Anfragen `scp -t name` und `scp -f name`.

## Blockschicht (`kernel/blk.tmxl`, lead)

```
const BLK_SECTOR: u64 = 512
proc virtio_blk_init() -> bool in boot        -- finds the device, sets up queue 0
proc virtio_blk_capacity() -> u64 in any      -- sectors
proc virtio_blk_read(sector: u64, count: u64, buf: @u8) -> bool in any
proc virtio_blk_write(sector: u64, count: u64, buf: @u8) -> bool in any
```

Anfragen werden bis zum Abschluss gepollt. Das Dateisystem erreicht das Gerät
über Hooks, damit es auf dem Host gegen eine RAM-Disk laufen kann:

```
static blk_read  : proc(u64, u64, @u8) -> bool = blk_read_unset   -- (sector, count, buf)
static blk_write : proc(u64, u64, @u8) -> bool = blk_write_unset
static blk_sectors : u64
```

`blk.tmxl` hält diese Hooks und die Standardwerte für „nicht gesetzt“;
`virtio_blk_init` richtet sie auf den Treiber und setzt `blk_sectors`. Das
Dateisystem ruft `blk_read_sectors` und `blk_write_sectors` auf (Wrapper mit
Grenzprüfung und Zählern), nie die Hooks direkt. `fs.tmxl` bezieht seine Uhr über
`static fs_clock : proc() -> u64 = fs_clock_zero`, sodass es keine
Hardware-Abhängigkeit hat; `main.tmxl` richtet sie auf `arch_ticks`.

## Dateisystem TamFS (`kernel/fs.tmxl`, agent A)

Ein flaches Dateisystem eigenen Entwurfs mit 4-KiB-Blöcken:

- Block 0: Superblock `TamSuper` – `magic: [u8; 8]` = `TAMFS001`,
  `block_count: u64`, `inode_count: u64` (256), `bitmap_block: u64` (1),
  `bitmap_blocks: u64`, `inode_block: u64`, `inode_blocks: u64`,
  `data_block: u64`, `generation: u64` (bei jedem Einhängen erhöht).
- Block-Bitmap: ein Bit je Block, gesetztes Bit = belegt; Blöcke vor
  `data_block` sind immer belegt.
- Inode-Tabelle: `TamInode` zu 128 Bytes – `name: [u8; 56]` (nullterminiert,
  leer = frei), `size: u64`, `blocks: [u32; 12]` (direkt), `indirect: u32`
  (ein Block mit bis zu 1024 Blocknummern), `flags: u32`, `mtime: u64`
  (Ticks), Auffüllung auf 128.
- Maximale Dateigröße 12 × 4 KiB + 1024 × 4 KiB = 4 MiB + 48 KiB.

```
proc fs_format(sectors: u64) -> bool in any         -- writes an empty file system onto the device
proc fs_mount() -> bool in any                      -- reads and validates the superblock
proc fs_mounted() -> bool in any
proc fs_count() -> u64 in any                       -- files
proc fs_name(index: u64, out: @u8) -> u64 in any    -- name of the n-th used inode (0 when none), returns the length
proc fs_size(name: @u8, len: u64) -> u64 in any     -- u64 max when absent
proc fs_exists(name: @u8, len: u64) -> bool in any
proc fs_read(name: @u8, len: u64, offset: u64, buf: @u8, max: u64) -> u64 in any  -- bytes read
proc fs_write(name: @u8, len: u64, offset: u64, data: @u8, n: u64) -> bool in any -- creates or grows the file
proc fs_truncate(name: @u8, len: u64, size: u64) -> bool in any
proc fs_delete(name: @u8, len: u64) -> bool in any
proc fs_free_blocks() -> u64 in any, proc fs_total_blocks() -> u64 in any
proc fs_selftest() -> bool in any                   -- creates, writes, reads back, deletes a file
```

Namen sind 1 bis 55 Bytes druckbares ASCII ohne `/`. Schreibzugriffe sind
Write-through: Ein geänderter Bitmap-, Inode- oder Datenblock geht an das
Gerät, bevor der Aufruf zurückkehrt; ein kleiner Cache aus wenigen Blöcken ist
erlaubt. `fs_write` über die aktuelle Größe hinaus füllt die Lücke mit Nullen.
Host-Test mit einer RAM-Disk von 2 MiB hinter den Hooks: Formatieren,
Einhängen, erneutes Einhängen behält Dateien, Wachsen über den indirekten
Block, Löschen gibt Blöcke frei, Namensgrenzen, Lesen mit Offset, Kürzen.

## scp-Senke und -Quelle (`kernel/ssh/scp.tmxl`, agent B)

Ein Zustandsautomat für das scp-Wire-Protokoll, byteweise getrieben, mit einem
Ausgabe-Hook und unabhängig von der SSH-Sitzung:

```
record ScpSession ... end
proc scp_begin_sink(s: @ScpSession, name: @u8, len: u64, write: proc(@u8, u64)) in any   -- "scp -t name"
proc scp_begin_source(s: @ScpSession, name: @u8, len: u64, write: proc(@u8, u64)) in any -- "scp -f name"
proc scp_feed(s: @ScpSession, c: u8) in any       -- one byte from the client
proc scp_pump(s: @ScpSession) in any              -- source side: sends the next piece of the file
proc scp_done(s: @ScpSession) -> bool in any
proc scp_failed(s: @ScpSession) -> bool in any
```

Senke: `\0` senden, `C<mode> <size> <name>\n` lesen (auch `T`-Zeitzeilen
akzeptieren und mit `\0` beantworten), `\0` senden, `size` Bytes über
`fs_write` in 4-KiB-Stücken in die Datei speichern (vorher kürzen), das
abschließende `\0` lesen, `\0` senden, fertig. Fehler (`D`-Verzeichnissätze,
fehlende Größe) werden mit `\1error\n` beantwortet und schlagen fehl. Quelle:
auf das `\0` des Clients warten, `C0644 <size> <name>\n` senden, auf `\0`
warten, die Datei in 4-KiB-Stücken über den Hook senden, `\0` senden, auf `\0`
warten, fertig. Der in der Kommandozeile angegebene Name hat Vorrang vor dem
Namen in der `C`-Zeile. Host-Test mit einem RAM-Dateisystem (den Hooks des
fs-Moduls) und einem mitschneidenden Ausgabe-Hook.

## Shell-Befehle (agent C, ändert `kernel/shell.tmxl` und deren Test)

`ls` (Name und Größe je Zeile, dann `<n> files, <free>/<total> blocks`),
`cat <name>` (gibt die Datei als Text aus, nicht druckbare Bytes als `.`,
höchstens 64 KiB), `rm <name>`, `write <name> <text>` (ersetzt den Inhalt der
Datei durch den Text), `df` (Blöcke), `hexdump <name>` (die ersten 256 Bytes).
Alle über die `fs_*`-API; `help` listet sie auf.

## Integration (lead)

`main.tmxl`: `virtio_blk_init`, `fs_mount` (formatieren, wenn der Superblock
fehlt), Selbsttest `fs`. `ssh.tmxl`: Exec-Anfragen, die mit `scp -t ` oder
`scp -f ` beginnen, führen auf dem Kanal eine `ScpSession` statt der Shell aus.
`docker/run-qemu.sh` und `compose.yml`: das Daten-Volume und das Laufwerk.
`scripts/storage-test.ps1`: eine Datei per `scp` hinaufladen, per `ssh ... cat`
lesen, per `scp` herunterladen, vergleichen, `rm`, und prüfen, dass eine Datei
einen Container-Neustart übersteht.

## Ergebnis

Wie entworfen umgesetzt, mit diesen Verfeinerungen: `fs_format` hängt das neue
Dateisystem ein, `fs_total_blocks` zählt den Datenbereich, `fs_truncate` legt
eine fehlende Datei an, Lücken sind Löcher, die als Nullen gelesen werden, und
`fs_write` schlägt ohne Nebenwirkungen fehl, wenn Platz oder ein Inode fehlt.
Der scp-Parser akzeptiert Optionsgruppen, `--` und in Anführungszeichen
gesetzte Pfade und nimmt die letzte Pfadkomponente; eine fehlgeschlagene
Übertragung meldet den Exit-Status 1. Der SSH-Ausgabepuffer wuchs auf 80 KiB,
damit `cat` einer 64-KiB-Datei in eine Antwort passt. Der scp-Client braucht
`-O`, da OpenSSH 9 und neuer standardmäßig SFTP verwendet.

Dateinamen dürfen `/` als Trennzeichen enthalten (nicht an erster oder letzter
Stelle, nie doppelt), sodass `kernel/net/tcp.tmxl` ein einziger flacher Name ist.
Die scp-Senke nimmt mehrere Dateien je Sitzung an, folgt `D`/`E`-Sätzen mit
einem Verzeichnispräfix (acht Ebenen, 55 Bytes) und endet, wenn der Client
seine Eingabe schließt; die Quelle behält den vollen Pfad und kündigt nur
ihren Basisnamen an.

Die Senke schreibt später 64 KiB je `fs_write`, wie `cp`: Jedes
`fs_write` ist eine eigene Journal-Transaktion, und Stücke von 4 KiB
hielten einen Upload auf etwa 0,25 MB/s auf dem Heimserver und 0,3 MB/s
auf einem schnelleren PC, während 64 KiB etwa 1,4 MB/s erreichen. Die
Quelle sendet weiter Stücke von 4 KiB, die ihr Antwortpuffer von 4352
Bytes fasst.
