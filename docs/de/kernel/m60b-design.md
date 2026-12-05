# M60b – virtio-net für den Gast

ADR 0087 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.47.0, die zweite Hälfte von M60 in Roadmap 5: Der Linux-Gast von M60a
(`docs/kernel/m60a-design.md`) bekommt eine Netzwerkkarte, virtio-net
auf demselben Bus und Transport, über eine Brücke an die Netzwerkkarte
von TamXOs angeschlossen, unter einer eigenen MAC-Adresse des Gasts.
Der Gast macht sein eigenes DHCP, erreicht das Internet, holt ein
Debian-Paket auf seine Platte, führt es aus und findet es nach einem
Neustart wieder.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/virt/guest.tmxl` | der Record `VmNet` (`mac`, `tap`, `rx_frames`, `tx_frames`, `rx_dropped`, `tx_dropped`) als `Guest.net` |
| `kernel/virt/vmnet.tmxl` | virtio-net: die Features und die Konfiguration (`vmnet_config`), der Sendeweg (`vmnet_kick`, `vmnet_send`, `vmnet_gather`), der Empfangsweg (`vmnet_poll`, `vmnet_room`, `vmnet_scatter`), `vmnet_dev` |
| `kernel/net/vmtap.tmxl` | die Taps: die geteilten Ringe (`VmTap`, `vmtap_slots`), `vmtap_open`, `vmtap_close`, `vmtap_input`, `vmtap_recv`, `vmtap_pending`, `vmtap_send`, `vmtap_stats`, `vmtap_open_count`, `vmtap_is_open`, `vmtap_test_push` |
| `kernel/net/nic.tmxl` | die neunte Operation von `nic_use`, `promisc: proc(bool) in net`; `nic_promisc`, `nic_promisc_state` |
| `kernel/net/virtio_net.tmxl` | die Steuerwarteschlange (`virtio_net_ctrl_setup`, `virtio_net_ctrl`), `virtio_net_promisc`; jeder Portzugriff über die Hooks `virtio_io_read`, `virtio_io_write`, das Log über `virtio_log` |
| `kernel/net/e1000.tmxl`, `igb.tmxl` | `e1000_promisc`, `igb_promisc`: UPE und MPE in RCTL |
| `kernel/net/rtl8169.tmxl` | `rtl_promisc`, `rtl_rx_accept`: AcceptAllPhys in RxConfig, über die zweite Einrichtung erhalten |
| `kernel/net/net.tmxl` | `vmtap_input` vor `net_rx_hook` in `net_poll`; die Zeile `taps N promisc on\|off` in `net_status_text` |
| `kernel/net/config.tmxl` | `net_mac_copy`: die MAC von TamXOs für Code außerhalb von `net` |
| `kernel/virt/vmpci.tmxl` | das Netzgerät nach der Konsole in `vmpci_setup`; `vmpci_features` |
| `kernel/virt/vmvirtio.tmxl` | Konfiguration und Benachrichtigung der Netzart gehen an `vmnet_config` und `vmnet_kick` |
| `kernel/virt/vmint.tmxl` | `vmint_poll` ruft zuerst `vmnet_poll` |
| `kernel/virt/vm.tmxl` | `vm_net_mac`, der Tap, in `vm_start_linux` geöffnet und in `vm_end` geschlossen, `VM_START_NO_TAP` |
| `kernel/virt/shellvm.tmxl` | `net <MAC> rx N tx N` in der Liste, `shell_vm_put_mac`, `vm: no free tap` |
| `docker/guest/make-guest.sh` | die Module der Karte, die Netz-Applets, das udhcpc-Skript, Debians Lader und C-Bibliothek |
| `kernel/virt/tests/vmnet_test.tmxl`, `kernel/net/tests/vmtap_test.tmxl`, `kernel/tests/virtio_net_test.tmxl` | Host-Tests der neuen Teile |
| `kernel/virt/tests/vmpci_test.tmxl`, `vmvirtio_test.tmxl`, `vmint_test.tmxl`, `e1000_test.tmxl`, `igb_test.tmxl`, `rtl_test.tmxl`, `shell_test.tmxl` | die Ergänzungen der bestehenden Tests |
| `scripts/vm-linux-test.ps1` | der Netzabschnitt auf `tamxos-next` |

## Das Gerät

Der Bus von M60a setzt das Netzgerät hinter die Konsole: Mit Platte
hält der Bus die Platte auf Platz 1, die Konsole auf 2 und die
Netzwerkkarte auf 3; ohne Platte die Konsole auf 1 und die Karte auf 2.
Ihr Header trägt die Legacy-Geräte-Id `0x1000`, die Klasse `0x020000`
und die Subsystem-Id 1; sie hat zwei Warteschlangen zu 128 Einträgen
(`vmpci_queues`), 0 Empfangen und 1 Senden, eine MSI-X-Seite und eine
INTx-Leitung wie die anderen Geräte.

### Features und Konfiguration

Das Gerät bietet `VMNET_FEATURES` = `0x10020` an (`vmpci_features`
setzt es in `vmpci_add`): `VIRTIO_NET_F_MAC` (Bit 5) und
`VIRTIO_NET_F_STATUS` (Bit 16), sonst nichts – keine Prüfsummen- oder
Segmentierungs-Offloads, keine zusammenführbaren Empfangspuffer, keine
Steuerwarteschlange. Die Konfiguration liest die MAC in den Bytes 0 bis
5 (`g.net.mac`) und den Status in den Bytes 6 und 7: 1, Verbindung
steht; alles danach liest 0. Ein Interrupt für eine geänderte
Konfiguration wird nicht ausgelöst, da die Verbindung für den Gast nie
abreißt.

### Der Header

Ohne zusammenführbare Puffer steht vor jedem Frame der Legacy-Header
von 10 Bytes (`VMNET_HEADER`): Flags, GSO-Typ, Header-Länge, GSO-Größe,
Prüfsummenbeginn und Prüfsummen-Offset. Das Gerät schreibt ihn vor
jedem empfangenen Frame ganz mit Nullen und übergeht ihn vor jedem
gesendeten, da es keine Offloads nimmt.

### Senden

Eine Benachrichtigung von Warteschlange 1 führt `vmnet_kick` auf dem
Kern des Gasts im Austritt aus, höchstens `size` Ketten. Für jede Kette
sammelt `vmnet_send` die für das Gerät lesbaren Bytes (`vmnet_gather`,
Header und Frame, höchstens `VMNET_BUF` 1546 Bytes) in einen Puffer auf
dem Stack, überspringt den Header und reicht den Frame an
`vmtap_send(g.net.tap - 1, ...)`, das `net` betritt und
`link_send_frame` ruft. Die Kette geht mit benutzter Länge 0 zurück und
bekommt ein `vmvirtio_interrupt`. `tx_frames` zählt einen Frame, den
der Tap nahm; `tx_dropped` zählt einen, wenn der Gast keinen Tap hat,
der Frame kürzer als 14 oder länger als 1536 Bytes ist, die Kette
abgebrochen oder nicht lesbar ist oder der Tap den Frame ablehnt (die
Verbindung ist unten).

### Empfangen

`vmnet_poll(g)` bewegt Frames aus dem Tap des Gasts in seine
Empfangswarteschlange. Es tut nichts, solange der Gast keinen Tap und
kein Netzgerät hat, der Treiber DRIVER_OK (Statusbit 2, Wert 4) nicht
gesetzt hat oder die Warteschlange keinen Ring hat. Solange
`vmtap_pending` gilt und eine Kette verfügbar ist, nimmt es die Kette,
legt den Null-Header und den Frame aus `vmtap_recv` in einen Puffer auf
dem Stack und schreibt beide der Reihe nach in die für das Gerät
schreibbaren Deskriptoren der Kette (`vmnet_scatter`); die Kette geht
mit benutzter Länge 10 plus Länge des Frames zurück und zählt
`rx_frames`. Eine Kette, die für den Frame zu kurz ist (`vmnet_room`),
oder eine in nicht abgebildetem Gastspeicher geht mit Länge 0 zurück
und zählt `rx_dropped`; der Frame ist verloren. Liefert `vmtap_recv`
doch nichts (ein anderer Kontext hält die Probiersperre des Lesers),
wird die Kette zurückgelegt (`last_avail - 1`), für die nächste
Abfrage. Ein Interrupt je Abfrage, wenn sich etwas bewegte.

`vmnet_poll` läuft oft und aus jedem Kontext: zuerst in jedem
`vmint_poll`, also auf dem Kern des Gasts vor jedem Eintritt und auf
dem ersten Kern in `proc_halt_wakes` für einen haltenden Gast; und aus
`vmnet_kick`, wenn der Gast Warteschlange 0 benachrichtigt, weil er
Puffer hinzufügte. Den Interrupt, den es auslöst, gleicht dasselbe
`vmint_poll` ab, also macht ein Frame für einen haltenden Gast
`vmint_pending` wahr, und der erste Kern weckt den Gast, höchstens 1 ms
zu spät.

### Die Zähler

| Feld | Zählt |
| --- | --- |
| `VmNet.rx_frames` | Frames, die in die Empfangswarteschlange des Gasts gelegt wurden |
| `VmNet.rx_dropped` | Frames aus dem Tap, die keine Kette aufnehmen konnte |
| `VmNet.tx_frames` | Frames, die der Tap an die Karte reichte |
| `VmNet.tx_dropped` | Sendeketten, die nicht gesendet wurden |
| `VmTapStats.received` | Frames, die in den Ring des Taps gelegt wurden |
| `VmTapStats.dropped` | Frames, die der Ring ablehnte (voll, oder länger als 1536), und Frames, die länger als der Puffer des Lesers sind |
| `VmTapStats.sent` | Frames, die der Tap sendete |

`vm` zeigt `rx_frames` und `tx_frames`.

## Die Taps

`kernel/net/vmtap.tmxl` hält `VMTAP_SLOTS` (4) Taps im `shared`-Static
`vmtap_slots`. Ein `VmTap` hat `used` (offen, solange 1), `reading` (die
Probiersperre des Lesers), `head` und `tail` (seit dem Start gezählte
Frames, der Platz ist die Zahl modulo `VMTAP_RING`), die drei Zähler,
alle über Atomics erreicht, dann die MAC, 64 Längen und 64 × 1536
Bytes (`VMTAP_RING`, `VMTAP_FRAME`). Neue Felder von `VmTap` und
`VmNet` werden nur angehängt, wie bei den anderen Records des Gasts.

| Prozedur | Kontext | Was |
| --- | --- | --- |
| `vmtap_open(mac)` | `thread` | lehnt eine Gruppenadresse ab; nimmt in `enter net` (`vmtap_open_in`) den ersten geschlossenen Tap, setzt die MAC, leert den Ring (`tail <- head`), nullt die Zähler, öffnet ihn und ruft `nic_promisc(true)`, wenn er der erste ist; der Index oder `VMTAP_NONE` |
| `vmtap_close(t)` | `any` | schließt in `enter net` (`vmtap_close_in`) den Tap, leert den Ring und ruft `nic_promisc(false)`, wenn er der letzte war |
| `vmtap_input(frame, len)` | `net` | der Erzeuger, siehe unten |
| `vmtap_recv(t, dst, max)` | `any` | der Verbraucher: der nächste Frame nach `dst` kopiert, seine Länge oder 0 |
| `vmtap_pending(t)` | `any` | ein Frame wartet |
| `vmtap_send(t, frame, len)` | `any` | lehnt einen Frame unter 14 oder über 1536 Bytes und einen geschlossenen Tap ab; in `enter net` (`vmtap_send_in`) `link_send_frame`, solange `nic_link_up` gilt; zählt `sent` |
| `vmtap_stats(t, out)` | `any` | die drei Zähler |
| `vmtap_test_push(t, frame, len)` | `any` | legt einen Frame in den Ring, wie es die Pumpe täte, für Host-Tests |

Öffnen und Schließen laufen in `net`, also trifft die Pumpe nie einen
halb angelegten oder halb abgebauten Tap.

### Der Erzeuger

`net_poll` reicht jeden Frame, den `nic_recv` liefert, vor
`net_rx_hook` an `vmtap_input` und überspringt den Hook, wenn es true
liefert. `vmtap_input` sieht auf die Zieladresse: Eine Gruppenadresse
(Bit 0 von Byte 0, also Broadcasts und Multicasts) kommt in jeden
offenen Tap, und der Stapel bekommt sie auch; ein Unicast kommt in den
Tap, dessen MAC er nennt, und dann bekommt der Stapel ihn nicht; jeder
andere Unicast geht allein an den Stapel, wo die Frames der
Promiscuous-Karte für andere Maschinen als `drops not-us` enden. Das
Ablegen eines Frames (`vmtap_put`) kopiert ihn in den Platz bei `head`,
speichert seine Länge und bewegt dann `head` mit einem atomaren
Schreiben, also sieht der Verbraucher einen ganzen Frame; ein voller
Ring (64 Frames zwischen tail und head) oder ein Frame über 1536 Bytes
wird verworfen und gezählt. Nur die Pumpe legt Frames ab, und es läuft
immer nur eine Pumpe (`net_pumping`), also hat jeder Ring einen
Erzeuger.

### Der Verbraucher

`vmtap_recv` nimmt die Probiersperre `reading` mit einem atomaren
Compare-and-Swap und liefert 0, wenn ein anderer Kontext sie hält: Der
Kern des Gasts und der erste Kern, der einen haltenden Gast abfragt,
können denselben Gast zugleich abfragen, und der Ring hat nur für einen
Verbraucher Platz. Mit der Sperre liest es den Frame bei `tail`,
kopiert ihn, wenn er in `max` Bytes passt (sonst zählt es ihn als
verworfen und geht zum nächsten), bewegt `tail` und gibt die Sperre
zurück. Nur `vmtap_recv` leert einen Ring.

## Die Karte im Promiscuous-Modus

`nic_use` nimmt `promisc: proc(bool) in net` als neuntes Argument;
`nic_take` reicht die eigene jedes Treibers, und eine Karte ohne
Treiber behält `nic_promisc_none`, das nichts tut. `nic_promisc(on)`
hält in `nic_promisc_on` fest, was verlangt wurde, und ruft die
Operation; `nic_promisc_state` liefert, was verlangt wurde, nicht, was
die Karte tat. `nic_use` setzt es auf false zurück.

| Karte | `promisc(true)` | `promisc(false)` |
| --- | --- | --- |
| virtio-net | `VIRTIO_NET_CTRL_RX_PROMISC` mit Daten 1 auf der Steuerwarteschlange | dasselbe mit Daten 0 |
| e1000 (`e1000_promisc`) | RCTL gelesen, UPE (0x8) und MPE (0x10) gesetzt, zurückgeschrieben | UPE gelöscht; MPE bleibt, da die Einrichtung es beim Start setzt |
| igb (`igb_promisc`) | wie die e1000 | wie die e1000 |
| RTL8111/8168, RTL8125 (`rtl_promisc`) | AcceptAllPhys (0x01) in RxConfig neben `RTL_RX_ACCEPT` gesetzt | AcceptAllPhys gelöscht |

Der Empfänger bleibt die ganze Zeit eingeschaltet. `rtl_hw_start`
schreibt `rtl_rx_accept()`, also behält die zweite Einrichtung der
RTL8168G, sobald ihre Verbindung steht, den Promiscuous-Modus
(`rtl_promisc_on`).

### Die Steuerwarteschlange von virtio-net

Der Treiber nimmt `VIRTIO_NET_F_CTRL_VQ` (Bit 17) und
`VIRTIO_NET_F_CTRL_RX` (Bit 18) nur, wenn das Gerät beide anbietet, und
dann richtet `virtio_net_ctrl_setup` Warteschlange 2 als
Steuerwarteschlange auf einer eigenen Arena (36 KiB) ein; eine Größe
unter 3 oder über 1024 lässt die Warteschlange aus.
`virtio_net_ctrl(class, cmd, data)` legt eine Kette aus drei
Deskriptoren an – den Header von 2 Bytes (Klasse, Befehl), das
Datenbyte und ein für das Gerät schreibbares Ack-Byte, vorbelegt mit
`0xFF` –, benachrichtigt Warteschlange 2 und fragt den benutzten Ring
bis zu `VIRTIO_CTRL_POLLS` (4096) Mal ab; QEMU antwortet schon während
der Benachrichtigung. Die Antwort 0 (`VIRTIO_NET_OK`) ist Erfolg.
`virtio_net_promisc` sendet Klasse 0 (`VIRTIO_NET_CTRL_RX`), Befehl 0
(`VIRTIO_NET_CTRL_RX_PROMISC`) mit 1 oder 0.

Jeder Portzugriff des Treibers geht über die Hooks
`virtio_io_read(off, width)` und `virtio_io_write(off, width, v)`,
deren Vorgaben die alten Portzugriffe sind, und seine Logzeilen über
`virtio_log` (`net_klog`); Host-Tests richten sie auf ein Modellgerät.

| Logzeile | Wann |
| --- | --- |
| `virtio-net: no control queue, the card cannot be made promiscuous` | einmal, beim ersten Aufruf von `promisc` auf einer Karte ohne Steuerwarteschlange |
| `virtio-net: promiscuous mode refused` | das Gerät antwortete etwas anderes als OK |
| `virtio-net: control command not answered, control queue off` | keine Antwort innerhalb der Abfragen; die Warteschlange ist von da an aus, und spätere Aufrufe senden nichts |

Das virtio-net von QEMU ist nach seinem Reset im Promiscuous-Modus, und
TamXOs sendet beim Start keinen Befehl, also nimmt die Karte im
Container jeden Frame, bis der erste Gast endet; der Stapel von TamXOs
verwirft, was nicht für ihn ist.

## Der Start

`vm_start_linux` macht, nachdem Kernel und initrd geladen sind und vor
`vmpci_setup`, mit `vm_net_mac(k, mac)` die MAC des Gasts und öffnet
seinen Tap:

```
02:54:58:m3:m4:(m5 + 1 + slot)
```

`m0` bis `m5` ist die MAC von TamXOs, gelesen über `net_mac_copy` (`in
any`, betritt `net`), und das letzte Byte läuft modulo 256 um. Das
erste Byte setzt das Bit für lokal verwaltete Adressen und löscht das
Gruppenbit; `54:58` ist „TX“. Die letzten drei Bytes folgen denen von
TamXOs, also geben zwei TamXOs-Maschinen in einem LAN ihren Gästen
verschiedene Adressen, und die vier Plätze einer Maschine treffen sich
nie. Ein Gast, der auf demselben Platz wieder startet, bekommt dieselbe
MAC und damit dieselbe Lease. Im Container hat TamXOs
`52:54:00:12:34:56`, sein erster Gast `02:54:58:12:34:57`.

Liefert `vmtap_open` `VMTAP_NONE`, beendet `vm_end` den Start mit
`VM_START_NO_TAP` (9), was die Shell `vm: no free tap` nennt; sonst
`g.net.tap <- t + 1`. `vm_end` schließt den Tap, wenn `g.net.tap` nicht
0 ist, und setzt es auf 0, bevor es irgendetwas anderes freigibt, also
findet das Gerätemodell keinen Tap, während der Gast abgebaut wird.
`vm_start_hello` bekommt weder Karte noch Tap.

## Die Shell

`vm` listet einen Gast mit Tap als `… disk 64M blk 310/42 net
02:54:58:12:34:57 rx 812 tx 455 262668K con 21345`: die MAC in
Großbuchstaben mit Doppelpunkten, wie `ifconfig` sie zeigt
(`shell_vm_put_mac`), dann `rx_frames` und `tx_frames`. `net` hat nach
`tls sessions` eine Zeile `taps N promisc on|off`: die offenen Taps und
`nic_promisc_state`.

## Das Gast-Image

`docker/guest/make-guest.sh` entpackt `failover`, `net_failover` und
`virtio_net` nach den Modulen der Platte, in der Reihenfolge von
`modules.dep`, und `/init` lädt sie mit `insmod`; `virtio_net` braucht
die beiden anderen. `/init` führt auch `ifconfig lo 127.0.0.1 up` aus und bringt `eth0`
hoch, damit udhcpc senden kann, bevor sein Skript lief.
Die Applets gewinnen `udhcpc`, `wget`, `ar`, `tar`, `xz`, `unxz`,
`ifconfig`, `route`, `ip`, `ping`, `nslookup`, `hostname`, `rm`, `cp`,
`mv`, `chmod`, `test` und `[`. `/etc/udhcpc/default.script`, der
Pfad, in dem Debians busybox es sucht, setzt bei `bound` und `renew` Adresse und
Netzmaske mit `ifconfig`, die Standardroute mit `route add default gw`
(die alte zuvor entfernt) und schreibt `/etc/resolv.conf` aus `$dns`;
bei `deconfig` nimmt es die Adresse weg. `wget` von busybox spricht
reines HTTP, das `deb.debian.org` bedient. Debians
`ld-linux-x86-64.so.2` und `libc.so.6` werden hineinkopiert, da `hello`
und jedes andere Programm aus Debians Paketen gegen glibc gelinkt ist.
Die initrd wächst auf etwa 2,8 MB; die Kommandozeile bleibt
unverändert.

## Tests

- `kernel/virt/tests/vmnet_test.tmxl`: die Konfiguration und die Features;
  Senden mit dem Header in einem eigenen Deskriptor und mit Header und
  Frame in einem, die gesammelten Bytes verglichen; verworfen ohne Tap,
  mit Länge 0 benutzt, INTx ausgelöst; ein zu langer Frame verworfen;
  Empfangen: Ohne Tap bewegt sich nichts; mit einem Tap aus
  `vmtap_open` landet ein Frame aus `vmtap_test_push` mit einem
  Null-Header und benutzter Länge 74 in der Kette, und der Interrupt
  wird ausgelöst; ein Frame wartet, bis der Gast einen Puffer anbietet,
  dann stellt eine Benachrichtigung von Warteschlange 0 ihn in einen
  einzelnen Deskriptor zu (benutzte Länge 110); eine kurze Kette zählt
  `rx_dropped` und wird mit Länge 0 benutzt; Senden über einen offenen
  Tap zählt als gesendet oder verworfen.
- `kernel/net/tests/vmtap_test.tmxl`: eine Gruppen-MAC abgelehnt;
  Öffnen und Schließen mit den Promiscuous-Aufrufen, gesehen über ein
  falsches `promisc`, das `nic_use` übergeben wird; zwei Taps; der Ring
  füllt sich bis 64, lehnt den 65. ab und läuft über drei Runden um;
  ein Frame, zu lang für den Ring, und einer, zu lang für den Leser;
  über `net_poll`: Ein Unicast für einen Tap bleibt vom Stapel fern,
  ein Broadcast und ein Multicast erreichen beide Taps und den Stapel,
  jeder andere Unicast nur den Stapel; Senden bei stehender und bei
  unterbrochener Verbindung, ein zu kurzer Frame, ein geschlossener
  Tap; mit allen Taps geschlossen erreicht die alte MAC wieder den
  Stapel; ein wieder geöffneter Tap hat frische Zähler; höchstens vier
  Taps.
- `kernel/tests/virtio_net_test.tmxl`: Das Modellgerät liest die Kette
  aus dem Ring, den der Treiber anlegte, prüft die Längen (2, 1, 1) und
  Flags (NEXT, NEXT, WRITE), wendet Klasse 0 und Befehl 0 an und
  schreibt das Ack und den benutzten Eintrag während der
  Benachrichtigung, wie QEMU es tut; Ein und Aus mit je einer
  Benachrichtigung bestätigt, 150 weitere Befehle lassen die Ringe mit
  64 Einträgen umlaufen; abgelehnt (geloggt, die Warteschlange bleibt
  an); unbeantwortet (der Treiber gibt auf, schaltet die Warteschlange
  aus, loggt einmal, spätere Aufrufe senden nichts); die Features (kein
  CTRL_VQ, CTRL_VQ ohne CTRL_RX, Größe 0 der Steuerwarteschlange: keins
  der Features genommen oder keine Warteschlange, und eine Logzeile);
  die MAC, DRIVER_OK, der Verbindungsstatus und ein gesendeter Frame.
- `kernel/tests/e1000_test.tmxl`, `igb_test.tmxl`: RCTL von
  `0x04008012` auf `0x0400801A` und zurück. `kernel/tests/rtl_test.tmxl`:
  RxConfig von `0xCF0E` auf `0xCF0F` und zurück, und eine ganze
  Einrichtung im Promiscuous-Modus behält `0xCF0F`.
- `kernel/virt/tests/vmpci_test.tmxl`: der Header des dritten Geräts (Ids,
  Klasse `0x020000`, Subsystem 1, BARs `0xC0C1` und `0xFEB03000`,
  Leitung 12), seine Warteschlangen, Features und Zähler, und die
  Anordnung ohne Platte (Konsole auf 1, Netz auf 2).
  `kernel/virt/tests/vmvirtio_test.tmxl` (11): die Features des Netzgeräts
  und die Feature-Maske des Gasts, MAC und Status in der Konfiguration
  bei `0x14`, eine Sendebenachrichtigung, die `vmnet_kick` erreicht.
  `kernel/virt/tests/vmint_test.tmxl` (15): ein Gast mit MSI-X auf der Karte;
  ein über `vmtap_test_push` geschobener Frame macht `vmint_pending`
  wahr und wird als Vektor `0x47` der Warteschlange genommen.
  `kernel/tests/shell_test.tmxl` (16, 243, 244): `taps 0 promisc off`
  in `net`; der `net`-Teil der Liste und keiner ohne Tap; `vm: no free
  tap`.
- `scripts/vm-linux-test.ps1` (`tamxos-next`, verschachtelt), Abschnitt
  5c nach den Prüfungen der Platte: `ifconfig eth0` zeigt `HWaddr
  02:54:58:`; `udhcpc -i eth0 -n -q` meldet `lease of … obtained`
  binnen 20 s, und `ifconfig eth0` zeigt `inet addr:10.0.2.`; der Gast
  hängt `/dev/vda` ein und legt `/mnt/pkg` an; `wget -q -P /mnt
  $D/dists/trixie/Release` (mit `D=http://deb.debian.org/debian`, damit
  jede Zeile unter 76 Spalten bleibt) und `grep -m1 ^Codename:` zeigt
  `Codename: trixie` (die Release-Datei sagt `Suite: stable`); die
  Liste von `pool/main/h/hello/` nach `/tmp/l`, das erste
  `hello_*_amd64.deb` mit `grep -o` und `head -1` genommen, nach `/mnt`
  geholt, `ar x` in `/mnt`, `tar xJf /mnt/data.tar.xz -C /mnt/pkg`
  (busybox' `tar xf` erkennt xz nicht), `/mnt/pkg/usr/bin/hello` gibt
  `Hello, world!` aus, `umount`; `vm` zeigt `net 02:54:58:… rx` und
  `tx` über 0; `net` zeigt `promisc on`. Abschnitt 8b führt `hello`
  nach dem Neustart wieder von der Platte aus; Abschnitt 9 prüft
  `promisc off` nach dem letzten `vm stop`. `-NetSeconds` (60) begrenzt
  das Holen.

## Bekannte Grenzen von M60b

Keine lokale Zustellung: Frames zwischen zwei Gästen oder zwischen
einem Gast und der eigenen Adresse von TamXOs gehen über die Karte
hinaus und werden nicht zurückgespiegelt, also treffen sie sich nur,
wenn das Netz draußen sie zurückgibt. `promisc` in `net` ist, was
verlangt wurde: Eine virtio-Karte ohne Steuerwarteschlange zeigt
`promisc on`, obwohl sie nichts tat, und ihre Logzeile sagt es. Der
Ring eines Taps hält 64 Frames; solange der Gast langsam ist oder bevor
sein Treiber DRIVER_OK setzte, werden weitere Frames verworfen. Das
Gerät bietet nur die Features MAC und STATUS: keine Prüfsummen- oder
Segmentierungs-Offloads, keine zusammenführbaren Puffer, keine
Steuerwarteschlange (der Gast kann weder seinen eigenen Empfangsfilter
setzen noch seine MAC für die Brücke ändern), keine
Verbindungswechsel. Die kleinen Empfangspuffer von Linux fassen 10 +
1518 Bytes, also zählt ein Frame von 1519 bis 1536 Bytes (ein voller
Frame mit VLAN-Tag) als `rx_dropped`. Vier Taps, einer je Platz eines
Gasts. Solange ein Gast läuft, kopiert die Pumpe jeden Broadcast und
Multicast in jeden Tap und sieht jeden Frame an, den die
Promiscuous-Karte nimmt. Frames werden in beiden Richtungen Kopie für
Kopie bewegt (aus dem Puffer der Karte in den Ring, aus dem Ring in den
Speicher des Gasts), jede auf dem Stack des Kontexts, der sie bewegt.

## Was als Nächstes kommt

M61, der Connector: `virtio-vsock` für Nachrichten und gemeinsamer
Speicher für große Daten zwischen TamXOs und dem Gast, mit dem Speicher
des Gasts als eigenem Raum in TamXL (`guest@T`), sodass der Checker
erlaubt, aus ihm zu kopieren und einen Wert einmal zu lesen, aber nie
einen Gastzeiger zu benutzen oder eine Stelle zweimal zu lesen;
`lib/guest.tmxl` lässt ein Programm einen Dienst im Gast fragen.
