*Deutsche Fassung von [docs/kernel/m21-design.md](../../kernel/m21-design.md); das englische Original ist maßgeblich.*

# M21-Entwurf – Netzwerkkarten

M21 gibt TamXOs die Ethernet-Chips heutiger PCs:
- Intels klassische Gigabit-Familie: den 8254x (`e1000`), den 82574L
  (`e1000e`) und die I217, I218 und I219, die auf den Platinen der meisten
  Intel-Desktops sitzen;
- Intels neuere Familie: 82575/82576, I350, I210 und I211 (`igb`) sowie
  die 2,5-GbE-Chips I225 und I226 (`igc`);
- Realteks RTL8111/8168 (Gigabit) und RTL8125 (2,5 GbE).

QEMU emuliert `e1000` (82540EM), `e1000e` (82574L) und `igb` (82576),
also werden diese drei im Container durchgängig getestet. Der I219, die
I225 und I226 sowie die Realtek-Chips laufen hier auf ihren Host-Tests und
treffen in M23 auf echte Hardware. virtio-net bleibt die normale Karte des
Containers. Die Entscheidungen stehen in ADR 0032.

Drei Agenten arbeiteten parallel:
- A: `kernel/net/e1000.tmxl` – 8254x, 82574L und die I217/I218/I219;
- B: `kernel/net/igb.tmxl` – 82575/82576, I350, I210/I211, I225/I226;
- C: `kernel/net/rtl8169.tmxl` – RTL8111/8168 und RTL8125.

Die Leitung machte die Kartentabelle `kernel/net/nic.tmxl`, MSI in
`kernel/pci.tmxl`, die Verdrahtung in `net.tmxl`, `main.tmxl` und der
Shell, den Container (ein einmaliger Kartentausch),
`scripts/nic-test.ps1`, die Doku und den Deploy. Diese Seite ist der
Vertrag, nachgeführt auf das Gebaute.

Gemeinsame Regeln:
- Kein neues Sprachmerkmal, und der Seed bleibt, wie er ist.
- Host-Tests (`proc kmain(u: u64) -> u64 in boot`, 0 heißt bestanden)
  laufen auch im laufenden Kernel, also berühren sie nie einen Port, MMIO
  oder ein echtes Gerät. Jeder Treiber wird gegen ein Modell seines Chips
  im Speicher getestet, hinter Prozedur-Statics für die Registerzugriffe,
  wie es `kernel/ahci.tmxl` und `kernel/tests/ahci_test.tmxl` tun.
- Code-Kommentare: ein sachlicher Satz.
- `kernel/ssh/ssh.tmxl` und `kernel/net/tcp.tmxl` bleiben unverändert.
- `cd seed && cargo test`, jeder Host-Test des Kernels (`tamxlc run` auf
  jedem `kernel/**/tests/*_test.tmxl`) und `cargo run --release -- build
  ../tamxos.toml` laufen durch.

## Treiberschnittstelle (A, B, C)

Jeder Treiber, `<p>` ist `e1000`, `igb` oder `rtl`, bietet:

```
proc <p>_probe() -> bool in boot          -- the first supported card is set up; false when there is none or it fails
proc <p>_send(frame: @u8, len: u64) in any -- one Ethernet frame without FCS, len <= ETH_FRAME_MAX; a full ring drops it
proc <p>_recv(buf: @u8, max: u64) -> u64 in any  -- the next received frame without FCS, 0 when none is pending
proc <p>_link_up() -> bool in any
proc <p>_ack() in any                     -- reads and clears the card's interrupt cause; called from the MSI handler
proc <p>_name() -> str in any             -- the chip, for example "e1000e 82574L" or "rtl8125"
proc <p>_tx_dropped() -> u64 in any
proc <p>_device() -> @PciDevice in any   -- the card probe set up, for MSI
proc <p>_selftest() -> bool in any        -- the card is set up and its MAC is not zero
```

- **Probe.** `pci_count()`/`pci_device(i)` durchlaufen, bis das erste
  Gerät kommt, dessen Hersteller- und Geräte-ID der Treiber kennt (eine
  Tabelle von IDs; die Familie bestimmt die Eigenheiten). Memory Space und
  Bus Mastering im Command-Register einschalten, die Register-BAR mit
  `pci_map_mmio` (ungecacht) abbilden, den Chip zurücksetzen, mit einem
  Zeitlimit auf das Ende des Resets warten, die Ringe einrichten, die
  MAC-Adresse nach `net_mac` (`kernel/net/config.tmxl`) lesen, Empfang und
  Senden einschalten und den Link hochfahren, wo der Chip das braucht.
  Eine Zeile über einen Log-Hook ausgeben: `<p>: <name> <vendor>:<device>
  mac 52:54:00:12:34:56` (Hex in Kleinbuchstaben) oder `<p>: <reason>` bei
  einem Fehler.
- **Ringe.** Statisch, 16-Byte-ausgerichtet (die Chips brauchen für die
  Ringbasis 128 oder 256 Byte: die Statics auf 256 ausrichten), je 32
  Empfangs- und 32 Sendedeskriptoren (die Intel-Chips wollen die
  Ringlänge in Vielfachen von 128 Byte), Puffer zu 2048 Byte.
  Busadressen sind die identisch abgebildeten Adressen der Statics
  (`trust u64 &buf[0]`). Der Empfang kopiert aus dem Ringpuffer und gibt
  den Deskriptor zurück; das Senden kopiert in den Ringpuffer. Keine
  Offloads, kein Prüfsummen-Offload, kein VLAN, keine Jumbo-Frames, CRC
  vom Chip entfernt, Broadcast angenommen, kein Multicast-Filter
  (Multicast also auch annehmen).
- **Warten.** Jedes Warten pollt mit einem Zeitlimit, gemessen mit
  `arch_ticks()`, und endet auch nach 200 Millionen `cpu.pause()` ohne
  Tick, wie in M20.
- **Interrupts.** Der Treiber schaltet nur die Empfangs- und Link-Ursachen
  im Maskenregister des Chips ein. Nach einem erfolgreichen Probe ruft
  die Kartentabelle `pci_msi_enable(<p>_device(), 49)` auf; bis dahin und
  ohne MSI bleibt die INTx-Leitung im APIC-Modus ungeroutet. Die
  Hauptschleife pollt weiter; der Interrupt weckt sie nur aus `hlt`,
  sonst tut es der Timer-Tick. `<p>_ack` liest das Ursachenregister, was
  es bei den Intel-Chips löscht; der Realtek-Status wird durch Schreiben
  einer Eins gelöscht, also schreibt `rtl_ack` die gelesenen Bits zurück.
- **Hooks für die Tests.** Registerzugriff über `static <p>_read32 :
  proc(u64) -> u32` und `<p>_write32 : proc(u64, u32)` (und die 8- und
  16-Bit-Zugriffe, die der Realtek-Chip braucht), die Abbildung über
  `static <p>_map : proc(u64, u64) -> bool = pci_map_uncached`, das
  Protokoll über `static <p>_log : proc(@u8, u64) = serial_line_bytes`,
  die Uhr für die Zeitlimits über `static <p>_clock : proc() -> u64 =
  arch_ticks`.
  Das Modell des Tests beobachtet die Schreibzugriffe auf das
  Tail-Register, verbraucht Sendedeskriptoren, füllt Empfangsdeskriptoren
  mit Frames, die es liefern will, und setzt die Done-Bits.
- **Host-Test** `kernel/tests/<p>_test.tmxl` prüft mindestens: den Probe
  für jede Familie (eine bekannte ID je Familie, eine unbekannte ID
  abgelehnt), den Reset und seine Zeitüberschreitung, die MAC aus den
  Registern (und den Ersatzweg, den jeder Chip hat), die Ringregister
  (Basis, Länge, Head, Tail), einen gesendeten Frame mit Länge und Bytes,
  einen vollen Ring, der einen Frame verwirft, einen empfangenen Frame und
  einen Frame, der länger ist als `max`, den Ringumlauf über mehr als 32
  Frames in jede Richtung, Link oben und unten sowie `<p>_ack`.

### A – e1000.tmxl

- 8254x (QEMUs `e1000` ist der 82540EM, 8086:100E) und seine Verwandten,
  82574L (`e1000e`, 8086:10D3) und die PCH-Chips I217-LM/V, I218-LM/V und
  I219-LM/V (die lange Liste der 8086:15xx-, 0Dxx-, 1Axx- und 55xx-IDs,
  die Linux' `e1000e` kennt; alle nehmen).
- Legacy-Deskriptoren: `RDBAL/RDBAH/RDLEN/RDH/RDT` bei 0x2800,
  `TDBAL/…/TDT` bei 0x3800, `RCTL`, `TCTL`, `TIPG`, `IMS`/`IMC`, `ICR`.
- MAC aus `RAL0/RAH0`, wenn `RAH0.AV` gesetzt ist (QEMU und die
  PCH-Firmware füllen sie), sonst aus dem EEPROM über `EERD` beim
  8254x/82574.
- Die PCH-Chips brauchen: die PHY mit Strom (die Bits in
  `CTRL_EXT`/`FEXTNVM`, die Linux' `e1000e` für einen Kaltstart setzt,
  ULP aus), `CTRL.SLU` und kein Hardware-Semaphor über das hinaus, was
  der Reset braucht. Auf dem einfachen Weg bleiben, den das Datenblatt
  und Linux gehen, und dokumentieren, was für M23 bleibt.

### B – igb.tmxl

- 82575/82576 (QEMUs `igb` ist der 82576, 8086:10C9), I350, I210/I211 und
  die I225/I226 (`igc`, 8086:15F2, 15F3, 125B, 125C, 125D und Verwandte).
- Erweiterte Deskriptoren, Register der Queue 0 bei 0xC000 (Empfang) und
  0xE000 (Senden): `RDBAL0`, `RDLEN0`, `RDH0`, `RDT0`, `RXDCTL0`
  (einschalten, darauf warten), `SRRCTL0` (ein Puffer, erweiterter
  Ein-Puffer-Deskriptortyp) und die Gegenstücke zum Senden mit `TXDCTL0`.
- MAC aus `RAL0/RAH0`, sonst aus dem NVM über `EERD`, wo die Familie es
  hat.
- `CTRL.SLU`, Link aus `STATUS.LU`.

### C – rtl8169.tmxl

- RTL8111/8168 (10EC:8168, 8161, 8169; 8136 ist nicht im Umfang) und
  RTL8125 (10EC:8125, 3000).
- MMIO-BAR (die erste Memory-BAR, oft BAR 2), `IDR0–5` für die MAC (mit
  `Cfg9346` entsperren, um sie zurückzuschreiben, hier nicht nötig), die
  Deskriptorringe bei `TNPDS` und `RDSAR`, `ChipCmd` für Reset und
  Einschalten, `RxConfig`, `TxConfig`, `TxPoll` (0x38 beim 8168, 0x90 beim
  8125), `IntrMask`/`IntrStatus` (16 Bit bei 0x3C/0x3E beim 8168, 32 Bit
  bei 0x38/0x3C beim 8125), `RxMaxSize`, `CPlusCmd`.
- Der Deskriptor: Own-Bit 31, End-of-Ring-Bit 30, First- und
  Last-Segment-Bits 29 und 28, die Länge in den unteren Bits; 16 Byte mit
  der Pufferadresse in der zweiten Hälfte.
- Die Chipversion aus den Bits von `TxConfig` benennt die Variante; den
  gemeinsamen Weg nehmen und die Version protokollieren.

## Leitung: die Kartentabelle und die Verdrahtung

- `kernel/net/nic.tmxl` probiert `virtio_net_init`, `e1000_probe`,
  `igb_probe`, `rtl_probe` in dieser Reihenfolge und nimmt die erste, die
  hochkommt; es setzt `link_send` und seine eigenen Hooks für Empfang,
  Link, Name, verworfene Frames und den Selbsttest. Es protokolliert `net: nic
  <name>` und die MAC.
- `pci_msi_enable(d, vector)` in `kernel/pci.tmxl` (Capability 0x05, 32-
  und 64-Bit-Adresse, INTx aus); das MSI der Karte geht an Vektor 49,
  dessen Handler zählt, das `ack` des Treibers aufruft und das EOI sendet.
  virtio-net behält MSI-X auf Vektor 48.
- `net` in der Shell nennt die Karte in seiner ersten Zeile; die Zähler
  lesen `tx drops` und `irq` der Karte, die gerade läuft. Der Selbsttest
  `virtio-net` wird zu `nic`.
- `docker/run-qemu.sh`: `TAMXOS_NIC` wählt das Kartenmodell
  (`virtio-net-pci` als Vorgabe, `e1000`, `e1000e`, `igb`); eine Datei
  `/data/nic` mit einem dieser Namen tauscht die Karte für einen Start und
  wird bei diesem Start entfernt.
- `scripts/nic-test.ps1` bootet `tamxos-next` einmal mit jeder
  emulierten Intel-Karte und prüft die Bootzeile, den Selbsttest, SSH, die
  `net`-Zeile, ein UDP- und TCP-Echo und eine `scp`-Rundreise von 1 MiB,
  dann bootet es wieder mit virtio-net.

## Was gebaut wurde

- **e1000.tmxl:** 99 Geräte-IDs: der 8254x (82540, 82541, 82544, 82545,
  82546, 82547), der 82574L und 82583V, die I217, I218 und I219 (bis zu
  den 57xx-IDs). Namen wie `e1000 82540EM`, `e1000e 82574L`, `e1000e
  I219-LM/-V`. MAC aus `RAL0/RAH0`, sonst `EERD` im alten oder neuen
  Format, mit zurückgeschriebener Adresse; der zweite Port eines 82546
  kippt das letzte Bit. Bei den PCH-Chips: ULP über die ME verlassen
  (`H2ME`, `FWSM.ULP_CFG_DONE`), sonst ein Power-Cycle der PHY über
  `LANPHYPC` und die gelöschten SMBus-Bits.
- **igb.tmxl:** 54 Geräte-IDs: 82575, 82576, 82580 und DH89xx, I350,
  I354, I210, I211, I225 (mit I220-V), I226 (mit I221-V). Namen `igb
  82576`, `igc I225` und so weiter. igc setzt mit `CTRL.DEV_RST`
  zurück und hat `ICR`/`IMS` bei 0x1500/0x1508 und `EERD` bei 0x12014.
  MAC aus `RAL0/RAH0`, sonst aus dem NVM, den iNVM-Records eines I211 oder
  eines I210 ohne Flash oder dem eigenen NVM-Abschnitt des Ports beim
  82580 und I350.
- **rtl8169.tmxl:** 10EC:8168, 8161, 8162, 8167, 8169, 8129, 2502, 2600
  und die Hersteller-Varianten der 8168-Familie sowie 10EC:8125 und 3000.
  Die Chipversion aus `TxConfig` benennt die Variante (`rtl8168h`,
  `rtl8125b`, …) und wird mit ihrer XID protokolliert. Der Chip behält die
  FCS, also entfernt sie der Treiber; kurze Frames werden auf 60 Byte
  aufgefüllt. MAC aus `IDR0–5`, sonst aus der Sicherung, die der 8168H und
  der 8125 halten. Der RTL8168G des ersten echten PCs empfing nach der
  ersten Runde durch den Ring nichts mehr, ohne einen Überlauf zu melden;
  folgen auf einen Überlauf (`RxDescUnavail` oder `RxFIFOOver`) oder eine
  volle Runde seit dem letzten Start zwei Sekunden ohne Frame, setzt der
  Treiber den Chip zurück und richtet ihn neu ein (`rtl: receive stalled
  after …, chip restarted`). Das war nur das Symptom: Eingerichtet, bevor
  seine Verbindung stand, verlor dieser RTL8168G die Daten der ersten
  Frames und empfing nach einigen Dutzend nichts mehr; erneut
  eingerichtet, sobald die Verbindung steht, empfängt er fehlerfrei.
  Deshalb wartet die Erkennung eines RTL8168G oder neuer bis zu fünf
  Sekunden auf die Verbindung und richtet den Chip dann noch einmal ein
  (`rtl: link up, set up again`, oder `rtl: no link yet, set up once`);
  der Neustart bleibt als Rückfallnetz. Wie bei r8169 geht die
  Initialisierung weiter, wenn die Link-List-FIFO ihre Bereitschaft zu
  spät meldet, was dieser Chip nie rechtzeitig tat (`rtl: init went on
  although …`), und ein Frame, dessen Deskriptor ihn meldet, dessen
  Puffer aber leer blieb, wird protokolliert (`rtl: empty frame in
  descriptor …`). Wie r8169 schaltet er ASPM und die Taktanforderung ab.
  Die Wartezeiten der Treiber decken ihre volle Dauer ab: einen Takt
  mehr als die aufgerundete Zahl, weil der erste Takt sofort kommen kann.
- **nic.tmxl:** die Reihenfolge virtio-net, e1000, igb, Realtek; die Zeile
  `net: nic <name> mac <mac> msi|polled`; Vektor 49 für MSI.
- **pci.tmxl:** `pci_msi_enable` mit einer Nachricht, 32- oder
  64-Bit-Adresse, die Maske je Vektor gelöscht, INTx aus.

## Für echte Hardware übrig (M23)

- **I217/I218/I219:** keine MDIC-Zugriffe und kein PHY-Reset, also weder
  der PHY-seitige ULP-Ausstieg noch die Workarounds nach dem Reset
  (OEM-Bits, K1, LCD-Konfiguration aus dem NVM); kein `SWFLAG`; kein
  Leeren des Deskriptorrings vor dem Reset für den Fall, dass das PXE der
  Firmware die Ringe laufen ließ; keine der SPT-Workarounds für Senden
  und `FEXTNVM`; die MAC nur aus `RAL0/RAH0`. Keine Flusskontrolle bei
  einem e1000-Chip, und die Errata-Bits des 82574L sind nicht gesetzt.
- **82576 bis I226:** keine PHY-Behandlung außer dem Neustart der
  Autonegotiation (kein Einschalten, kein PHY-Reset des igc und
  `SW_FW_SYNC`), keine
  NVM-Semaphore, kein IVAR oder GPIE, kein PCIe-Master-Disable vor dem
  Reset, keine EEE- oder LTR-Einstellungen beim I225.
- **Realtek:** keine der PHY-, ephy- und MAC-OCP-Tabellen je Version und
  keine PHY-Firmware für den 8125; ASPM und CLKREQ bleiben, wie sie sind;
  keine FIFO- und Pause-Einstellungen beim 8168G und später; kein
  DASH-Stopp beim 8168EP; alte PCI-8169-Chips brauchen
  `Config2.MSIEnable`, das nicht gesetzt ist. Der Link ist, was die
  Firmware hinterlassen hat.
- Die Adresse ist weiterhin die feste des User-Netzes von QEMU.

## Ergebnisse

Auf `tamxos-next` (q35, OVMF) bootete `nic-test` TamXOs je einmal mit
QEMUs `e1000`, `e1000e` und `igb`. Jeder Boot bestand den Selbsttest;
SSH, das TCP- und UDP-Echo und ein `scp`-Hin-und-Zurück von 1 MiB
liefen; der 82574L und der 82576 meldeten sich über MSI, der 82540EM lief
mit Polling. Beim ersten igb-Boot blieb der Link unten: QEMUs 82576
wartet wie der echte Chip nach einem Reset darauf, dass der Treiber die
Autonegotiation über MDIC neu startet, was `igb_link_setup` jetzt tut.

## Hinweise aus späteren Runden

- Seit M53c zählt der Handler von Vektor 49 nur, setzt `net_kick` und
  ruft `net_irq`, das die Pumpe weckt; die Pumpe liest die Ursachen der
  Karte über `nic_ack` (siehe den M53c-Entwurf).
- 0.33.2 und 0.33.3 nahmen den 82579LM und den 82579V in die
  e1000-Tabelle auf. Der Treiber ändert in TCTL nur seine eigenen Felder
  (`E1000_TCTL_FIELDS`, Kollisionsschwelle und -abstand) und lässt die
  Bits stehen, die der Reset dort setzt, wie Linux: Ohne sie holt ein
  PCH-Chip nichts zum Senden ab. `net` zeigt die eigenen Zähler der
  Karte über `e1000_diag`; `done 0` mit `tdh 0` heißt, dass die Karte
  nichts zum Senden abholt.
- Live getestet: QEMUs drei Intel-Modelle, der RTL8168G des ersten
  Lenovo, der 82579LM des Mini-PCs (seit 0.33.3) und der I217-LM eines
  dritten Lenovo; die übrigen Chips warten auf andere PCs.
