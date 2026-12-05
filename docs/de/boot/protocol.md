*Deutsche Fassung von [docs/boot/protocol.md](../../boot/protocol.md); das englische Original ist maßgeblich.*

# Boot-Protokoll

TamXOs bootet von einer rohen GPT-Platte über ein BIOS (SeaBIOS in QEMU)
oder über UEFI (OVMF in QEMU, seit M19, ADR 0029). Es ist kein externer
Bootloader beteiligt: Der BIOS-Weg führt Stage 1 und Stage 2 aus dem
Boot-Bereich aus, der UEFI-Weg den eigenen Loader `BOOTX64.EFI` von der
EFI-Systempartition. Beide übergeben dem Kernel dieselbe Boot-Info.

## Disk-Layout

| Sektoren | Inhalt | Geladen nach |
| --- | --- | --- |
| 0 | Stage 1 (MBR, 512 Bytes) mit dem schützenden Partitionseintrag | `0x7C00` |
| 1–33 | primäre GPT | – |
| 34– | Stage 2 (`stage2_sectors`, 4 KiB) | `0x7E00` |
| 34 + `stage2_sectors` – | Kernel-Blob, auf ganze Sektoren aufgefüllt | blockweise über `0x10000` gelesen, kopiert nach `0x100000` |
| 8191 | Install-Markierung `TAMXOS-SELF` | – |
| 8192– | TamFS-Partition, dann die ESP und die Backup-GPT | – |

Die Sektoren 34–8191 bilden die BIOS-Boot-Partition. Stage 1 hält zwei
Felder, die der Image-Writer nachträglich einträgt: bei Offset `0x1B0`
ein `u32` mit der Anzahl der Kernel-Sektoren, bei Offset `0x1B4` ein
`u16` mit der Anzahl der Stage-2-Sektoren. Davor stehen bei `0x1A4` die
Kennung `TXPB` und bei `0x1A8` ein `u64` `part_base`: der erste Sektor der
Partition, von der Stage 1 startet, 0 auf einer ganzen Platte (M24). Die
Bytes `0x1B8`–`0x1FD`
enthalten die Plattensignatur und den schützenden Partitionseintrag, die
das Image null lässt und die Platte behält; es folgt die Signatur `0x55
0xAA`. Das Image `tamxos.img` hat Nullen in den Sektoren 1–33, und
`install` und `run-qemu.sh` überspringen sie auf einer GPT-Platte. Die
Partitionen beschreibt
[docs/de/kernel/tamfs.md](../kernel/tamfs.md#plattenlayout).

## Stage 1

Läuft im Real Mode mit `DL` = Boot-Laufwerk. Ihr erster Befehl springt über
die Bytes 3–89, in die manche BIOS einen FAT-Parameterblock in den
Bootsektor eines USB-Sticks schreiben. Sie richtet Segmente und einen Stack
bei `0x7C00` ein, schreibt über `int 10h` ein `J`, liest Stage 2 ab LBA
`part_base` + 34 mit `int 13h` Funktion `42h` (LBA-Paket) und springt nach
`0x7E00`.

Auf einer Platte, die TamXOs mit einem anderen System teilt, enthält eine
TamXOs-Partition dieselben 8192 Sektoren ab ihrem ersten, mit TamFS
dahinter, und ein anderer Bootloader wie GRUB lädt ihren ersten Sektor
nach; `install-part` trägt `part_base` ein
([docs/de/kernel/m24-design.md](../kernel/m24-design.md)).

## Stage 2

Bis der Videomodus gesetzt ist, geht jede Meldung an COM1 und über
`int 10h` auf den Bildschirm.

1. Aktiviert A20 (Fast Gate `0x92`).
2. Sammelt die E820-Speicherkarte in 64 KiB eigenen Speicher bei `0x20000`
   (bis zu 2730 Einträge) und lässt `map_addr` und `map_count` der Boot-Info
   darauf zeigen.
3. Mit `part_base` 0 liest es LBA 1 des Boot-Laufwerks; steht dort ein
   GPT-Header (`EFI PART`), kopiert es dessen Platten-GUID nach
   `boot_guid`, setzt `boot_match = 1` und meldet `stage2: boot disk
   guid`. Sonst liest es LBA 0, kopiert die Plattensignatur des MBR in die
   Bytes 0–3 von `boot_guid` und `part_base` in die Bytes 8–15, setzt
   `boot_match = 3` und meldet `stage2: boot partition`.
4. Liest den Kernel ab LBA `part_base` + 34 + `stage2_sectors` in Blöcken von 64
   Sektoren mit `int 13h` `42h` in den Puffer bei `0x10000` und kopiert
   jeden Block mit `int 15h` `87h` an seinen Platz ab `0x100000` (M16).
   Der Kernel darf die Sektoren bis zur Install-Markierung füllen, `8191
   − (34 + stage2_sectors)`, eine Grenze, die Stage 2 zur Laufzeit
   berechnet.
5. Wählt einen VBE-Modus aus der Modusliste des BIOS (`int 10h` `4F00h`):
   Jeder Modus wird mit `4F01h` abgefragt und muss ein unterstützter
   Grafikmodus mit 32 bpp, linearem Framebuffer und 640x480 bis 4096x2400
   sein; 1024x768 gewinnt, sonst der erste solche Modus. Ohne Liste
   probiert sie QEMUs feste Nummern `0x144` (1024x768x32), `0x143`
   (800x600x32) und `0x142` (640x480x32). Sie setzt den Modus mit `4F02h`
   und dem LFB-Bit; die Zeilenlänge ist ab VBE 3.0 die lineare. Passt
   keiner, bleibt `fb_addr` bei 0, der Kernel läuft nur über die serielle
   Schnittstelle und der Bildschirm zeigt `stage2: no 32-bit linear
   framebuffer`.
6. Baut Seitentabellen bei `0x1000`–`0x6FFF`: eine PML4, eine PDPT, vier
   Page Directories mit 2-MiB-Seiten, die die ersten 4 GiB identisch abbilden.
7. Lädt eine GDT, wechselt in den Protected Mode, aktiviert PAE und Long Mode,
   aktiviert Paging und springt in ein 64-Bit-Codesegment.
8. Setzt `rsp = 0x7C00`,
   `rdi = 0x9000` (Boot-Info) und springt nach `0x100000`.

Stage 2 lässt `rsdp` und `firmware` null.

## Der UEFI-Loader

`tamxos.efi`, auf der ESP als `EFI/BOOT/BOOTX64.EFI` installiert, ist eine
EFI-Anwendung im Format PE32+ aus `boot/uefi.asm` mit dem Kernel-Blob
darin. Einzelheiten in
[docs/de/kernel/m19-design.md](../kernel/m19-design.md).
1. Gibt `TamXOs loader` aus, schaltet den Watchdog ab und lehnt
   5-Level-Paging und ein Image ohne Kernel ab.
2. Legt einen Block von 11 Seiten unterhalb von 4 GiB für die Boot-Info,
   die Seitentabellen und einen Stack an.
3. Nimmt den Framebuffer aus GOP: den aktuellen Modus, wenn er
   32-Bit-BGRX zwischen 640x480 und 4096x2400 ist, sonst 1024x768, sonst
   den ersten solchen Modus.
4. Legt die ACPI-2.0-Tabelle der Konfigurationstabelle, sonst die 1.0, in
   `rsdp` ab. Fragt das Gerät des geladenen Images nach seinem
   Gerätepfad; hat der einen Hard-Drive-Knoten mit einer
   GPT-Partitions-GUID, kopiert es diese GUID nach `boot_guid` und setzt
   `boot_match = 2`.
5. Baut dieselbe Identitätsabbildung der ersten 4 GiB wie Stage 2.
6. Holt die Speicherkarte, prüft, dass `[0x100000, Kernelende)` nutzbar
   oder ACPI NVS ist, und beendet die Boot Services.
7. Ohne weitere Ausgabe: lädt sein eigenes `cr3`, kopiert den Kernel nach
   `0x100000`, nullt bss und Stack, rechnet die Speicherkarte in
   E820-Einträge um (nutzbar, reserviert, ACPI, NVS; sein Block und der
   Kernel reserviert), jeden davon, in einem Arbeitsbereich hinter den
   Seiten der Karte, lässt `map_addr` und `map_count` darauf zeigen, setzt
   `firmware = 1` und `efi_system` auf die Systemtabelle und springt mit
   `rdi` = Boot-Info nach `0x100000`.

## Boot-Info (bei `0x9000` von Stage 2, unter UEFI im Block des Loaders)

```
record BootInfo
    magic      : u64        -- 0x54616D584F532121 ("TamXOS!!")
    fb_addr    : u64
    fb_pitch   : u32
    fb_width   : u32
    fb_height  : u32
    fb_bpp     : u32
    e820_count : u32
    reserved   : u32
    e820       : [E820Entry; 32]
    rsdp       : u64        -- physical address of the RSDP, 0 = search EBDA and BIOS area
    firmware   : u32        -- 0 = BIOS, 1 = UEFI
    boot_match : u32        -- 0 = none, 1 = boot_guid is the GPT disk GUID, 2 = a GPT partition GUID, 3 = an MBR signature and part_base
    boot_guid  : [u8; 16]   -- the boot disk, for the choice of the root disk
    efi_system : u64        -- the UEFI system table for the runtime services; set by the loader only
    mode_count : u32        -- the screen modes of M39
    mode_pad   : u32
    modes      : [u32; 32]
    map_addr   : u64        -- the whole memory map (M47); e820 stays empty when it is set
    map_count  : u64
end

record E820Entry
    base   : u64
    length : u64
    kind   : u32          -- 1 = usable, 2 = reserved, 3 = ACPI, 4 = NVS
    attrs  : u32
end
```

## Kernel-Einstieg

Der Kernel-Blob beginnt mit dem Einstiegs-Stub, den der Seed-Compiler erzeugt:
Er nullt bss, lädt `rsp` mit dem Ende des kerneleigenen Stacks, legt `rdi` auf
den Stack und ruft `kmain` auf. `kmain` kehrt nie zurück. Es meldet
`kernel: firmware uefi` oder `kernel: firmware bios` und reicht `rsdp` an
ACPI weiter.

## aarch64 (M88a)

Auf ARM lädt `-kernel` von QEMU `tamxos-arm.img` als arm64-Linux-Image
bei RAM + 2 MiB (`0x40200000` in der Maschine `virt`) und springt es mit
der Adresse des Device Tree in x0 an, auf EL2 oder EL1. Der Lader
`boot/a64.asm` füllt die ersten 12 KiB des Image: den Image-Kopf mit
`image_size`, den Schritt von EL2 nach EL1, eine vierstufige
Boot-Abbildung mit vier Blöcken zu 1 GiB (Gerätespeicher, dann normaler
Speicher) mit MMU und Caches. Er springt mit unverändertem x0 zum Kernel
bei `0x40203000`; danach baut der Kernel eigene Tabellen (M88b, ADR
0133).
Der Boot-Stub des Kernels nullt bss und Stack, nimmt seinen Stack und
ruft `kmain` mit der Adresse des Baums auf. Seit M89a ist das `kmain`
aus `main.tmxl`, dessen erster Schritt `arch_boot_start` aus dem Baum
über `kernel/fdt.tmxl` die BootInfo macht (`BOOT_FIRMWARE_DT`, ADR
0135); es schreibt `kernel: firmware device tree`. Das Image, die Schritte des
Laders und der Stub stehen auf
[docs/kernel/m88-design.md](../kernel/m88-design.md) (ADR 0132, ADR
0133).
