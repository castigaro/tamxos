*Deutsche Fassung von [docs/kernel/m23-design.md](../../kernel/m23-design.md); das englische Original ist maßgeblich.*

# M23-Entwurf – der Live-Stick

M23 bringt TamXOs auf einen echten PC, ohne dessen Platten anzufassen: Das
ganze System startet von einem USB-Stick und hält dort seine Dateien und
sein Boot-Protokoll. Die Installation neben Linux oder Windows folgt in M24.
Die Entscheidungen stehen in ADR 0034.

Drei Agenten arbeiten parallel:
- A: USB-Massenspeicher – Bulk-Endpunkte in `kernel/usb/xhci.tmxl`, das
  Bulk-Only-Transport-Protokoll und SCSI in `kernel/usb/msc.tmxl`,
  Speichergeräte in `kernel/usb/usb.tmxl`, die Plattenart `usb` in
  `kernel/blkdev.tmxl`;
- B: das Boot-Protokoll und der erste Start – `kernel/bootlog.tmxl`, der
  Abgriff in `kernel/serial.tmxl`, das Boot-Protokoll auf dem Bildschirm und
  in `BOOTLOG.TXT` auf der ESP, und das Setzen von tams Passwort an der
  lokalen Konsole, wenn tam keines hat;
- C: das Stick-Image – `tamxlc stick` im Seed schreibt
  `build/tamxos-stick.img`.

Die Leitung macht die Verdrahtung in `main.tmxl`, hebt feste Grenzen an, die
echte Hardware erreicht (die PCI-Tabelle), den Container (ein einmaliger
Start von einem nachgebildeten Stick), `scripts/stick-test.ps1`,
`scripts/write-stick.ps1`, die Doku und den Deploy. Diese Seite ist der
Vertrag.

Gemeinsame Regeln:
- Kein neues Sprachmerkmal, und der Compiler des Seeds bleibt, wie er ist (C
  fügt daneben einen Befehl hinzu, Rust nur mit der Standardbibliothek).
- Host-Tests (`proc kmain(u: u64) -> u64 in boot`, 0 heißt bestanden)
  laufen auch im laufenden Kernel, also berühren sie nie einen Port, MMIO
  oder ein echtes Gerät. Jeder Teil wird gegen ein Modell oder Platzhalter
  im Speicher getestet, hinter Prozedur-Statics.
- Code-Kommentare: ein sachlicher Satz.
- `kernel/ssh/ssh.tmxl` und `kernel/net/tcp.tmxl` bleiben unverändert.
- `cd seed && cargo test`, jeder Host-Test des Kernels und `cargo run
  --release -- build ../tamxos.toml` laufen durch.
- TamXOs schreibt nie auf eine Platte, die kein TamXOs enthält, und richtet
  nie von selbst eine leere Platte ein; der Stick enthält TamXOs von
  Anfang an, also richtet ihn sein Image ein, nicht der Kernel.

## A – USB-Massenspeicher

```
-- xhci.tmxl, beside the interrupt endpoints:
proc xhci_open_bulk(c: u64, slot: u64, address: u8, mps: u64, speed: u64) -> u64 in any   -- Configure Endpoint for a bulk IN or OUT endpoint; the DCI, 0 on failure
proc xhci_bulk(c: u64, slot: u64, dci: u64, buf: @u8, len: u64) -> i64 in any             -- one synchronous bulk transfer up to 64 KiB straight from buf; bytes moved, -1 on error, stall or timeout
proc xhci_clear_halt(c: u64, slot: u64, dci: u64) -> bool in any                          -- Reset Endpoint and Set TR Dequeue after a stall

-- msc.tmxl:
proc msc_attach(dev: u64, c: u64, slot: u64, iface: u8, bulk_in: u64, bulk_out: u64) -> u64 in any   -- INQUIRY, TEST UNIT READY with retries, READ CAPACITY; the msc index, MSC_NONE on failure
proc msc_detach(m: u64) in any
proc msc_count() -> u64 in any
proc msc_sectors(m: u64) -> u64 in any            -- in 512-byte sectors
proc msc_read(m: u64, lba: u64, count: u64, buf: @u8) -> bool in any
proc msc_write(m: u64, lba: u64, count: u64, buf: @u8) -> bool in any
proc msc_flush(m: u64) -> bool in any             -- SYNCHRONIZE CACHE(10); a device that rejects it counts as flushed
proc msc_model(m: u64, out: @u8, cap: u64) -> u64 in any   -- vendor and product from INQUIRY, trimmed
proc msc_present(m: u64) -> bool in any           -- false after the device was pulled
```

- **xHCI.** Ein Slot bekommt neben seinen Interrupt-Endpunkten bis zu zwei
  Bulk-Endpunkte. Bulk-Transfers laufen synchron wie Control-Transfers, als
  verkettete Normal-TRBs, die nie eine 64-KiB-Grenze überschreiten; der
  Puffer wird direkt benutzt (Aufrufer übergeben identitätsgemappte
  Statics). Der Max Burst aus dem SuperSpeed-Companion-Deskriptor wird
  übergeben, wenn bekannt, sonst 0.
- **Bulk-Only Transport** (USB MSC BOT 1.0): CBW von 31 Bytes, Daten, CSW
  von 13 Bytes, dessen Tag und Rest geprüft werden; ein Stall in der
  Datenphase löscht das Halt und liest trotzdem die CSW; ein Phasenfehler
  oder eine fehlerhafte CSW führt die Reset-Recovery aus (Bulk-Only Mass
  Storage Reset, dann Clear Halt an beiden Endpunkten). GET MAX LUN wird
  gefragt; nur LUN 0 wird benutzt.
- **SCSI:** INQUIRY, TEST UNIT READY (bis zu 5 s für einen Stick, dessen
  Controller noch hochläuft, mit REQUEST SENSE nach einer Check Condition),
  READ CAPACITY(10) und (16), wenn die erste 0xFFFFFFFF liefert,
  READ(10)/WRITE(10) (READ(16)/WRITE(16) jenseits von 2^32 Blöcken),
  SYNCHRONIZE CACHE(10). Andere Blockgrößen als 512 werden abgelehnt
  (protokolliert), da TamFS und der GPT-Code 512 voraussetzen.
- **usb.tmxl:** Eine Schnittstelle der Klasse 8, Unterklasse 6 (SCSI) und
  des Protokolls 0x50 (BOT) macht die Art `USB_KIND_STORAGE` („storage“ in
  `usb` und dessen Protokollzeile); ein reines UAS-Gerät (Protokoll 0x62)
  bleibt `device`. Das Gerät wird konfiguriert, beide Bulk-Endpunkte werden
  geöffnet und `msc_attach` aufgerufen. Das Entfernen ruft `msc_detach`; die
  Platte antwortet danach auf jedes Lesen und Schreiben mit false.
- **blkdev.tmxl:** Art `BLKDEV_USB` (Name `ub0`, `ub1` …, Artwort `usb`),
  deren Sektoren, Lesen, Schreiben, Flush und Modell über Prozedur-Statics
  wie bei AHCI und NVMe. USB-Platten kommen nach NVMe in den Scan; die
  Boot-Platten-Regel aus ADR 0031 wählt den Stick als Root, wenn die
  Firmware von ihm gestartet hat.
- Protokollzeilen: `usb: storage 0781:5581 on xhci0 port 6`, `msc: ub0
  SanDisk Ultra 30031872 sectors`, `msc: ub0 block size 4096 refused`.
- **Tests:** `kernel/tests/msc_test.tmxl` (BOT und SCSI gegen ein Modell
  eines Sticks hinter falschen Bulk-Endpunkten: Kapazität, Lesen,
  Schreiben, ein Stall in der Datenphase, eine fehlerhafte CSW mit
  Reset-Recovery, eine Check Condition mit REQUEST SENSE, abgelehnte
  4096-Byte-Blöcke, ein abgezogenes Gerät); `xhci_test` um Bulk-Endpunkte
  erweitert (verkettete TRBs an einer 64-KiB-Grenze, ein kurzer Transfer,
  ein Stall); `usb_test` um ein Speichergerät; `blkdev_test` um eine
  USB-Platte, die über ihre GPT-GUID als Root gewählt wird.

## B – Boot-Protokoll und erster Start

```
-- bootlog.tmxl:
proc bootlog_put(c: u8) in any                 -- every byte of the serial console, through the tap
proc bootlog_size() -> u64 in any
proc bootlog_copy(out: @u8, cap: u64) -> u64 in any   -- the kept log, oldest byte first
proc bootlog_screen(on: bool) in any           -- mirrors new lines onto the framebuffer while on
proc bootlog_save() -> bool in any             -- writes the log to /boot/BOOTLOG.TXT on the root disk's ESP
proc bootlog_poll(now: u64) in any             -- saves again 10 s after the last change, at most once a minute
```

- **Der Abgriff.** `serial_putc` reicht jedes Byte auch an einen
  Prozedur-Static `serial_tap` weiter (standardmäßig ein Nichts), sodass
  alles, was der Kernel protokolliert, das Boot-Protokoll erreicht, ob es
  eine serielle Schnittstelle gibt oder nicht.
- **Das Protokoll** behält die ersten 32 KiB eines Starts und danach die
  neuesten 32 KiB in einem Ring, sodass sowohl der Anfang als auch die
  letzten Zeilen erhalten bleiben.
- **Der Bildschirm.** Von `fb_init` bis `desktop_init` erscheinen die
  Protokollzeilen als Text auf dem Framebuffer (weiß auf schwarz, die
  8x8-Schrift, scrollend), sodass ein PC ohne serielle Schnittstelle zeigt,
  wie weit der Start kam. Bleibt der Start stehen (der Halt nach einem
  falschen Boot-Magic, eine fatale Ausnahme), bleiben die Zeilen auf dem
  Bildschirm.
- **Die Datei.** `bootlog_save` schreibt `BOOTLOG.TXT` in die Wurzel der ESP
  (das `/boot` der Root-Platte) mit dem FAT-Code aus M19, mit CR-LF-
  Zeilenenden, lesbar an jedem PC, in den der Stick gesteckt wird. Der
  Kernel sichert nach `TamXOs … booted` und über `bootlog_poll`.
- **Erster Start.** Auf einer Maschine ohne `.env` (keine fw_cfg-Schlüssel)
  gibt `/etc/users` tam den Hash `*`, sodass sich niemand anmelden kann. Die
  lokale Konsole zeigt dann `set a password for tam` statt `press Enter to
  log in`: Enter fragt zuerst `keyboard us or de [us]:` (einmal pro
  Start; `us`/`de` tippen sich auf beiden Layouts gleich, Enter behält
  das aktuelle, die Wahl geht nach `/etc/keymap` und wird als `console:
  keyboard …` protokolliert), damit das Passwort auf dem richtigen Layout
  getippt wird; dann wird das Passwort zweimal ohne Echo getippt (8 bis 128 Bytes),
  als PBKDF2-Hash über `users_set_password` gespeichert, als `console:
  password set for tam` protokolliert, und die normale Anmeldung folgt. Das
  Angebot erscheint nur, solange tam kein Passwort hat; ein Schlüssel in
  `TAMXOS_AUTHORIZED_KEY` hält es nicht auf.
- **Tests:** `kernel/tests/bootlog_test.tmxl` (Anfang und Ring, die
  Reihenfolge beim Kopieren, die Bildschirmspiegelung gegen einen falschen
  Framebuffer, das Sichern gegen einen falschen ESP-Schreiber);
  `console_test` um den ersten Start erweitert.

## C – das Stick-Image

`tamxlc stick ../tamxos.toml [--size <MiB>]` (Standard 1024) schreibt
`build/tamxos-stick.img`, das Plattenlayout, das `kernel/gpt.tmxl`
einrichtet, Byte für Byte dort, wo es entscheidet:

- Sektor 0: Stage 1 mit dem Partitionseintrag des Schutz-MBR; Sektoren 1–33
  die primäre GPT; die BIOS-Boot-Partition 34–8191 mit Stage 2 und dem
  Kernel, wie der Image-Schreiber sie ablegt, und dem Install-Marker in
  8191, wie `kernel/install.tmxl` ihn schreibt;
- die TamFS-Partition ab 8192 bis zur ESP, ganz Null, sodass TamXOs sie beim
  ersten Start formatiert;
- die ESP mit 73728 Sektoren (36 MiB), auf 2048 ausgerichtet vor der
  Backup-GPT, FAT32, wie `kernel/fat.tmxl` es formatiert, mit
  `EFI/BOOT/BOOTX64.EFI` (dem Loader aus dem Abschnitt `[efi]` des
  Manifests);
- die Backup-GPT in den letzten 33 Sektoren; Partitionsnamen, Typ-GUIDs und
  frische zufällige Platten- und Partitions-GUIDs, wie `gpt.tmxl` sie
  schreibt.
- **Tests** im Seed: die GPT-Köpfe und CRCs, die Partitionseinträge, der
  FAT32-Bootsektor, FSInfo, beide FATs, die Verzeichniskette bis hinunter zu
  `BOOTX64.EFI` mit Größe und Inhalt, und der genullte TamFS-Bereich. Der
  Stil von `gpt_test` und `fat_test` des Kernels ist der Maßstab dafür, was
  TamXOs akzeptiert.

## Leitung

- `main.tmxl`: der Abgriff von Anfang an, das Bildschirmprotokoll ab
  `fb_init`, `bootlog_save` nach dem Banner, `bootlog_poll` in der Schleife.
- Grenzen: Die PCI-Tabelle wächst von 32 auf 128 Funktionen.
- Container: `TAMXOS_STICK=1` oder eine Datei `/data/stick` (ein Start)
  hängt `/data/stick.img` als `usb-storage` an `qemu-xhci` mit Bootindex 0
  an, dazu eine USB-Tastatur und kein i8042, und gibt QEMU eine Schlüsseldatei
  mit nur `TAMXOS_HOST_SEED` und `TAMXOS_AUTHORIZED_KEY` aus der `.env`, sodass
  tam wie auf dem PC ohne Passwort startet, der Test sich aber weiter mit
  seinem Schlüssel über SSH anmelden kann.
  `scripts/stick-test.ps1` baut das Image mit dem Seed, lädt es hoch, bootet
  davon unter OVMF und prüft `root disk ub0 (usb …, boot disk)`, `file
  system formatted`, `BOOTLOG.TXT` auf `/boot`, setzt tams Passwort mit der
  USB-Tastatur über QMP und meldet sich an.
- `scripts/write-stick.ps1 -Image build/tamxos-stick.img`: listet die
  wechselbaren USB-Platten, schreibt nur auf eine davon, nachdem die
  Plattennummer noch einmal getippt wurde, nie auf eine Platte mit einer
  Windows- oder Boot-Partition.

## Was gebaut wurde

- **A** (`msc.tmxl`, Bulk-Endpunkte in `xhci.tmxl`, `usb.tmxl`,
  `blkdev.tmxl`): `xhci_open_bulk` nimmt einen sechsten Parameter, den Burst
  aus dem SuperSpeed-Companion-Deskriptor. Bulk-Transfers benutzen höchstens
  zwei verkettete TRBs mit 5 s Zeitlimit; ein zweites Ereignis für denselben
  Transfer nach einem kurzen Paket wird ignoriert, und ein Link-TRB in einer
  Kette trägt das Chain-Bit. Jeder Controller hat einen Vorrat von vier
  Bulk-Endpunkt-Paaren. msc-Indizes werden innerhalb eines Starts nicht
  wiederverwendet, also folgen die `ub`-Namen den `msc:`-Zeilen, und ein
  abgezogener Stick hinterlässt eine Lücke. USB-Platten werden nach AHCI
  gescannt. Etwa 108 KiB Statics.
- **B** (`bootlog.tmxl`, `serial.tmxl`, `console.tmxl`, `users.tmxl`): Der
  Abgriff läuft, bevor der Port berührt wird; die Bildschirmspiegelung
  überspringt ein Byte, das aus einem Interrupt protokolliert wird, während
  sie zeichnet (das Byte bleibt im Protokoll). `bootlog_save` schreibt über
  `boot_write_file` und protokolliert nur den ersten Erfolg und den ersten
  Fehler, sodass das Sichern das Protokoll nicht ständig ändert.
  `bootlog_poll` sichert nach 10 s Ruhe und höchstens einmal pro Minute. Der
  erste Start der Konsole benutzt `users_make_hash`/`users_set_hash`, das
  Paar, das `passwd` benutzt, und `users_has_password`. Etwa 246 KiB Statics.
- **C** (`seed/src/stick.rs`, `build.rs` aufgeteilt in `produce` und das
  Schreiben): Die ESP des Sticks enthält `EFI` in Cluster 3, `BOOT` in 4 und
  den Loader ab Cluster 5, wie das Format des Kernels gefolgt von `install`
  sie hinterlässt; Sektor 8191 trägt den Install-Marker. Frische GUIDs aus
  dem zufällig geschlüsselten Hasher der Standardbibliothek, der Zeit und dem
  Prozess.
- **Leitung:** Die PCI-Tabelle fasst 128 Funktionen; `run-qemu.sh` startet
  von `/data/stick.img` als `usb-storage` (Bootindex 0) mit einer
  USB-Tastatur, ohne i8042 und mit einer Schlüsseldatei ohne das Passwort;
  `write-stick.ps1` löscht den Stick, schaltet ihn offline, schreibt die
  ersten 4 MiB mit den Partitionstabellen zuletzt und legt danach die
  Sicherungskopie der GPT in die letzten Sektoren des Sticks und setzt
  primären Header und Schutz-MBR auf die Größe des Sticks;
  `stick-test.ps1` lässt dasselbe Skript in eine Datei von 3800 MiB
  schreiben (`-TargetFile`), wie ein 4-GB-Stick.
- **Der erste echte PC** (ein Lenovo ThinkCentre M710t, UEFI von 2018)
  bot den ersten Stick nur als Legacy-Gerät an: Seine Firmware nimmt
  vermutlich keine GPT an, deren Sicherungskopie innerhalb der Platte
  statt an ihrem Ende liegt, was OVMF hinnimmt. Deshalb verschiebt
  `write-stick.ps1` sie.
- **USB auf diesem PC.** Sein xHCI zeigte beim Booten kein Gerät: Nach
  dem Reset des Controllers brauchen die Ports Zeit zum Verbinden, in
  QEMU nie. `xhci_setup` schaltet jetzt stromlose Root-Ports ein, wenn
  der Controller Port Power Control hat (HCCPARAMS1.PPC), und wartet,
  bis sich die Ports beruhigt haben: 100 ms nach dem Einschalten, dann
  bis die Menge der verbundenen Ports 100 ms lang gleich bleibt und
  kein verbundener USB-3-Port mehr trainiert (noch nicht aktiviert
  oder sein Link in Polling); eine leere Menge wartet 500 ms, alles
  höchstens 1,5 s. Die Verbindungsänderungen dieser Wartezeit werden
  gelöscht, sodass `usb_init` jedes Gerät einmal aufzählt. Logzeile:
  `usb: xhci0 ports settled, 3 connected after 340 ms` (nach einem
  Einschalten mit `, 22 powered on`). QEMU zahlt 100 ms pro Controller.
- **Mehrere Interfaces pro Gerät.** Eine einfache Maus bewegte sich
  nicht, weil sie auch ein Boot-Tastatur-Interface anbietet und
  `usb.tmxl` nur das beste Interface betrieb. Jetzt betreibt ein Gerät
  sein erstes Boot-Tastatur- und sein erstes Boot-Maus-Interface, oder
  statt der Maus sein erstes anderes HID-Interface als Tablet (ein
  Touchpad ohne Boot-Protokoll); ein Hub bleibt allein. Jedes
  betriebene Interface hat eigenen Endpunkt, Report-Puffer,
  Wiederholungen und Stopp (`UsbFunc`, höchstens zwei pro Gerät, was zu
  den zwei Interrupt-Ringen pro Slot passt); `usb_report` trägt die Art
  des Interfaces (`proc(dev, kind, report, bytes)`), sodass
  `input.tmxl` danach verteilt; `usb_has_kind(i, kind)` antwortet für
  jedes Interface. Das Artwort verbindet die Interfaces: `usb:
  keyboard+mouse 046d:c077 on xhci0 port 3`, genauso in `usb` und in
  `usb: removed …`; ein Interface, das allein stoppt, loggt `usb: mouse
  046d:c077 on xhci0 port 3 interface 1 stopped`, und `usb` hängt
  ` mouse stopped` an. Ein abgewiesenes SET_PROTOCOL stoppt kein
  Interface.
- **Mäuse im Report-Protokoll.** Eine Razer Basilisk (1532:00cb)
  ignorierte SET_PROTOCOL(Boot) und schickte weiter ihre eigenen
  8-Byte-Reports (`00 00 00 00 00 00 ff ff`), sodass die
  Boot-Dekodierung Nullen las und der Zeiger stillstand. `usb.tmxl`
  liest jetzt auch den Report-Deskriptor jedes Maus-Interfaces
  (GET_DESCRIPTOR 0x22, die Länge aus dem HID-Deskriptor, höchstens
  512 Byte) und parst ihn mit `hid_parse_pointer`, das neben absoluten
  auch relative X und Y annimmt (`HidLayout.relative`, vorzeichenbehaftet
  bei negativem Logical Minimum), die Report ID der Collection mit X
  und Y nimmt, die Tasten dieses Reports, und den längsten Input-Report
  festhält (`report_bytes`). Eine Maus mit relativem Layout bekommt
  SET_PROTOCOL 1 (Report) und wird mit `hid_pointer_report` gelesen,
  das dx und dy liefert; eine Maus ohne Längenangabe im HID-Deskriptor
  oder mit einem Deskriptor, der sich nicht parsen lässt, bleibt beim
  Boot-Protokoll und `hid_mouse_report`. Ein HID-Interface ohne
  Boot-Protokoll, dessen Deskriptor relative Achsen hat, wird als Maus
  statt als Tablet betrieben. Das Gerät behält Deskriptor und Layout
  seines Maus- oder Tablet-Interfaces (`usb_report_descriptor`,
  `usb_pointer_layout(i)`); `input.tmxl` verteilt danach und parst nicht
  mehr selbst. Ein Report, der länger als die Paketgröße des Endpunkts
  ist, bekommt einen Transfer in Reportlänge. Logzeile: `usb: mouse
  1532:00cb interface 0 report protocol, id 0, 8 bytes, buttons 5 at 0,
  x 16 at 32, y 16 at 48` (Bitversätze nach dem ID-Byte), oder `… boot
  protocol, descriptor 52 bytes`.

## Für den echten PC übrig

- Ein Stick, der nach dem Start eingesteckt wird, erreicht msc, aber nicht
  blkdev.
- Bulk-Transfers laufen nach 5 s in ein Zeitlimit (Linux erlaubt 30 s); der
  Schreibschutz wird nicht erkannt; Kartenleser ohne Medium werden nicht
  angemeldet.
- Nur LUN 0; kein UAS; höchstens vier Sticks pro Controller.
- `write-stick.ps1` ist nur bis zu seinen Prüfungen gelaufen; das erste
  echte Schreiben macht der Nutzer.
- Der echte PC selbst: der USB-Start seiner Firmware, sein xHCI und seine
  Netzwerkkarte, seine ACPI-Tabellen und sein Bildschirmmodus.

## Ergebnisse

- Host-Tests: `msc_test`, `bootlog_test` und die erweiterten `xhci_test`,
  `usb_test`, `blkdev_test`, `console_test` und `users_test` laufen mit
  jedem anderen Kernel-Test durch; `cargo test` läuft durch, mit 17 neuen
  Tests für `tamxlc stick`.
- `tamxos-next`: `stick-test.ps1` läuft unter OVMF durch – der Stick als
  `ub0`, das Root als Boot-Platte, das formatierte TamFS, `BOOTLOG.TXT` auf
  `/boot`, tams Passwort mit der USB-Tastatur gesetzt und eine Anmeldung
  damit, dann der normale Start von `vd0`.

## Der erste echte PC

Ein Lenovo ThinkCentre M710t (Firmware von 2018, RTL8168G, Debian auf
seiner eigenen Platte, unberührt) startete den Stick über UEFI. Was er
brauchte:

- Seine Firmware zeigte im Modus „Legacy only“ einen blinkenden Cursor;
  mit Boot Mode „Auto“ startet der UEFI-Eintrag des Sticks. Für den
  BIOS-Weg wurde der schützende MBR-Eintrag des Sticks als aktiv
  markiert, was manche BIOS von einer USB-Platte verlangen; danach führte
  die UEFI-Firmware des Lenovo den Stick nicht mehr auf, weil UEFI einen
  inaktiven schützenden Eintrag erwartet, deshalb ist die Markierung
  wieder aus und `tamxlc stick --active` setzt sie. Ohne sie führt der
  Lenovo beide Einträge auf und startet jeden davon. Stage 1
  schreibt ein `J` in die linke obere Ecke, das zeigt, ob das BIOS sie
  ausgeführt hat. Der Lenovo zeigte das `J` und blieb stehen, deshalb
  springt Stage 1 jetzt über die 87 Bytes, in die manche BIOS einen
  FAT-Parameterblock in den Bootsektor eines USB-Sticks schreiben, und
  Stage 2 schreibt ihre Meldungen auch auf den Bildschirm; den
  Videomodus setzt sie zuletzt, nach dem Laden des Kernels, damit jeder
  Schritt davor zu sehen ist. Danach blieb er bei `stage2: video mode`
  stehen: Die Modusnummern `0x142`–`0x144` gibt es nur im Video-BIOS von
  QEMU, deshalb wählt Stage 2 den Modus jetzt aus der eigenen Liste des
  BIOS.
- `write-stick.ps1` verschiebt die Backup-GPT ans Ende des echten Sticks.
- xHCI-Ports mit Strom versorgt und bis zu 1,5 s Zeit zum Einschwingen;
  Geräte mit mehreren HID-Schnittstellen; auf die Boot-Platte wird bis zu
  10 s gewartet; F12 zeigt das Boot-Protokoll über dem Desktop.
- Eine Razer Basilisk ignoriert das Boot-Protokoll: Mäuse werden über ihren
  Report-Deskriptor gelesen, der bis zu dreimal angefragt wird.
- DHCP statt der festen QEMU-Adresse, die als Rückfall bleibt.
- RTL8168G: die 8168G-Startsequenz von r8169; ein Neustart, wenn der
  Empfangsring überlief oder eine volle Runde drehte und danach zwei
  Sekunden ohne Frame vergingen (der Chip verstummte nach seiner ersten
  Runde); ASPM und Taktanforderung aus; der Überlauf-Interrupt maskiert, da
  er nach dem Neustart etwa 550-mal pro Sekunde kam; Interrupts nach Ursache
  gezählt.
- Der erste Start fragt vor tams Passwort nach dem Tastaturlayout.
- Ohne Adresse von DHCP werden die Selbsttests `link` und `icmp`
  übersprungen (`SELFTEST OK (21 checks, 2 skipped)`), da sie ein Gateway
  brauchen, das antwortet.
