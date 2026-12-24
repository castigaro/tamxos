*Deutsche Fassung von [docs/kernel/m22-design.md](../../kernel/m22-design.md); das englische Original ist maßgeblich.*

# M22-Entwurf – USB-Tastatur und -Maus

M22 gibt TamXOs den Eingabeweg eines heutigen PCs: einen xHCI-Hostcontroller,
Hubs sowie HID-Tastaturen, -Mäuse und -Tablets. Ein PC ohne PS/2-Anschluss
kann sich dann auf dem eigenen Bildschirm anmelden und den Desktop mit
eigener Tastatur und Maus benutzen. QEMU emuliert all das (`qemu-xhci`,
`usb-kbd`, `usb-mouse`, `usb-tablet`, `usb-hub`), also wird der ganze Weg im
Container durchgängig getestet. Die Entscheidungen stehen in ADR 0033.

Drei Agenten arbeiteten parallel:
- A: `kernel/usb/xhci.tmxl` – der Hostcontroller;
- B: `kernel/usb/usb.tmxl` – Enumeration, Hubs und die Gerätetabelle;
- C: `kernel/usb/hid.tmxl` – HID-Reports, umgesetzt in Tastenbytes und
  Zeigerbewegungen.

Die Leitung machte die Verdrahtung (`kernel/input.tmxl`, die Konsole, die
Entsperrabfrage, `main.tmxl`, den Shell-Befehl `usb`), den Container (ein
einmaliger USB-Satz), `scripts/usb-test.ps1`, die Doku und den Deploy. Diese
Seite ist der Vertrag, nachgeführt auf das Gebaute.

Gemeinsame Regeln:
- Kein neues Sprachmerkmal, und der Seed bleibt, wie er ist.
- Host-Tests (`proc kmain(u: u64) -> u64 in boot`, 0 heißt bestanden)
  laufen auch im laufenden Kernel, also berühren sie nie einen Port, MMIO
  oder ein echtes Gerät. Jeder Teil wird gegen ein Modell oder Platzhalter
  im Speicher getestet, hinter Prozedur-Statics, wie es `kernel/ahci.tmxl`
  und `kernel/net/e1000.tmxl` tun.
- Code-Kommentare: ein sachlicher Satz.
- `kernel/ssh/ssh.tmxl` und `kernel/net/tcp.tmxl` bleiben unverändert.
- `cd seed && cargo test`, jeder Host-Test des Kernels (`tamxlc run` auf
  jedem `kernel/**/tests/*_test.tmxl`) und `cargo run --release -- build
  ../tamxos.toml` laufen durch.
- Alles wird aus der Hauptschleife gepollt. Das MSI eines Controllers auf
  Vektor 50 weckt die CPU nur aus `hlt`, wie bei den Netzwerkkarten.
- Speicher für den Controller (Kontexte, Ringe, Scratchpad-Seiten) kommt aus
  von Hand ausgerichteten Statics oder beim Boot aus
  `pmm_alloc_contiguous`, immer unterhalb von 4 GiB, damit auch ein
  Controller ohne 64-Bit-Adressierung funktioniert. Der Speicher des Kernels
  ist identisch abgebildet, also ist die Adresse eines Statics seine
  physische Adresse.

## Zahlen

- Bis zu 4 Controller, 16 Gerätesteckplätze (Slots) je Controller, 32 Geräte
  in der Tabelle von `usb.tmxl`, Hubs bis zu 5 Ebenen tief (der
  xHCI-Route-String).
- Die Geschwindigkeiten sind die Standard-Protokoll-Speed-IDs von xHCI: 1
  Full, 2 Low, 3 High, 4 Super, 5 Super+.

## A – xhci.tmxl

```
proc xhci_init() -> u64 in boot                 -- sets up every xHCI (class 0x0C, 0x03, 0x30) up to 4; returns how many run
proc xhci_count() -> u64 in any
proc xhci_ports(c: u64) -> u64 in any           -- root ports of controller c, numbered 1 .. n
proc xhci_port_connected(c: u64, port: u64) -> bool in any
proc xhci_port_reset(c: u64, port: u64) -> u64 in any   -- resets a USB2 port (a USB3 port only waits for enabled); the speed, 0 on failure
proc xhci_port_changes(c: u64) -> u64 in any     -- bit (port - 1) for every root port of controller c (ports up to 64) whose connection changed since the last call
proc xhci_slot_enable(c: u64) -> u64 in any     -- Enable Slot; the slot ID, 0 on failure
proc xhci_slot_disable(c: u64, slot: u64) in any
proc xhci_address(c: u64, slot: u64, speed: u64, route: u32, root_port: u64, tt_slot: u64, tt_port: u64, bsr: bool) -> bool in any   -- with bsr only the Default state (M125)
proc xhci_set_mps0(c: u64, slot: u64, mps: u64) -> bool in any   -- Evaluate Context with endpoint 0's packet size
proc xhci_set_hub(c: u64, slot: u64, ports: u64, mtt: bool, ttt: u64) -> bool in any
proc xhci_control(c: u64, slot: u64, request_type: u8, request: u8, value: u16, index: u16, buf: @u8, len: u64) -> i64 in any
proc xhci_open_interrupt(c: u64, slot: u64, address: u8, mps: u64, interval: u8, speed: u64) -> u64 in any  -- Configure Endpoint; the DCI, 0 on failure
proc xhci_submit(c: u64, slot: u64, dci: u64, buf: @u8, len: u64) -> bool in any   -- queues one Normal TRB with interrupt on completion
proc xhci_poll() in any                          -- drains every event ring
proc xhci_name(c: u64) -> str in any             -- "xhci"
proc xhci_ids(c: u64) -> u64 in any              -- PCI vendor ID << 16 | device ID, 0 for no such controller
proc xhci_selftest() -> bool in any             -- true without a controller; a halted or failed one is logged with its status
static xhci_done : proc(u64, u64, u64, u64, bool) = …   -- (c, slot, dci, bytes, ok) for each finished transfer outside endpoint 0
static xhci_read32 / xhci_write32 / xhci_map / xhci_clock / xhci_log / xhci_alloc / xhci_msi
```

- **Init.** Memory Space und Bus Mastering einschalten, BAR0 ungecacht
  abbilden. Den Controller dem BIOS über die USB-Legacy-Support-Capability
  abnehmen (Extended Capability ID 1: das Bit „OS-owned“ setzen, bis zu
  einer Sekunde warten, bis das Bit „BIOS-owned“ gelöscht ist, dann die
  SMI-Freigaben löschen). Ihn anhalten (RS=0, auf HCH warten), zurücksetzen
  (HCRST, warten, bis HCRST und CNR gelöscht sind). CAPLENGTH,
  HCSPARAMS1/2, HCCPARAMS1 (CSZ: 64-Byte-Kontexte), DBOFF und RTSOFF lesen.
  MaxSlotsEn = min(16, MaxSlots); DCBAA mit dem Scratchpad-Array im Eintrag
  0, wenn HCSPARAMS2 Scratchpad-Seiten verlangt; ein Command-Ring und ein
  Event-Ring-Segment (ERST mit einem Eintrag) auf Interrupter 0, IMAN.IE und
  USBCMD.INTE gesetzt; Run. Eine Zeile je Controller ausgeben:
  `usb: xhci 1b36:000d ports 8 slots 16 msi|polled`.
- **Ringe.** 64 TRBs je Ring mit einem Link-TRB am Ende, der das Cycle-Bit
  kippt. Befehle und ihre Abschlussereignisse werden über die Adresse des
  TRBs zugeordnet. Jedes Warten hat ein Zeitlimit aus dem Clock-Hook
  (Befehle 1 s, Control-Transfers 1 s, ein Port-Reset 0,5 s) und eine
  Spin-Grenze, damit ein toter Controller den Boot nie aufhält.
- **Address Device.** Input-Kontext mit A0 und A1; Slot-Kontext mit
  Route-String, Geschwindigkeit, Context Entries 1, Root-Hub-Portnummer und
  bei einem Low- oder Full-Speed-Gerät hinter einem High-Speed-Hub dessen
  TT-Hub-Slot und -Port; Endpoint 0 als Control mit CErr 3, die Paketgröße
  nach Geschwindigkeit (8 für Low und Full, 64 für High, 512 für Super) und
  DCS 1.
- **Control.** Setup-TRB (IDT, TRT nach Richtung), ein Data-TRB bei len >
  0, ein Status-TRB in der Gegenrichtung mit IOC, Doorbell-Ziel 1. Liefert
  die bewegten Bytes (Länge minus den Rest eines Short-Packet-Ereignisses)
  oder -1 bei einem Fehler, einem Stall oder der Zeitüberschreitung. Ein
  blockierter Endpoint 0 wird mit Reset Endpoint und Set TR Dequeue Pointer
  zurückgeholt.
- **Interrupt-Endpoints.** DCI = Endpoint-Nummer × 2 + 1 für IN. Intervall:
  bei Low und Full Speed wird `bInterval` in Frames zum Exponenten in
  Einheiten von 125 µs (log2(bInterval × 8), auf 3..10 begrenzt); bei High
  und Super Speed `bInterval - 1`, auf 0..15 begrenzt. CErr 3, durchschnittliche
  TRB-Länge und Max ESIT Payload die Paketgröße.
- **Ereignisse.** Transfer-Ereignisse außerhalb von Endpoint 0 rufen
  `xhci_done` auf; Port-Status-Change-Ereignisse setzen das Bit für
  `xhci_port_changes` und löschen die Change-Bits des Ports (ein Schreiben
  von PORTSC behält PP und schreibt nie eine 1 nach PED); jedes behandelte
  Ereignis bewegt ERDP mit gelöschtem EHB.
- **Test** `kernel/tests/xhci_test.tmxl`: ein Modell des Controllers im
  Speicher, das die Registerzugriffe beantwortet, den Command-Ring liest und
  Abschlussereignisse einstellt, Control-Transfers aus einem vorbereiteten
  Gerätedeskriptor beantwortet und einen Interrupt-TRB mit einem Report
  abschließt. Es deckt die BIOS-Übergabe, den Reset und seine
  Zeitüberschreitung, den Command-Ring beim Umlauf über seinen Link-TRB,
  einen Stall, einen Port-Reset je Geschwindigkeit und ein Port-Change-Bit
  ab.

## B – usb.tmxl

```
proc usb_init() -> u64 in boot          -- xhci_init, then enumerates every connected root port; returns devices found
proc usb_poll() in any                  -- xhci_poll, hot plug on root ports and hubs, resubmits finished reports
proc usb_count() -> u64 in any
proc usb_line(i: u64, out: @u8, max: u64) -> u64 in any   -- one line of the shell command usb for device i
proc usb_has_keyboard() -> bool in any
proc usb_selftest() -> bool in any      -- every entry has a slot on a running controller, children sit one tier below a hub
proc usb_kind(i: u64) -> u64 in any     -- USB_KIND_NONE 0 (a free entry), KEYBOARD 1, MOUSE 2, TABLET 3, HUB 4, OTHER 5
proc usb_report_descriptor(i: u64, len: @u64) -> @u8 in any   -- a tablet's report descriptor as read at enumeration (up to 512 bytes)
static usb_report : proc(u64, @u8, u64) = …   -- (device index, report, bytes) for every HID report of a keyboard, mouse or tablet
static usb_attached : proc(u64) = …           -- device index of a keyboard, mouse or tablet that was just set up
static usb_removed : proc(u64) = …            -- device index of one that is about to be dropped
```

Geräteindizes bleiben stabil, solange ein Gerät angesteckt ist, und werden
nach seiner Entfernung wiederverwendet.

- **Enumeration** eines Geräts an (Controller, Route, Root-Port,
  Geschwindigkeit, Eltern-Hub-Gerät, Eltern-Port): Enable Slot, Address
  Device, die ersten 8 Byte des Gerätedeskriptors lesen, Evaluate Context,
  wenn `bMaxPacketSize0` abweicht (bei Super Speed ist es 2^n), dann der
  volle Gerätedeskriptor und der Konfigurationsdeskriptor (9 Byte, dann
  `wTotalLength` bis 512). Die Interfaces durchlaufen: Klasse 3 (HID) mit
  Boot-Subklasse 1 und Protokoll 1 (Tastatur) oder 2 (Maus) oder ein
  HID-Interface ohne Boot-Protokoll (ein Tablet, dessen Report-Deskriptor
  mit GET_DESCRIPTOR 0x22 auf dem Interface gelesen wird); Klasse 9 ist ein
  Hub. SET_CONFIGURATION, dann bei einer Boot-Tastatur oder -Maus
  SET_PROTOCOL 0 (Boot) und SET_IDLE 0, den Interrupt-IN-Endpoint öffnen und
  seinen ersten Report abschicken. Andere Geräte werden aufgelistet, aber
  nicht bedient.
- **Hubs** (USB 2 und USB 3): `xhci_set_hub`, GET_DESCRIPTOR der Hub-Klasse
  (0x29, oder 0x2A für einen SuperSpeed-Hub nach SET_HUB_DEPTH), PORT_POWER
  auf jedem Port, die Einschaltzeit abwarten, dann je angeschlossenem Port
  PORT_RESET, auf C_PORT_RESET warten, die Change-Bits löschen, die
  Geschwindigkeit aus dem Portstatus lesen und das Gerät mit dem um den Port
  erweiterten Route-String enumerieren (4 Bit je Ebene). Der
  Interrupt-Endpoint des Hubs meldet geänderte Ports; eine Änderung wird in
  `usb_poll` behandelt. Ein Low- oder Full-Speed-Gerät hinter einem
  High-Speed-Hub bekommt dessen Slot und Port als sein TT.
- **Hot-Plug.** Ein Root-Port oder Hub-Port, dessen Verbindung sich
  geändert hat, wird bei Anschluss zurückgesetzt und erneut enumeriert; ein
  entferntes Gerät und alles dahinter wird fallengelassen (Disable Slot) und
  protokolliert. Seit 0.70.2 wird ein Root-Port, dessen Gerät die
  Einrichtung nicht bestand, nach 0,5, 1 und 2 s erneut versucht, seit
  0.70.3 auch ein Hub-Port
  (`usb_retry_note`, `usb_retry_poll`; `usb: trying again on …`, `usb: gave
  up on the device on …`), da eine Maus am Lenovo direkt nach dem
  Einschalten nicht antwortete und bis zum Neueinstecken tot blieb.
- Logzeilen: `usb: keyboard 0627:0001 on xhci0 port 1`,
  `usb: mouse … on xhci0 port 2.3`, `usb: tablet …`, `usb: hub … ports 8`,
  `usb: device … class 08, not used`, `usb: removed … from port …`.
- **Test** `kernel/tests/usb_test.tmxl`: die xhci-Prozeduren ersetzt durch
  einen Scheinbus aus Geräten (Deskriptoren im Speicher): eine Tastatur und
  ein Tablet an Root-Ports, ein High-Speed-Hub mit einer Low-Speed-Maus
  dahinter (TT), ein Massenspeichergerät, das aufgelistet, aber nicht
  benutzt wird, ein Gerät, das blockiert, das Entfernen des Hubs samt Maus,
  ein später angestecktes Gerät.

## C – hid.tmxl

```
proc hid_reset() in any
proc hid_keyboard_report(dev: u64, report: @u8, len: u64) in any   -- a boot keyboard report; the changes become scan code set 1 bytes
proc hid_key_byte(out: @u8) -> bool in any                          -- the next byte of that ring
proc hid_tick(now: u64) in any                                      -- key repeat: after 500 ms held, every 33 ms
proc hid_mouse_report(report: @u8, len: u64, out: @HidPointer) -> bool in any   -- a boot mouse report: dx, dy, buttons
proc hid_parse_pointer(desc: @u8, len: u64, out: @HidLayout) -> bool in any    -- a report descriptor with absolute X and Y
proc hid_pointer_report(layout: @HidLayout, report: @u8, len: u64, out: @HidPointer) -> bool in any
```

- **Tastatur.** Der Boot-Report besteht aus einem Modifier-Byte, einem
  reservierten Byte und sechs Tasten-Usages. Verglichen mit dem vorigen
  Report derselben Tastatur ergibt jede losgelassene Taste ihren Break-Code
  und jede neue Taste ihren Make-Code im Scan-Code-Set 1, wie der i8042 ihn
  nach seiner Übersetzung liefert, sodass `keymap.tmxl` beide Tastaturen
  unverändert dekodiert: `E0`-präfigierte Codes für rechtes Strg und Alt, die
  Pfeile, Einfg, Entf, Pos1, Ende, Bild auf/ab, Enter und Schrägstrich des
  Ziffernblocks; Modifier (Usages E0–E7) als linkes/rechtes Shift, Strg, Alt
  und GUI. Ein Report mit Rollover-Fehlern (Usage 1 in jedem Platz) wird
  ignoriert. Die zuletzt gehaltene Taste wiederholt ihren Make-Code nach
  500 ms, dann alle 33 ms, wie es eine PS/2-Tastatur in Hardware tut. Bis zu
  4 Tastaturen halten getrennte vorige Reports.
- **Maus.** Boot-Report: Tasten, dx, dy als vorzeichenbehaftete Bytes (ein
  Radbyte wird ignoriert).
- **Tablet.** Ein kleiner Parser für Report-Deskriptoren: globale Items
  (Usage Page, Logical Minimum/Maximum, Report Size, Report Count,
  Report ID), lokale Items (Usage, Usage Minimum/Maximum), Hauptitem Input.
  Er findet die Bitversätze und Größen der Tasten (Usage Page 9), von X
  (0x30) und Y (0x31) auf der Generic-Desktop-Page mit dem Absolut-Flag, das
  Logical Maximum jedes Felds und gegebenenfalls die Report ID. Der
  Zeigerreport wird dann von der Leitung auf den Bildschirm skaliert.
- **Test** `kernel/tests/hid_test.tmxl`: Reports zu Set-1-Bytes (einfache
  Buchstaben, Shift, rechtes Alt, Pfeile, Loslass-Reihenfolge, Rollover),
  Zeitverhalten der Tastenwiederholung, der Mausreport, der
  Report-Deskriptor von QEMUs `usb-tablet`, ein Deskriptor mit Report ID und
  fehlerhafte Deskriptoren.

## Leitung: die Verdrahtung

- `kernel/input.tmxl` führt die Quellen zusammen: Tastenbytes aus dem
  PS/2-Ring und danach dem USB-Ring durch einen `keymap.tmxl`-Dekoder,
  Mausbewegungen von PS/2- und USB-Mäusen, absolute Positionen von Tablets,
  auf den Bildschirm skaliert.
- `console.tmxl` läuft, wenn ein PS/2-Controller oder eine USB-Tastatur da
  ist; die Entsperrabfrage nimmt auch USB-Tastaturen und pollt USB, während
  sie wartet. `main.tmxl` führt `usb_init` nach `ps2_init` (seit M85c `arch_input_init`) und vor der
  Platte aus.
- Der Shell-Befehl `usb` (jeder Benutzer) listet die Controller und Geräte.
- Container: `TAMXOS_USB=1` fügt `qemu-xhci` mit `usb-kbd`, `usb-tablet`
  und einem `usb-hub` mit einer `usb-mouse` dahinter hinzu und schaltet den
  i8042 ab (`-machine q35,i8042=off`), wie bei einem PC ohne PS/2-Anschlüsse;
  eine Datei `/data/usb` tut dasselbe für einen Start.
  `scripts/usb-test.ps1` bootet so, prüft die Bootzeilen und `usb`, meldet
  sich über QMP mit der USB-Tastatur auf der lokalen Konsole an, zieht das
  Fenster mit dem Tablet und mit der Maus, steckt zur Laufzeit eine zweite
  Tastatur an (`device_add`) und zieht sie wieder ab, dann bootet es normal.

## Was gebaut wurde

- `xhci.tmxl`: etwa 1150 Zeilen; 390 KiB Statics (vier DMA-Bereiche zu je
  92 KiB für DCBAA, Kontexte, den Command-Ring, ein 64-TRB-Event-Ring-Segment
  und die Transfer-Ringe), Scratchpad-Seiten aus `pmm_alloc_contiguous`.
  Jeder Slot hat Endpoint 0 und bis zu zwei Interrupt-Endpoints;
  Control-Transfers und Reports laufen über Bounce-Puffer. Ein Befehl mit
  Zeitüberschreitung nimmt seinen Controller vom Netz
  (`usb: xhci vvvv:dddd command timed out`). Interrupts: MSI, sonst
  MSI-X-Eintrag 0, da QEMUs `qemu-xhci` nur MSI-X hat.
- `usb.tmxl`: etwa 900 Zeilen, 26 KiB Statics. `usb_done` reicht einen
  Report innerhalb der Ereignisverteilung an `usb_report` weiter und schickt
  am Ende von `usb_poll` neu ab; ein fehlgeschlagener Transfer wird dreimal
  wiederholt, dann wird das Gerät als `stopped` protokolliert. Pro Gerät
  wird nur ein Interface bedient (Tastatur vor Maus vor Tablet vor Hub),
  immer in der ersten Konfiguration; ein Hub bleibt Single-TT.
- `hid.tmxl`: etwa 580 Zeilen. Tastenwiederholung nach 50 Ticks, dann alle 3
  (30 ms). Rollover-Reports (Usages 1 bis 3) werden ignoriert; Pause liefert
  seine sechs Byte lange Folge einmal; `hid_forget` lässt die Tasten einer
  abgezogenen Tastatur los.
- `input.tmxl`: die Zusammenführungsschicht. Tablets werden mit
  `(v × (size − 1) + max / 2) / max` auf den Framebuffer skaliert, dessen
  Größe die der Firmware ist (1280×800 unter OVMF).
- `run-qemu.sh`: QEMU nummeriert die USB-2-Ports von `qemu-xhci` hinter
  seinen vier USB-3-Ports, also sind seine Ports 1 bis 4 die xHCI-Ports 5
  bis 8, und die Maus hinter dem Hub sitzt auf `7.1`.
- `usb-test.ps1` sendet seine Eingabeereignisse ohne `device`: Eines zu
  nennen bricht QEMU 10 mit diesem Display-Aufbau ab
  (`qemu-fixed-text-console` hat keine Eigenschaft `device`). Bei
  abgeschaltetem i8042 leitet QEMU Tasten an die USB-Tastatur, absolute
  Bewegungen an das Tablet und relative Bewegungen an die Maus.
- Das `help` der Shell hat eine Zeile mehr (`usb`), also zählt Kurslektion
  12 und ihre Episode 52.

## Für echte Hardware übrig (M23)

- Kein Warm-Reset eines USB-3-Ports, der nicht aktiviert hochkommt.
- Max Burst und Multiplier von SuperSpeed-Interrupt-Endpoints bleiben 0.
- Ein Event-Ring-Segment mit 64 TRBs; ein längerer Schwall nicht
  abgeholter Ereignisse würde es überlaufen lassen. Das geschah mit
  1.17.2 auf dem Pi, wo die 1000 Events je Sekunde einer Soundkarte auf
  eine Hauptschleife trafen, die 170 ms wartete, und die Abschlüsse von
  Tastatur und Maus verloren gingen; seit 1.17.3 hat das Segment 256 TRBs
  in einer eigenen Seite, und eine Soundkarte meldet sich bei jedem
  achten TD ([m95-design.md](m95-design.md)).
- Nur 4-KiB-Controllerseiten; keine Rückgabe an das BIOS.
- Ein Kind eines USB-3-Hubs gilt als Super Speed, Super+ hinter einem Hub
  wird nicht erkannt, Hub-Ports über 15 werden ignoriert.
- Die Tastatur eines kombinierten Tastatur-Touchpad-Empfängers
  funktioniert, sein Zeiger nicht; jedes HID-Interface ohne Boot-Protokoll
  wird als Tablet versucht.
- Tastatur-LEDs bleiben aus; ein Mausrad wird ignoriert.
- Multi-TT-Hubs laufen als Single-TT.

## Ergebnisse

- Host-Tests: `xhci_test`, `usb_test` und `hid_test` bestehen, ebenso jeder
  andere Kernel-Test, `cargo test` und der Build.
- `tamxos-next`: `usb-test.ps1` besteht – die Bootzeilen, `usb`, die
  Anmeldung mit der USB-Tastatur, ein damit getippter Befehl, das mit dem
  Tablet und mit der Maus hinter dem Hub gezogene Fenster, eine zur Laufzeit
  angesteckte und wieder abgezogene zweite Tastatur, Abmelden und der normale
  Boot ohne den USB-Satz.

## Hinweise aus späteren Runden

- 0.33.1: Intels Chipsätze der Serien 7 bis 9 (Panther, Lynx und
  Wildcat Point) starten mit ihren USB-Ports an EHCI, das TamXOs nicht
  treibt. `xhci_init` übergibt zuerst jeden Port, den der Chipsatz
  erlaubt, an xHCI, wie Linux (`xhci_intel_switchable`,
  `xhci_intel_switch`, die PCI-Register 0xD0 bis 0xDC: USB-2-Route und
  -Maske, USB-3-Freigabe und -Maske), und protokolliert UHCI-, OHCI- und
  EHCI-Controller, für die es keinen Treiber gibt (`xhci_note_old`),
  sowie einen fehlenden xHCI.
- 0.33.1: Ohne Root-Disk ließe sich kein Passwort behalten, daher öffnet
  `kernel_no_disk_console` in `kernel/main.tmxl` die Sitzung der Konsole
  ohne eines und setzt `shell_no_disk`, und jede Shell sagt, warum; der
  Shell-Befehl `bootlog` gibt das Startprotokoll aus dem Speicher aus.
- M125: Am Intel-xHCI des Lenovo blieb das Einrichten von USB-Geräten
  oft an der Adresse stehen (`usb: xhci0 port N stopped at the
  address`), bei Full-Speed-Geräten am Root-Port wie hinter einem Hub:
  ein Bluetooth-Stick kam im dritten Anlauf, ein anderer Stick nie, eine
  Maus hinter einem Hub erst nach dem Umstecken. Die Ursache lag in der
  Reihenfolge des Einrichtens, nicht in den Kontexten, die der
  xHCI-Spezifikation entsprechen (4.3, 6.2.2, 6.2.3): Ein eingestecktes
  Gerät und eines hinter einem Hub, dessen Ports gerade Strom bekamen,
  wurde zurückgesetzt, sobald seine Verbindung erschien, während USB 2.0
  zuerst eine Verbindung verlangt, die 100 ms gehalten hat (das Entprellen
  aus 7.1.7.3 und 9.1.2); ein Gerät, das noch hochfuhr oder in der Buchse
  prellte, verpasste den Reset oder das SET_ADDRESS, das als Erstes kam,
  und die nächste Verbindungsänderung des Prellens setzte es sofort
  wieder zurück: Das Log zeigte die Fehler in Schüben, einen je
  Verbindungsänderung beim Einstecken eines Sticks, ohne einen
  zeitgesteuerten Neuversuch dazwischen. Zwei weitere Schritte blieben hinter USB 2.0 zurück: Die
  erste Anfrage folgte SET_ADDRESS ohne seine 2 ms Erholung (9.2.6.3),
  und ein Hub-Port, dessen Gerät scheiterte, blieb freigegeben, sodass das
  Gerät neben dem nächsten Gerät des Hubs noch an Adresse 0 antworten
  konnte (9.1.2: immer nur ein Gerät an der Standardadresse). Seitdem:
  - werden eine Verbindungsänderung eines Root-Ports (`usb_root_change`)
    oder Hub-Ports (`usb_hub_change`) und die Ports eines Hubs, der gerade
    Strom gab (alle zugleich in `usb_setup_hub`), erst zurückgesetzt,
    wenn ihre Verbindungen 100 ms gehalten haben, alle 20 ms abgefragt,
    höchstens 1,5 s lang, die Event-Ringe währenddessen geleert
    (`usb_debounce`, `usb_links`); die Root-Ports beim Start haben das
    aus `xhci_settle`;
  - wird ein Low-, Full- oder High-Speed-Gerät eingerichtet, wie Windows
    und Linux es tun: Address Device mit BSR (der Slot im Zustand
    Default, kein SET_ADDRESS), die ersten 8 Byte des Gerätedeskriptors
    von Adresse 0, Address Device ohne BSR, Evaluate Context, wenn
    `bMaxPacketSize0` abweicht, der ganze Deskriptor (xHCI 4.6.5 für BSR,
    USB 2.0 5.5.3 für die 8 Byte); ein SuperSpeed-Gerät und die letzten
    beiden Versuche eines Ports adressieren sofort (`usb_old_way`), wie
    Linux beide Reihenfolgen versucht;
  - wartet `xhci_address` nach SET_ADDRESS 10 ms (`XHCI_ADDRESS_MS`),
    und die Erholung nach einem Reset dauert an Root-Ports
    (`XHCI_RECOVERY_MS`) und Hub-Ports (`USB_RECOVERY_TICKS`) 50 ms, die
    2 und 10 ms aus USB 2.0 9.2.6.3 und 9.2.6.2 mit dem Spielraum, den
    Linux gibt;
  - wird ein Hub-Port, dessen Gerät scheiterte, bis zu seinem nächsten
    Reset abgeschaltet (CLEAR_FEATURE PORT_ENABLE, USB 2.0 11.24.2.2);
  - protokolliert ein gescheitertes Address Device seinen Abschlusscode
    (`usb: xhci0 slot 3 address failed with code 4`, 4 ist ein
    USB-Transaktionsfehler, `default address` für eines mit BSR), und die
    Schritte, an denen ein Einrichten stehen bleibt, heißen the default
    address, the first device descriptor, the address, the packet size,
    the device descriptor, the configuration und set configuration.

  `xhci_test` prüft das BSR-Flag, die Zustände Default und Addressed, die
  ersten 8 Byte im Zustand Default, die Wartezeiten nach einem Port-Reset
  und nach SET_ADDRESS, den Context State Error eines zweiten BSR und
  einen protokollierten Abschlusscode; `usb_test` die Reihenfolge der
  Schritte für jede Geschwindigkeit und für die letzten Versuche, das
  Entprellen eines prellenden Root-Ports, Hub-Ports und eines Hubs, der
  gerade Strom gab, die Erholung vor der ersten Anfrage hinter einem Hub
  und den abgeschalteten Port eines gescheiterten Geräts. Linux'
  `drivers/usb/core/hub.c` (das Entprellen von 100 ms in Schritten von
  25 ms, das neue und das alte Schema von `hub_port_init`, 10 + 40 ms
  nach einem Reset, 10 ms nach SET_ADDRESS) wurde zum Lernen gelesen,
  nicht kopiert (ADR 0119). Am Lenovo richtete ein Start mit der
  Änderung den Bluetooth-Stick und den Kartenleser beim ersten Mal ein,
  am Pi 400 beide Hubs, die Maus dahinter, beide Tastaturen und die
  Soundkarte.
- M125: Das Interface eines Bluetooth-Adapters der Klasse e0,
  Unterklasse 01, Protokoll 01 ist die Art `bluetooth` (`usb: bluetooth
  0a12:0001 on xhci0 port 3`), getrieben vom Klassentreiber
  `kernel/usb/bthci.tmxl` ([m125-design.md](m125-design.md#bluetooth-über-usb),
  ADR 0163); sein Interrupt-Endpunkt ist die Funktion des Interfaces,
  mit 64 Bytes gestellt, und er ruht nach Fehlern wie eine Tastatur. Die
  Gerätetabelle behält das bcdDevice jedes Geräts. `xhci_submit_bulk`
  stellt einen Bulk-Transfer direkt aus dem Puffer des Aufrufers ein und
  meldet sein Ende über `xhci_done`, wie `xhci_submit` es für
  Interrupt-Endpunkte tut, also kann ein Bulk-Endpunkt auf Daten warten,
  ohne die Hauptschleife festzuhalten; `xhci_bulk` lehnt einen Endpunkt
  mit einem solchen offenen Transfer ab.
