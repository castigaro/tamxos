# M61 – Der Connector

ADR 0088 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.48.0, der Connector von Roadmap 5: TamXOs spricht mit seinem
Linux-Gast. Der Speicher des Gasts wird ein eigener Space in TamXL,
`guest@T`, dessen Regeln den Double Fetch zu einem Kompilierfehler
machen ([types.md](../language/types.md#guest-zeiger),
[checker.md](../language/checker.md#lesen-aus-dem-gast)); jedes
Gerätemodell von M60 liest den Gast über ihn. Nachrichten gehen über
ein `virtio-vsock`-Gerät auf dem Bus von M60a
(`docs/kernel/m60a-design.md`), große Daten über ein Gerät für
gemeinsamen Speicher, dessen BAR2 die Frames eines geteilten Bereichs
von M56b trägt (`docs/kernel/m56b-design.md`). Ein Daemon im Gast-Image
beantwortet Anfragen; `lib/guest.tmxl` gibt Programmen `guest_ask` und
`guest_shm`, und `vm ask` gibt der Shell dasselbe.

## Die Teile

| Datei | Was |
| --- | --- |
| `seed/src/lang/sema.rs`, `ast.rs`, `guest_tests.rs` | der Space `Space::Guest` und seine Prüfungen im Seed, mit angenommenen und abgewiesenen Programmen |
| `kernel/tamxl/check.tmxl`, `types.tmxl`, `ast.tmxl`, `parser.tmxl`, `tests/check_test.tmxl` | derselbe Space (`SP_GUEST` 6) und dieselben Prüfungen im selbst gehosteten Compiler |
| `kernel/virt/guest.tmxl` | `VM_PCI_DEVS` 6, die Arten `VM_VIRTIO_VSOCK` 4 und `VM_PCI_SHM` 5, `VM_SHM_BASE`, `VM_SHM_MAX`, die Konstanten `VM_VSOCK_*`, die Records `VmVsockConn`, `VmVsock`, `VmShm` als `Guest.vsock` und `Guest.shm`, `VmPciDev.bar2_written` |
| `kernel/virt/guestmem.tmxl` | die einzigen Leser und Schreiber des Gastspeichers (`gm_rd8/16/32/64`, `gm_wr8/16/32/64`, `gm_copy_in`, `gm_copy_out`, `gm_host`), der Seitengang darunter (`gm_at`, `gm_in`, `gm_out`, `gm_value_in`, `gm_value_out`) und die Records des Gast-Layouts `VirtqDescG`, `VirtqAvailG`, `VirtqUsedG`, `VirtqUsedElemG`, `VirtioBlkReqG`, `VirtioNetHdrG`, `VsockHdrG` |
| `kernel/virt/vmvirtq.tmxl` | `vmvq_next`, `vmvq_desc`, `vmvq_push`, `vmvq_no_interrupt` über `guest@`-Pfade; `vmvq_chain`, eine ganze Kette in einem Gang kopiert; die alten `vmvq_rd*`, `vmvq_wr*`, `vmvq_read`, `vmvq_write`, `vmvq_copy_in`, `vmvq_copy_out` und `vmvq_host` entfernt |
| `kernel/virt/vmblk.tmxl` | ein Gang je Anfrage in `[VmvqDesc; 128]`, die Kopie geprüft (`vmblk_data_ok`), der Header einmal gelesen; `vmblk_read`, `vmblk_write`, `vmblk_data_ok` nehmen die Kopie |
| `kernel/virt/vmnet.tmxl` | die Empfangskette einmal kopiert für den Platz und das Verteilen (`vmnet_room(chain, n)`, `vmnet_scatter(g, chain, n, buf, len)`); ein `trust guest@u8` je Sendepuffer |
| `kernel/virt/vmvcon.tmxl`, `kernel/virt/vmboot.tmxl` | Puffer über `gm_copy_in`; das Laden von Kernel und Initrd über einen Seitenpuffer (`vmboot_page`) und `gm_copy_out`, `vmboot_copy(g, gpa, path, len, at, size)` |
| `kernel/virt/ept.tmxl` | `EPT_SHARED` (Bit 11), `ept_map_bits`, `ept_map_shared`, `ept_unmap`; `ept_free_pt` lässt geteilte Blätter in Ruhe |
| `kernel/virt/vmvsock.tmxl` | das vsock-Gerät und die Wirtsseite des Protokolls (`vmvsock_config`, `vmvsock_kick`, `vmvsock_poll`, `vmvsock_connect`, `vmvsock_state`, `vmvsock_send`, `vmvsock_recv`, `vmvsock_waiting`, `vmvsock_close`, `vmvsock_open_count`, `vmvsock_dev`, die Sperre) |
| `kernel/virt/vmshm.tmxl` | `vmshm_make`, `vmshm_free`, `vmshm_id`, `vmshm_release`, `VM_SHM_MIB` 4 |
| `kernel/virt/vmpci.tmxl` | das vsock- und das shm-Gerät in `vmpci_setup`, BAR2, keine Leitung für das shm-Gerät in `vmpci_intx_sync` |
| `kernel/virt/vmvirtio.tmxl` | Konfiguration und Benachrichtigung des vsock gehen an `vmvsock_config` und `vmvsock_kick`; `vmvirtio_dev` ist für die shm-Art falsch |
| `kernel/virt/vmint.tmxl` | `vmint_poll` ruft `vmvsock_poll` gleich nach `vmnet_poll` |
| `kernel/virt/vm.tmxl` | die CID und der geteilte Bereich in `vm_start_linux`, `vmshm_free` in `vm_end`, `vm_linux_extra`; die Anfrage-Maschine (`VmAsk`, `vm_ask_begin`, `vm_ask_step`, `vm_ask_end`, `vm_ask_frame`, `vm_ask_nudge`, `vm_guest_alive`, `vm_guest_of`, `VM_ASK_*`) |
| `kernel/proc.tmxl` | die Dienste 52 `PROC_SYS_GUEST_ASK` und 53 `PROC_SYS_GUEST_SHM`, `ProcGuestAskReq`, `proc_sys_guest_ask` (seit M85d `virt_sys_guest_ask` in `kernel/virt/vmsys.tmxl`), `proc_sys_guest_shm` (seit M85d `virt_sys_guest_shm`), `proc_ask_msg`, `PROC_ASK_SPINS` |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl`, `kernel/ssh/ssh.tmxl` | `vm ask` als Shell-Job `SHELL_JOB_ASK` (`shell_vm_ask_step`, `shell_vm_ask_abort`), die Teile `vsock` und `shm` der Liste |
| `kernel/main.tmxl` | bettet `lib/guest.tmxl` ein |
| `lib/sys.tmxl`, `lib/guest.tmxl` | `SYS_GUEST_ASK` 52, `SYS_GUEST_SHM` 53; die Codes, `GuestAskReq`, `guest_ask`, `guest_ask_str`, `guest_shm`, `guest_code_text` |
| `programs/ask.tmxl` | fragt den Daemon unter Last und prüft den geteilten Bereich |
| `docker/guest/tamxd.c`, `Dockerfile`, `make-guest.sh` | der Daemon, statisch gebaut; die vsock-Module; `/init` startet den Daemon |
| `kernel/virt/tests/guestmem_test.tmxl`, `vmvsock_test.tmxl`, `vmshm_test.tmxl` | Host-Tests der neuen Teile |
| `kernel/virt/tests/ept_test.tmxl`, `vmvirtq_test.tmxl`, `vmpci_test.tmxl`, `vmvirtio_test.tmxl`, `vmint_test.tmxl`, `vmblk_test.tmxl`, `vmnet_test.tmxl`, `vmvcon_test.tmxl`, `vmdev_test.tmxl`, `proc_test.tmxl`, `shell_test.tmxl` | die Ergänzungen der bestehenden Tests |
| `scripts/guest-test.ps1` | der Connector auf `tamxos-next` |

## Der Space guest@ in den Gerätemodellen

`guest@T` ist eine gastphysische Adresse eines `T`. Er wird nie
dereferenziert; `&d.f`, `&t[i]` und `&r.ring[k]` geben die Adresse
eines Felds oder Elements als `guest@F`, die ein Leser von `guestmem`
nimmt. Eine Bindung wird je Stelle einmal benutzt: Ein zweites Lesen
desselben Felds oder ein Lesen in einer Schleife, außerhalb derer sie
gebunden wurde, ohne den `for`-Zähler der Schleife im Pfad, ist ein
Kompilierfehler. Ein Gastzeiger lebt nur in lokalen Variablen und
Parametern und entsteht nur durch `trust guest@T` aus einem `u64`,
gezählt wie jedes `trust`. Ein Bootstrap von vor M61 kennt `guest@`
nicht und kann diesen Kernel nicht bauen: mit `-Bootstrap` ausrollen
oder nach einem neuen `bootstrap-`-Release.

Der Code des Hypervisors folgt über die Regeln hinaus einer Konvention:
ein `trust guest@` je Gastobjekt je Behandlung – ein Deskriptor, ein
Anfrage-Header, ein Puffer –, an eine lokale Variable gebunden, jedes
seiner Felder einmal über `&d.f` von einem Leser von `guestmem`
gelesen; eine Kette wird mit einem `var d: guest@VirtqDescG` gegangen,
das je Deskriptor neu gebunden wird; dieselbe Adresse wird nie zweimal
mit `trust` gewandelt; was der Code zweimal braucht, hält er in einer Kopie (ein
`VmvqDesc`, ein `VmVsockHdr`, ein lokales Array). Ein Puffer, der in
Stücken gelesen wird, nimmt je Stück ein frisches `trust guest@u8
(addr + off)`, jedes Mal ein neues Objekt (Lesen und Schreiben von
`vmblk`, `vmvcon`, `vmboot`, die Nutzdaten des vsock, wo der Ring
umbricht).

Die Trust-Zählung des Builds ist das Maß:

| Datei | `trust guest@` | Was jedes ist |
| --- | --- | --- |
| `kernel/virt/vmvirtq.tmxl` | 4 | der verfügbare Ring in `vmvq_next`, der Deskriptor in `vmvq_desc`, der benutzte Ring in `vmvq_push`, die Flags des verfügbaren Rings in `vmvq_no_interrupt` |
| `kernel/virt/vmblk.tmxl` | 5 | der Anfrage-Header, das Statusbyte, die Antwort von get id, die Datenstücke eines Lesens und eines Schreibens |
| `kernel/virt/vmnet.tmxl` | 2 | ein Sendepuffer beim Sammeln, ein Empfangsdeskriptor beim Verteilen |
| `kernel/virt/vmvcon.tmxl` | 1 | ein Sendepuffer |
| `kernel/virt/vmboot.tmxl` | 1 | eine Seite des Kernels oder der Initrd |
| `kernel/virt/vmvsock.tmxl` | 3 | ein Sende-Header (zehn Felder, jedes einmal gelesen), ein Stück Nutzdaten, ein beschreibbarer Empfangsdeskriptor |
| `kernel/virt/guestmem.tmxl` | 0 | (11 `trust u64 p`, eins je Leser oder Schreiber, zurück zu einer Adresse für den Gang) |

`vmblk` zeigt, was die Regeln brachten: Vor M61 ging es eine Kette
einmal zum Prüfen und noch einmal zum Übertragen, und der Gast konnte
dazwischen einen Deskriptor ändern. Jetzt kopiert `vmvq_chain` die
Kette einmal, die Kopie wird ganz geprüft, und die Übertragung benutzt
die Kopie.

## Die Leser von guestmem

`kernel/virt/guestmem.tmxl` ist der einzige Code, der gastphysischen
Speicher liest oder schreibt. Jeder Leser und Schreiber ist `in any`
und wandelt seinen einen Gastzeiger mit `trust u64`; der Seitengang
geht über `ept_host_frame(g.ept, ...)`, Seite für Seite, und antwortet
falsch, wenn eine Seite nicht abgebildet ist.

| Prozedur | Was |
| --- | --- |
| `gm_rd8`, `gm_rd16`, `gm_rd32`, `gm_rd64(g, p, v: @u64) -> bool` | ein Wert, Little-Endian, mit Nullen erweitert nach `v` |
| `gm_wr8`, `gm_wr16`, `gm_wr32`, `gm_wr64(g, p, v: u64) -> bool` | ein Wert, Little-Endian |
| `gm_copy_in(g, p: guest@u8, dst, n) -> bool` | `n` Bytes aus dem Gast |
| `gm_copy_out(g, p: guest@u8, src, n) -> bool` | `n` Bytes in den Gast; die Seiten vor einer nicht abgebildeten werden geschrieben |
| `gm_host(g, p: guest@u8) -> u64` | die Wirtsadresse des Bytes, 0 wenn nicht abgebildet, für die wenigen Stellen, die eine Seite direkt anfassen müssen |

Die Helfer darunter, `gm_at`, `gm_in`, `gm_out`, `gm_value_in` und
`gm_value_out`, nehmen einfache `u64`-Adressen und umgehen damit
`guest@`; außerhalb von `guestmem.tmxl` rufen sie nur Host-Tests, um
den Gast zu spielen.

Die Records des Gast-Layouts stehen hier, damit jedes Modell über
dieselben Pfade liest: `VirtqDescG` (`addr`, `len`, `flags`, `next`),
`VirtqAvailG` (`flags`, `idx`, `ring : [u16; 0]`), `VirtqUsedG`
(`flags`, `idx`, `ring : [VirtqUsedElemG; 0]`), `VirtqUsedElemG`
(`id`, `len`), `VirtioBlkReqG` (`kind`, `reserved`, `sector`),
`VirtioNetHdrG` (10 Bytes) und `VsockHdrG` (44 Bytes). Ein Array der
Länge 0 in einem Record hat keine Grenze, wie die Bytes eines `str`,
also nimmt `&a.ring[k]` jedes `k`.

## Das vsock-Gerät

### Auf dem Bus

`vmpci_setup` setzt das vsock hinter die Netzwerkkarte und das
shm-Gerät hinter das vsock: Mit Platte hält der Bus die Platte auf
Platz 1, die Konsole auf 2, die Karte auf 3, das vsock auf 4 und das
shm-Gerät auf 5; ohne Platte die Konsole auf 1, die Karte auf 2, das
vsock auf 3 und das shm-Gerät auf 4. Das vsock ist ein transitionales
virtio-pci-Gerät auf dem Legacy-Transport von M60a: Geräte-Id
`0x1012`, Subsystem-Id 19, Klasse `0x078000`, drei Warteschlangen zu
128 Einträgen (0 Empfangen, 1 Senden, 2 Ereignisse), keine Features,
eine MSI-X-Seite und eine INTx-Leitung wie die anderen Geräte. Die
Legacy-Erkennung von Linux nimmt jede Id von `0x1000` bis `0x103F` und
liest die Geräteart aus der Subsystem-Id, also bindet sein
`vsock`-Treiber, obwohl QEMU nie ein solches Gerät baute. Die
Konfiguration ist `guest_cid` als u64 bei Offset 0 (`vmvsock_config`),
Nullen dahinter.

TamXOs ist CID 2 (`VM_VSOCK_HOST_CID`); `vm_start_linux` gibt dem Gast
auf Platz `k` vor `vmpci_setup` die CID `3 + k`.

### Der Paket-Header

44 Bytes, Little-Endian, `VsockHdrG`: `src_cid` u64, `dst_cid` u64,
`src_port` u32, `dst_port` u32, `len` u32, `kind` u16 (1 Stream), `op`
u16, `flags` u32, `buf_alloc` u32, `fwd_cnt` u32.

| `op` | Name | Vom Gast | An den Gast |
| --- | --- | --- | --- |
| 1 | REQUEST | mit RST beantwortet, auf TamXOs lauscht nichts | öffnet eine Verbindung |
| 2 | RESPONSE | öffnet die Verbindung, deren lokaler Port `dst_port` ist | – |
| 3 | RST | schließt; beim Verbinden ist der Zustand `REFUSED` | lehnt ab oder beendet |
| 4 | SHUTDOWN | Bits sammeln sich in `peer_shut`; beide Bits schließen | nach den Daten, Flags 3 |
| 5 | RW | die Nutzdaten nach `in_buf` | die wartende Nachricht |
| 6 | CREDIT_UPDATE | erneuert den Kredit der Gegenseite | wenn der Platz wuchs |
| 7 | CREDIT_REQUEST | schuldet ein CREDIT_UPDATE | – |

### Vom Gast: die Sendewarteschlange

Eine Benachrichtigung von Warteschlange 1 führt `vmvsock_kick` auf dem
Kern des Gasts im Austritt aus; `vmvsock_tx` nimmt jede Kette. Die
Kette wird einmal mit `vmvq_chain` kopiert, höchstens `VMVSOCK_CHAIN`
(20) Deskriptoren, und ganz geprüft: abgebrochen oder länger, ein
beschreibbarer Deskriptor, ein erster Deskriptor unter 44 Bytes oder
Nutzdaten kürzer als das `len` des Headers verwerfen sie. Der Header
wird einmal über `h = trust guest@VsockHdrG` gelesen und seine zehn
Felder über `&h.*` in die Kopie `VmVsockHdr` (`vmvsock_hdr_in`); der
Header darf seinen Deskriptor mit den Nutzdaten teilen. Ein Paket,
dessen Quelle nicht die CID des Gasts ist, dessen Ziel nicht CID 2 ist
oder dessen Typ nicht Stream ist, wird verworfen und gezählt. Jeder
Header erneuert `peer_buf_alloc` und `peer_fwd_cnt` der Verbindung. Die
Nutzdaten eines RW werden bei `in_tail` nach `in_buf` kopiert
(`vmvsock_payload_in`, ein frisches Gastobjekt je Stück, wo der Ring
umbricht); Nutzdaten über den Platz hinaus werden verworfen und
gezählt, was die Kreditrechnung des Gasts verhindert. REQUESTs vom Gast
und Pakete für unbekannte Verbindungen bekommen ein RST aus einer
Schlange von 8 am Gerät (`VmVsock.rst`, Überlauf gezählt); ein RST wird
nie beantwortet. Das SHUTDOWN des Gasts mit beiden Bits schließt die
Verbindung und wird mit einem RST beantwortet, da Linux den Socket
sonst 8 s hielte; ein einzelnes Bit wird vermerkt, und `send` lehnt ab,
sobald der Gast seine Empfangsseite schloss. Jede Kette geht mit Länge
0 und einem Interrupt zurück, und was die Kette dem Gast schuldig
machte, wird sofort gesendet.

### An den Gast: die Empfangswarteschlange

`vmvsock_poll(g)` läuft in jedem `vmint_poll` gleich nach
`vmnet_poll`, sodass ein haltender Gast für ein Paket aufwacht, und bei
einer Benachrichtigung der Empfangswarteschlange. Ohne vsock oder vor
DRIVER_OK tut es nichts. Solange etwas geschuldet und eine Kette
verfügbar ist, nennt `vmvsock_pick` das nächste Paket in fester
Reihenfolge: zuerst wartende RSTs, dann je Verbindung das REQUEST, das
RW, solange der Kredit reicht, ein CREDIT_UPDATE und das SHUTDOWN,
nachdem das RW hinaus ist. Header und Nutzdaten werden als ein Puffer
gebaut (`vmvsock_hdr_out`: Quell-CID 2, Ziel die CID des Gasts, die
Ports, `len`, Art 1, die Operation, Flags, `buf_alloc` =
`VM_VSOCK_IN`, `fwd_cnt` die Bytes, die der Leser verbrauchte) und über
die beschreibbaren Deskriptoren der Kette verteilt (`vmvsock_scatter`,
ein frisches Gastobjekt je Deskriptor), sodass der einzelne Puffer von
Linux mit 4 KiB plus 44 und ein geteilter beide gehen. `vmvsock_commit`
markiert es dann als gesendet; jedes Paket trägt `fwd_cnt` und löscht
ein geschuldetes CREDIT_UPDATE. Ein RW geht nur hinaus, solange
`peer_buf_alloc - (tx_cnt - peer_fwd_cnt) >= len`, die Menge unterwegs
modulo 2^32 genommen; sonst wartet es. Eine zu kurze Kette geht leer
zurück und wird gezählt, und das Paket wartet auf die nächste Kette. Die
Ereigniswarteschlange nimmt die Puffer des Gasts und sendet nichts.

### Die Wirtsseite

Alle `in any`, `k` der Platz des Gasts:

| Prozedur | Was |
| --- | --- |
| `vmvsock_connect(k, port)` | ein freier Eintrag (`FREE`, `CLOSED` oder `REFUSED`), lokaler Port `1024 + next_port % 60000`, `CONNECTING` mit einem geschuldeten REQUEST; der Index oder `VM_VSOCK_CONNS` |
| `vmvsock_state(k, c)` | der Zustand `VM_VSOCK_*`; `CLOSED`, sobald der Gast fort oder `c` außerhalb ist |
| `vmvsock_send(k, c, src, n)` | bis zu `VM_VSOCK_OUT` (4096) Bytes als ein RW, solange offen, nichts anderes wartet und kein Shutdown verlangt ist; die genommenen Bytes, 0 wenn belegt |
| `vmvsock_recv(k, c, dst, max)` | die Bytes, die in `in_buf` warten, auch nach dem Schließen; rückt `in_head` und `fwd_cnt` vor, schuldet ein CREDIT_UPDATE, sobald der Platz um den halben Puffer wuchs |
| `vmvsock_waiting(k, c)` | die wartenden Bytes |
| `vmvsock_close(k, c)` | geordnet: das wartende RW, dann ein SHUTDOWN mit Flags 3, `CLOSED` sobald gesendet; eine Verbindung, die noch verbindet, schließt sofort, mit einem RST nur, wenn ihr REQUEST hinaus ist; sofort, wenn der Gast fort ist |
| `vmvsock_open_count(g)` | Verbindungen, die verbinden oder offen sind |

Ein Gast hat `VM_VSOCK_CONNS` (4) Verbindungen; jede hält `in_buf` von
`VM_VSOCK_IN` (16 KiB) nach Position (`in_tail` zählt die je empfangenen
Bytes, der Leser folgt mit `in_head`) und `out_buf` von 4 KiB mit
seiner Operation.

### Die Sperre

Das Gerätemodell läuft auf dem Kern des Gasts in dessen Austritten,
während `vmint_poll` für einen haltenden Gast und die Dienste auf dem
ersten Kern laufen. Jeder Zugriff auf `g.vsock` nimmt `g.vsock.lock`
mit `atomic.cas` und dreht dabei mit `cpu.pause` (`vmvsock_lock`,
`vmvsock_try_lock`, `vmvsock_unlock`). Die Sperre wird gehalten,
während Gastspeicher kopiert wird, aber nie um `fs` oder `net`. Der
Zustand der Warteschlangen bleibt ungesperrt, da ihn nur der Kern des
Gasts oder die Halt-Abfrage anfasst.

### Die Zähler

`VmVsock.rx_packets` zählt Pakete vom Gast, `tx_packets` Pakete an ihn,
`dropped` fehlerhafte Ketten, fremde Pakete, Nutzdaten über den Platz
hinaus, zu kurze Empfangsketten und RSTs über die Schlange hinaus.
`vm` zeigt die offenen Verbindungen, `rx_packets` und `tx_packets`.

## Der gemeinsame Speicher

### Das Gerät

Das shm-Gerät ist ein einfaches PCI-Gerät mit den Ids von QEMUs
ivshmem: Hersteller `0x1AF4`, Gerät `0x1110`, Revision 1, Klasse
`0x050000`, Subsystem `0x1AF4:0x1110`, keine Capabilities, kein
Interrupt-Pin, keine MSI-X-Seite und keine Warteschlangen. BAR0 und
BAR1 lesen 0; BAR2 liest `VM_SHM_BASE | 0x8` (`0xE0000000`, 32 Bit,
prefetchable), und seine Probe mit lauter Einsen gibt die Größe des
geteilten Bereichs, auf eine Zweierpotenz aufgerundet, mindestens 1 MiB
(`VmPciDev.bar2_written`). `vmpci_intx_sync` übergeht ein Gerät, dessen
Leitung `VM_PCI_NONE` ist, also treibt das Gerät nie IRQ 0;
`vmvirtio_dev` ist für es falsch, also erreicht es kein Port. Der Gast
hat keinen Treiber dafür und liest nur seine Konfiguration; ein Zugriff
auf BAR2 geht über die EPT direkt auf die Frames des geteilten
Bereichs.

### Der geteilte Bereich

`vm_start_linux` ruft `vmshm_make(g, VM_SHM_MIB)` nach `vmpci_setup`;
ein Fehlschlag ist `VM_START_MEM`. `vmshm_make` macht einen geteilten
Bereich von `mib` MiB (höchstens `VM_SHM_MAX`, 64 MiB) für den Benutzer
des Gasts mit `SHARE_WRITE`, hält eine Referenz darauf wie ein Fenster,
das ihn abbildet (`refs + 1`), und bildet jeden Frame bei `VM_SHM_BASE
+ 4096 × k` mit `ept_map_shared` ab, das `EPT_SHARED` (Bit 11, von der
Hardware übergangen) im Blatt setzt. Die EPT-Tabellen, die es nimmt,
zählen in `g.frames`; bei einem Fehlschlag mittendrin werden die schon
abgebildeten Seiten mit `ept_unmap` wieder gelöscht und der Bereich
freigegeben. `g.shm.share` ist der Index des Bereichs plus eins,
`g.shm.pages` seine Seiten. `vm_linux_extra` zählt die Seiten des
Bereichs und ihre Tabellen zu dem, was ein Start braucht.

`vm_end` ruft `vmshm_free(g)` vor der VMCS und `ept_free`: Es gibt die
Referenz des Gasts frei (`vmshm_release`, `share_free` bei null) und
löscht `g.shm`; die EPT-Einträge bleiben für `ept_free`, dessen
`ept_free_pt` Blätter mit `EPT_SHARED` übergeht, da die Frames des
Bereichs nicht die des Gasts sind. Ein Programm, das den Bereich noch
abbildet, behält die Frames nach dem Ende des Gasts; die letzte
Referenz gibt sie frei. `vmshm_id(g)` ist die Id des Bereichs oder 0.
`vmshm_make` und `vmshm_free` fassen `share_table` an, ein einfaches
Static, und laufen deshalb auf dem ersten Kern.

Ein Programm desselben Benutzers bildet den Bereich mit
`sys_share_map` und der Id ab, die `guest_shm` gibt; der Daemon bildet
`resource2` des Geräts über sysfs ab. Nachrichten über vsock nennen
Offsets darin.

## Die Anfrage-Maschine und die Dienste 52 und 53

`kernel/virt/vm.tmxl` hält eine Anfrage-Maschine, die der Dienst und die
Shell teilen. Ein `VmAsk` hält Platz und Prozess-Id des Gasts, die
Verbindung, die Phase, die Frist, die Länge der Antwort, die genommenen
Bytes, die Bytes der Länge bisher, die Obergrenze, ob der letzte
Schritt etwas bewegte, und den Code.

| Prozedur | Was |
| --- | --- |
| `vm_guest_alive(k, pid)` | Platz `k` hält den lebenden Gast `pid` |
| `vm_guest_of(pid, uid, admin)` | der Platz eines lebenden Gasts, den der Benutzer erreichen darf (sein Besitzer oder ein Admin), sonst `VM_NONE` |
| `vm_ask_begin(a, pid, uid, admin, cap)` | `NO_GUEST` ohne solchen Gast, `NO_DAEMON` ohne vsock, `BUSY` ohne freie Verbindung; sonst verbindet es mit Port `VM_ASK_PORT` (5000) und einer Frist von `VM_ASK_MS` (2000) |
| `vm_ask_step(a, msg, n, buf, max)` | ein Schritt der Phasen `CONNECT`, `SEND`, `LEN`, `BODY`, `DONE`; die Bytes der Antwort nach `buf` bewegt |
| `vm_ask_end(a, code)` | schließt die Verbindung und setzt den Code |
| `vm_ask_frame(out, req, n)` | die Nachricht: eine Länge von 4 Bytes Little-Endian, dann die Bytes |
| `vm_ask_nudge(k)` | weckt einen haltenden Gast und reiht ihn ein, für einen Fragenden, der auf dem ersten Kern wartet |

Eine Anfrage hat höchstens `VM_ASK_MAX` (4092) Bytes, sodass ihr Rahmen
in ein RW passt; eine Antwort höchstens `VM_ASK_ANSWER_MAX` (64 KiB)
und die Obergrenze des Fragenden. Das Warten auf die Verbindung dauert
höchstens 2 s, das Warten auf die Antwort weitere 2 s. Die Codes sind
`VM_ASK_OK` 0, `NO_GUEST` 1, `NO_DAEMON` 2 (abgelehnt oder vor der
Antwort geschlossen), `TIMEOUT` 3, `TOO_BIG` 4, `BUSY` 5, `ARG` 6. Bei
jedem Ausgang wird die Verbindung geschlossen.

Dienst 52 (`PROC_SYS_GUEST_ASK`, `SYS_GUEST_ASK`) nimmt ein
`ProcGuestAskReq` aus dem Programm (`guest`, `req`, `n`, `out`, `cap`,
dazu `got` und `code` zurückgeschrieben), mit `proc_req_in` herein- und
mit `proc_req_done` zurückkopiert. Beide Puffer werden vor dem Start mit
`proc_range_ok` geprüft. Das Static `proc_ask_msg` hält die gerahmte
Anfrage, unmittelbar vor jedem Sendeversuch aus dem Programmspeicher
gefüllt, ohne Yield dazwischen. Jede Runde führt ein `vm_ask_step` über
einen Puffer von 512 Bytes auf dem Stack aus, und jedes Schreiben in den
Speicher des Programms wird erneut geprüft. Eine Runde ohne Fortschritt
gibt ab: die ersten `PROC_ASK_SPINS` (8) als `PROC_READY`, danach als
`PROC_SLEEP` mit `wake_at` einen Tick voraus, jede über
`proc_block_now`. Ein Puffer außerhalb des Programms ist
`PROC_SYS_FAIL`, das `guest_ask` auf `GUEST_E_ARG` abbildet.

Dienst 53 (`PROC_SYS_GUEST_SHM`, `SYS_GUEST_SHM`) nimmt die Prozess-Id
des Gasts in `b` und gibt `vmshm_id` eines Gasts, den der Benutzer des
Programms erreichen darf, sonst 0. Beide Dienste laufen in `proc_serve`
auf dem ersten Kern und erreichen den `Guest` über `vm_guests`.

## lib/guest.tmxl und programs/ask.tmxl

`lib/guest.tmxl` wird von `kernel/main.tmxl` eingebettet wie
`lib/thread.tmxl`, sodass `use "/lib/guest.tmxl"` auf TamXOs und unter
`tamxlc` vom Wurzelverzeichnis des Repositorys aus geht. Es hält die
Codes `GUEST_OK` 0, `GUEST_E_NO_GUEST` 1, `GUEST_E_NO_DAEMON` 2,
`GUEST_E_TIMEOUT` 3, `GUEST_E_TOO_BIG` 4, `GUEST_E_BUSY` 5,
`GUEST_E_ARG` 6, `GUEST_REQ_MAX` 4092, den Record `GuestAskReq` und:

| Prozedur | Was |
| --- | --- |
| `guest_ask(id, req, n, out, cap, got) -> u64` | die Antwort des Daemons in `out`, ihre Länge in `got`; der Code |
| `guest_ask_str(id, s, out, cap, got) -> u64` | dasselbe mit einem String als Anfrage |
| `guest_shm(id) -> u64` | die Id des geteilten Bereichs für `sys_share_map`, 0 ohne einen |
| `guest_code_text(code) -> str` | die Worte eines Codes für eine Logzeile |

`code` beginnt als `GUEST_E_NO_GUEST`, also meldet ein Programm unter
`tamxlc run`, wo jeder Dienst 0 antwortet, keinen Gast.

`programs/ask.tmxl` nimmt die Id des Gasts als Argument. Es fragt
`uname` einmal, dann `date` und `run echo hi` je hundertmal, bildet den
geteilten Bereich ab, füllt dessen erste 64 KiB mit `k & 0xFF`, fragt
`sum 0 65536` und `fill 65536 4096 170` und prüft die Bytes. Seine
Logzeilen sind `ask: uname …`, `ask: date N/100 run N/100 in X ms`,
`ask: share <id> mapped 4096 KiB`, `ask: sum A own B equal`, `ask:
fill seen`, `ask: done` und `ask: <req> refused: <text> (<code>)` für
jede Absage.

## Der Daemon und das Gast-Image

`docker/guest/tamxd.c` wird im Dockerfile des Helfers statisch gebaut
(`gcc -static -Os -s`, mit `gcc` und `libc6-dev`) und von
`make-guest.sh` nach `/sbin/tamxd` kopiert, das `tamxd <n> bytes`
ausgibt. `make-guest.sh` entpackt die Module `vsock`,
`vmw_vsock_virtio_transport_common` und `vmw_vsock_virtio_transport`
nach denen des Netzes, und `/init` lädt sie und startet den Daemon im
Hintergrund vor der Shell.

Der Daemon öffnet `socket(AF_VSOCK, SOCK_STREAM)`, bindet an
`VMADDR_CID_ANY` Port 5000, lauscht und gibt `tamxd: listening on vsock
port 5000` aus. Er nimmt eine Verbindung nach der anderen an, mit
`SO_RCVTIMEO` von 10 s, sodass ein Fragender, der fortging, ihn nicht
blockieren kann. Jede Nachricht ist eine Länge von 4 Bytes
Little-Endian und höchstens 4092 Bytes, die Antwort ebenso gerahmt:

| Anfrage | Antwort |
| --- | --- |
| `uname` | die Zeile, die `uname -a` ausgibt, aus `uname(2)` |
| `date` | die aktuelle Zeit, wie `date` sie ausgibt |
| `run <command>` | die Ausgabe von `popen`, höchstens 60000 Bytes |
| `sum <offset> <len>` | die dezimale Summe dieser Bytes des gemeinsamen Speichers |
| `fill <offset> <len> <byte>` | `ok`, nachdem das Byte dort geschrieben ist |
| alles andere | `error: unknown command` |

Der gemeinsame Speicher ist BAR2 des PCI-Geräts `1af4:1110` unter
`/sys/bus/pci/devices/*/`, als `resource2` geöffnet und beim ersten
`sum` oder `fill` mit `mmap` abgebildet; ohne ihn ist die Antwort
`error: no shared memory`. Fehler gehen nach stderr; eine schlechte
Nachricht beendet den Daemon nie.

## Die Shell

`vm ask <id> <text>` sendet den Rest der Zeile an den Daemon und gibt
die Antwort aus, oder `vm: no guest`, `vm: no daemon`, `vm: timeout`,
`vm: answer too big`, `vm: busy`. Es läuft als Shell-Job
`SHELL_JOB_ASK` (5), über SSH Schritt für Schritt von `shell_pump`
ausgeführt (`shell_vm_ask_step`); eine Shell, die nicht gepumpt wird, die des
Desktops, schleift synchron mit `vm_ask_nudge` und `cpu.pause`, was den
Desktop schlimmstenfalls etwa 4 s aufhält. `shell_vm_ask_abort`
schließt eine unfertige Anfrage aus `shell_reset` und
`ssh_end_session`. `SHELL_VM_USAGE` und die Hilfezeile enthalten `ask`.

Die Liste von `vm` fügt nach dem Teil `net` ` vsock <open> rx <n> tx
<n>` für einen Gast mit vsock und ` shm <MiB>M id <id>` für einen mit
geteiltem Bereich an: `guest 0 pid 7 running  linux exits 4183 irq 912
disk 64M blk 310/42 net 02:54:58:12:34:57 rx 812 tx 455 vsock 0 rx 24
tx 18 shm 4M id 513 262668K con 21345`.

## Tests

- `kernel/virt/tests/guestmem_test.tmxl`: jeder Leser und Schreiber auf
  einem Gast aus dem Test-pmm, Seitenübergänge, nicht abgebildete
  Seiten abgewiesen, `gm_host`, Records Feld für Feld über Pfade
  gelesen, eine Tabelle mit einem `for`-Zähler gelesen.
- `kernel/virt/tests/vmvsock_test.tmxl`: ein Connect legt ein REQUEST mit
  dem richtigen Header in die Empfangswarteschlange; ein RESPONSE vom
  Gast öffnet es; ein Send wird ein RW mit den Kreditfeldern; ein RW vom
  Gast landet in `in_buf`, `recv` gibt es und erhöht `fwd_cnt`; ein
  CREDIT_REQUEST bekommt ein CREDIT_UPDATE; erschöpfter Kredit hält ein
  RW zurück bis zu einem CREDIT_UPDATE; SHUTDOWN und RST schließen; ein
  REQUEST vom Gast bekommt ein RST; zwei Verbindungen zugleich; eine zu
  kurze Kette gezählt; die Sperre genommen und gegeben; ein Gast, der
  fort ist; `pmm_free_frames` am Ende wie zuvor.
- `kernel/virt/tests/vmshm_test.tmxl`: die Absagen, der Bereich bei den
  Adressen des BAR über `ept_host_frame` abgebildet, ein mit `gm_wr8`
  geschriebenes Byte im Frame des Bereichs gesehen, der Bereich über
  den Gast hinaus behalten, solange ein Programm ihn abbildet, und mit
  der letzten Referenz freigegeben, `pmm_free_frames` am Ende wie zuvor.
- `kernel/virt/tests/ept_test.tmxl` (19): `ept_map_shared`, `ept_unmap`,
  `ept_free`, das die Frames eines Bereichs in Ruhe lässt.
  `kernel/virt/tests/vmvirtq_test.tmxl` (12): `vmvq_chain`.
  `kernel/virt/tests/vmpci_test.tmxl` (2, 13a, 13b, 14): die Belegung mit und
  ohne Platte, der Header des vsock (BAR0 `0xC100`, BAR1 `0xFEB04000`,
  Leitung 13, drei Warteschlangen), der Header des shm-Geräts und die
  Größenmaske seines BAR2. `kernel/virt/tests/vmvirtio_test.tmxl` (12): die
  Konfiguration des vsock und eine Sendebenachrichtigung, die
  `vmvsock_kick` erreicht. `kernel/virt/tests/vmint_test.tmxl` (16): ein dem
  Gast geschuldetes REQUEST steht als MSI-X-Vektor der vsock-Warteschlange
  an. `vmblk_test`, `vmnet_test` und `vmvcon_test` gingen auf `gm_*`
  über; `vmdev_test` (22) liest hinter den sechs Plätzen des Busses
  lauter Einsen.
- `kernel/tests/proc_test.tmxl` (452): die Dienste 52 und 53 auf einem
  Gast auf Platz 2: zu groß, kein Gast, der Gast eines anderen Benutzers,
  kein vsock, alle Verbindungen belegt, ein Puffer außerhalb des
  Programms, die Id des Bereichs. `kernel/tests/shell_test.tmxl` (245):
  die Texte von Usage und Hilfe, `vm: no guest`, die Usage von `vm
  ask`, die Teile `vsock` und `shm` der Liste.
- Die Compiler: `seed/src/lang/guest_tests.rs` und
  `kernel/tamxl/tests/check_test.tmxl` halten die angenommenen und
  abgewiesenen Programme des Space mit denselben Meldungen;
  `selfhost-test` hält die Bytes des Kernels gleich, da sich der
  Codegenerator nicht änderte.
- `scripts/guest-test.ps1` (`tamxos-next`, verschachtelt): baut den
  Helfer mit `tamxd`, lädt die Dateien des Gasts, `ask.tmxl`,
  `par.tmxl`, `sys.tmxl` und `guest.tmxl` hoch; `vm ask` nennt einen
  fehlenden Gast; nach `vm start linux` zeigt die Konsole `tamxd:
  listening on vsock port 5000` und kein gescheitertes `insmod`; `vm ask
  <id> uname` gibt eine Zeile `Linux … x86_64 GNU/Linux` aus, `run echo
  hi` gibt `hi` aus, `date` eine Uhrzeit, ein unbekannter Befehl `error:
  unknown command`; `vm` listet `vsock … rx … tx … shm 4M id`; `mem`
  zählt den Bereich; `ask.tmxl` unter `par spin 16` loggt 100 Antworten
  auf `date` und 100 auf `run echo hi`, den abgebildeten Bereich, gleiche
  Summen, das gesehene Füllen, keine Absage, und endet mit `done 0`;
  nach `vm stop`: keine Gäste, `vm ask` nennt den Gast fehlend, die
  Zeile der geteilten Bereiche wie zuvor, der freie Speicher auf 2 MiB
  genau, keine Zeile `guests:` in `mem`, `promisc off` in `net`.

## Bekannte Grenzen von M61

Eine Verbindung je Anfrage und vier je Gast; Anfragen bis 4 KiB,
Antworten bis zum Puffer des Aufrufers und 64 KiB; 2 s Warten auf die
Verbindung und 2 s auf die Antwort. Keine Verbindung vom Gast zu
TamXOs: Nichts lauscht, also bekommen die REQUESTs des Gasts ein RST.
Die Ereigniswarteschlange nimmt Puffer und sendet nie etwas. Eine
Verbindung, deren RW nie Kredit bekommt, hält ihren Platz bis zum Ende
des Gasts, ohne Zeitgrenze. Ein Programm, das beendet wird, während es
in Dienst 52 wartet, lässt seine Verbindung offen, bis die
Leerlaufgrenze des Daemons von 10 s sie schließt. Die Shell des
Desktops hält den Desktop auf, solange `vm ask` wartet, bis etwa 4 s.
Die Größe des geteilten Bereichs steht beim Start des Gasts fest
(4 MiB). Der Daemon beantwortet eine Verbindung nach der anderen. Die
Zero Page, die GDT, die Kommandozeile und die MP-Tabelle in `vmboot`
werden noch über Wirtszeiger geschrieben (`vmboot_host`): Es sind
Schreibvorgänge des Hypervisors, kein Lesen von Gastdaten. Das
Scheitern von `ept_map_shared` mitten in `vmshm_make` ist auf dem Host
nicht getestet. Die Namen der vsock-Module, das `mmap` von `resource2`
und `SO_RCVTIMEO` auf vsock prüft erst der Lauf auf der Maschine. Die
Regel des Space weist manche korrekten Programme ab: zwei Lesevorgänge
eines Felds in zwei Zweigen, ein dynamischer Index außerhalb eines
`for`, ein Helfer, der denselben Zeiger zweimal nimmt; die Abhilfen
sind eine Kopie, ein Zähler oder ein frisches `trust`.

## Was als Nächstes kommt

M62, Geräte übergeben: die IOMMU aus M57 mit Seitentabellen je Gast und
Interrupt-Remapping eingerichtet, sodass ein echtes Gerät TamXOs für
den Gast verlässt und zurückkommt, wenn der Gast endet – zuerst eine
Netzwerkkarte hinter QEMUs nachgebildeter IOMMU auf `tamxos-next`, dann
auf dem Lenovo.
