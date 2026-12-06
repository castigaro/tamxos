*Deutsche Fassung von [docs/kernel/m19-design.md](../../kernel/m19-design.md); das englische Original ist maßgeblich.*

# M19-Entwurf – UEFI-Boot

M19 bootet TamXOs über UEFI, mit OVMF in QEMU als Firmware (ADR 0022).
Die Entscheidungen stehen in ADR 0029:
- ein eigener Loader `BOOTX64.EFI` im Format PE32+, der den Kernel in
  sich trägt;
- eine GPT-Platte mit einer BIOS-Boot-Partition, der TamFS-Partition und
  einer EFI-Systempartition (ESP) in FAT32;
- der Framebuffer aus GOP, die Speicherkarte und der RSDP aus UEFI;
- eine Pfadschicht, die die ESP unter `/boot` einhängt, sodass `install`
  den Loader schreiben kann.

Der BIOS-Weg bleibt: Dieselbe Platte bootet über SeaBIOS und über OVMF.
`tamxos-next` wechselt zu OVMF; `tamxos` behält vorerst SeaBIOS.

Vier Agenten arbeiten parallel:
- A: der Bau, im Seed und im Port: das neue Layout des Boot-Bereichs, der
  PE32+-Schreiber und die zweite Ausgabe `tamxos.efi`;
- B: der Loader `boot/uefi.asm`, die Assembler-Merkmale, die er im Seed
  und im Port braucht, und die Seite des Kernels bei der Übergabe;
- C: GPT, das Partitionsfenster, die Migration bestehender Platten,
  `install` und `disk`;
- D: FAT32, die ESP, die Pfadschicht `/boot` und die Dateikommandos.

Die Leitung macht den Container (`docker/`, `scripts/deploy.ps1`,
`scripts/bootstrap.ps1`, ein neues `scripts/uefi-test.ps1`), verdrahtet
`kernel/main.tmxl`, schreibt die Dokumente und deployt. Diese Seite ist
der Vertrag; wo unten ein Name steht, wird er genau so benutzt. Sie
beschreibt, was gebaut wurde, auch dort, wo die Runde vom ersten Plan
abwich.

Gemeinsame Regeln:
- Kein neues Sprachmerkmal. Der Seed darf Assembler-Syntax und ein
  Ausgabeformat dazubekommen, jeweils mit Tests, und der Port muss
  folgen, damit der Selbstbau byte-gleich bleibt.
- Host-Tests (`proc kmain(u: u64) -> u64 in boot`, 0 heißt bestanden)
  laufen auch im laufenden Kernel. Sie berühren also nie einen Port,
  MMIO oder die echte Platte, sondern benutzen RAM-Platten über die
  Hooks `blk_read`/`blk_write`, wie die Dateisystemtests.
- Nie einen Bereich formatieren oder überschreiben, der nicht leer ist
  oder nicht TamXOs gehört (die Regel aus M17 in `CONTRIBUTING.md`).
- Code-Kommentare: ein sachlicher Satz.
- `kernel/ssh/ssh.tmxl` und `kernel/net/tcp.tmxl` bleiben unverändert
  (`front_test` des Ports zählt ihre Deklarationen).
- Vor dem Bericht laufen `cd seed && cargo test`, jeder Host-Test des
  Kernels (`tamxlc run <datei>` auf jedem
  `kernel/**/tests/*_test.tmxl`) und `cargo run --release -- build
  ../tamxos.toml`.

## Plattenlayout (A für das Image, C für die Platte)

| LBA | Inhalt |
|---|---|
| 0 | MBR: Stage 1, der schützende Partitionseintrag, `55 AA` |
| 1–33 | primäre GPT: Header bei 1, 128 Einträge zu 128 Byte bei 2–33 |
| 34–8190 | BIOS-Boot-Partition: Stage 2 bei 34, danach der Kernel |
| 8191 | die Installationsmarke `TAMXOS-SELF` (in der BIOS-Boot-Partition) |
| 8192 – … | TamFS-Partition (das Volume aus M17, unverschlüsselt oder verschlüsselt) |
| auf 2048 ausgerichtet | ESP, FAT32, 73728 Sektoren (36 MiB) |
| letzte 33 | Backup-GPT: Einträge, dann der Header im letzten Sektor |

- **Partitionstypen:**
  - BIOS-Boot `21686148-6449-6E6F-744E-656564454649`;
  - TamFS `54616D58-4F53-5446-5333-000000000001` (`TAMXOS_GUID_TAMFS`);
  - ESP `C12A7328-F81F-11D2-BA4B-00A0C93EC93B`.
  - Die Platten-GUID und die Partitions-GUIDs kommen aus dem
    Zufallspool.
  - Namen (UTF-16LE): `BIOS boot`, `TamFS`, `EFI system`.
- **Stage 1 verlegt ihre Patch-Felder** aus der Partitionstabelle:
  - `kernel_sectors` (dd) und `stage2_sectors` (dw) liegen bei 0x1B0 und
    0x1B4;
  - 0x1B8–0x1BD bleiben null für die Plattensignatur;
  - 0x1BE–0x1FD bleiben im Image null.
  - Stage 1 lädt Stage 2 ab LBA 34, und Stage 2 lädt den Kernel ab LBA
    34 + `stage2_sectors`.
- **Das Image `tamxos.img`** behält Sektor 0 und hat Nullen in 1–33,
  beginnt also weiter bei LBA 0. Wer es auf eine Platte schreibt
  (`install`, `run-qemu.sh`), schreibt Sektor 0 ohne die Bytes
  0x1B8–0x1FD, überspringt 1–33 und schreibt ab LBA 34. Ein Image, dessen
  Sektoren 1–33 nicht alle null sind, hat das alte Layout. `install`
  lehnt es auf einer GPT-Platte ab, ebenso `run-qemu.sh`; auf einer
  Platte ohne GPT schreibt `run-qemu.sh` jedes Image ganz, wie bisher.
- **BootInfo** wächst um `rsdp: u64` und `firmware: u32` (0 BIOS,
  1 UEFI) sowie `reserved2: u32`, nach `e820`. `BOOT_INFO_SIZE` in
  Stage 2 wird `40 + 32 * 24 + 16`, und Stage 2 lässt die neuen Felder
  null.

## Bau: Seed und Port (Agent A: `seed/src/image/`, `seed/src/build.rs`, `seed/src/manifest.rs`, `boot/stage1.asm`, `boot/stage2.asm`, Bau-, Manifest- und Image-Code des Ports unter `kernel/tamxl/`, seine Tests, `scripts/selfhost-test.ps1`)

- **Layout.** Das Layout oben, in `image::build_image` und im Port.
  - Die Bytes und Symbole von Stage 2 in
    `kernel/tamxl/tests/asm_test.tmxl` werden neu erzeugt (aus
    `build/tamxos.img`, jetzt bei Offset 34 × 512).
  - Stage 2 hat kein festes `MAX_SECTORS` mehr: Sie berechnet ihre
    Grenze zur Laufzeit als `8191 − (34 + stage2_sectors)`, die Sektoren
    zwischen der ersten LBA des Kernels und der Installationsmarke.
- **Manifest.** Ein neuer Abschnitt:
  ```
  [efi]
  out = "tamxos.efi"
  loader = "boot/uefi.asm"
  ```
  Ohne ihn gibt es, wie bisher, keine zweite Ausgabe.
- **PE32+.** `image::build_efi(loader: &[u8], symbols, kernel: &[u8],
  kernel_memory: u64)` schreibt den Loader mit dem Kernel darin:
  - DOS-Header `MZ` mit `e_lfanew` 0x40, dann `PE\0\0`.
  - COFF-Header:
    - Machine 0x8664, ein Abschnitt, TimeDateStamp 0;
    - Characteristics 0x0022 (ausführbar, large address aware; *nicht*
      relocations stripped, sodass die Firmware es überallhin laden darf,
      und der Code ist positionsunabhängig).
  - Optional Header:
    - PE32+ (0x20B), Subsystem 10 (EFI-Anwendung);
    - ImageBase 0x10000000, SectionAlignment 0x1000, FileAlignment
      0x200, SizeOfHeaders 0x200;
    - 16 Datenverzeichnisse, alle null; Prüfsumme 0;
    - AddressOfEntryPoint = RVA des Loader-Symbols `efi_main`.
  - Ein Abschnitt `.text` bei RVA 0x1000:
    - Characteristics 0xE0000060 (Code, initialisierte Daten, ausführen,
      lesen, schreiben);
    - er enthält den mit `org 0x1000` assemblierten Loader, auf eine
      4-KiB-Grenze aufgefüllt, dann den Kernel-Blob.
  - Vor dem Schreiben werden die Symbole des Loaders gepatcht:
    - `kernel_offset` (dq): der Offset des Blobs vom Abschnittsanfang;
    - `kernel_size` (dq): seine Länge;
    - `kernel_memory` (dq): die Bytes von der Ladeadresse bis zum Ende
      von bss und Stack des Kernels, also `kernel_end - load_address`.
  - Deterministische Bytes, keine Zeitstempel.
  - Tests prüfen jedes Header-Feld, das Patchen und die Ausrichtung.
- **Ausgaben.**
  - `build` schreibt `tamxos.efi` neben `tamxos.img`, `.map` und `.lst`.
    Die Zusammenfassung nennt beide, im Seed und in der Shell:
    `wrote tamxos.img (<n> bytes: stage1 512, stage2 <s> sectors, kernel
    <k> sectors) and tamxos.efi (<m> bytes)`.
  - Das `build` von TamXOs (der Port) tut dasselbe und schreibt
    `tamxos.efi` also ebenfalls ins Verzeichnis der Sitzung.
  - `scripts/selfhost-test.ps1` vergleicht auch `tamxos.efi` Byte für
    Byte mit dem des Seeds.

## Der Loader und die Übergabe (Agent B: `boot/uefi.asm`, Assembler und Encoder in Seed und Port, `kernel/boot_info.tmxl`, `kernel/arch/x86/acpi.tmxl` für den RSDP, `kernel/fb.tmxl` und der Desktop, wo Größen zählen, Tests)

- **`boot/uefi.asm`** im Dialekt des Projekts, `bits 64`, `org 0x1000`,
  positionsunabhängig durch RIP-relative Adressierung.
- **Einstieg.** `efi_main` bekommt das Image-Handle in rcx und die
  Systemtabelle in rdx (Microsoft-x64-Konvention: 32 Byte Shadow Space,
  rsp vor jedem Aufruf auf 16 ausgerichtet, rax/rcx/rdx/r8–r11 werden
  überschrieben).
- **Schritte:**
  1. `TamXOs loader` auf ConOut ausgeben und den Watchdog abschalten.
     5-Level-Paging (LA57 in cr4) ablehnen, ebenso ein Image, dessen
     `kernel_size` 0 oder größer als `kernel_memory` ist, also eines, das
     der PE-Schreiber nicht gepatcht hat.
  2. **Speicher für den Loader.** Ein Block von 11 Seiten als LoaderData
     unterhalb von 4 GiB (`AllocateMaxAddress`): die BootInfo an seinem
     Anfang, die PML4, die PDPT, vier Page Directories und ein Stack von
     16 KiB für die Zeit nach `ExitBootServices`.
     `AllocatePages(AllocateAddress)` bei 0x100000 über `kernel_memory`
     Byte wird nur als Reservierung versucht; das Ergebnis wird nicht
     geprüft.
  3. **Framebuffer.** GOP suchen und den aktuellen Modus behalten, wenn
     er 32-Bit-BGRX ist (`PixelBlueGreenRedReserved8BitPerColor`) und
     zwischen 640×480 und 1920×1200 liegt. Sonst den ersten Modus
     1024×768 BGRX setzen, sonst den ersten BGRX-Modus in denselben
     Grenzen.
     - Die BootInfo-Felder sind `fb_addr`, `fb_pitch` (=
       PixelsPerScanLine × 4), `fb_width`, `fb_height` und `fb_bpp` 32.
     - Ohne GOP oder passenden Modus bleiben sie null.
  4. **RSDP.** Die Konfigurationstabelle nach der ACPI-2.0-GUID
     `8868E871-E4F1-11D3-BC22-0080C73C8881` durchsuchen, sonst nach der
     1.0-GUID `EB9D2D30-2D88-11D3-9A16-0090273FC14D`, und das Ergebnis in
     `BootInfo.rsdp` ablegen.
  5. **Seitentabellen.** Identitätsabbildung der ersten 4 GiB mit
     2-MiB-Seiten im Block, so wie Stage 2 sie baut.
  6. **Speicherkarte.** `GetMemoryMap` in einen vorher unterhalb von
     4 GiB angelegten Puffer. Der Block, der Puffer und das Loader-Image
     müssen außerhalb des Kernelbereichs `[1 MiB, 1 MiB + kernel_memory)`
     liegen, das Image unterhalb von 4 GiB. Die letzte Karte muss diesen
     Bereich als nutzbar oder ACPI NVS zeigen (`efimap_covers`), sonst
     scheitert der Loader mit `the memory from 1 MiB for the kernel is
     not free`. Dann `ExitBootServices`; bei `EFI_INVALID_PARAMETER` die
     Karte neu holen und noch einmal versuchen.
     - OVMF hält bei 0x800000 ACPI NVS für das Aufwachen aus S3 und
       darüber Boot-Services-Daten, mitten im Kernelbereich von etwa
       66 MiB samt bss. Der Kernel lässt sich deshalb nicht vor
       `ExitBootServices` ablegen. Seine Kopie überschreibt das S3-NVS
       von OVMF; das schadet nicht, weil TamXOs nie aus S3 aufwacht.
  7. **Nach `ExitBootServices`**, ohne jede Ausgabe: `cli`, der Stack
     des Blocks, die Abdeckung noch einmal prüfen (sonst anhalten), cr3
     mit den Tabellen des Blocks laden, den Blob nach 0x100000 kopieren
     und den Rest von `kernel_memory` (bss und Stack) nullen. Dann die
     Karte in die E820-Einträge der BootInfo umrechnen:
     - nutzbar (1): conventional, Boot-Services-Code und -Daten,
       Loader-Code und -Daten;
     - ACPI (3): ACPI reclaim;
     - NVS (4): ACPI NVS;
     - reserviert (2): alles andere.
     - Der Block des Loaders und der Kernelbereich werden ausgeschnitten
       und werden eigene Einträge (reserviert), sodass der Allokator des
       Kernels sie wie bisher behandelt.
     - Nach Basis sortieren und Nachbarn gleichen Typs zusammenfassen.
       Höchstens 32 Einträge behalten: Bei mehr fallen zuerst die
       kleinsten nicht nutzbaren weg.
     - Die Magic setzen und `firmware` auf 1.
  8. **Sprung.** rdi = BootInfo, dann Sprung zum Einstieg des Kernels
     bei 0x100000, wie Stage 2 es tut. Der Kernel lädt seine eigene GDT,
     IDT und Seitentabellen.
  - Bei einem Fehler vor `ExitBootServices`: eine Meldung, `Stall` 5 s,
    dann `EFI_LOAD_ERROR` an die Firmware zurück.
- **Assembler.** Seed und Port hatten `call` über ein Register oder
  einen Speicheroperanden und `rep movsb`/`stosb` schon; es fehlte die
  Operandensyntax `[rel label]` (RIP-relativ), jetzt in beiden, mit
  Tests in `seed/src/asm/tests.rs`, `kernel/tamxl/tests/x86_test.tmxl`
  und `asm_test.tmxl`. Die Host-Tests des Seeds führen außerdem den
  echten Maschinencode des Loaders gegen eine nachgebildete Firmware
  aus (Systemtabelle, Boot Services, GOP und Speicherkarte im
  Host-Speicher).
- **Seite des Kernels:**
  - `BootInfo` mit den neuen Feldern.
  - `acpi.tmxl`: `static acpi_rsdp_hint: u64`. Ist er nicht 0, parst
    `acpi_init` den RSDP dort und überspringt die Suche in EBDA und
    BIOS-Bereich, weil Seite 0 unter UEFI keinen EBDA-Zeiger enthält.
    Die Leitung setzt `acpi_rsdp_hint <- info.rsdp` vor `acpi_init`.
  - `fb.tmxl`: Die RAM-Kopie des Bildschirms deckt bis 1920×1200 ab
    (`FB_SHADOW_PIXELS` 2304000), sodass die GOP-Größe von OVMF
    (1280×800) und jeder Modus, den der Loader wählt, die Kopie behalten.
    Desktop und Remote-Desktop folgen `fb_width`/`fb_height`; der
    Web-Client liest die Größe schon aus dem Protokoll.
  - Startprotokoll: `kernel: firmware uefi` oder `kernel: firmware bios`
    (in kmain, von der Leitung).
- **Tests:**
  - Assembler- und Encoder-Fälle in beiden Compilern;
  - ein Host-Test der E820-Umrechnung aus einer nachgebildeten
    UEFI-Speicherkarte (`kernel/tests/efimap_test.tmxl`). Das Modul
    `kernel/efimap.tmxl` hält die Regeln der Umrechnung (`efimap_kind`,
    `efimap_kernel_ok`, `efimap_covers`, `efimap_convert`); der Loader
    bleibt Assembler und folgt ihnen;
  - Tests des Wegs über `acpi_rsdp_hint`.

## GPT und die Migration (Agent C: `kernel/gpt.tmxl`, `kernel/crc32.tmxl`, `kernel/blk.tmxl`, `kernel/virtio_blk.tmxl` (nur die Gerätegröße), `kernel/install.tmxl`, `kernel/fs.tmxl` und `kernel/crypt.tmxl` nur, wo das Fenster es braucht, `kernel/shell.tmxl` nur `disk`, Tests)

- **Fenster.**
  - `blk.tmxl` bekommt `static blk_device_sectors: u64` (das ganze
    Gerät; `virtio_blk_init` setzt es neben `blk_sectors`) und
    `blk_read_raw`/`blk_write_raw(sector, count, buf) -> bool`, begrenzt
    durch `blk_device_sectors`.
  - `blk_sectors` wird das Ende der TamFS-Partition. Dateisystem und
    Volume aus M17 benutzen weiter `blk_sectors` und `fs_set_base` und
    sehen so genau ihre Partition.
  - GPT, ESP und `install` benutzen die Raw-Prozeduren. `crypt_read`
    und `crypt_write` reichen Sektoren hinter dem Volume unverschlüsselt
    durch, sodass ESP und Backup-GPT auf einer verschlüsselten Platte
    im Klartext bleiben.
- **`gpt.tmxl`**, alle Lese- und Schreibzugriffe raw:
  - `gpt_init() in boot` liest LBA 1. Findet es einen gültigen primären
    Header (Signatur, Header-CRC, Einträge-CRC), setzt es die Ergebnisse
    aus den Einträgen; sonst greift es auf das Backup in der letzten LBA
    zurück (`gpt: primary damaged, using the backup`). Eine beschädigte
    primäre GPT wird nicht repariert. Ergebnisse:
    - `gpt_present: bool`;
    - `gpt_fs_start`/`gpt_fs_sectors`;
    - `gpt_esp_start`/`gpt_esp_sectors`;
    - `gpt_pending: bool` (die primäre GPT verlangt eine größere
      Platte);
    - `gpt_alternate: u64`.
  - Ohne GPT meldet es `gpt: none, legacy layout` und setzt trotzdem
    `gpt_fs_start` 8192 und `gpt_fs_sectors` D − 8192.
  - Auf einer GPT, die TamXOs geschrieben hat, passt es die Größe des
    schützenden Eintrags an die des Geräts an und meldet das Layout:
    `gpt: tamfs <a>-<b>, esp <c>-<d>`, mit `, pending`, solange die
    Platte nicht gewachsen ist (oder `, no esp`).
  - `gpt_window()` ruft dann `fs_set_base(gpt_fs_start)` und setzt
    `blk_sectors <- gpt_fs_start + gpt_fs_sectors`; das Fenster ist leer,
    wenn die GPT keine TamFS-Partition hat, die ins Gerät passt (`gpt: no
    TamFS partition, file system left alone`), und ohne GPT `[8192,
    Geräteende)`.
- **Anlegen der GPT** (`gpt_setup() in boot`, nach `gpt_init`, wenn
  `not gpt_present`). D sei die Gerätegröße in Sektoren. Es handelt nur,
  wenn:
  - Sektor 0 die Stage 1 von TamXOs enthält, erkannt an ihren
    Meldungsbytes `TamXOs: stage 2 read failed`, sonst `gpt: no TamXOs
    boot sector, disk left alone`;
  - die Bytes 0x1BE–0x1FD von Sektor 0 null sind, sonst `gpt: sector 0
    holds a partition table or the old boot layout, disk left alone`.
    Das alte Layout hat die Patch-Felder von Stage 1 bei 0x1F8, also
    werden eine alte Stage 1 und ihre Stage 2 in LBA 1–8 nie
    überschrieben: Zuerst muss das Image des neuen Layouts im
    Boot-Bereich stehen. `run-qemu.sh` schreibt es auf einer Platte ohne
    GPT ganz.
  - D größer als 8192 + 2048 ist (`gpt: disk too small, legacy layout
    kept`).
  - *Leere Platte* (`fs_area_blank()` über `[8192, D)`):
    - die ESP sind die letzten ausgerichteten 73728 Sektoren vor der
      Backup-GPT;
    - TamFS reicht von 8192 bis zur ESP;
    - geschrieben werden das Backup, dann die primären Einträge, der
      primäre Header und zuletzt der schützende MBR, sodass ein
      unterbrochenes Schreiben eine Platte hinterlässt, die der nächste
      Start neu einrichtet oder liest;
    - eine leere Platte, die für eine ESP zu klein ist, behält das alte
      Layout (`gpt: disk too small for an esp, legacy layout kept`);
    - Meldung `gpt: written`; TamFS wird danach nach der bisherigen
      Regel formatiert.
  - *Bestehendes TamFS oder Volume* (nicht leer):
    - TamFS behält `[8192, D)`, genau dort, wo es liegt;
    - die ESP kommt bei `align_up(D, 2048)` über 73728 Sektoren;
    - die Backup-GPT folgt ihr, und `gpt_alternate` ist die LBA ihres
      Headers (ESP-Anfang + 73728 + 32);
    - geschrieben werden die primären Einträge, der primäre Header und
      der schützende MBR; sie beschreiben eine Platte, die größer ist
      als das Gerät, also ist `gpt_pending` wahr.
    - Meldung `gpt: written; the disk must grow to <n> sectors for the
      ESP`.
  - `run-qemu.sh` vergrößert die Plattendatei beim nächsten Start auf
    `(AlternateLBA + 1) × 512` Byte, gelesen bei Offset 32 des primären
    Headers. Auf echter Hardware bleibt eine schwebende GPT schwebend,
    nur die ESP fehlt.
  - Der schützende Eintrag: Typ 0xEE, Start-LBA 1, Größe `min(D − 1,
    0xFFFFFFFF)`, CHS-Bytes `00 02 00` / `FF FF FF`; der Rest von
    0x1BE–0x1FD null; eine Plattensignatur aus dem Zufallspool bei
    0x1B8.
- **Vervollständigen einer schwebenden GPT** (in `gpt_init`, wenn das
  Gerät auf mindestens `gpt_alternate + 1` gewachsen ist):
  - Backup-Einträge und -Header bei `gpt_alternate` schreiben;
  - die schützende Größe korrigieren;
  - `gpt_pending` löschen;
  - Meldung `gpt: backup written, esp ready`.
  - Ein darüber hinaus gewachsenes Gerät behält seine Partitionen. Seit
    1.19.0 zieht seine Sicherung ans Ende des Geräts (`gpt_move_backup`,
    M97, ADR 0147), wie bei einem Image, das auf einen größeren Stick
    kopiert wurde; der Rest bleibt ungenutzt.
- **`install`** (`install.tmxl`):
  - `install_image` schreibt den Boot-Bereich nach den Regeln aus
    „Plattenlayout" (Sektor 0 ohne 0x1B8–0x1FD, dann ab LBA 34) und
    lehnt ein Image des alten Layouts auf einer GPT-Platte mit
    `INSTALL_ERR_LAYOUT` ab; die Shell gibt `install failed: the image
    has the old layout and the disk a GPT` aus.
  - Nach dem Boot-Bereich kopiert es, wenn neben dem Image eine Datei mit
    demselben Stamm und der Endung `.efi` liegt (`tamxos.img` →
    `tamxos.efi`), diese mit `boot_write_file` nach
    `/boot/EFI/BOOT/BOOTX64.EFI`. Die Shell meldet wie bisher `installed
    tamxos.img: <n> sectors` und dazu eine zweite Zeile `installed
    tamxos.efi to /boot/EFI/BOOT/BOOTX64.EFI`, oder `install: could not
    copy tamxos.efi to /boot/EFI/BOOT/BOOTX64.EFI`, wenn die ESP fehlt
    oder voll ist; der Boot-Bereich bleibt in jedem Fall installiert.
  - Dann die Marke, wie bisher.
- **`disk`** bekommt Zeilen im bisherigen Stil. Auf einer Platte ohne
  GPT gibt es `partitions: none (legacy layout)` aus; mit GPT:
  ```
  partitions: gpt, disk 237568 sectors
    1 BIOS boot  34-8191
    2 TamFS      8192-163839
    3 EFI system 163840-237567
  ```
  Eine schwebende GPT fügt `partitions: pending, the disk must grow to
  <n> sectors for the ESP` an.
- **`crc32.tmxl`**: CRC-32 (IEEE, reflektiert, 0xEDB88320), mit dem
  Prüfwert von `123456789` (0xCBF43926) in einem Test.
- **Tests** (`kernel/tests/gpt_test.tmxl`):
  - eine leere RAM-Platte bekommt das volle Layout, und ihre CRCs werden
    gegen Werte geprüft, die der Test unabhängig berechnet;
  - eine RAM-Platte des alten Layouts mit einem TamFS bekommt eine
    schwebende primäre GPT, die jeden TamFS-Sektor unberührt lässt; sie
    „wächst" (eine größere RAM-Platte mit denselben Bytes), und das
    nächste `gpt_init` schreibt das Backup;
  - eine beschädigte primäre GPT fällt auf das Backup zurück;
  - ein fremder MBR bleibt unberührt;
  - `install` auf einer GPT-Platte behält LBA 1–33 und die
    Partitionstabelle und lehnt ein altes Image ab;
  - ein TamFS und ein verschlüsseltes Volume aus M17 lassen sich nach
    der Migration weiter durch das Fenster einhängen.

## FAT32, die ESP und `/boot` (Agent D: `kernel/fat.tmxl`, `kernel/vfs.tmxl`, `kernel/shell.tmxl` für die Dateikommandos, Tests)

- **FAT32** (`fat.tmxl`), auf den Raw-Prozeduren:
  - `fat_format(start: u64, sectors: u64) -> bool`:
    - 512 Byte pro Sektor, 1 Sektor pro Cluster, 32 reservierte
      Sektoren, 2 FATs;
    - FSInfo in Sektor 1 und der Backup-Bootsektor in 6;
    - Volume-Label `TAMXOS ESP`, Seriennummer aus dem Zufallspool;
    - Root-Cluster 2;
    - es lehnt ein Volume mit weniger als 65525 Clustern ab.
  - `fat_area_blank(start, sectors) -> bool` (erste und letzte 4 KiB
    null).
  - `fat_mount(start, sectors) -> bool` prüft den BPB (nur FAT32) und
    nimmt jede Clustergröße, sodass auch eine anderswo formatierte ESP
    eingehängt wird.
  - Pfade mit `/` als Trenner. Namen:
    - beim Lesen werden 8.3-Einträge ohne Rücksicht auf
      Groß-/Kleinschreibung erkannt und Langnamen-Einträge übersprungen,
      gefunden wird über ihren 8.3-Alias;
    - beim Schreiben entstehen nur 8.3-Namen in Großbuchstaben, ein
      Name, der nicht passt, wird abgelehnt (`invalid name, FAT takes
      8.3 names`);
    - beim Löschen einer Datei verschwinden auch ihre
      Langnamen-Einträge.
  - Operationen:
    - `fat_list(path, out, cap) -> u64` (Zeilen `name size` oder
      `name/`);
    - `fat_size(path) -> u64`;
    - `fat_read(path, offset, buf, cap) -> u64`;
    - `fat_write_file(path, data, len) -> bool` (anlegen oder ersetzen;
      beim Ersetzen wird erst die neue Kette geschrieben, dann die alte
      freigegeben);
    - `fat_mkdir(path) -> bool` (mit `.` und `..`);
    - `fat_remove(path) -> bool` (Dateien und leere Verzeichnisse).
  - Freizähler und Hinweis auf den nächsten freien Cluster in FSInfo
    bleiben aktuell. Beide FATs werden geschrieben.
  - `fat_sync()` schreibt einen Cache zurück.
- **ESP** (`esp_init() in boot`, von der Leitung nach dem Dateisystem
  aufgerufen):
  - wenn `gpt_esp_sectors > 0` und nicht `gpt_pending`: die ESP nur
    formatieren, wenn `fat_area_blank`, dann einhängen;
  - Meldung `esp: formatted`, `esp: mounted, <n> KiB free` oder `esp:
    unknown file system, left alone`.
- **Pfadschicht** (`vfs.tmxl`):
  - `vfs_boot(path, len) -> bool` sagt, ob ein Pfad unter `/boot`
    liegt.
  - `boot_write_file(path: @u8, len: u64, data: @u8, n: u64) -> bool`
    nimmt einen Pfad unter `/boot`, legt fehlende Verzeichnisse an und
    schreibt die Datei.
  - `boot_kind`, `boot_size`, `boot_read`, `boot_list`, `boot_remove`
    und `boot_mkdir` sind die Einstiege der Shell.
  - FAT kennt keine Besitzer: Alle dürfen `/boot` lesen, nur Admins es
    ändern, und die Shell prüft die Rolle.
  - `ls /` zeigt `boot/`, wenn die ESP eingehängt ist.
- **Shell.**
  - `ls` (auch `ls -l`), `cat`, `hexdump`, `write`, `mkdir`, `rmdir` und
    `rm` leiten Pfade unter `/boot` durch die Pfadschicht; Änderungen
    sind Admins vorbehalten. `ls /boot…` endet mit `<n> entries, <k> KiB
    free`.
  - Ein Kommando `cp` gibt es nicht; Dateien gelangen über `install`
    oder `write` nach `/boot`.
  - `cd`, `mv`, `chmod`, `chown`, `rm -r`, `parse`, `check`, `build`,
    `run` und `test` beantworten Pfade unter `/boot` mit `<cmd>: /boot
    is not supported here`.
  - `scp` und `sftp` prüfen nicht auf `/boot`: Ein Hochladen nach
    `/boot/...` landet in einem TamFS-Verzeichnis `boot`, das die ESP in
    der Shell verdeckt, solange sie eingehängt ist. Das ist eine
    bekannte Grenze.
  - `help` hat eine neue Zeile für `/boot` und listet damit 48 Zeilen;
    Lektion 12 des Kurses zählt mit ihrem eigenen Kommando 49, und der
    Rechnerschritt dort ist 213.
- **Tests** (`kernel/tests/fat_test.tmxl`, `kernel/tests/vfs_test.tmxl`):
  - eine RAM-Platte von 36 MiB formatieren und BPB, FSInfo und den
    Backup-Sektor gegen die Felder der FAT32-Spezifikation prüfen;
  - Dateien über viele Cluster, ein Ersetzen, das Cluster freigibt,
    Verzeichnisse, Löschen, ein volles Volume;
  - ein von Hand geschriebener Langnamen-Eintrag wird übersprungen und
    sein Alias gefunden;
  - der Freizähler nach jedem Schritt;
  - `fat_area_blank` lehnt einen nicht leeren Bereich ab;
  - die Pfadschicht und `boot_write_file` mit fehlenden Verzeichnissen.

## Container und Skripte (Leitung)

- **Dockerfile.** `ovmf` installieren und `bootstrap/tamxos.efi`
  kopieren.
- **`run-qemu.sh`:**
  - `TAMXOS_FIRMWARE=bios|uefi` (Vorgabe `bios`). UEFI benutzt
    `OVMF_CODE_4M.fd` von OVMF als schreibgeschützten Pflash und eine
    Kopie von `OVMF_VARS_4M.fd` je Platte unter `/data/ovmf-vars.fd`.
  - Die Plattendatei wächst auf `(AlternateLBA + 1) × 512` Byte, wenn
    die primäre GPT es verlangt (`run-qemu: disk grown to <n> bytes for
    the GPT`).
  - Das Bootstrap-Image wird nach den Layoutregeln geschrieben; ein
    Image des alten Layouts auf einer GPT-Platte wird abgelehnt
    (`run-qemu: the bootstrap image has the old layout and would destroy
    the GPT; boot area left as it is`).
  - Unter UEFI startet dieser Boot, wenn der Bootstrap gebraucht wird
    (dieselben drei Bedingungen wie bisher), den Bootstrap-Loader statt
    der ESP der Platte: ein schreibgeschütztes QEMU-Laufwerk `fat:`
    (vvfat) mit `EFI/BOOT/BOOTX64.EFI`, mit `bootindex` 0 und der Platte
    auf 1. QEMUs `-kernel` wurde nicht benutzt.
  - Das Startprotokoll: `run-qemu: firmware uefi, bootstrap loader`,
    `run-qemu: firmware uefi, loader from the disk` oder `run-qemu:
    firmware bios`.
  - Die Vorgabegröße einer neuen Platte wächst auf 256M.
- **Compose und Instanzen.** `compose.yml` reicht `TAMXOS_FIRMWARE` mit
  der Vorgabe `bios` durch. `instance-next.env` setzt es auf `uefi`,
  aber erst, nachdem das BIOS-Deploy die Platte dieser Instanz migriert
  hat.
- **Skripte.**
  - `deploy.ps1` kopiert `tamxos.efi` mit dem Bootstrap und holt es aus
    einem Release, wenn es dort liegt; ein Release ohne bekommt einen
    leeren Platzhalter, und eine solche Instanz bootet nur über das
    BIOS.
  - `bootstrap.ps1` veröffentlicht `tamxos.efi` neben dem Image.
  - Die Skripte, die Quellen für einen Bau auf TamXOs hochladen
    (`deploy.ps1`, `selfhost-test.ps1`, `dev-test.ps1`,
    `install-test.ps1`), laden auch `boot/uefi.asm` hoch.
- **`scripts/uefi-test.ps1`:**
  - das Startprotokoll zeigt `firmware uefi`, die GOP-Größe, den RSDP,
    den APIC-Modus, `esp: mounted` und den Selbsttest;
  - `disk` listet drei Partitionen, und `ls /boot/EFI/BOOT` zeigt
    `BOOTX64.EFI` mit der Größe des gebauten `tamxos.efi`;
  - ein `cat` einer nach `/boot` geschriebenen Testdatei liefert sie
    unverändert zurück, und `rm` entfernt sie wieder;
  - nach einem Neustart hat der Kernel von der ESP der Platte gebootet
    (`loader from the disk`).

## Leitung: Verdrahtung

Nach `virtio_blk_init` ist die Reihenfolge:
1. `gpt_init`, dann `gpt_setup`, wenn es keine GPT gibt;
2. `gpt_window`;
3. das bisherige Entsperren und Einhängen;
4. `esp_init`;
5. `keys_load` und der Rest.

Vor `acpi_init`: `acpi_rsdp_hint <- info.rsdp`. Die Firmware-Zeile
gleich nach der Prüfung der Magic ausgeben.

## Deploy und Ergebnisse

- `tamxos-next` wurde an Ort und Stelle migriert: zuerst ein
  BIOS-Deploy mit dem Bootstrap von M19, der die schwebende primäre GPT
  schrieb; der nächste Start vergrößerte die Platte von 64 MiB auf
  204833 Sektoren, und der Boot danach schrieb das Backup und
  formatierte die ESP. Die TamFS-Partition 8192–131071 blieb unberührt
  und verschlüsselt; die ESP ist 131072–204799. Eine Kopie der Platte
  vor der Migration liegt im Volume der Instanz als
  `/data/backup-m18.img`.
- Dann `TAMXOS_FIRMWARE=uefi`: OVMF bootet den eigenen Loader von
  TamXOs aus der ESP mit 1280×800, ACPI findet einen RSDP der Revision 2
  mit einer XSDT aus UEFI, und ECAM liegt unter OVMF bei 0xe0000000.
- `tamxos` bleibt bei SeaBIOS. Ein Deploy des Bootstraps von M19
  migriert seine Platte auf dieselbe Weise, und es bootet weiter über
  SeaBIOS.

## Hinweise aus späteren Runden

- FAT32 schreibt seit M26c lange Namen, die Regel oben, nur 8.3-Namen
  zu schreiben, gilt also nicht mehr ([m26d-design.md](m26d-design.md)),
  und `cp` (M25b) kopiert nach `/boot` und von dort. `scp` und `sftp`
  kennen `/boot` weiterhin nicht.
