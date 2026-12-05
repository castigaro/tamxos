# M60a – Ein PCI-Bus für den Gast

ADR 0086 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.46.0, die erste Hälfte von M60 in Roadmap 5: Der Linux-Gast von M59b
(`docs/kernel/m59b-design.md`) bekommt einen PCI-Bus mit einer
Host-Bridge und zwei virtio-Geräten, eine Platte über einem Abbild auf
TamFS und eine Konsole neben der seriellen Schnittstelle. M60b bringt
virtio-net.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/virt/guest.tmxl` | die Records `VmVirtq`, `VmPciDev`, `VmPci`, `VmBlk`; `Guest.pci`, `blk`, `uid`, `admin`; die Konstanten `VM_PCI_*`, `VM_VQ_PER_DEV`, `VM_VIRTIO_*` |
| `kernel/virt/ept.tmxl` | `ept_map`: eine Seite außerhalb des RAM des Gasts auf einen Frame, die Tabellen auf dem Weg gezählt |
| `kernel/virt/vmpci.tmxl` | der Bus: die Konfigurationsports (`vmpci_in`, `vmpci_out`), die Header Byte für Byte (`vmpci_cfg_byte`, `vmpci_cfg_write`), das Ausmessen der BARs, MSI-X (`vmpci_msix_fire`, `vmpci_msix_poll`), INTx (`vmpci_intx`, `vmpci_intx_sync`), `vmpci_setup` |
| `kernel/virt/vmvirtq.tmxl` | die geteilte Legacy-Virtqueue im Speicher des Gasts: die Kopien nach physischer Gastadresse (`vmvq_copy_in`, `vmvq_copy_out`, `vmvq_read`, `vmvq_write`, `vmvq_rd16/32/64`, `vmvq_wr16/32`), die Anordnung, `vmvq_next`, `vmvq_desc`, der Gang (`VmvqWalk`), `vmvq_push`, `vmvq_no_interrupt` |
| `kernel/virt/vmvirtio.tmxl` | die Legacy-Registerdatei in BAR0 (`vmvirtio_in`, `vmvirtio_out`), der Reset, die Benachrichtigung, `vmvirtio_interrupt` |
| `kernel/virt/vmblk.tmxl` | virtio-blk: die Konfiguration, die Anfragekette, Lesen, Schreiben, Flush, Get-ID, das Statusbyte |
| `kernel/virt/vmvcon.tmxl` | virtio-console: die Konfiguration, die Sendewarteschlange in den Konsolenring |
| `kernel/virt/vmdisk.tmxl` | das Abbild hinter der Platte: `vmdisk_sectors`, `vmdisk_read`, `vmdisk_write`, `vmdisk_flush` in `fs` |
| `kernel/virt/vmdev.tmxl` | die Konfigurationsports `0xCF8`–`0xCFF` und die BAR0-Ports `0xC000`–`0xC0FF` vor den byte-breiten Geräten |
| `kernel/virt/vmint.tmxl` | `vmint_poll` stellt auch MSI-X-Einträge zu, deren Maske fiel, und legt den INTx-Pegel jedes Geräts auf seine Leitung |
| `kernel/virt/vm.tmxl` | `vm_disk_attach`, `g.uid` und `g.admin`, `vmpci_setup` in `vm_start_linux`, `vm_linux_extra` mit den MSI-X-Seiten |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl` | `vm disk`, die Platte in der Liste, die Usage- und Hilfezeilen |
| `docker/guest/make-guest.sh` | die Module der Platte in der initramfs, `/init` lädt sie, weitere Applets |
| `kernel/virt/tests/vmpci_test.tmxl`, `vmvirtq_test.tmxl`, `vmvirtio_test.tmxl`, `vmblk_test.tmxl`, `vmvcon_test.tmxl`, `vmdisk_test.tmxl` | Host-Tests der neuen Module |
| `kernel/virt/tests/vmdev_test.tmxl`, `vmint_test.tmxl`, `ept_test.tmxl`, `vmexit_test.tmxl`, `proc_test.tmxl`, `shell_test.tmxl` | die Ergänzungen der bestehenden Tests |
| `scripts/vm-linux-test.ps1` | der Rundweg über die Platte auf `tamxos-next` |

## Die Records

| Record und Feld | Bedeutung |
| --- | --- |
| `VmVirtq.size` | die Einträge, die die Warteschlange anbietet, 128, 0 für eine Warteschlange, die das Gerät nicht hat |
| `VmVirtq.pfn` | der Seitenrahmen des Rings im Gast, 0, solange nicht gesetzt |
| `VmVirtq.vector` | ihr MSI-X-Eintrag, `VM_PCI_NONE` (`0xFFFF`) für keinen |
| `VmVirtq.last_avail`, `used_idx` | die genommenen verfügbaren und die veröffentlichten benutzten Einträge, Zähler, die nur wachsen |
| `VmVirtq.kicks`, `interrupts` | Benachrichtigungen und Interrupts, für die Tests |
| `VmPciDev.kind` | `VM_VIRTIO_NONE` (die Bridge oder ein leerer Platz), `VM_VIRTIO_BLK`, `VM_VIRTIO_CONSOLE`, `VM_VIRTIO_NET` (M60b) |
| `VmPciDev.present` | der Platz ist belegt |
| `VmPciDev.command` | das Command-Register, Bits 0, 1, 2 und 10 |
| `VmPciDev.msix_ctrl` | Enable (Bit 15) und Function Mask (Bit 14) der Message Control |
| `VmPciDev.msix_frame` | der Host-Frame der Seite von BAR1, 0, solange nicht abgebildet |
| `VmPciDev.msix_pending` | die Einträge, die auf das Fallen ihrer Maske warten, eine Kopie der PBA |
| `VmPciDev.line`, `intx` | die INTx-Leitung an den 8259 und ihr Pegel |
| `VmPciDev.features`, `guest_features` | die angebotenen (0) und die genommenen Features |
| `VmPciDev.status`, `isr`, `queue_sel`, `config_vector` | die Legacy-Register |
| `VmPciDev.vq` | drei Warteschlangen, `VM_VQ_PER_DEV` |
| `VmPciDev.bar_written` | BAR0 und BAR1, wie der Gast sie zuletzt schrieb, Byte für Byte |
| `VmPciDev.irq_reg` | das Interrupt-Line-Register, das der Gast überschreiben darf |
| `VmPci.addr` | das Adressregister `0xCF8` |
| `VmPci.devs` | `VM_PCI_DEVS` (4) Plätze: 0 die Host-Bridge, 1 bis 3 virtio-Geräte |
| `VmBlk.sectors` | die Größe des Abbilds in Sektoren zu 512 Bytes, 0 ohne Platte |
| `VmBlk.path`, `path_len` | der Pfad des Abbilds auf TamFS, `vm/<name>/disk` |
| `VmBlk.reads`, `writes`, `errors` | die bedienten Lese- und Schreibanfragen und die gescheiterten |
| `Guest.uid`, `admin` | der Nutzer, der den Gast startete und mit dessen Rechten die Geräte arbeiten |

`vm_reset` nullt den ganzen Record des Gasts, also beginnt ein wieder
belegter Platz ohne Bus und ohne Platte; `vmpci_setup` nullt `g.pci`
noch einmal, bevor es den Bus aufbaut.

## Der Bus, wie Linux ihn sieht

Konfigurationsmechanismus 1: Ein 32-Bit-Schreiben auf Port `0xCF8`
speichert das Adressregister, ein 32-Bit-Lesen liefert es zurück
(`pci_check_type1` von Linux schreibt `0x80000000` und liest es
zurück); jede andere Breite liest dort lauter Einsen und nimmt nichts.
Die Ports `0xCFC` bis `0xCFF` sind das Datenfenster: Mit gesetztem Bit
31 der Adresse, Bus 0 (Bits 23:16), einem vorhandenen Gerät unter
`VM_PCI_DEVS` (Bits 15:11) und Funktion 0 (Bits 10:8) geht ein Zugriff
mit 1, 2 oder 4 Bytes an das Register `(addr & 0xFC) + (port -
0xCFC)`; alles andere liest lauter Einsen und nimmt nichts. Ein Header
wird Byte für Byte beantwortet (`vmpci_cfg_byte`) und Byte für Byte
geschrieben (`vmpci_cfg_write`); breitere Zugriffe setzen sich aus
Bytes zusammen. Ein Gast ohne Host-Bridge – der Hello-Gast, der nie
`vmpci_setup` durchläuft – liest an jedem Konfigurationsport lauter
Einsen.

Gerät 0 ist die Host-Bridge: Hersteller `0x8086`, Gerät `0x1237` (der
440FX), Klasse `0x060000`, Header-Typ 0, Status 0 (keine Capabilities),
jede BAR 0; nur ihr Command-Register ist schreibbar.
`pci_sanity_check` von Linux braucht sie.

Der Header des virtio-Geräts n (1 bis 3):

| Offset | Wert |
| --- | --- |
| `0x00` | Hersteller `0x1AF4` |
| `0x02` | Geräte-Id: `0x1001` Platte, `0x1003` Konsole, `0x1000` Netz (die Legacy-Ids) |
| `0x04` | Command: Bits 0 (I/O), 1 (Speicher), 2 (Bus-Master) und 10 (INTx aus) schreibbar |
| `0x06` | Status `0x0010`: eine Capability-Liste |
| `0x08` | Revision 0, das Übergangsgerät |
| `0x09` | Klasse: `0x010000` Platte, `0x078000` Konsole, `0x020000` Netz |
| `0x0E` | Header-Typ 0 |
| `0x10` | BAR0: I/O bei `0xC000 + n × 0x40`, Bit 0 gesetzt |
| `0x14` | BAR1: 32-Bit-Speicher ohne Prefetch bei `0xFEB00000 + n × 4096` |
| `0x18`–`0x27` | BARs 2 bis 5: 0 |
| `0x2C` | Subsystem-Hersteller `0x1AF4` |
| `0x2E` | Subsystem-Id, der virtio-Gerätetyp: 1 Netz, 2 Platte, 3 Konsole |
| `0x30` | Erweiterungs-ROM 0 |
| `0x34` | Capability-Zeiger `0x40` |
| `0x3C` | Interrupt-Line, schreibbar, anfangs `10 + n - 1` |
| `0x3D` | Interrupt-Pin 1 (INTA) |
| `0x40` | MSI-X-Capability: Id `0x11`, nächste 0 |
| `0x42` | Message Control: Tabellengröße − 1 (3, `VM_PCI_MSIX_ENTRIES` 4) in Bits 10:0, die Bits 14 (Function Mask) und 15 (Enable) des Gasts |
| `0x44` | Tabelle: Offset 0 in BAR1 (Wert 1) |
| `0x48` | PBA: Offset `0x800` in BAR1 (Wert `0x801`) |

Ausmessen der BARs: Linux schreibt lauter Einsen in eine BAR, liest
die Größenmaske zurück und schreibt den alten Wert wieder hinein.
`bar_written` hält, was der Gast zuletzt schrieb, Byte für Byte;
solange es lauter Einsen hält, liest BAR0 `0xFFFFFFC1` (64 Ports, I/O)
und BAR1 `0xFFFFF000` (eine Seite), jeder andere Wert liest die feste
Basis. Nichts verschiebt eine BAR. Für INTx liest Linux das
Interrupt-Line-Register, da der Gast keine Routing-Tabelle hat.
Die Orte sind die Konstanten von `kernel/virt/guest.tmxl`: `VM_PCI_IO_BASE`
`0xC000` und `VM_PCI_IO_STEP` `0x40` für BAR0, `VM_PCI_MEM_BASE`
`0xFEB00000` für BAR1, `VM_PCI_PBA` `0x800` in dieser Seite und
`VM_PCI_LINE_FIRST` 10 für die erste INTx-Leitung.

`vmpci_setup(g)` läuft in `vm_start_linux`, nachdem Speicher, Kernel,
initrd und MP-Tabelle des Gasts an ihrem Platz sind: Es nullt `g.pci`,
macht die Host-Bridge vorhanden, setzt virtio-blk auf Platz 1, wenn
`g.blk.sectors` nicht 0 ist, und die Konsole auf den nächsten freien
Platz. Jedes virtio-Gerät (`vmpci_add`) bekommt seine Warteschlangen
(je 128 Einträge: eine für die Platte, Empfangen und Senden für die
Konsole), jeden Vektor `VM_PCI_NONE`, seine Leitung und einen Frame des
Besitzers `guest`, mit `ept_map` an seiner BAR1-Adresse abgebildet, die
Vector Control jedes Tabelleneintrags maskiert (Bit 0). Der Frame und
die Tabellen, die `ept_map` hinzufügte, zählen in `g.frames`; geht ein
Frame aus, liefert `vmpci_setup` false, und `vm_start_linux` beendet
den Start mit `VM_START_MEM`.

## Der Transport

Die Legacy-Register von virtio-pci des Geräts n liegen in BAR0, Offset
`(port - 0xC000) % 0x40`; `vmdev.tmxl` reicht die Ports `0xC000` bis
`0xC0FF` mit ihrer Breite an `vmvirtio_in` und `vmvirtio_out`, bevor es
die byte-breiten Geräte beantwortet.

| Offset | Breite | Register |
| --- | --- | --- |
| `0x00` | 32 | Geräte-Features, nur lesbar: 0 |
| `0x04` | 32 | Gast-Features, mit denen des Geräts maskiert behalten |
| `0x08` | 32 | Warteschlangenadresse: `pfn` der gewählten Warteschlange; ein Schreiben setzt auch ihre Indizes zurück |
| `0x0C` | 16 | Warteschlangengröße, nur lesbar; 0 für eine Warteschlange, die das Gerät nicht hat |
| `0x0E` | 16 | Warteschlangenwahl |
| `0x10` | 16 | Benachrichtigung: `kicks` der Warteschlange hoch, das Gerät leert sie |
| `0x12` | 8 | Gerätestatus; ein Schreiben von 0 setzt das Gerät zurück |
| `0x13` | 8 | ISR-Status: ein Lesen liefert ihn, löscht ihn und senkt die INTx-Leitung |
| `0x14` | 16 | Konfigurationsvektor, nur bei eingeschaltetem MSI-X |
| `0x16` | 16 | Warteschlangenvektor, nur bei eingeschaltetem MSI-X |
| `0x18` oder `0x14` | | die Gerätekonfiguration, ab `0x18` mit eingeschaltetem MSI-X, ab `0x14` ohne |

Ein geschriebener Vektor, der keinen Eintrag unter
`VM_PCI_MSIX_ENTRIES` nennt, liest sich als `VM_PCI_NONE` zurück; so
erfährt Linux, dass eine Zuordnung scheiterte. Der Reset löscht `pfn`,
Indizes und Vektor jeder Warteschlange, `guest_features`, `isr`,
`status`, `queue_sel`, `config_vector` und den INTx-Pegel.

### Die Virtqueue

Die Legacy-Anordnung bei `pfn × 4096` im Speicher des Gasts, für eine
Warteschlange mit `size` Einträgen:

| Teil | Wo | Inhalt |
| --- | --- | --- |
| Deskriptortabelle | `pfn × 4096` | je 16 Bytes: Adresse u64, Länge u32, Flags u16 (`VMVQ_F_NEXT` 1, `VMVQ_F_WRITE` 2), next u16 |
| verfügbarer Ring | direkt nach den Deskriptoren | Flags u16 (`VMVQ_AVAIL_NO_INTERRUPT` 1), idx u16, Ring aus `size` u16, used_event u16 |
| benutzter Ring | an der nächsten 4096-Byte-Grenze | Flags u16, idx u16, Ring aus `size` Elementen (id u32, Länge u32) |

Jeder Zugriff geht Seite für Seite über `ept_host_frame`, also darf ein
Puffer Seitengrenzen überqueren, und eine nicht abgebildete Seite lässt
den Zugriff scheitern; `ept_host_frame` findet nur Seiten des Gasts,
also erreicht eine Gastadresse nie den Speicher des Wirts. `vmvq_next`
liest den verfügbaren Index und nimmt, solange er sich modulo 65536 von
`last_avail` unterscheidet, den Kopf bei `ring[last_avail % size]` und
erhöht `last_avail`; `VMVQ_NONE` (`0x10000`), wenn nichts wartet. Eine
Kette wird mit einem `VmvqWalk` abgegangen: `vmvq_walk_next` liest den
Deskriptor `next`, folgt dem Next-Flag und hält nach `size`
Deskriptoren an; ein Deskriptor außerhalb des Bereichs oder nicht
lesbar und ein Zyklus markieren den Gang als `bad`. `vmvq_push`
schreibt zuerst das benutzte Element bei `used_idx % size` und dann den
benutzten Index, wie der Treiber des Gasts es erwartet. Den Interrupt
löst der Aufrufer aus. Die Flags des Rings heißen `VMVQ_*`, da `VIRTQ_*`
dem Treiber des Hosts in `kernel/virtio.tmxl` gehören.

### Interrupts

`vmvirtio_interrupt(g, d, q)` ist der einzige Weg, der den Interrupt
eines Geräts auslöst. Außer wenn die Flags des verfügbaren Rings keinen
wollen, setzt es Bit 0 des ISR-Status, zählt die `interrupts` der
Warteschlange und dann:

- mit eingeschaltetem MSI-X `vmpci_msix_fire` für den Vektor der
  Warteschlange (keiner, wenn er `VM_PCI_NONE` ist): Es liest den
  Eintrag (Adresse unten und oben, Daten, Vector Control) aus der Seite
  bei `msix_frame`; solange weder die Function Mask noch das Maskenbit
  des Eintrags gesetzt ist, ruft es `vmapic_request(g, data & 0xFF)`,
  sonst setzt es das Bit des Eintrags in der PBA bei `0x800` der Seite
  und in `msix_pending`. Die Adresse wird nicht angesehen: Der Gast hat
  eine virtuelle CPU, und ein MSI ist immer ein fester Interrupt an
  sie. `vmint_poll` ruft `vmpci_msix_poll`, das einen wartenden Eintrag
  zustellt, sobald die Funktion offen und die Maske des Eintrags frei
  ist, und sein PBA-Bit löscht.
- ohne MSI-X geht `intx` hoch, und `vmpci_intx_sync` legt den Pegel
  sofort auf die 8259-Leitung des Geräts (Leitung 10 ist Leitung 2 des
  Slaves, Vektor `0x3A` mit den Basen von Linux). Ein Lesen des
  ISR-Status senkt ihn ebenso. `vmint_poll` legt auch den Pegel jedes
  Geräts auf seine Leitung, aber das sofortige Nachführen verhindert,
  dass ein Fallen und ein neues Steigen zwischen zwei Abfragen die
  Flanke am flankengesteuerten 8259-Modell verlieren. Bit 10 des
  Command-Registers hält die Leitung tief. Debians 6.12 nimmt auf
  `tamxos-next` MSI-X (`/proc/interrupts` zeigt
  `PCI-MSIX-0000:00:01.0 … virtio0-req.0` und `virtio1-input`/
  `virtio1-output` der Konsole); INTx ist der Rückfall, den die
  Host-Tests abdecken.

Die MSI-X-Seite ist Speicher des Gasts: Er schreibt Tabelle und Masken
ohne Austritt, und der Hypervisor liest sie, wenn er auslöst und
abfragt. Er schreibt dort nichts außer der PBA, und die nur über
`vmpci_pba`.

## virtio-blk

Keine Features. Die Konfiguration ist die Kapazität in Sektoren, ein
u64 bei Offset 0 (`vmdisk_sectors`), danach Nullen. Eine
Warteschlange.

Eine Anfrage ist eine Kette aus mindestens zwei Deskriptoren: ein für
das Gerät lesbarer Header von mindestens 16 Bytes (Typ u32 bei 0,
Sektor u64 bei 8), Datendeskriptoren und zuletzt ein für das Gerät
schreibbares Statusbyte.

| Typ | Bedient |
| --- | --- |
| 0 Lesen | jeder Datendeskriptor für das Gerät schreibbar und ganze Sektoren; `vmdisk_read` in den Zwischenpuffer, dann in den Speicher des Gasts |
| 1 Schreiben | jeder Datendeskriptor für das Gerät lesbar und ganze Sektoren; aus dem Speicher des Gasts in den Zwischenpuffer, dann `vmdisk_write` |
| 4 Flush | `vmdisk_flush` |
| 8 Get-ID | `tamxos`, mit NUL auf 20 Bytes aufgefüllt, in den ersten Datendeskriptor (für das Gerät schreibbar) |
| andere | Status 2, nicht unterstützt |

Die Kette wird ganz geprüft, bevor sich etwas bewegt (`vmblk_request`,
`vmblk_data_ok`): ein abgebrochener Gang, weniger als zwei
Deskriptoren, ein zu kurzer oder für das Gerät schreibbarer Header, ein
Statusdeskriptor, der für das Gerät lesbar oder leer ist, ein
Datendeskriptor in der falschen Richtung oder nicht aus ganzen
Sektoren, ein Get-ID ohne Datendeskriptor. Eine solche Kette bekommt
Status 1, wo ihr Statusbyte schreibbar ist, zählt `errors` und geht mit
Länge 0 zurück. Eine Übertragung, die scheitert (eine Adresse außerhalb
des Gasts, ein Sektor außerhalb des Abbilds, eine Absage des
Dateisystems), endet mit Status 1 und zählt `errors`. `reads` und
`writes` zählen die wohlgeformten Lese- und Schreibanfragen. Die
benutzte Länge sind die Bytes, die in für das Gerät schreibbare
Deskriptoren geschrieben wurden: die gelesenen Daten oder die Id, dazu
das Statusbyte. `vmblk_kick` leert die Warteschlange, höchstens `size`
Ketten je Benachrichtigung, mit einem Interrupt je Kette.

Die Daten bewegen sich in Stücken von 4096 Bytes durch einen
Zwischenpuffer auf dem Stack (der Stack eines Kerns fasst 64 KiB, und
zwei Gäste können zugleich auf zwei Kernen laufen, ein Static bräuchte
also einen je Gast). Für die Übertragung wird die Kette erneut
abgegangen; ein Gast, der sie nach der Prüfung ändert, schadet nur
seiner eigenen Anfrage, da jede Kopie in seinem Speicher und jeder
Sektor in seinem Abbild bleibt.

### Das Abbild

`kernel/virt/vmdisk.tmxl` ist das Abbild hinter der Platte:
`/vm/<name>/disk` auf TamFS, Sektoren zu 512 Bytes. `vmdisk_read(g,
sector, dst, n)` und `vmdisk_write(g, sector, src, n)` bewegen n Bytes,
ein Vielfaches von 512, und lehnen einen Gast ohne Platte und alles
jenseits des Endes ab (`vmdisk_fits`); beide laufen in `enter fs do ...
end` mit `users_enter(g.uid, g.admin)` und `users_leave()`. Ein Lesen
muss alle n Bytes liefern; Löcher lesen sich als Nullen. Jedes
Schreiben ist eine eigene TamFS-Transaktion, also sagt `vmdisk_flush`
nur, ob eine Platte angehängt ist. Sie sind `in any` und laufen auf dem
Kern im Austritt der Benachrichtigung: `vmx_slice` → `vmexit_handle` →
`vmexit_io` → `vmdev_out` → `vmvirtio_out` → `vmblk_kick` →
`vmdisk_write`, und betreten `fs`, wie es die Dateidienste eines
Programms auf einem Kern tun.

## virtio-console

Keine Features. Die Konfiguration liest 80 Spalten und 25 Zeilen (u16
bei 0 und 2). Warteschlange 0 empfängt: Die Puffer des Gasts warten
dort, nichts füllt sie in M60a. Warteschlange 1 sendet: `vmvcon_kick`
leert jede Kette, legt die Bytes ihrer für das Gerät lesbaren
Deskriptoren (höchstens 64 KiB je Deskriptor) mit `vm_con_put` in den
Konsolenring, neben die Bytes der 16550, überspringt für das Gerät
schreibbare und einen nicht abgebildeten Puffer, gibt die Kette mit
Länge 0 zurück und löst den Interrupt aus. Eine Benachrichtigung von
Warteschlange 0 wird nur gezählt.

## Der Start

`vm_start_linux` setzt `g.uid` und `g.admin`; im `enter fs`, das den
Kernel lädt, macht nach erfolgreichem `vmboot_load` `vm_disk_attach(g,
name, n)` (`in fs`) mit `vmboot_path` den Pfad `vm/<name>/disk` und
hängt ihn an, wenn `fs_exists` ihn findet und `fs_size` mindestens 512
Bytes nennt: `blk.sectors` ist die Größe geteilt durch 512, `blk.path`
und `path_len` der Pfad. Sonst hat der Gast keine Platte. Alle Gäste,
die aus demselben Satz starten, teilen sich dieses Abbild. Nach
`vmboot_mp` ruft es `vmpci_setup`, und ein false beendet den Start mit
`vm_end` und `VM_START_MEM`. `vm_linux_extra(mib)` zählt `2 +
VM_PCI_DEVS` Frames mehr: die MSI-X-Seiten und das Page Directory und
die Page Table, die sie abbilden. `vm_start_hello` und `vm_end` bleiben
unverändert; `ept_free` gibt die MSI-X-Seiten mit jedem anderen Frame
frei.

## Die Shell

| Befehl | Antwort |
| --- | --- |
| `vm disk <name> <MiB>` | legt `/vm/<name>/disk` mit 1 bis 4096 MiB (`SHELL_VM_DISK_MAX`) mit den Rechten des Shell-Nutzers an, als dünn besetzte Datei durch ein Null-Byte an ihrer letzten Stelle; `disk /vm/<name>/disk: <MiB> MiB` |

Fehler: `vm: disk exists` für ein schon vorhandenes Abbild, `vm:
/vm/<name>/disk: <Grund>`, wenn das Dateisystem ablehnt, die
Usage-Zeile für einen falschen Namen (`vmboot_name_ok`), eine Größe
außerhalb von 1 bis 4096, ein fehlendes Argument oder ein Wort zu viel.
Jeder Nutzer darf ein Abbild in einem Verzeichnis anlegen, in das er
schreiben darf. Die Usage-Zeile ist `usage: vm [hello | start <name>
[<MiB>] | stop <id> | output <id> [<bytes>] | send <id> [<text>] |
console <id> | disk <name> <MiB>]`.

`vm` listet jeden Gast als `guest <slot> pid <pid> <state> <kind> exits
<n> irq <n> [disk <MiB>M blk <reads>/<writes>] <KiB>K con <bytes>`, den
Teil der Platte nur für einen Gast mit Platte.

## Das Gast-Image

`docker/guest/make-guest.sh` entpackt die Module der Platte aus
`/lib/modules/<version>/kernel/` des Kernels (`.ko.xz`, `busybox unxz
-c`) nach `/lib/modules/` der initramfs, in der Reihenfolge von
`modules.dep`: `crc32c_generic`, `crc16`, `mbcache`, `jbd2`, `ext4`,
`virtio_blk`. `crc32c_generic` kommt zuerst, weil Debians `ext4` und
`jbd2` `softdep pre: crypto-crc32c` erklären, dem `insmod` nicht folgt,
und ext4 es beim Einhängen braucht. Ein fehlendes Modul hält den
Hilfscontainer an. `/init` lädt sie mit `insmod`, nachdem es `/proc`,
`/sys` und `/dev` eingehängt hat und vor `TamXOs guest ready`; ein
Modul, das scheitert, gibt `init: insmod <modul> failed` aus, und der
Start geht weiter. Die Applets gewinnen `insmod`, `mke2fs`, `sync`,
`mkdir`, `head`, `grep`, `cut`, `sed` und `lsmod`; die initramfs hat
`/mnt`. `virtio_pci` (mit der Legacy-Schnittstelle), `virtio_console`
und `PCI_MSI` sind in Debians Kernel eingebaut. Die initrd hat etwa
1,75 MB; die Kommandozeile bleibt unverändert.

## Tests

- `kernel/virt/tests/vmpci_test.tmxl`: die Typ-1-Prüfung von Linux und die
  Host-Bridge der Plausibilitätsprüfung; die Header der Platte und der
  Konsole als Bytes, Wörter und Doppelwörter gelesen; ein leerer Platz,
  eine andere Funktion, ein anderer Bus und ein gelöschtes Enable-Bit;
  das Ausmessen der BARs und ihre Wiederherstellung, BAR2 und das ROM
  bleiben 0; die Command- und Line-Register; die MSI-X-Capability; ein
  Auslösen über einen in die abgebildete Seite geschriebenen
  Tabelleneintrag; ein maskierter Eintrag, der in der PBA wartet; die
  Function Mask; der INTx-Pegel; ein Gast ohne Platte; `ept_free` gibt
  jeden gezählten Frame zurück; ein Aufbau, dem die Frames ausgehen.
- `kernel/virt/tests/vmvirtq_test.tmxl`: die Anordnung für 8, 128 und 256
  Einträge; ein Wert und ein Puffer von 300 Bytes über eine
  Seitengrenze; nicht abgebildeter Speicher; Ketten aus einem und drei
  Deskriptoren; der benutzte Ring; Indizes, die über 65536 umlaufen;
  ein Zyklus und ein Deskriptor außerhalb des Bereichs angehalten.
- `kernel/virt/tests/vmvirtio_test.tmxl`: die Legacy-Abfrage von Linux
  (Status 0, ACKNOWLEDGE, DRIVER, Features, Warteschlangenwahl und
  -größe, Warteschlangenadresse, DRIVER_OK); die Konfiguration mit und
  ohne MSI-X; ein Vektor, der sich als `VM_PCI_NONE` zurückliest; eine
  Benachrichtigung, die die Konsole mit dem MSI-X-Vektor `0x51`
  erreicht; INTx auf Leitung 11, durch Lesen des ISR-Status gesenkt;
  das No-Interrupt-Flag; der Reset; eine Benachrichtigung an eine
  Warteschlange ohne Ring.
- `kernel/virt/tests/vmblk_test.tmxl` (mit `vmdisk` und ohne Abbild, also
  scheitert jede Übertragung, und kein Dateisystem wird berührt):
  Statusbytes, benutzte Längen und Zähler; die Id, ganz und gekürzt;
  ein nicht unterstützter Typ; vier Arten fehlgeformter Ketten, eine
  Kette ohne Statusbyte, eine Kette aus einem Deskriptor; zwei Ketten
  in einer Benachrichtigung.
- `kernel/virt/tests/vmvcon_test.tmxl`: die Konfiguration; Ketten aus einem
  und drei Deskriptoren (einer über eine Seitengrenze, einer für das
  Gerät schreibbar und übersprungen); zwei Ketten in einer
  Benachrichtigung; ein Puffer in nicht abgebildetem Speicher
  übersprungen; Empfangspuffer bleiben wartend.
- `kernel/virt/tests/vmdisk_test.tmxl` (das RAM-Dateisystem aus
  `kernel/tests/fs_outside.tmxl`): ein Gast ohne Platte abgelehnt; ein
  dünn besetztes Abbild von 1 MiB unter `vm/t/disk`, das an Anfang und
  Ende Nullen liest; 4096 Bytes bei Sektor 8 geschrieben und
  zurückgelesen, die Sektoren darum weiter null; ein Schreiben auf den
  letzten Sektor behält die Größe; Grenzen abgelehnt; ein gewöhnlicher
  Nutzer abgelehnt bei einer Datei mit Modus 060, die ein Admin lesen
  darf; ein entferntes Abbild wird nicht mehr gelesen.
- `kernel/virt/tests/vmdev_test.tmxl` (21, 22): die PCI-Ports und die
  BAR0-Register mit 1, 2 und 4 Bytes. `kernel/virt/tests/vmint_test.tmxl`
  (11 bis 14): ein MSI-X-Auslösen erreicht das IRR; ein maskierter
  Eintrag wird zugestellt, nachdem seine Maske fiel; INTx auf Leitung
  10 als `0x3A` genommen und gefallen, wenn der ISR-Status gelesen
  wird; das INTx-Aus des Command-Registers.
  `kernel/virt/tests/ept_test.tmxl` (15 bis 18): eine Geräteseite bei
  `0xFEB00000` neben einem Gast von vier Seiten mit ihren zwei
  Tabellen; eine zweite Abbildung abgelehnt, ebenso eine RAM-Seite,
  eine nicht ausgerichtete Seite, eine Seite jenseits des Bereichs, ein
  Frame 0 und eine Wurzel 0; eine zweite Geräteseite in derselben
  Tabelle; `ept_free` gibt alle 12 Frames zurück.
  `kernel/virt/tests/vmexit_test.tmxl` (19, 20): `in` mit 4 und 2 Bytes von
  einem Port, den niemand beantwortet, `0xCFC` ohne Gerät, das
  Adressregister über ein `out` und ein `in` mit 4 Bytes.
  `kernel/tests/proc_test.tmxl` (451): `vm_disk_attach` ohne Abbild,
  mit einem Abbild von 64 KiB und mit einem anderen Namen;
  `vm_linux_extra(256)`. `kernel/tests/shell_test.tmxl` (240 bis 242):
  die Usage für jede falsche Form von `vm disk`; `vm disk linux 64` auf
  dem RAM-Dateisystem mit seiner Größe und seinem letzten Byte, ein
  zweiter Aufruf abgelehnt; die Liste `irq 12 disk 64M blk 3/4`.
- `scripts/vm-linux-test.ps1` (`tamxos-next`, verschachtelt): Abschnitt
  1 entfernt ein altes Abbild und prüft `vm disk linux 64` und `vm:
  disk exists`; Abschnitt 5b nach den Prüfungen von M59b: `mke2fs -q
  /dev/vda`, `mount /dev/vda /mnt` mit `tamxos-m60` in `/mnt/marker`
  geschrieben, `umount` (`DISK-OK`), `0x1af4` aus
  `/sys/bus/pci/devices/0000:00:01.0/vendor`, eine Zahl über 0 aus
  `grep -c virtio /proc/interrupts`, `hvc-ok` zurück aus `echo hvc-ok >
  /dev/hvc0`, `vm` mit `disk 64M blk` und Lese- und Schreibzahlen über
  0; Abschnitt 8b, nachdem der erste Gast endete: ein neues `vm start
  linux`, der Prompt, `mount /dev/vda /mnt && cat /mnt/marker` zeigt
  `tamxos-m60`, `umount`, `vm stop`, `no guests` vor dem Vergleich des
  Speichers; am Ende wird `/vm/linux/disk` entfernt. `-DiskSeconds`
  (60) begrenzt die Antworten der Platte.

## Bekannte Grenzen von M60a

Die Geräte bieten keine Features an: kein Nur-Lese-Flag, kein
Flush-Feature (also behandelt Linux die Platte als Write-Through),
keine Segment- oder Größengrenzen, weder Multiport noch Größe für die
Konsole. Ein Interrupt für eine geänderte Konfiguration wird nie
ausgelöst, und das Interrupt-Bit des PCI-Statusregisters (Bit 3) ist
nicht nachgebildet. Eine Platte je Gast, gefunden über den Namen des
Gasts: Zwei Gäste desselben Namens teilen das Abbild (der zweite Gast
mit 128 MiB im Test ist einer und hängt es nie ein), nichts hindert
TamXOs daran, ein Abbild zu schreiben, während sein Gast läuft, und ein
währenddessen entferntes Abbild kommt beim nächsten Schreiben des Gasts
dünn besetzt zurück, da `fs_write` fehlende Dateien anlegt. Anfragen
laufen synchron im Austritt der Benachrichtigung und halten den Kern
so lange; jedes Stück von 4 KiB ist ein TamFS-Schreiben und eine
Transaktion, und der Interrupt kommt einmal je Kette, nicht einmal je
Benachrichtigung. Die Empfangswarteschlange der Konsole wird nie
gefüllt, die Eingabe des Gasts kommt also weiter über die serielle
Schnittstelle. Die Netzwerkart kennt der Bus (zwei Warteschlangen in
`vmpci_queues`), legt sie aber nie an. Die Prüfung von `0000:00:01.0`
im Test setzt die Platte auf Platz 1 voraus. MSI-X-Adressen werden
nicht angesehen, was gilt, solange ein Gast eine virtuelle CPU hat.

## Was M60b braucht

virtio-net auf demselben Bus und Transport: Die Frames des Gasts gehen
über die Netzwerkkarte von TamXOs mit einer eigenen MAC-Adresse des
Gasts hinaus, also läuft die Karte im Promiscuous-Modus oder mit einem
Unicast-Filter, der die Adresse des Gasts hält; ein Empfangsring je
Gast in der Domäne `net` nimmt die Frames für diese Adresse, und ein
Frame für einen haltenden Gast weckt ihn über `vmint` wie jede andere
Interrupt-Quelle. Der eigene DHCP-Client des Gasts fragt das LAN nach
seiner Adresse; der Netzwerkstapel von TamXOs bleibt aus dem Verkehr
des Gasts heraus.
