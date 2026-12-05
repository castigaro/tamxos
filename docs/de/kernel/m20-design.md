*Deutsche Fassung von [docs/kernel/m20-design.md](../../kernel/m20-design.md); das englische Original ist maßgeblich.*

# M20-Entwurf – Speicher

M20 gibt TamXOs die Platten eines echten PCs: SATA über AHCI und NVMe.
Der Befehl `install-disk` bringt ein vollständiges TamXOs auf eine solche
Platte:
- den BIOS-Boot-Bereich;
- die ESP mit dem Loader;
- die TamFS-Partition.

Die Maschine bootet dann von dieser Platte. virtio-blk bleibt für den
Container. Die Entscheidungen stehen in ADR 0030; die Sicht des Nutzers
steht in [disk.md](../guide/disk.md#plattengeräte-und-install-disk).

Vier Agenten arbeiteten parallel:
- A: der AHCI-Treiber, in `kernel/ahci.tmxl`;
- B: der NVMe-Treiber, in `kernel/nvme.tmxl`;
- C: die Gerätetabelle, in `kernel/blkdev.tmxl`: die Wahl der
  Root-Platte, der Shell-Befehl `disks` und die Treiber-Hooks;
- D: `install-disk`, in `kernel/setup.tmxl`, und sein Shell-Befehl.

Die Leitung machte den Container (zusätzliche Platten auf `tamxos-next`,
ein einmaliger Boot von ihnen), `scripts/disk-test.ps1`, die Verdrahtung
in `kernel/main.tmxl`, die Doku und den Deploy. Diese Seite ist der
Vertrag, nachgeführt auf das Gebaute; die Namen unten sind die im Code.

Gemeinsame Regeln:
- Kein neues Sprachmerkmal, und der Seed bleibt, wie er ist.
- Host-Tests (`proc kmain(u: u64) -> u64 in boot`, 0 heißt bestanden)
  laufen auch im laufenden Kernel, also berühren sie nie einen Port,
  MMIO oder eine echte Platte. Die Treiber werden gegen ein Gerätemodell
  im Speicher getestet, hinter Prozedur-Statics für die
  Registerzugriffe, wie es `lapic.tmxl` und `pci.tmxl` tun.
- **Nie auf eine Platte schreiben, die nicht leer ist oder nicht TamXOs
  gehört.** Die einzige Ausnahme ist ein ausdrückliches `erase` eines
  Admins. Kein Treiber formatiert, partitioniert oder schreibt etwas von
  sich aus; nur `install-disk` schreibt auf eine Platte, die nicht die
  Root-Platte ist.
- Code-Kommentare: ein sachlicher Satz.
- `kernel/ssh/ssh.tmxl` und `kernel/net/tcp.tmxl` bleiben unverändert.
- `cd seed && cargo test`, jeder Host-Test des Kernels (`tamxlc run` auf
  jedem `kernel/**/tests/*_test.tmxl`) und `cargo run --release -- build
  ../tamxos.toml` laufen durch.

## Treiberschnittstelle (A und B)

Beide Treiber bieten dieselben Prozeduren, `<p>` ist `ahci` oder `nvme`:

```
proc <p>_init() -> u64 in boot          -- disks found; logs one line per disk
proc <p>_count() -> u64 in any
proc <p>_sectors(i: u64) -> u64 in any  -- in 512-byte sectors
proc <p>_read(i: u64, sector: u64, count: u64, buf: @u8) -> bool in any
proc <p>_write(i: u64, sector: u64, count: u64, buf: @u8) -> bool in any
proc <p>_flush(i: u64) -> bool in any
proc <p>_model(i: u64, out: @u8, cap: u64) -> u64 in any   -- model text, trimmed
```

- **Polling.** Jeder Aufruf wartet durch Polling auf den Abschluss, mit
  einem Zeitlimit von 5 s, gemessen mit `arch_ticks()`, und dreht dabei
  mit `cpu.pause()`. Ein Warten endet auch nach 200 Millionen Pausen
  ohne Tick, sodass ein stehender Timer es nicht aufhängt. Eine
  Zeitüberschreitung gibt false zurück und wird einmal gemeldet. In
  dieser Runde gibt es keine Interrupts.
- **Puffer.** Jede Länge und Ausrichtung, über einen statischen,
  seitenausgerichteten Bounce-Puffer von 128 KiB je Treiber. Anfragen
  werden in Stücke von höchstens 256 Sektoren geteilt (NVMe: auch
  höchstens so viel, wie `MDTS` erlaubt). `count` darf bis 65535 gehen.
- **Platten.** Höchstens 4 je Treiber. Platten müssen 512-Byte-Sektoren
  haben; jede andere Sektorgröße wird gemeldet und nicht angeboten.
- **Abbildungen.** BARs werden mit `paging_map_range` und
  `PAGE_NO_CACHE` ungecacht abgebildet. Bus Mastering und Memory Space
  werden im PCI-Command-Register eingeschaltet.
- **Hooks.** Registerzugriffe, Abbildung, Uhr und Protokoll sind
  Prozedur-Statics (`ahci_rd`, `ahci_wr`, `ahci_map`, `ahci_clock`,
  `ahci_log`; `nvme_read32`, `nvme_write32`, `nvme_map`, `nvme_clock`,
  `nvme_log`), die die Tests auf ihre Modelle richten.

## AHCI (Agent A: `kernel/ahci.tmxl`, `kernel/tests/ahci_test.tmxl`)

- **Controller.** Klasse 01/06 Prog-IF 01 in der PCI-Tabelle suchen (der
  ICH9 von q35 ist 8086:2922). ABAR ist BAR5. `GHC.AE` setzen. Die
  BIOS/OS-Übergabe erledigen, wenn `CAP2.BOH` gesetzt ist.
- **Ports.** Für jeden Port in `PI`, dessen `SSTS.DET` 3 ist:
  - die Signatur wird vor dem Start und danach noch einmal geprüft: Ein
    unberührter Port darf vor dem Start noch 0xFFFFFFFF lesen, danach
    wird nur ATA (0x00000101) genommen;
  - ihn anhalten (ST und FRE löschen, auf CR und FR warten);
  - ihm eine Befehlsliste (1 KiB), einen Bereich für empfangene FIS
    (256 B) und eine Befehlstabelle mit bis zu 8 PRDT-Einträgen zu 16 KiB
    geben, alles statisch;
  - `SERR` und `IS` löschen, `SUD` und `POD` setzen, dann ihn starten;
  - IDENTIFY DEVICE (0xEC) liefert das Modell (Wörter 27–46,
    bytevertauscht) und die 48-Bit-Sektorzahl (Wörter 100–103); eine
    Platte ohne 48-Bit-Adressierung wird nicht angeboten;
  - logische Sektorgröße aus den Wörtern 106 und 117–118: nur 512 wird
    angenommen.
  - ATAPI (0xEB140101) und Port-Multiplier werden übersprungen.
- **E/A.** READ DMA EXT (0x25), WRITE DMA EXT (0x35) und FLUSH CACHE EXT
  (0xEA) über Befehlsslot 0, in Anfragen von höchstens 256 Sektoren (die
  8 PRDT-Einträge zu 16 KiB). `CI` pollen und `IS.TFES`, `TFD`
  ERR/DRQ/BSY prüfen. Bei einem Fehler oder einer Zeitüberschreitung
  einen Port-Reset (COMRESET über `SCTL`) ausführen und die Anfrage
  scheitern lassen.
- **Protokoll:**
  - `ahci: port 0 disk QEMU HARDDISK, 524288 sectors` oder `ahci: none`;
  - `ahci: port N sector size 4096, not offered`;
  - `ahci: port N no 48-bit addressing, not offered`;
  - `ahci: port N does not start`;
  - `ahci: port N timeout`;
  - `ahci: port N error, status 0x.., error 0x..`.
- **Tests.** Ein Modell des HBA und eines Ports im Speicher. Der Test
  beantwortet einen Befehl, indem er die Befehlsliste und die Tabelle,
  auf die sie zeigt, ansieht, dann Daten kopiert und die Bits setzt. Er
  prüft:
  - das Auswerten von IDENTIFY (Modell, Größe, eine 4-KiB-Platte
    abgelehnt);
  - Lese- und Schreib-Rundreisen durch den Bounce-Puffer mit ungeraden
    Ausrichtungen und Anfragen größer als 128 KiB;
  - einen Task-File-Fehler;
  - eine Zeitüberschreitung mit einem Modell, das nie fertig wird.

## NVMe (Agent B: `kernel/nvme.tmxl`, `kernel/tests/nvme_test.tmxl`)

- **Controller.** Klasse 01/08 Prog-IF 02. BAR0 ist 64-bittig. Der
  Doorbell-Abstand kommt aus `CAP.DSTRD`, das Zeitlimit aus `CAP.TO`.
- **Einrichtung:**
  - abschalten (`CC.EN` 0, auf `CSTS.RDY` 0 warten);
  - Admin-Queues mit 16 Einträgen (statisch, seitenausgerichtet) in
    `AQA`/`ASQ`/`ACQ`;
  - `CC` mit I/O-SQ-Eintragsgröße 6, CQ-Eintragsgröße 4, MPS 0 (4 KiB);
    einschalten, auf `RDY` warten; `CSTS.CFS` prüfen.
- **Identify.** Identify Controller (CNS 1) liefert das Modell, Bytes
  24–63, und `MDTS`, das eine Übertragung auf 2^MDTS Seiten begrenzt.
  Identify Namespace (CNS 0) für jede aktive Namespace-ID aus der
  CNS-2-Liste, oder, wenn der Controller diese Liste nicht liefert, für
  die IDs 1 bis `NN`; bis zu 4. `NSZE` ist die Größe, das Format kommt aus
  `FLBAS`/`LBAF`; nur LBADS 9 (512 Byte) ohne Metadaten wird angenommen.
- **I/O-Queue-Paar** mit 64 Einträgen: Create I/O CQ (Opcode 5, ohne
  Interrupts), dann Create I/O SQ (Opcode 1).
  - Read (0x02), Write (0x01) und Flush (0x00) auf Queue 1, geteilt beim
    kleineren Wert von 256 Sektoren und `MDTS`.
  - Die PRPs zeigen in den Bounce-Puffer: PRP1 auf die erste Seite, PRP2
    auf die zweite Seite oder auf eine PRP-Liste, wenn mehr Seiten
    benutzt werden (eine statische, seitenausgerichtete Liste).
  - Abschluss über das Phasenbit; ein Statusfeld ungleich 0 ist ein
    Fehler.
  - Doorbells: SQ-Tail und CQ-Head.
- **Zeitüberschreitung.** Ein Befehl, der die Zeit überschreitet, nimmt
  den ganzen Controller vom Netz, einmal gemeldet; seine Namespaces
  scheitern bei jeder späteren Anfrage.
- **Protokoll:**
  - `nvme: nvme0 namespace 1 QEMU NVMe Ctrl, 524288 sectors` oder
    `nvme: none`;
  - `nvme: namespace N has 4096-byte sectors, not offered`;
  - `nvme: controller bb:dd.f <reason>`, zum Beispiel `timed out; its
    disks are offline`.
- **Tests.** Ein Controller-Modell im Speicher, das bei einem
  Doorbell-Schreiben Submission-Einträge verbraucht und Completions mit
  der Phase einstellt. Es prüft:
  - die Admin-Einrichtung (Registerwerte);
  - das Auswerten von Identify, samt einem abgelehnten 4-KiB-Format;
  - PRP1, PRP2 und die PRP-Liste für 1, 2 und 32 Seiten;
  - Lese- und Schreib-Rundreisen;
  - einen Fehlerstatus;
  - einen Phasenwechsel nach 64 Befehlen;
  - eine Zeitüberschreitung.

## Gerätetabelle und Root-Platte (Agent C: `kernel/blkdev.tmxl`, Hooks in `kernel/virtio_blk.tmxl`, `kernel/shell.tmxl` für `disks` und die Kopfzeile von `disk`, `kernel/tests/blkdev_test.tmxl`)

- **Tabelle.** `blkdev_scan() in boot` füllt eine Tabelle von bis zu 12
  Geräten aus der virtio-Platte und beiden Treibern, in dieser
  Reihenfolge: virtio, NVMe, AHCI. Jeder Eintrag hält `name`, Art,
  Treiberindex und Sektoren. Die Namen sind `vd0`, `nvme0` … und
  `sd0` …, je Art gezählt.
- **Zugriff.**
  - `blkdev_count()`, `blkdev_name(i, out, cap)`, `blkdev_find(name,
    len) -> u64` (`BLKDEV_NONE`, wenn es fehlt), `blkdev_sectors(i)`,
    `blkdev_kind(i)`, `blkdev_kind_name(i)` (`virtio`, `nvme`, `ahci`)
    und `blkdev_model(i, out, cap)` (leer für die virtio-Platte);
  - `blkdev_read`/`blkdev_write`/`blkdev_flush(i, …)`, die nach der Art
    verteilen. Sie arbeiten auf dem rohen Gerät, unterhalb der
    Verschlüsselung von M17;
  - `blkdev_tamxos(i)`, `blkdev_blank(i)`, `blkdev_state(i)` und
    `blkdev_describe(i, out, cap)` für das, was eine Platte enthält.
- **virtio.** `virtio_blk_read` und `virtio_blk_write` teilen Anfragen in
  Stücke von höchstens 1024 Sektoren, und `virtio_blk_flush` gibt es für
  die Verteilung; das Legacy-Gerät schreibt durch, also prüft es nur,
  dass das Gerät da ist.
- **Root-Platte.** `blkdev_choose_root() in boot` nimmt das erste Gerät
  in der Tabellenreihenfolge, das eine TamXOs-Platte enthält:
  - eine GPT (die primäre, sonst das Backup im letzten Sektor), deren
    Einträge den TamFS-Typ enthalten, oder
  - Sektor 0 mit den Bytes der Stage 1 von TamXOs.
  Enthält keines eine, nimmt es `vd0`, falls vorhanden, denn nur die
  virtio-Platte des Containers darf aus dem leeren Zustand eingerichtet
  werden (die Regel von M17 und M19). Sonst gibt es keine Root, und der
  Kernel läuft ohne Dateisystem.
  - `blkdev_use_root(i)` richtet `blk_read`/`blk_write` auf
    `blkdev_root_read`/`blkdev_root_write` und setzt `blk_sectors` und
    `blk_device_sectors`, sodass GPT, Fenster, Verschlüsselung, TamFS
    und ESP unverändert darauf arbeiten.
  - Es meldet `kernel: root disk sd0 (ahci, 524288 sectors)` oder
    `kernel: no root disk`.
  - `blkdev_root() -> u64` liefert ihren Index.
- **`virtio_blk_init`** setzt die Hooks nicht mehr selbst;
  `blkdev_choose_root` tut es. `kmain` ruft nach der virtio-Platte
  `ahci_init`, `nvme_init`, `blkdev_scan` und `blkdev_choose_root` auf.
- **Selbsttest.** `blkdev_selftest` besteht, wenn es eine Root-Platte
  gibt und ihr Sektor 0 sich lesen lässt; die Selbsttestzeile
  `virtio-blk` wurde zu `disk`.
- **`disks`** (jeder Nutzer) gibt eine Zeile je Gerät aus: `<name>
  <kind> <sectors> sectors <MiB> MiB <model> <state>`, etwa `sd0 ahci
  8192 sectors 4 MiB QEMU HARDDISK root`. Das Modell ist `-`, wenn es
  keines gibt, und ohne Geräte lautet die Antwort `disks: none`. Der
  Zustand ist, in dieser Rangfolge:
  - `root`, die Root-Platte;
  - `tamxos`, eine GPT mit dem TamFS-Typ oder die Stage 1 von TamXOs;
  - `gpt`, eine andere GPT oder ein schützender MBR;
  - `mbr`, die Signatur 55 AA in Sektor 0;
  - `blank`, das erste und das letzte MiB lesen sich als Nullen (ein
    Lesefehler zählt als nicht leer);
  - `unknown`, alles andere.
- **`disk`** beginnt mit einer Zeile für die Root, `disk: root vd0
  (virtio, N sectors)`, und lässt sie ohne Root weg.
- **Hilfe.** `disks` und `install-disk` bekommen je eine Hilfezeile;
  `shell_test` zählt 50 Zeilen und Lektion 12 des Kurses 51.
- **Tests:** RAM-gestützte Attrappen jeder Art hinter der Verteilung,
  die Benennung, die Wahl der Root (eine TamXOs-Platte auf `sd0` gewinnt
  gegen ein leeres `vd0`; ein leeres `sd0` wird nie gewählt) und die
  Zustände von `disks`.

## install-disk (Agent D: `kernel/setup.tmxl`, `kernel/shell.tmxl` für den Befehl, `kernel/tests/setup_test.tmxl`)

- **`install-disk <dev> [erase]`** (Admins) klont das laufende System auf
  eine andere Platte. Seine Hilfezeile lautet `copy TamXOs onto a blank
  disk, or with erase onto any but the root; admins`.
  - die Root-Platte muss eine vollständige GPT mit ESP haben (nicht
    schwebend), und das Ziel darf nicht die Root sein;
  - das Ziel muss leer sein (wie `disks` es bestimmt), oder das zweite
    Wort muss `erase` sein;
  - das Ziel muss mindestens den letzten benutzten Sektor der Root (das
    Ende der ESP) plus 34 Sektoren fassen.
- **Was es schreibt,** alles über `blkdev_read`/`blkdev_write` auf den
  rohen Geräten, sodass ein verschlüsseltes TamFS als Chiffretext kopiert
  wird, samt seinem Header:
  1. Nullen über das erste und das letzte MiB des Ziels schreiben (die
     alten Tabellen).
  2. LBA 0 und LBA 34 bis zum Ende der ESP von der Root kopieren, nach
     `fs_sync()` und `fat_sync()`. Sektor 0 geht ohne seine
     MBR-Plattensignatur hinüber, sodass der Tabellenschritt eine neue
     zieht.
  3. Eine neue primäre und Backup-GPT für die Größe des Ziels schreiben:
     - dieselben drei Partitionen an denselben LBAs;
     - eine neue Platten-GUID und neue Partitions-GUIDs aus dem
       Zufallspool;
     - LastUsableLBA = Größe − 34; der schützende MBR passend zum Ziel.
     Die Bausteine von `gpt.tmxl` wurden dafür geräteneutral:
     `gpt_protect_on(rd, wr, sectors)`, `gpt_write_backup_on(hdr,
     entries, alt, wr)` und `gpt_build_header(hdr, entries, alt)`;
     `gpt_protect`, `gpt_write_backup` und `gpt_setup` rufen sie für die
     Root auf und verhalten sich wie bisher.
  4. Das Ziel flushen.
  Der Platz hinter der ESP bleibt in dieser Runde ungenutzt.
- **In Schritten.** Die Kopie läuft in Schritten von 1 MiB aus dem Poll
  der Shell, wie `encrypt` (`shell_busy`), sodass das Netz lebendig
  bleibt. Die Shell gibt aus:
  - `install-disk: copying N MiB to sd0`;
  - `install-disk: 10 %` … `install-disk: 100 %`;
  - `install-disk: sd0 holds TamXOs; it boots from the BIOS and from
    UEFI`.
  Ein Gerätefehler beendet sie mit `install-disk: device error, stopped;
  the target is not usable until install-disk runs again`.
- **Ohne ihre Shell.** Hat 3 s lang keine Shell die Kopie
  weitergeschoben, etwa weil ihre SSH-Sitzung geschlossen wurde, beendet
  `setup_poll` in der Hauptschleife sie und meldet `install-disk:
  finished without its shell; the disk holds TamXOs` oder `install-disk:
  device error without its shell, stopped`.
- **Ablehnungen,** jede mit einer Zeile und ohne etwas zu schreiben; alle
  außer der Usage-Zeile beginnen mit `install-disk: `:
  - `permission denied: for admins only` für einen Nutzer, der kein
    Admin ist;
  - `usage: install-disk <dev> [erase]`;
  - `<dev>: no such device`;
  - `<dev> is the root disk`;
  - `<dev> is not blank; add erase to overwrite it`;
  - `<dev> is too small; it needs N sectors`;
  - `the root disk has no complete GPT with an ESP`;
  - `a copy is running`;
  - `cannot sync the file systems`.
- **Während der Kopie.** Schreibzugriffe des Dateisystems dürfen die
  Quelle nicht ändern, solange die Kopie läuft. `setup_wrap_root()`
  setzt `setup_root_write` vor den Schreib-Hook der Root, direkt auf das
  Gerät und unter die Verschlüsselung. Solange `setup_copying` gesetzt
  ist, scheitert jeder Schreibzugriff auf die Root mit einem
  E/A-Fehler, den TamFS zurückrollt. Die Shell beantwortet andere
  Befehle mit `busy`, wie während `encrypt`. Eine laufende
  `encrypt`-Umwandlung hält bei diesem Fehler an und geht mit dem
  nächsten `encrypt` weiter.
- **Tests:**
  - eine RAM-Root mit GPT, TamFS und ESP;
  - ein leeres, größeres RAM-Ziel;
  - nach `install-disk` hängt sich das TamFS des Ziels über ein zweites
    Fenster ein und listet dieselben Dateien, seine ESP hängt sich ein
    und hat den Loader, und beide GPT-Kopien sind gültig mit neuen
    GUIDs;
  - jede Ablehnung;
  - während der Kopie abgelehnte Schreibzugriffe auf die Root;
  - eine verschlüsselte Root, als Chiffretext kopiert, die sich mit
    derselben Passphrase entsperren lässt.

## Container und Test (Leitung)

- **`run-qemu.sh`.** Mit `TAMXOS_TEST_DISKS=1` auf q35 hängt es eine
  SATA-Platte `/data/sata.img` an den AHCI von q35 (`ide.2`) und eine
  NVMe-Platte `/data/nvme.img` (Seriennummer `tamxos-nvme`) an, beide
  dünn mit 256M angelegt, wenn sie fehlen. Es meldet `run-qemu: test
  disks sata and nvme attached`. Compose reicht `TAMXOS_TEST_DISKS`
  durch, mit 0 als Vorgabe.
- **Einmaliger Boot.** Eine Datei `/data/boot-from` mit `sata` oder
  `nvme` lässt den nächsten Start allein von dieser Platte booten: Nur
  diese Testplatte wird angehängt, ohne die virtio-Platte, sodass der
  Kernel keine andere TamXOs-Platte wählen kann, und die
  Bootstrap-Logik wird übersprungen. Die Datei wird bei diesem Start
  entfernt, und das Protokoll sagt `run-qemu: one-shot boot from the
  sata disk, the virtio disk stays out`.
- **`instance-next.env`** setzt `TAMXOS_TEST_DISKS=1`.
- **`scripts/disk-test.ps1`:**
  1. `disks` listet `vd0 … root`, `sd0` und `nvme0`.
  2. Eine Markierungsdatei auf der Root.
  3. `install-disk sd0 erase`, dann `install-disk nvme0 erase`.
  4. `disks` zeigt beide als `tamxos`.
  5. Ein einmaliger Boot von jeder: Das Protokoll zeigt `root disk sd0`
     oder `root disk nvme0`, Dateisystem und ESP hängen sich ein, der
     Selbsttest besteht, und die Markierungsdatei ist über SSH da.
  6. Der normale Boot danach zeigt wieder `root disk vd0`.

## Ergebnisse

Auf `tamxos-next` (q35, OVMF) wurden beide Testplatten mit
`install-disk` installiert. OVMF bootete den Loader von der SATA-Platte
(`Sata(0x2,…)`) und von der NVMe-Platte; der Kernel nahm `sd0` und
`nvme0` als Root-Platte, das verschlüsselte Volume wurde entsperrt, die
201 Dateien und die ESP hängten sich ein, und SSH antwortete mit der
Markierungsdatei.

## Später: die Boot-Platte als Root (ADR 0031)

Stage 2 übergibt die GPT-Platten-GUID des BIOS-Bootlaufwerks, der
UEFI-Loader die Partitions-GUID aus seinem Gerätepfad, in den neuen
Feldern `boot_match` und `boot_guid` der BootInfo.
`blkdev_choose_root` bevorzugt die TamXOs-Platte, die diese GUID trägt,
und meldet `, boot disk`; ohne Hinweis entscheidet weiter die
Reihenfolge der Tabelle aus dieser Runde. Der einmalige Boot lässt jetzt
alle Platten angehängt, so prüft `disk-test`, dass der Kernel `sd0` oder
`nvme0` nimmt, obwohl `vd0` vorn steht.
