# M125 – Bluetooth (1.30.0)

Der Meilenstein der [Roadmap 10](../roadmap10.md) bringt Bluetooth in
Teilen auf einem Zweig zu TamXOs. Diese Seite hält die Einzelheiten
jedes Teils, sobald er kommt; ADR 0159 entscheidet die Gestalt des
Stacks, ADR 0160 den Patch des Chips, ADR 0161 das Koppeln, die
Verbindungen und die gekoppelten Geräte, ADR 0162 die Gamepads für
Programme, ADR 0163 Bluetooth über einen USB-Adapter.

| Teil | Stand |
| --- | --- |
| Funkchip und HCI | erreicht: unten |
| Koppeln und Geräte | erreicht: [unten](#koppeln-und-geräte) |
| Das Gamepad | erreicht: [unten](#das-gamepad) |
| USB-Geräte, die beim ersten Mal hochkommen | erreicht: [m22-design.md](m22-design.md#hinweise-aus-späteren-runden) |
| Bluetooth über USB | erreicht: [unten](#bluetooth-über-usb) |

Die Schritte des Herstellers sind aus Linux'
`drivers/bluetooth/btbcm.c`, `drivers/bluetooth/hci_bcm.c`,
`drivers/bluetooth/hci_ldisc.c` (die Flusssteuerung um das Einschalten)
und `drivers/gpio/gpio-raspberrypi-exp.c` sowie aus BlueZ'
`tools/hciattach_bcm43xx.c` verstanden, nicht kopiert (ADR 0119).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/bt/h4.tmxl` | H4: ein Paket, aus dem Bytestrom nach der Länge seines Kopfes geschnitten, `H4Rx`, `h4_rx_byte`, `h4_put` |
| `kernel/bt/hci.tmxl` | HCI: `hci_command`, `hci_event_read` mit `HciEvent`, die Rückgabeparameter von Version, Adresse und Name |
| `kernel/bt/bcm.tmxl` | der Herstellerteil von Broadcom und Cypress: die Hersteller-Opcodes, die Patch-Datei nach Unterversion, die Hersteller, die Datensätze einer `.hcd`-Datei |
| `kernel/bt/bt.tmxl` | die Domäne `bt`: der Transport, die Schritte des Starts, was der erste Kern erledigen soll, `BtInfo`; nach dem Start geht jedes Paket an `link.tmxl` |
| `kernel/bt/link.tmxl` | die Verbindungen: die Warteschlange der HCI-Befehle, ACL-Daten hinaus und ihr Zusammensetzen herein, die Ereignisse nach dem Start, die Sicherheit, das Kopplungsfenster, die Inquiry, die Vorgänge der Shell, `BtDevInfo`, `BtOpInfo`, `BtRadio` |
| `kernel/bt/l2cap.tmxl` | L2CAP: der Signalkanal, die Kanäle einer Verbindung, ihre Konfiguration, Rahmen |
| `kernel/bt/sdp.tmxl` | der SDP-Client: Datenelemente, die Anfragen, die Antworten, der HID-Eintrag und die Device ID |
| `kernel/bt/dev.tmxl` | die gekoppelten Geräte mit ihren Schlüsseln und die gefundenen; der Text von `/etc/bt-bonds`; Adressen als Text; die Art aus der Class of Device |
| `kernel/bt/hid.tmxl` | wo die Kanäle von HID ankommen: `bt_hid_up`, `bt_hid_down`, `bt_hid_data`, `bt_hid_descriptor`; die Plätze der Pads `BtPad`, `bt_pad_take`, der letzte Bericht eines Geräts |
| `kernel/hidpad.tmxl` | die HID-Berichte eines Pads, unabhängig vom Transport: `hp_parse` läuft einen Report-Deskriptor in eine `HpMap` ab, `hp_read` liest einen Bericht, `hp_ds4` die Belegung des DualShock 4 |
| `kernel/pad.tmxl` | die Pad-Schicht: `PadState`, die Wörter von `EV_PAD`, die Nummern der Pads des ersten Kerns, `pad_post` und der Haken `pad_sink` des Desktops |
| `kernel/bt/uart.tmxl` | der Transport des Pi: die PL011, ihre Pins, ihr Interrupt und Ring, H4 darüber |
| `kernel/bt/usb.tmxl` | der USB-Transport: die Datensätze der Ringe in Pakete geschnitten, `btx_take`, `btx_send`, `btx_poll`, was der Adapter ist (`btx_clone`) |
| `kernel/bt/usbring.tmxl` | der gemeinsame Teil der Domänen `usb` und `bt`: die Wörter des Adapters `btr_dev` und die Ringe `btr_rx` und `btr_tx` mit `btr_put` und `btr_get` |
| `kernel/usb/bthci.tmxl` | der Klassentreiber in der Domäne `usb`: `bth_setup`, die Transfers herein als Datensätze, `bth_pump` mit den Befehlen und den ACL-Daten hinaus |
| `kernel/usb/usb.tmxl`, `kernel/usb/xhci.tmxl` | die Art `bluetooth` und ihr Interface in `usb_parse_config`, das bcdDevice des Geräts; `xhci_submit_bulk`, ein Bulk-Transfer, den `xhci_done` meldet |
| `kernel/bt/piconf.tmxl` | jede `config.txt`, die ein früheres `tamxlc sdcard` schrieb, die heutige und `piconf_plan`, was der Start mit der der Karte tut |
| `kernel/btcore.tmxl` | der erste Kern: das Angebot, `bt_boot`, die Prüfung von `config.txt`, ein USB-Adapter genommen und losgelassen (`btc_usb_watch`), `/etc/bt`, `/etc/bt-bonds`, die Pumpe, `BT_ON`, die Patch-Datei, `bt_switch`, `bt_status`, `bt_go_*` und `bt_get_*` der Shell |
| `kernel/shellbt.tmxl` | der Befehl `bt` mit seinen Wörtern, `bt hid`, und der Modus `SHELL_INPUT_BT` der Shell |
| `programs/bluetooth/` | das Desktop-Programm Bluetooth (`main.tmxl`) und wie es die Antworten der Shell liest (`text.tmxl`) |
| `kernel/desktop.tmxl`, `kernel/deskshort.tmxl`, `kernel/deskcore.tmxl` | das Symbol von Bluetooth auf einer Platine mit Bluetooth-Chip, sein Schlüssel `bluetooth` in `~/.desktop`, sein Start; `pad` eines Fensters, `desktop_pad`, `desktop_program_pad`, `desk_pad_in` |
| `kernel/proc.tmxl`, `lib/sys.tmxl` | `PROC_SYS_PAD` 73 und `PROC_EV_PAD` 15; `sys_pad`, `EV_PAD`, die Konstanten `PAD_*`, `pad_axis` |
| `programs/pad.tmxl` | das Testprogramm: Knöpfe, Trigger und Sticks eines Pads auf dem Bildschirm und im Log |
| `kernel/arch/a64/boot.tmxl` | `a64_bt_boot`: der Knoten, sein Interrupt, die Leitung `BT_ON`, der Takt |
| `kernel/arch/a64/mbox.tmxl` | `arch_fw_gpio`: der GPIO-Expander der Firmware (Stellvertreter auf x86 und in Host-Tests) |
| `kernel/domain.tmxl` | `domain bt` |
| `seed/src/sdcard.rs` | `config.txt` ohne `disable-bt`, die Patches auf der Karte |
| `scripts/pi-firmware.ps1` | die Patches und ihre Lizenz in fester Fassung |

## Die Hardware

| Was | Wo |
| --- | --- |
| die UART des Funkchips | die PL011 `serial@7e201000` bei 0xFE201000, GIC-SPI 121 (153), das Kind `bluetooth` ihres Knotens (`brcm,bcm43438-bt`) mit `max-speed` 3000000 und `local-bd-address`, die die Firmware füllt |
| ihre Pins | GPIO 30 CTS0, 31 RTS0, 32 TXD0, 33 RXD0, alle alt3; die Firmware lässt sie als Eingänge, also setzt sie der Kernel, mit Pull-ups an 30 und 33 |
| ihr Takt | 48 MHz aus Takt 2 der Mailbox |
| ihr Strom | Leitung 0 des GPIO-Expanders der Firmware, `BT_ON` in `gpio-line-names` von `raspberrypi,firmware-gpio`; die Tags 0x00030043 (Konfiguration lesen), 0x00038043 (setzen), 0x00038041 (Zustand setzen) und 0x00030041 (lesen) nehmen die Leitung als 128 + 0 |
| die Konsole | die Mini-UART `serial@7e215040`, die `stdout-path` nennt, sobald `disable-bt` fehlt |

Die Firmware beantwortet einen Tag, der eine Leitung setzt, mit Status 0
im ersten Wort, lässt das Antwortbit des Tags aber gelöscht; darum prüft
`arch_fw_gpio` dieses Bit nur bei einem lesenden Tag und liest die
Leitung nach dem Setzen zurück.

### Die Chips

| Platine | Chip | Read Local Version des ROM | Name des ROM | Patch | nach dem Patch |
| --- | --- | --- | --- | --- | --- |
| Pi 400 | CYW43456 | HCI 8, Revision 0x0000, LMP 8, Unterversion 0x6606, Hersteller 15 (Broadcom) | `BCM4345C5` | `BCM4345C5.hcd`, 235 Datensätze | HCI 9 (Bluetooth 5.0), Revision 0x0454, LMP 9, Name `BCM43456 37.4MHz Raspberry Pi BT` |
| Pi 4 Model B | CYW43455 | Unterversion 0x6119 (Tabelle von btbcm, an einer Platine noch nicht gesehen) | `BCM4345C0` | `BCM4345C0.hcd`, 323 Datensätze | – |

Das ROM antwortet mit der Adresse `aa:aa:aa:aa:aa:aa`, auf jeder Platine
derselben; der Start schreibt die Adresse der Platine aus
`local-bd-address` mit Write BD_ADDR und liest sie zurück.

## Die Domäne bt

```
domain bt                     der Stack; betritt keine andere Domäne
```

Alles am Stack ist `in bt`. Der erste Kern betritt die Domäne aus der
Hauptschleife und aus der Shell; was außerhalb liegt, die Mailbox und
die Dateien von `/boot`, erbittet die Domäne vom ersten Kern
(`bt_want`).

### Der Transport

Der Stack kennt keine UART. Ein Transport reicht ihm HCI-Pakete und
nimmt seine, hinter den Hooks von `kernel/bt/bt.tmxl`, die `bt_use`
setzt:

| Hook | Tut |
| --- | --- |
| `bt_tr_send(kind, p, n) -> bool` | sendet ein Paket eines H4-Typs (`H4_COMMAND`, `H4_ACL`, `H4_SCO`) mit Kopf und Nutzdaten; false, wenn es nicht geht |
| `bt_tr_poll()` | reicht jedes seither angekommene Paket an `bt_packet(kind, p, n)`, mit dem H4-Typ `H4_EVENT`, `H4_ACL` oder `H4_SCO` |
| `bt_tr_rate(rate) -> bool` | setzt die Rate der Host-Seite; ein Transport der Art `BT_TR_USB` hat keine, und sein Start überspringt die Rate des Herstellers |
| `bt_tr_flush()` | vergisst, was unterwegs war, nachdem der Chip seinen Strom verlor |
| `bt_tr_hold(hold)` | hält das Senden des Controllers zurück, während er hochfährt |
| `bt_tr_ver(v)` | erfährt etwas aus Read Local Version des Chips, so wie ein USB-Adapter daran einen Nachbau erkennt; `bt_use` setzt es zurück |

`bt_use` nimmt die Art des Transports, `BT_TR_UART` oder `BT_TR_USB`.
Ein USB-Adapter behält die Arten der Pakete: Befehle an den
Steuerendpunkt, Ereignisse vom Interrupt-Endpunkt, ACL-Daten auf Bulk,
keine Rate, kein `BT_ON` und kein Halten ([unten](#bluetooth-über-usb)).
Die Schichten darüber, von HCI bis HID, sehen nur `bt_packet` und
`bt_tr_send`.

### Der Transport des Pi

```
GIC-SPI 153 ─► btu_irq (irq):      ICR, FIFO ─► btu_ring (shared, 4096 Bytes), irq_wake
Hauptschleife ─► bt_poll_first ─► enter bt ─► bt_pump ─► btu_poll: Ring ─► h4_rx_byte ─► bt_packet
bt_send ─► btu_send: Typbyte, dann die Bytes, jedes, sobald das FIFO Platz hat
```

- `a64_bt_boot` maskiert die Interrupts der PL011 (`btu_quiet`), bevor
  es den SPI einschaltet, denn der Handler fasst die UART erst an,
  nachdem `btu_start` ihre Basis veröffentlicht hat.
- Die UART läuft mit 8N1, ihren FIFOs auf halber Füllung, RTS und CTS
  durch die Hardware; `btu_set_rate` wartet, bis sie nicht mehr
  beschäftigt ist, und setzt dann den Teiler in 64steln des
  48-MHz-Takts (115200: 26 + 3/64, 3 MBaud: genau 1).
- **Das Halten:** Ein Broadcom-Chip, der beim Einschalten sein CTS
  gesetzt findet, startet im Autobaud-Modus, in dem er nur HCI Reset und
  Download Minidriver beantwortet und sonst nichts, auch Read Local
  Version nicht. Darum bleibt RTS aus (`BTU_CR_HELD`), von `BT_ON` low
  bis zum ersten Befehl, wie es Linux' `hci_uart_set_flow_control` um
  das Einschalten tut.
- Ein zu sendendes Byte wartet höchstens 4000000 Abfragen des
  Flag-Registers auf Platz, dann zählt das Paket als nicht gesendet.

### Der Start

| Schritt | Tut | Danach |
| --- | --- | --- |
| `BT_STEP_LOW` | der Transport hält; erbittet `BT_ON` low | 20 ms |
| `BT_STEP_HIGH` | erbittet `BT_ON` high; der Ring geleert, 115200 Baud | 150 ms |
| `BT_STEP_RESET` | das Halten endet; HCI Reset | 100 ms, wie btbcm wartet |
| `BT_STEP_VERSION` | Read Local Version: HCI, LMP, Hersteller, Unterversion | |
| `BT_STEP_NAME` | Read Local Name, sein druckbarer Anfang; eine Ablehnung beendet den Start nicht | |
| `BT_STEP_ADDR` | Read BD_ADDR | der Patch, sofern der Chip ihn nicht schon hat |
| `BT_STEP_PATCH` | erbittet vom ersten Kern `/boot/<Name>` der Unterversion | |
| `BT_STEP_PATCH_RATE` | Update UART Baud Rate (0xFC18) auf die Rate des Knotens, dann die UART | 20 ms |
| `BT_STEP_MINIDRIVER` | Download Minidriver (0xFC2E) | 50 ms |
| `BT_STEP_RECORD` | jeder Datensatz der Datei als der Befehl, der er ist (Write RAM 0xFC4C, zuletzt Launch RAM 0xFC4E) | nach Launch RAM die UART zurück auf 115200, 250 ms, dann wieder Reset |
| `BT_STEP_RATE` | Update UART Baud Rate auf die Rate des Knotens, dann die UART | 20 ms |
| `BT_STEP_WRITE_ADDR` | Write BD_ADDR (0xFC01) mit der Adresse aus `local-bd-address`, wenn sie nicht nur Nullen hat | |
| `BT_STEP_CONFIRM` | Read BD_ADDR | bereit |

- Jeder Befehl wartet 2 s auf sein Command Complete mit seinem Opcode;
  ein Command Status mit Fehler, ein Status ungleich 0 oder ein Hardware
  Error beendet den Start mit Grund und Code des Chips.
- Ein Patch ohne Datei oder mit beschädigter Datei lässt den Chip auf
  seinem ROM, und der Start geht weiter; ein Fehler während des
  Ladens lässt den Patch abgebrochen.
- Der Boot wartet bis zu 5 s auf den Start (`btc_settle`), damit seine
  Zeilen vor dem Login der Konsole im Bootlog stehen; am Pi 400 dauerte
  er mit Patch deutlich unter einer Sekunde.
- `bt off` setzt `BT_ON` low und beendet den Start; `bt on` startet
  wieder ab `BT_ON` low, mit dem Patch.

### Was der erste Kern erledigt

`bt_pump(now)` gibt `BT_WANT_*`-Bits zurück; `bt_poll_first` erledigt
sie und antwortet:

| Bit | Erster Kern | Antwort |
| --- | --- | --- |
| `BT_WANT_LOW`, `BT_WANT_HIGH` | `arch_fw_gpio(line, 0 oder 1)` | `bt_powered(high, ok, now)` |
| `BT_WANT_PATCH` | liest `/boot/` + `bt_patch_name` in Rahmen von `pmm` | `bt_patch_give(found, mem, n, now)` |
| `BT_WANT_FREE` | gibt diese Rahmen frei | `bt_patch_freed()` |
| `BT_WANT_SAVE` | schreibt den Text von `bt_bonds_save` als `/etc/bt-bonds` | `bt_bonds_unsaved(now)`, wenn es nicht ging, das es nach 30 s noch einmal versucht |

## Fremde Eingaben

- H4 behält höchstens 1028 Bytes, einen ACL-Kopf und 1024 Bytes Daten;
  ein längeres Paket wird nach der Länge seines Kopfes bis zu seinem Ende
  übersprungen und gezählt, ein Byte, das kein Paket beginnt, ist Müll.
- `hci_event_read` liest kein Feld, bevor die Länge des Ereignisses und
  die Größe seines Codes übereinstimmen; gelesen werden Command
  Complete, Command Status und Hardware Error, jeder andere Code zählt
  als nicht erwartet.
- Rückgabeparameter werden nur in ihrer genauen Länge mit Status 0
  gelesen.
- Eine Patch-Datei wird nur ganz genommen: höchstens 256 KiB
  vollständiger Datensätze, jeder Write RAM mit Adresse und Daten,
  zuletzt Launch RAM mit seiner Adresse allein.
- Nach dem Start wird jedes Ereignis nur gelesen, wenn seine Parameter
  die Länge haben, die sein Code hat (`hci_ev_len`); Inquiry-Ergebnisse
  und Number of Completed Packets nur, wenn ihre Zahl und ihre Bytes
  zusammenpassen, die Felder einer Extended Inquiry Response nur
  innerhalb ihrer Längen.
- ACL-Daten werden nur mit einem Kopf genommen, dessen Länge zum Paket
  passt, und mit dem Handle einer Verbindung, die steht; L2CAP-Rahmen,
  Signalbefehle, Konfigurationsoptionen und SDP-Datenelemente wie unten.

## config.txt

| Fassung | Geschrieben von | Überschrift | `disable-bt` | `hdmi_force_hotplug=1` |
| --- | --- | --- | --- | --- |
| 1 | 1.12.0 bis 1.13.1 | Raspberry Pi 400 | ja | nein |
| 2 | 1.13.2 bis 1.18 | Raspberry Pi 400 | ja | ja |
| 3 | 1.19.0 bis 1.29 | Raspberry Pi 4 family | ja | ja |
| heute | 1.30.0 | Raspberry Pi 4 family | nein | ja |

`btc_config_check` läuft einmal je Start auf einer Platine mit
Bluetooth-Knoten: Ist `/boot/config.txt` Wort für Wort eine der
Fassungen, mit einem Kernelnamen von bis zu 64 Bytes aus Buchstaben,
Ziffern, `.`, `-` und `_`, wird sie zum heutigen Text mit diesem Namen;
die alte geht zuerst nach `/boot/config.bak`, außer diese Datei hält
etwas anderes, und die neue wird zurückgelesen. Der FAT-Schreiber
schreibt eine neue Kette, bevor der Verzeichniseintrag auf sie zeigt, so
bleiben die anderen Dateien von `/boot`, wie sie sind. Eine von Hand
geänderte Datei bleibt; solange der Gerätebaum den Funkchip aus hält,
sagt `bt`, dass `dtoverlay=disable-bt` zu entfernen ist.

## Koppeln und Geräte

ADR 0161 entscheidet diesen Teil. Die Reihenfolge der Ereignisse einer
Verbindung, die Inquiry-Ergebnisse als Datensätze gelesen und die
Event Mask sind aus Linux' `net/bluetooth/hci_event.c` und `hci_core.c`
verstanden, das Pagen ohne Inquiry (Page Scan Repetition Mode R2, die
Pakettypen) aus `net/bluetooth/hci_conn.c`, die Antwort „pending“,
solange die Authentisierung läuft, und die Optionen der Konfiguration
aus `net/bluetooth/l2cap_core.c`, und SDP vor den HID-Kanälen, Control
vor Interrupt, aus BlueZ' `src/sdp-client.c` und
`profiles/input/device.c`; nichts wurde kopiert (ADR 0119).

### Nach dem Start

Erreicht der Start „bereit“, reiht `bt_link_ready` die Einrichtung ein:

| Befehl | Parameter |
| --- | --- |
| Set Event Mask (0x0C01) | `HCI_EVENT_MASK`: die voreingestellte Maske mit Extended Inquiry Result, Key Refresh und den Ereignissen von Secure Simple Pairing, Bit n für den Ereigniscode n + 1 |
| Read Buffer Size (0x1005) | Paketlänge und Zahl der ACL-Puffer des Controllers |
| Write Simple Pairing Mode (0x0C56) | an |
| Write Inquiry Mode (0x0C45) | 2: Ergebnisse mit RSSI und Extended Inquiry Responses |
| Write Class of Device (0x0C24) | 0x000104, ein Desktop-Rechner |
| Write Local Name (0x0C13) | `TamXOs`, 248 Bytes |
| Write Default Link Policy Settings (0x080F) | Rollenwechsel und Sniff, wie Linux sie setzt |
| Write Scan Enable (0x0C1A) | wie [das Kopplungsfenster](#das-kopplungsfenster) sagt |

Der Pi 400 beantwortet jeden mit Status 0.

### Befehle und Daten

- **Die Warteschlange:** `bt_hcmd(opcode, p, n, tag)` nimmt einen Befehl
  in 16 Plätze zu 264 Bytes; ein Befehl zur Zeit wartet auf sein Command
  Complete oder Command Status, gesendet, sobald Num_HCI_Command_Packets
  des Controllers über 0 ist, höchstens 2 s, dann aufgegeben und
  gezählt. Der Tag sagt, wofür der Befehl ist, eine Verbindung oder ein
  gefundenes Gerät; ein Status ungleich 0 geht an `bt_q_failed`, das
  beendet, was darauf wartete (die Inquiry, ein Pagen, die Sicherheit
  einer Verbindung, einen Namen).
- **ACL hinaus:** `bt_acl_send(li, cid, p, n)` sendet einen L2CAP-Rahmen
  als ein ACL-Paket (Grenze 0x02, der Anfang eines flushbaren Rahmens);
  kein Rahmen wird in Fragmente geteilt, also nimmt ein Rahmen höchstens
  160 Bytes Nutzlast und die Paketlänge des Controllers. Bis zu 8 Pakete
  warten auf die Puffer des Controllers, die Read Buffer Size zählt und
  Number of Completed Packets zurückgibt; eine Verbindung, die endet,
  gibt ihre Pakete unterwegs zurück, wie die Spezifikation sagt.
- **ACL herein:** jede Verbindung setzt einen Rahmen von bis zu 1024
  Bytes aus einem Anfang (Grenze 0x02 oder 0x00) mit der L2CAP-Länge und
  den Fortsetzungen (0x01) zusammen. Ein Anfang unter 4 Bytes, eine
  Fortsetzung ohne Anfang oder über den Rahmen hinaus und ein Rahmen über
  1024 Bytes mit seinen Fortsetzungen werden verworfen und gezählt.

### Die Verbindungen

| Zustand | |
| --- | --- |
| `BT_LINK_PAGING` | unser Create Connection (0x0405) ging hinaus |
| `BT_LINK_ACCEPTING` | der Connection Request des Geräts wurde angenommen (0x0409, diese Seite bleibt Peripherie) |
| `BT_LINK_UP` | Connection Complete mit Handle; die Sicherheit wie unten |
| `BT_LINK_CLOSING` | unser Disconnect (0x0406) ging hinaus |

Jede Verbindung, die hochkommt, verlangt die Authentisierung (0x0411);
der Controller fragt nach dem Link Key, den nur ein gekoppeltes Gerät
bekommt (Link Key Request Reply, 0x040B), sonst läuft das Koppeln;
dann die Verschlüsselung (0x0413). Encryption Change mit eingeschalteter
Verschlüsselung sichert die Verbindung einmal (`bt_link_secured`); eine
Ablehnung, abgeschaltete Verschlüsselung, eine gescheiterte
Authentisierung oder 30 s ohne Verschlüsselung beenden die Verbindung.
Eine Verbindung, um die niemand bat, oder eine, deren Vorgang
aufgegeben wurde, wird beendet.

```
bt pair <adresse>: das Kopplungsfenster öffnet
  Create Connection ─► Connection Complete ─► Authentication Requested
  Link Key Request ─► Negative Reply (nicht gekoppelt)
  IO Capability Request ─► NoInputNoOutput, kein OOB, General Bonding
  User Confirmation Request ─► Reply           (oder PIN Code Request ─► 0000)
  Link Key Notification ─► in der Tabelle behalten, /etc/bt-bonds geschrieben
  Authentication Complete ─► Set Connection Encryption ─► Encryption Change
  SDP: der HID-Dienst, die Device ID ─► HID Control (0x11) ─► HID Interrupt (0x13) ─► bt_hid_up
PS später gedrückt:
  Connection Request (gekoppelt) ─► Accept ─► Connection Complete ─► Authentication Requested
  Link Key Request ─► Reply mit dem Schlüssel ─► Authentication Complete ─► Verschlüsselung
  die L2CAP-Anfragen des Geräts für 0x11 und 0x13, bis dahin pending beantwortet, werden genommen ─► bt_hid_up
```

Wofür eine Verbindung ist: `BT_JOB_PAIR` und `BT_JOB_CONNECT` öffnen
die HID-Kanäle nach SDP selbst, `BT_JOB_IN`, ein Gerät, das sich selbst
verband, wartet, bis das Gerät sie öffnet. SDP läuft, wenn das
gekoppelte Gerät noch keinen Report-Deskriptor hat. Ein Vorgang der
Shell hat Schritte (`BT_OPS_PAGING` bis `BT_OPS_DONE` oder
`BT_OPS_FAILED` mit Grund und Code des Chips), eine Frist von 60 s für
ein Koppeln und 30 s für ein Verbinden, und einer läuft zur Zeit.

### Das Kopplungsfenster

| | Scan Enable | Connection Request eines nicht gekoppelten Geräts | IO Capability, User Confirmation, PIN Code Request | Link Key Notification eines neuen Geräts |
| --- | --- | --- | --- | --- |
| Fenster offen, 2 Minuten | Inquiry und Page Scan (3) | angenommen | NoInputNoOutput mit General Bonding; ja; 0000 | behalten |
| zu, ein Gerät gekoppelt | Page Scan (2) | abgelehnt, Grund 0x0F | negativ, Koppeln nicht erlaubt (0x18) | übergangen |
| zu, keines gekoppelt | keiner (0) | abgelehnt | negativ | übergangen |

Das Fenster öffnet mit `bt pair` und dem Koppeln des Programms und
schließt zwei Minuten nach dem letzten davon; das Log sagt beides. Ein
Debug-Schlüssel (Typ 3) wird nie behalten. Ein geänderter
Combination Key behält den Typ des Schlüssels, den er ersetzt.

### L2CAP

- Der Signalkanal (CID 1) liest jeden Befehl erst, wenn sein Kopf und
  seine Länge zu dem passen, was vom Rahmen übrig ist: Verbindungs- und
  Trennanfragen und -antworten, Konfiguration, Echo, Information (keine
  erweiterten Funktionen), Command Reject; ein Befehl der falschen Länge
  oder ein unbekannter Code wird als nicht verstanden abgelehnt, einer
  für einen Kanal, den es nicht gibt, als ungültige CID.
- Bis zu vier Kanäle je Verbindung, unser Bezeichner 0x0040 plus der
  Index der Verbindung mal vier plus der Platz des Kanals; nur Basic
  Mode, empfangen mit einer MTU von 672. Unsere Konfigurationsanfrage
  nennt die MTU allein; die der Gegenseite darf eine MTU von mindestens
  48 nennen, die wir höchstens senden, einen Flush Timeout, QoS und FCS;
  ein anderer Modus wird mit Basic Mode als unannehmbar beantwortet,
  eine MTU unter 48 mit 48, eine unbekannte Option, die kein Hinweis
  ist, als unbekannt. Eine MTU von uns, die sie ablehnen, wird mit ihrer
  noch einmal versucht, bis zu dreimal.
- Eine Kanalanfrage eines Geräts wird nur für HIDs Control (0x11) und
  Interrupt (0x13) genommen, von einem gekoppelten Gerät oder einem, das
  im Fenster koppelt, ein Kanal je Protokoll und Bezeichner; SDP wird
  nicht angeboten (PSM not supported), ein Gerät, das weder gekoppelt
  ist noch koppelt, bekommt einen Security Block. Bis die Verbindung
  verschlüsselt ist, lautet die Antwort „pending“ mit „authentication
  pending“.
- Ein Kanal, der 20 s zum Öffnen oder Schließen braucht, endet. Daten auf
  einem Kanal, der nicht offen ist, oder länger als unsere MTU, werden
  verworfen.

### SDP

Nachdem eine Verbindung verschlüsselt ist, wird ein gekoppeltes Gerät
ohne Report-Deskriptor über einen Kanal zu PSM 1 gefragt, eine Anfrage
zur Zeit, höchstens 15 s:

1. ein Service Search Attribute Request für den HID-Dienst (UUID
   0x1124) mit den Attributen 0x0100 (der Name des Dienstes) und 0x0206
   (die HID-Deskriptorliste), höchstens 600 Bytes je Antwort,
   fortgesetzt, solange die Antwort einen Continuation State trägt, bis
   zu 2048 Bytes insgesamt;
2. dasselbe für die Device ID (UUID 0x1200) mit dem Bereich 0x0201 bis
   0x0202, Hersteller und Produkt.

`sdp_de` liest ein Datenelement nur innerhalb seines Behälters: ein Typ
oder eine Größe, die die Spezifikation nicht kennt, oder eine Länge über
den Behälter hinaus beendet das Lesen. Der erste Report-Deskriptor (Typ
0x22) der Deskriptorliste bleibt beim gekoppelten Gerät, bei 1024 Bytes
abgeschnitten mit gesetztem `hid_cut`, der Name des Dienstes, wenn das
Gerät noch keinen hatte, und Hersteller und Produkt zu je zwei Bytes.
Eine Fehlerantwort, eine kaputte Antwort oder eine zu lange beendet
diese Anfrage; die Verbindung geht trotzdem weiter zu den HID-Kanälen.

### Die gekoppelten Geräte

`bt_bonds`, 8 Einträge `BtBond`: die Adresse, der Link Key und sein
Typ, die Class of Device, Hersteller und Produkt der Device ID, der Name
(48 Bytes, Bytes unter einem Leerzeichen werden `?`, ein am Ende
abgeschnittenes UTF-8-Zeichen entfällt), die Länge des Report-Deskriptors
(seine Bytes in `bt_bond_hid`, 1024 je Eintrag) und die Berichte seit dem
Start. `/etc/bt-bonds`, Besitzer das System mit den Bits 60:

```
tamxos bt bonds 1
dev 11:22:33:44:55:66 <32 Hex-Ziffern des Schlüssels> 04 002508 054c 09cc Wireless Controller
hid 05010905a101...
```

- `btc_bonds_load` liest sie in die Tabelle, sobald `/etc` eingehängt
  ist, auch nach einem Entsperren: ein schon gekoppeltes Gerät bleibt,
  eine Zeile, die sich nicht lesen lässt, wird übersprungen und gezählt
  (`bt` nennt sie), eine Datei mit einer anderen ersten Zeile wird nicht
  gelesen. Eine Tabelle, die vorher ein Gerät hielt, wird mit beiden
  zurückgeschrieben.
- `bt_pump` verlangt `BT_WANT_SAVE`, solange die Tabelle neuer als die
  Datei ist; `btc_bonds_write` schreibt sie über `etc_write`, sobald die
  Datei gelesen ist, und versucht es nach 30 s noch einmal, wenn es nicht
  ging. Der Puffer von 24 KiB wird nach jedem Lesen und Schreiben
  gelöscht.

### Für das Gamepad

[Das Gamepad](#das-gamepad) füllt `kernel/bt/hid.tmxl`; die
Verbindungsschicht ruft:

| Prozedur | Wann |
| --- | --- |
| `bt_hid_up(dev)` | beide HID-Kanäle des gekoppelten Geräts `dev` sind auf einer verschlüsselten Verbindung offen |
| `bt_hid_data(dev, intr, p, n)` | eine Nutzlast von `n` Bytes, höchstens 672, auf dem Interrupt-Kanal (`intr`) oder dem Control-Kanal; ein Bericht beginnt mit seinem HID-Kopf, 0xA1 für Eingabedaten |
| `bt_hid_down(dev)` | einer der Kanäle schloss oder die Verbindung endete |

Er könnte mit `bt_hid_send(dev, intr, p, n)` senden und findet den
Report-Deskriptor mit `bt_hid_descriptor(dev, &len)`; `bt_bonds[dev]`
hat Hersteller und Produkt (`BT_NO_DEV`, wenn das Gerät keine Device ID
hat) und zählt die Berichte für `bt`.

### Die Shell und das Programm

- Die Shell wartet auf `bt scan`, `bt pair <adresse>` und `bt connect`
  im Modus `SHELL_INPUT_BT`: `shell_pump` zeigt die gefundenen Geräte,
  sobald ihre Namen feststehen, die Schritte eines Vorgangs, sobald sie
  wechseln, und das Ende mit dem Prompt; q oder Strg+C beendet das
  Warten, eine SSH-Sitzung hält ihren Kanal so lange offen.
  Shell-Fenster des Desktops werden in diesem Modus gepumpt wie in dem
  von `top`.
- Das Programm Bluetooth führt `keymap`, `bt` und `bt list` in einem
  versteckten Bereich aus, alle 3 s neu, solange nichts anderes läuft,
  `bt scan` mit den Geräten, wie sie kommen, und die Vorgänge; es zeigt
  den Funkchip, die übrigen Sekunden des Fensters, die gekoppelten
  Geräte mit ihrem Zustand, die gefundenen, die nicht gekoppelt sind,
  die Knöpfe Ein oder Aus, Suchen, Koppeln, Verbinden, Trennen und
  Entfernen, aktiv, wo sie passen, und die letzte Zeile eines Vorgangs.
  Zeilen und Knöpfe wachsen im Handy-Modus.
- Es ist im Kernel eingebettet; `kernel_bt_icon` zeigt sein Symbol nach
  den sechs festen (und dem des Installers oder der Gäste), beschriftet
  mit `Blue-` und `tooth`, auf einer Platine mit einem Bluetooth-Knoten.

### Am Pi 400

Die Einrichtung antwortete mit Status 0, `bt` sagte `not connectable,
no device is paired`; `bt scan` fand in einem Haus ohne sichtbares Gerät
nichts und einen PC, dessen Bluetooth-Einstellungen offen waren, mit
seinem Namen und der Art `computer`; `bt pair` machte den Pi für 120 s
sichtbar, und das Fenster schloss nach zwei Minuten, Scan Enable wieder
keiner; der Compiler des Kernels auf dem Pi prüfte und startete das
Programm. Eine Tabelle mit einem gekoppelten Gerät in `/etc/bt-bonds`
wurde beim Start gelesen und schaltete Page Scan ein, `bt connect` zu
ihm lief in den Page Timeout (0x04), und `bt forget` schrieb die Datei
neu, Besitzer das System mit den Bits 60. Das Programm auf dem
Bildschirm des Pi fand den Controller des Handtests, aber beide
Versuche, ihn zu koppeln, liefen in den Page Timeout (0x04): Der
Controller war noch mit einem PC in der Nähe gekoppelt und laut dessen
Aufzeichnung zu der Zeit mit ihm verbunden. Koppeln, Verbinden und
Wiederverbinden eines Controllers warten auf den Handtest des
Meilensteins.

## Das Gamepad

ADR 0162 entscheidet diesen Teil. Die HID-Items und ihre Usages sind aus
der HID-Spezifikation 1.11 und ihren Usage-Tabellen verstanden, die
Berichte 0x01 und 0x11 des DualShock 4, seine Reihenfolge der Knöpfe und
dass Bericht 0x11 zwei Bytes später beginnt, aus Linux'
`drivers/hid/hid-sony.c` und `drivers/hid/hid-playstation.c`; nichts ist
kopiert (ADR 0119).

```
Interrupt-Kanal ─► bt_hid_data: gezählt, die letzten 64 Bytes behalten ─► 0xA1? ─► hp_read(map) ─► PadState, frisch, wenn er sich änderte
bt_pump: ein Pad frisch oder fort ─► BT_WANT_PAD
erster Kern: btc_pads ─► bt_pad_take ─► pad_post(PAD_SRC_BT, Platz): eine Nummer 0 bis 3 ─► pad_sink = desk_pad_in
desk: desktop_pad behält die Wörter des Pads ─► EV_PAD an das Programm des obersten Fensters, wenn es fragte (sys_pad)
```

### Welches Gerät ein Pad ist

`bt_hid_up` gibt einem gekoppelten Gerät einen von vier Plätzen
(`BtPad`), wenn `bt_pad_map` einen Weg findet, es zu lesen:

| Gerät | Gelesen nach | Knöpfe |
| --- | --- | --- |
| ein Deskriptor mit Feldern eines Pads | der Karte von `hp_parse` | in der Reihenfolge des DualShock 4, wenn die Device ID die von Sony ist (054c) oder der Deskriptor Bericht 0x11 als den des Herstellers erklärt, sonst in ihrer HID-Reihenfolge |
| kein brauchbarer Deskriptor, die Device ID von Sony | der Belegung des DualShock 4 | seine Reihenfolge |
| kein Deskriptor, die Klasse eines Gamepads oder Joysticks | der Belegung des DualShock 4 | seine Reihenfolge |
| alles andere (eine Tastatur, eine Maus) | – | – |

Ein fünftes Pad kommt ins Log und wird nicht gelesen. Das Log nennt,
wie ein Pad gelesen wird.

### Der Deskriptor

`hp_parse` läuft die Items einmal ab: globale (Usage Page, logisches
Minimum und Maximum, Report Size, ID und Count, Push und Pop vier tief),
lokale (Usages, bis zu 16 je Main-Item, die letzte wiederholt, oder ein
Bereich; eine Usage aus vier Bytes trägt ihre Page) und Main-Items
(Input, Collection, End Collection; Output und Feature fügen nichts
hinzu). Es behält jedes variable Eingabefeld einer gewollten Usage in
einer Application Collection eines Joysticks (0x04), Gamepads (0x05)
oder Multi-axis Controllers (0x08) der Generic-Desktop-Page, höchstens
48, mit seiner Report-ID, seinem Bit-Versatz, einer Größe von höchstens
32 Bits und seinem logischen Bereich, das Maximum vorzeichenlos gelesen,
wenn das Minimum nicht negativ ist; und für jede von höchstens 16
Eingabe-Report-IDs ihre Bits und ob sie Felder des Pads oder des
Herstellers (Page 0xFF00 und darüber) hat. Auffüllung, Arrays und Felder
außerhalb einer solchen Collection verschieben nur den Versatz.

| Usage | Wird |
| --- | --- |
| X, Y | der linke Stick |
| Z, Rz | der rechte Stick, wenn beide da sind; Rx und Ry sind dann die Trigger L2 und R2 |
| Rx, Ry | der rechte Stick, wenn nicht Z und Rz beide da sind |
| Bremse, Gaspedal (Simulation-Page 0xC5, 0xC4) | L2, R2 |
| Hat Switch | der Hat, acht Richtungen über einen logischen Bereich von 8 Werten, vier über 4, keine außerhalb |
| D-Pad hoch, runter, rechts, links (0x90 bis 0x93) | die Bits des Steuerkreuzes |
| Knopf 1 bis 28 | in der Reihenfolge des DualShock 4: Quadrat West, Kreuz Süd, Kreis Ost, Dreieck Nord, L1, R1, L2, R2, Share, Options, L3, R3, PS, Touchpad; sonst ist Knopf n bis 12 das Bit n - 1 und ab 13 das Bit n + 3, hinter dem Steuerkreuz |

Der Lauf endet früh, behält, was er fand, und setzt `cut` bei einem
abgeschnittenen Item, einem langen Item über das Ende, einer Report Size
über 255, einem Count über 4096, mehr als 48 Feldern oder 16 IDs oder
einem Bericht von mehr als 8192 Bits; eine Report-ID 0 oder über 255
verwirft den Deskriptor. Ein Lauf ohne Feld gehört zu keinem Pad.

### Die Berichte

`hp_read` liest einen Eingabebericht nach dem HID-Kopf 0xA1, seine ID
zuerst, wenn der Deskriptor IDs hat: jedes Feld dieser ID, dessen Bits
alle im Bericht liegen, vorzeichenerweitert, wenn sein Minimum negativ
ist, auf seinen Bereich begrenzt und auf den des Pads umgerechnet (ein
Bereich aus einem Wert liest die Mitte). Ein Bericht einer nicht
erklärten ID oder ohne Feld des Pads wird nicht gelesen und gezählt
(`not` in `bt`); einer, der nichts ändert, wird gelesen, aber nicht
weitergegeben. Trigger, die nur Knöpfe sind, lesen 0 oder 32767. Der
Hat setzt die Bits des Steuerkreuzes, Bits des Steuerkreuzes ohne Hat
ergeben ihn.

Die Belegung des DualShock 4, `hp_ds4`:

| Bericht | Bytes ab seiner ID |
| --- | --- |
| 0x01, mindestens 10 Bytes | 1 links x, 2 links y, 3 rechts x, 4 rechts y (0 bis 255), 5 der Hat in Bit 0 bis 3 (8 in Ruhe) mit Quadrat, Kreuz, Kreis und Dreieck in Bit 4 bis 7, 6 L1, R1, L2, R2, Share, Options, L3, R3, 7 PS in Bit 0 und der Klick des Touchpads in Bit 1, 8 L2, 9 R2 (0 bis 255) |
| 0x11, mindestens 12 Bytes | dasselbe ab Byte 3 |

Der Controller beginnt mit Bericht 0x01 und sendet 0x11 erst, nachdem
ein Feature-Bericht gelesen wurde; TamXOs liest keinen Feature-Bericht
(ADR 0162) und nimmt 0x11, wenn er kommt. Seine CRC wird nicht geprüft.

### Für Programme

| | |
| --- | --- |
| `SYS_PAD` 73 | `sys_pad(on)`: das Programm des Fensters nimmt die Gamepads, solange sein Fenster oben liegt; false ohne Fenster |
| `EV_PAD` 15, `a` | Knöpfe in Bit 0 bis 31 (`PAD_SOUTH` 1 bis `PAD_TOUCH` 0x20000), Hat in 32 bis 35, die Nummer des Pads in 40 bis 47, `PAD_STATE` 1 oder `PAD_GONE` 2 in 48 bis 55 |
| `EV_PAD` 15, `b` | links x, links y, rechts x, rechts y als vorzeichenbehaftete 16-Bit-Werte ab Bit 0, -32767 bis 32767, rechts und unten positiv |
| `EV_PAD` 15, `c` | L2 in Bit 0 bis 15, R2 in 16 bis 31, 0 bis 32767 |

Die Bits der Knöpfe folgen der Standardbelegung der Gamepad-API des W3C,
so kopiert die Laufzeit des Portals `buttons[k].pressed` eines Browsers
in Bit k ([wasm-design.md](wasm-design.md#das-gamepad)). `pad_axis(w, k)`
liest die k-te vorzeichenbehaftete Hälfte von `b` oder `c`. Der Desktop
behält die letzten Wörter jedes Pads: Ein Programm, das oben liegend
fragt, und ein Fenster, das fragte und wieder nach oben kommt, bekommt
sofort den Zustand jedes Pads, das da ist; ein Fenster, das nicht
fragte oder darunter liegt, bekommt nichts. Ein Pad, das fort ist,
sendet einmal `PAD_GONE`, und seine Nummer ist für das nächste frei.

### Die Shell

- `bt` ergänzt die Zeile eines verbundenen Gamepads um seine Nummer, wie
  seine Berichte gelesen werden und wie viele gelesen wurden und nicht:
  `gamepad 0 by its report descriptor with the DualShock 4's buttons,
  9120 read, 0 not`.
- `bt hid <adresse>` zeigt den Report-Deskriptor eines gekoppelten
  Geräts und seinen letzten Bericht (höchstens 64 Bytes, mit seiner
  ganzen Länge) als Hex, nie seinen Schlüssel.

### Am Pi 400 mit dem Gamepad

Der Nachbau des Handtests gab einen Report-Deskriptor von 442 Bytes, den
des DualShock 4: Bericht 0x01 von 9 Bytes mit X, Y, Z, Rz, dem Hat, 14
Knöpfen, einer Konstanten von 6 Bits, Rx und Ry, die Eingabeberichte
0x11 bis 0x19 des Herstellers, jeder mit einem Ausgabebericht, und 34
Feature-Berichte; `hidpad_test` hält ihn. Er sandte Bericht 0x01 in Ruhe
etwa 164-mal je Sekunde, ohne Feature-Abruf, und kam nach `bt
disconnect`, nach einem Neustart und auf PS von selbst zurück, ohne
kaputten, zu langen oder verlorenen Bericht.

## Bluetooth über USB

ADR 0163 entscheidet diesen Teil. Der USB-Transport von HCI ist aus der
Bluetooth Core Specification 5.4, Vol 4 Part B verstanden, die
Transfers des Klassentreibers und die Regeln für Nachbauten des Chips
von CSR aus Linux' `drivers/bluetooth/btusb.c`; nichts ist kopiert (ADR
0119).

```
xHCI ─► usb_done (Domäne usb) ─► Interrupt-Endpunkt ─► bth_put: Datensatz EVENT ─┐
                              └► Bulk-Endpunkt herein ─► bth_done: Datensatz ACL ─┤ btr_rx, 8 KiB, gemeinsam
bt_pump (Domäne bt) ─► btx_poll ─► ein H4-Empfänger je Art ─► bt_packet ◄─────────┘
bt_tr_send ─► btx_send ─► btr_tx, 8 KiB, gemeinsam ─► usb_poll ─► bth_pump ─► Befehl: Steuerendpunkt
                                                                         └► ACL: Bulk-Endpunkt hinaus
```

### Der Adapter

`usb_parse_config` treibt das erste Interface der Klasse e0, Unterklasse
01, Protokoll 01 in seiner Alternativeinstellung 0, das einen
Interrupt-Endpunkt herein und Bulk-Endpunkte herein und hinaus hat, als
Art `bluetooth`; das SCO-Interface daneben, derselben Klasse mit
isochronen Endpunkten, bleibt ungenutzt. Nach SET_CONFIGURATION öffnet
`bth_setup` die Endpunkte und gibt dem Adapter in `btr_dev` eine neue
Nummer, mit seinem Hersteller, seinem Produkt und dem bcdDevice des
Gerätedeskriptors. Ein zweiter Adapter wird mit `, another adapter is
used` aufgeführt und in Ruhe gelassen; ein Gerät der Klasse e0 ohne
beide Bulk-Endpunkte bleibt `device class e0, not used`.

| Endpunkt | Trägt | Transfers |
| --- | --- | --- |
| Steuerendpunkt | HCI-Befehle, die Klassenanfrage 0x20, bRequest 0, wIndex das Interface (Vol 4 Part B 2.2.1) | einer nach dem anderen über `xhci_control`, aus `usb_poll`; einen, den der Endpunkt ablehnt, zählt er |
| Interrupt herein | Ereignisse | 64 Bytes, die Funktion des Interfaces wie bei HID, aus `usb_poll` neu gestellt; nach drei Fehlern hintereinander ruht er wie eine Tastatur |
| Bulk herein | ACL-Daten | 1024 Bytes direkt in einen eigenen Puffer (`xhci_submit_bulk`), neu aus `usb_poll`; ein Fehler löst das Halt des Endpunkts am Gerät, drei hintereinander ruhen eine Sekunde |
| Bulk hinaus | ACL-Daten | ein Paket je Transfer, der nächste Datensatz, sobald er fertig ist; ein Befehl dahinter wartet |
| isochron (Interface 1) | SCO | nicht genutzt |

`xhci_submit_bulk` stellt einen Normal TRB direkt aus dem Puffer des
Aufrufers ein, der keine 64-KiB-Grenze kreuzt, und sein Ende kommt über
`xhci_done` wie das eines Interrupt-Transfers, die Daten herein für ein
Gerät ohne Kohärenz synchronisiert; ein Transfer je Endpunkt zur Zeit,
ein angehaltener Endpunkt vor dem nächsten zurückgesetzt, und das
synchrone `xhci_bulk` lehnt einen Endpunkt mit einem offenen ab. Die
zwei Puffer von 1024 Bytes des Klassentreibers beginnen bei einem
Vielfachen ihrer Größe, also kreuzt keiner eine 64-KiB-Grenze oder
teilt eine Cache-Zeile.

### Zwischen den Domänen

Die Domäne `bt` betritt keine andere Domäne, und `usb` betritt nicht
`bt`: Sie treffen sich in gemeinsamen Statics, gelesen und geschrieben
über Atomics.

| Static | Hält |
| --- | --- |
| `btr_dev` | die Nummer des Adapters, neu mit jedem Adapter und 0 vor dem ersten; ob er jetzt da ist; ob die Domäne `bt` seine Pakete nimmt (`open`); Hersteller << 32, Produkt << 16 und bcdDevice; gescheiterte Transfers; Befehle, die der Steuerendpunkt nicht nahm |
| `btr_rx` | Datensätze vom Adapter: Art (Ereignis oder ACL), Flags (der Transfer endete kurz), Länge, Bytes |
| `btr_tx` | Datensätze an den Adapter: Art (Befehl oder ACL), Länge, Bytes |

Ein Datensatz von höchstens 1028 Bytes, der nicht passt, wird verworfen
und gezählt. Bis die Domäne den Adapter nimmt, verwirft der
Klassentreiber seine Transfers, also lässt der Pi, dessen eigener Chip
der Transport ist, einen USB-Adapter ungenutzt. `btr_get` nimmt einen
Datensatz nur, wenn seine Länge in den Puffer des Aufrufers und in den
Ring passt; sonst leert es den Ring.

### Pakete aus Transfers

`btx_poll` reicht die Bytes jedes Datensatzes an einen Empfänger von H4,
einen für Ereignisse und einen für ACL-Daten, und setzt den Typ des
Pakets vor das erste Byte jedes Pakets, also gelten die Prüfungen von H4
wie an der UART: Ein Paket darf sich über Transfers erstrecken und ein
Transfer mehrere Pakete halten, so wie Linux' btusb sie liest; ein Paket
von mehr als 1028 Bytes wird nach seiner Länge übersprungen und gezählt
(`too long`). Ein kurzes Paket beendet einen USB-Transfer, also wird ein
Paket, das ein kurzer Transfer vor seiner Länge beendet, verworfen und
gezählt (`cut off`), und der nächste Transfer beginnt wieder ein Paket.

### Der Start und das Schalten

| | UART | USB |
| --- | --- | --- |
| `bt_start` | ab `BT_ON` low | ab HCI Reset, der Ring der Datensätze geleert |
| die Rate | 115200, dann die des Knotens | keine |
| Read Local Version | der Patch nach der Unterversion | `bt_tr_ver`: was der Adapter ist, mit seinen IDs und seinem Release geloggt |
| der Patch | für Broadcom (15), Cypress (305) und Infineon (9) | auch nur für diese Hersteller, also keiner für einen Chip von CSR |
| die Adresse der Platine | Write BD_ADDR aus dem Gerätebaum | keine, die eigene des Adapters |
| `bt off` | `BT_ON` low | HCI Reset, der die Verbindungen und die Scans beendet (Vol 4 Part E 7.3.2), denn der Strom des Adapters bleibt |
| `bt on` | ab `BT_ON` low | ab HCI Reset |

Das Log sagt nach der Version `bt: usb adapter 0a12:0001 release 8891,
a CSR chip` und am Ende `bt: ready over USB, address …`; `bt` sagt `on,
ready over USB` und die Zeile des Adapters, und seine Zähler nennen `cut
off` und `usb errors`.

### Der erste Kern

`bt_boot` läuft, nachdem die Platten eingehängt sind, also nach dem
USB-Scan von `input_init`: Auf einem Rechner ohne Bluetooth-Knoten nimmt
es den Adapter, den der Scan fand (`btc_usb_watch`), mit
`BTC_NODE_USB`, was `bt_board` wahr macht und das Symbol des Desktops
zeigt, lädt dann `/etc/bt-bonds`, startet den Chip oder setzt ihn
zurück, wie `/etc/bt` sagt, und pumpt den Start mit `usb_poll`, bis er
endet. Die Hauptschleife ruft `bt_poll_first` nach `input_poll` auf,
also erreicht ein Transfer, den `usb_poll` nahm, den Stack und den
Desktop in derselben Runde. `bt_poll_first` sendet sofort, was der
Stack für den Adapter ließ (`bth_pump`), nimmt einen später
eingesteckten Adapter und lässt einen abgezogenen los: `bt_detach`, die
Pads enden für die Pad-Schicht, und `bt` sagt `no Bluetooth chip, the
usb adapter was unplugged`. Das Symbol eines späteren Adapters wartet
auf den nächsten Start. Das zweite `bt_boot` nach einem Entsperren
nimmt das Aus von `/etc/bt` und die gekoppelten Geräte, wie am Pi.

### Nachbauten

0a12:0001 sind die IDs von CSR, die viele Sticks mit dem Chip eines
anderen Herstellers tragen. `btx_clone` beurteilt einen Adapter dieser
IDs nach seinem Read Local Version und seinem bcdDevice mit den Regeln
von Linux' btusb:

| Ein echter Chip von CSR | sonst |
| --- | --- |
| nennt CSR (10) als Hersteller | ein Nachbau: `its maker is not CSR` |
| gibt seinen Firmware-Build als HCI-Revision und als LMP-Unterversion | ein Nachbau: `its HCI revision is not its LMP subversion` |
| hat einen Build, den CSR für die Bluetooth-Version machte, die er angibt: 1.1 bis 0x034e, 1.2 bis 0x0529, 2.0 bis 0x0c5c, 2.1 bis 0x1899, 4.0 bis 0x22bb | ein Nachbau: `its firmware is older than the Bluetooth version it claims` |
| ist nicht Release 0134 mit Build 0x0c5c und Bluetooth 2.0, das die übrigen besteht | ein Nachbau: `release 0134 with firmware 0x0c5c` |

Was Linux für einen Nachbau tut, und was TamXOs tut:

| Linux' btusb | TamXOs |
| --- | --- |
| überspringt Read und Delete Stored Link Key | sendet sie nie: Die Schlüssel liegen in `/etc/bt-bonds` |
| überspringt Read und Write Default Erroneous Data Reporting, das Clear All von Set Event Filter, Read Voice Setting, Read Page Scan Type | sendet sie nie |
| versetzt den Adapter einmal in Suspend, denn manche Nachbauten (ein Barrot 8041a02 mit Release 0134, ein Chip mit Release 7558) geben vorher keine Bulk-Daten | nicht getan: Der xHCI-Treiber versetzt keinen Port in Suspend; ein solcher Nachbau findet Geräte, kann sie aber nicht koppeln, und `bt` nennt ihn einen Nachbau |
| sendet HCI Reset beim Schließen für einen Chip von CSR unter Release 0x117 | sendet HCI Reset bei jedem `bt off` |

Adapter, deren Chips zuerst die Firmware ihres Herstellers wollen, wie
die von Intel und Realtek, bekommen keine über USB.

### Am Lenovo

Der Adapter an xHCI-Port 3 ist ein CSR8510 A10: Hersteller 10, HCI 6
(4.0) Revision 0x22bb, LMP 6 Unterversion 0x22bb, Release 8891, der
Build 8891 (0x22bb) an allen drei Stellen, nach den Regeln von Linux ein
echter Chip von CSR. Seine Einrichtung kam beim ersten Mal hoch; der
Start und die Einrichtung danach antworteten mit Status 0, `bt scan`
fand einen PC in der Nähe mit seinem Namen und der Art `computer`, `bt
off` und `bt on` schalteten ihn, auch über einen Neustart mit
`/etc/bt`, und `bt pair` öffnete das Kopplungsfenster. Am Lenovo
gebaut, glich das Image Byte für Byte dem des Seeds. Koppeln und Spielen mit dem
Controller warten auf den Handtest des Meilensteins.

## Tests

| Test | Prüft |
| --- | --- |
| `kernel/bt/tests/h4_test.tmxl` | Pakete nach Müll, Datenpakete, eines zu lang übersprungen, das größte behalten; Ereignisse vollständig, abgeschnitten, zu lang, mit anderem Code; Version, Adresse, Name; ein gepackter Befehl |
| `kernel/bt/tests/bcm_test.tmxl` | ein Patch aus Write RAM und Launch RAM; Dateien abgeschnitten, mit anderem Befehl, mit falsch platziertem oder zu langem Launch RAM, leer, zu groß; die Unterversionen, die Hersteller, die Rate |
| `kernel/bt/tests/piconf_test.tmxl` | der heutige Text Wort für Wort; jede frühere Fassung erkannt und mit ihrem Kernelnamen ersetzt; Dateien, die ein Byte, ein Zeilenende, eine Zeile oder die fehlende Kernel-Zeile ändert; der Plan für eine fehlende Datei und für eine `config.bak`, die denselben Text oder einen anderen hält |
| `kernel/bt/tests/bt_test.tmxl` | der Start über einen Transport des Tests mit und ohne Patch, das Halten, die Raten, die Adresse; keine Antwort, eine Ablehnung, ein Hardware Error, ein beschädigter Patch, `BT_ON` nicht geschaltet, ein Transport, der nichts nimmt, eine Rate, die die UART nicht kann, aus während des Ladens; der Ring durch H4 über sein Ende; der Teiler |
| `kernel/bt/tests/link_test.tmxl` | über den Controller von `radio.tmxl`: die Einrichtung; ein nicht gekoppeltes Gerät außerhalb des Fensters abgelehnt mit seinen Fragen; ein Koppeln mit Secure Simple Pairing bis zum Schlüssel, Verschlüsselung, SDP mit Fortsetzung, beide HID-Kanäle und ein Bericht; kein Schlüssel im Log; das Fenster schließt; ein Trennen; das Gerät verbindet sich mit seinem Schlüssel zurück, sein Kanal pending bis zur Verschlüsselung; Vergessen; eine Inquiry der drei Arten mit Namen; ein Koppeln mit PIN; gescheitertes Pagen und Authentisieren; ein Debug-Schlüssel; die ACL-Puffer; ein Hardware Error |
| `kernel/bt/tests/l2cap_test.tmxl` | ACL der falschen Länge oder ohne Verbindung, zu kurze Anfänge, Fortsetzungen ohne Anfang oder über ihren Rahmen, ein zu langer Rahmen; Befehle abgeschnitten, länger als ihr Rahmen, der falschen Länge, unbekannt, zwei in einem Rahmen; Verbindungsanfragen für SDP, von einem falschen Kanal, nicht gekoppelt, doppelt; Konfigurationsoptionen jeder Art und kaputte; eine MTU noch einmal versucht; Daten nicht offen oder zu lang; Trennen, ein Reject, eine Zeitüberschreitung; pending im Fenster |
| `kernel/bt/tests/sdp_test.tmxl` | Datenelemente jeder Art und Größe und solche, die es nicht gibt, Längen über die Bytes hinaus; die Anfragen; Antworten ganz, der falschen Länge, einer anderen Transaktion, Fehler, Zahlen und Fortsetzungen über die PDU hinaus; HID-Einträge und Device IDs, kaputte Verschachtelungen |
| `kernel/bt/tests/usb_test.tmxl` | der USB-Transport über die Ringe: der Adapter nach seiner Nummer genommen; der Start ohne `BT_ON` ab HCI Reset bis bereit, was der Ring vorher hielt, verworfen, ein Ereignis in zwei Transfers und eines in vier, kein Patch für einen Chip von CSR; ein Paket, das ein kurzer Transfer abschneidet, ein zu langes ACL-Paket über zwei Transfers übersprungen, zwei in einem Transfer; `bt off` mit seinem HCI Reset; ein Adapter, der ging; ein voller Ring, ein Datensatz über sein Ende; `btx_clone` mit einem echten Chip, einem neueren Build, Release 0100 und Nachbauten nach Hersteller, Revision, Builds und Release 0134 |
| `kernel/tests/bthci_test.tmxl` | der Klassentreiber über einen nachgebauten Bus: Interface 0 des Adapters mit seinen drei Endpunkten, nicht sein SCO-Interface; Ereignisse und ACL-Daten herein als Datensätze, markiert, wenn kurz, keine, bevor die Domäne den Adapter nimmt; Befehle als Klassenanfrage mit dem Interface, einer abgelehnt; ACL-Daten hinaus einer nach dem anderen mit einem Befehl dahinter; ein Fehler mit gelöstem Halt, die Ruhe nach dreien; ein Transfer, den der Controller nicht nimmt; abgezogen und wieder eingesteckt; ein zweiter Adapter; ein Gerät der Klasse e0 ohne Bulk-Endpunkte |
| `kernel/bt/tests/dev_test.tmxl` | Adressen als Text, die Arten, bereinigte Namen, die Datei geschrieben und zurückgelesen, Zeilen, die sich nicht lesen lassen, eine andere erste Zeile, ein neuntes Gerät, eine Tabelle mit der Datei vereinigt, ein vergessener Schlüssel gelöscht |
| `kernel/tests/hidpad_test.tmxl` | der Deskriptor des DualShock 4 und der des Nachbaus von 442 Bytes abgelaufen; Berichte 0x01 und 0x11 nach dem Deskriptor und nach der festen Belegung gleich, mit und ohne die Reihenfolge des DualShock 4; ein Joystick ohne IDs mit vorzeichenbehafteten und 16-Bit-Achsen, einem Hat mit vier Richtungen, Bremse, Gaspedal und 16 Knöpfen; Deskriptoren abgeschnitten, mit einem langen Item, einer Report-ID 0, zu großer Size, Count und zu großem Bericht, 60 Feldern, 17 IDs, Push und Pop über ihre Tiefe, Feldern außerhalb einer Collection eines Pads und einem Array; Berichte abgeschnitten, zu lang, einer nicht erklärten ID, leer, mit dem Hat in Ruhe, ein Bereich aus einem Wert; die Wörter von `EV_PAD`, Hat und Steuerkreuz, die Nummern des ersten Kerns |
| `kernel/bt/tests/hid_test.tmxl` | welches gekoppelte Gerät ein Pad ist und wie es gelesen wird, nach Deskriptor und Device ID, nach der Klasse ohne Deskriptor, eine Tastatur und eine Maus keins; eine Änderung, die einmal auf den ersten Kern wartet, derselbe Bericht noch einmal, der Control-Kanal, ein Bericht ohne den Kopf der Eingabe, abgeschnitten oder einer nicht erklärten ID; Bericht 0x11; das Ende eines Pads einmal genommen, zurück, bevor es genommen war; ein fünftes Pad; die Kopie für `bt hid` |
| `kernel/tests/xhci_test.tmxl` | `xhci_submit_bulk`: ein Transfer, den das Gerät hält, offen, ein zweiter und ein synchroner abgelehnt, seine Bytes im Puffer, kurz, hinaus, ein Stall und das Zurücksetzen vor dem nächsten, keiner über 64 KiB, ohne Bytes oder ohne Bulk-Ring |
| `kernel/tests/shell_test.tmxl` 268, 269, 270 | `bt` ohne Chip, die Usage; mit dem Controller des Tests `bt list`, `bt scan` wartet und zeigt, q, `bt pair` mit und ohne Adresse und ein Scheitern, `bt connect`, `bt forget`, das Fenster in `bt`, ein Benutzer, der kein Admin ist; `bt hid` mit und ohne Deskriptor und Bericht, eines nicht gekoppelten Geräts, ohne Adresse; ein verbundenes Gamepad in `bt` mit seiner Nummer, sein Ende gibt sie frei; ein USB-Adapter, erst genommen, wenn der Boot-Schritt lief, `bt` beim Start ab HCI Reset mit seinen IDs, bereit über USB mit dem Chip und was der Adapter ist, abgezogen, und der nächste genommen |
| `kernel/tests/desktop_test.tmxl` 83b | `EV_PAD` an kein Programm, bevor eins fragte, jedes Pad beim Aufruf, jede Änderung, nichts an ein oberes Fenster, das nicht fragte, die Zustände wieder oben, das Ende eines Pads, keins danach, eine Nummer jenseits der Pads |
| `kernel/tests/apps_test.tmxl` 17 | wie das Programm `bt`, `bt list` und `bt scan` liest |
| `kernel/tests/desktop_test.tmxl` 63e | das Symbol von Bluetooth, seine Beschriftung, sein Start und sein Schlüssel in `~/.desktop` |

| die `sdcard`-Tests des Seeds | `config.txt` ohne `disable-bt`, derselbe Text wie in `piconf_test` |
| `scripts/pi-boot-test.ps1` | QEMUs raspi4b: der Knoten, sein Interrupt und `BT_ON`, die Patches auf der Karte, `bt` (QEMUs Mailbox schaltet keine Leitung des Expanders, also scheitert der Start beim Einschalten); eine ältere `config.txt` beim nächsten Start ersetzt, als `config.bak` behalten, jede andere Datei von `/boot` wie vorher |
| `scripts/pi-loop-test.ps1` | die `config.txt` des Netzboot-Ordners ohne `disable-bt`, ein Patch über TFTP |
| der echte Pi 400 | der Chip mit und ohne Patch, die Konsole auf der Mini-UART, die `config.txt` der Karte des Nutzers ersetzt; die Einrichtung nach dem Start, `bt scan`, das Kopplungsfenster, das Programm geprüft und gestartet |
| der Lenovo | der Adapter von CSR als Art `bluetooth`, sein Start über USB, was er ist, die Einrichtung nach dem Start, `bt scan`, `bt off` und `bt on`, das Kopplungsfenster |

Jede Regel des Kopplungsfensters, der Schlüssel, der Verschlüsselung vor
HID und der Längen fremder Eingaben wurde einmal absichtlich gebrochen,
28 Änderungen insgesamt, und jede ließ ihren Test scheitern. Ebenso jede
Regel des Gamepad-Teils, 29 Änderungen: die abgeschnittenen Items,
Größen, Counts, Bits, Felder, IDs und Collections des Deskriptors, die
Längen und IDs der festen Belegung, ein Feld außerhalb seines Berichts,
ein Bereich aus einem Wert, der Kopf der Eingabe, der Interrupt-Kanal,
das Ende eines Pads, das fünfte Pad, die Kopie des letzten Berichts und
welches Fenster `EV_PAD` bekommt. Ebenso jede Regel von Bluetooth über
USB, 38 Änderungen: der Start ab HCI Reset, der beim Start geleerte
Ring, der Reset von `bt off`, der Patch nach Hersteller, das Abschneiden
und das Überspringen eines Pakets, nichts gesendet, wenn der Adapter
ging, der Adapter nach seiner Nummer genommen, jede Regel von
`btx_clone`, ein voller Ring, die Zeile des bereiten Chips; `open` des
Klassentreibers, die Markierung kurzer Transfers, die Länge des
Ereignis-Transfers, die Anfrage des Befehls und ihr Zähler, ACL-Daten
hinaus einer nach dem anderen, das gelöste Halt, die Ruhe, der Adapter,
der ging, der zweite Adapter, die verlangten Bulk-Endpunkte, die
weitergeleiteten Abschlüsse, der Name der Art; der Puffer von
`xhci_submit_bulk`, ein Transfer je Endpunkt, der synchrone daneben
abgelehnt, die 64-KiB-Grenze, die Ereignisse der Bulk-Ringe; das Warten
des ersten Kerns auf den Boot-Schritt, der losgelassene Adapter, die
Zeile der Shell für einen abgezogenen Adapter.
