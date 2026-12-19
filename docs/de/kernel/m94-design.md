# M94 – Ethernet und Zeit auf dem Pi (1.16.0)

Die elfte Runde von [Roadmap 8](../roadmap8.md) bringt den
Ethernet-Controller GENET v5 des Raspberry Pi 400 in Gang, sodass SSH,
SFTP und der Web-Desktop den Pi erreichen, und gibt dem Pi, der keine
eigene Uhr hat, die Zeit über das Netz (ADR 0144).

Register und Schritte wurden aus Linux'
`drivers/net/ethernet/broadcom/genet` gelernt, nicht kopiert (ADR 0119).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/net/genet.tmxl` | den Treiber: Start, Ringe, Senden und Empfangen, MDIO, den Link |
| `kernel/net/nic.tmxl` | `NIC_GENET`, nach den PCI-Karten geprüft |
| `kernel/arch/a64/boot.tmxl` | das Angebot aus dem Device Tree, `a64_mbox_mac` |
| `kernel/pci.tmxl` | `pci_dma_uncache`, nicht cachebarer Speicher für einen Controller neben PCI |
| `kernel/net/sntp.tmxl` | den SNTP-Client |
| `kernel/net/dhcp.tmxl` | Option 42 angefragt und in `dhcp_ntp` behalten |
| `kernel/net/udp.tmxl`, `kernel/net/net.tmxl` | Port 1230 des Clients, seine Abfrage in der Pumpe |
| `kernel/clock.tmxl` | `clock_set_net`, die Zeit des Netzes, mit `arch_us` fortgeschrieben |
| `kernel/setupblock.tmxl`, `seed/src/sdcard.rs` | `access 1` und die `key`-Zeilen einer Karte |
| `kernel/main.tmxl` | `nic` prüft die Karte, die kam |
| `programs/clock/main.tmxl` | `--:--` ohne Datum |
| `scripts/pi-net-test.ps1` | die Prüfungen des Pi über sein Ethernet |

## Der Controller

Der Knoten `/scb/ethernet@7d580000` (`brcm,bcm2711-genet-v5`) gibt die
Basis 0xFD580000 über die `ranges` des Busses `scb`, 64 KiB Register,
den PHY über `phy-handle` und die MAC-Adresse in `local-mac-address`,
die die Firmware schreibt; ohne sie gibt der Mailbox-Tag 0x00010003 die
des Boards.

| Versatz | Block |
| --- | --- |
| 0x0000 | SYS: Revision (Bit 24 bis 27: 6 oder 7 für v5), Port (3: externer PHY), RBUF-Leerung (Bit 0 der Puffer, Bit 1 der Reset des MAC) |
| 0x008C | RGMII: Bit 4 Link, Bit 5 Out-of-Band aus, Bit 6 RGMII, Bit 16 keine interne Verzögerung |
| 0x0200, 0x0240 | die beiden Interrupt-Blöcke, alle maskiert |
| 0x0300 | RBUF: Statusblock von 64 Byte und Ausrichtung auf 2 Byte |
| 0x0600 | TBUF: Statusblock von 64 Byte |
| 0x0808 | der Befehl des MAC: Senden, Empfangen, Tempo, promiskuitiv, die Pause-Bits, Halbduplex, Reset |
| 0x080C, 0x0810 | die MAC-Adresse |
| 0x0E14, 0x0E18 | MDIO-Befehl und -Takt |
| 0x0E50, 0x0E54 | der Filter genauer Treffer: Broadcast und die eigene Adresse |
| 0x2000, 0x3000, 0x3040 | Empfang: Deskriptoren, Ring 16, DMA-Steuerung |
| 0x4000, 0x5000, 0x5040 | Senden: Deskriptoren, Ring 16, DMA-Steuerung |
| 0xFC00 | die Filterblöcke, aus, sodass jeder Rahmen auf Ring 16 landet |

`genet_start` in dieser Reihenfolge:

1. anhalten, was der Bootloader laufen ließ: die Filter, den Empfang,
   die DMA des Sendens, 10 ms, die DMA des Empfangs, den Sender; Empfang
   und Sender nur, wenn Bit 1 der RBUF-Leerung frei ist, denn nach einem
   Start von der Karte steht der MAC noch im Reset, und seine Register
   antworten mit einem Busfehler (1.25.1);
2. der Reset-Puls des MAC, der MAC im Reset gehalten, die Zähler,
   Rahmen bis 1536 Byte, die Statusblöcke, die Interrupts maskiert, die
   Filterblöcke aus;
3. die MAC-Adresse und der Filter;
4. die Leerungen von Senden und Empfangen, die Empfangsdeskriptoren auf
   ihre Puffer gerichtet, Ring 16 von Empfang und Senden (64
   Deskriptoren, Puffer von 2048 Byte, Ende bei Wort 191, Bursts von 8),
   dann DMA an;
5. der Port des externen PHY, RGMII mit seiner internen Verzögerung, EEE
   aus, der MDIO-Takt beim langsamsten Teiler.

Die Wartezeiten zählen Lesezugriffe auf das Revisionsregister, jeder
mindestens eine Zehntelmikrosekunde auf dem Bus, da die Domäne `net`
die Uhr nicht lesen darf.

## Ringe

Ein Deskriptor sind drei Wörter im Registerraum: Länge und Status, die
Adresse des Puffers unten und oben. Die Indizes der Ringe sind
16-Bit-Zähler, die weiterlaufen; ein Platz ist der Index modulo 64.

| | Empfang | Senden |
| --- | --- | --- |
| der Index der Hardware | 0x3008, gefüllte Rahmen | 0x5008, gesendete Rahmen |
| der Index des Treibers | 0x300C, genommene Rahmen | 0x500C, eingereihte Rahmen |
| der Puffer | Statusblock, 2 Byte, der Rahmen; die Länge zählt die 66 mit | 64 Nullbytes, der Rahmen auf 60 aufgefüllt; die Länge zählt die 64 mit |
| Flags | Fehler in Bit 0 bis 4, Anfang 0x2000 und Ende 0x4000 | 0x7FC0: die Queue-Marke, die CRC angehängt, Anfang, Ende |

Die 256 KiB Puffer liegen in `genet_dma` an einer Seitengrenze und sind
nicht cachebar, da die DMA von GENET an den Caches vorbeigeht; kein
Puffer braucht dann ein Zurückschreiben oder Verwerfen.

## Der PHY und der Link

MDIO-Befehle gehen an 0xE14: das Startbit 29, Lesen 0x08000000 oder
Schreiben 0x04000000, die Adresse des PHY in Bit 21 bis 25, das Register
in 16 bis 20; der Treiber fragt das Startbit ab, und Bit 28 meldet, dass
der PHY nicht antwortete. Der PHY wird nicht zurückgesetzt: Der Start
des Bootloaders über das Netz hat seine RGMII-Empfangsverzögerung
gesetzt, die ein Reset zurücknähme.

`genet_link_up` liest das Statusregister zweimal, da sein Link-Bit einen
Verlust hält, bis es gelesen ist. Kommt der Link, nimmt `genet_mac_up`
das Tempo aus den 1000BASE-T-Registern (9 und 10) oder sonst aus den
gemeinsamen Fähigkeiten der Register 4 und 5, setzt das Link-Bit von
RGMII, Tempo und Duplex des MAC mit ignorierter Pause, nimmt den MAC aus
dem Reset und schaltet Senden und Empfangen ein.

## Die Zeit

`sntp_poll` läuft einmal je Tick in der Pumpe: Zeigt die Hardware-Uhr
kein Datum und ist die Lease gebunden, sendet es eine Anfrage (48 Byte,
das erste 0x23: Version 4, Client) von Port 1230 an den NTP-Server der
Lease, sonst an das Gateway, fünfmal alle 4 Sekunden, dann jede Minute.
`sntp_input` nimmt eine Antwort dieses Servers, deren Modus 4 ist, deren
Stratum nicht 0 ist und deren Sendezeit nach 2020 liegt, und gibt die
Sekunden seit 1970 an `clock_set_net`. `clock_unix` gibt die Zeit der
Hardware-Uhr, sonst diese Zeit mit `arch_us` fortgeschrieben, sonst 0.

DHCP fragt neben den anderen nach Option 42 und behält ihre erste
Adresse. Die Domäne `net` erreicht die Uhr über zwei Hooks, die
`net_start` auf `clock_lacks_hardware` und `clock_set_net` richtet.

## Der Setup-Block einer Karte

`tamxlc sdcard --keys <.env>` schreibt `access 1`, das SSH öffnet, wie es
ein aus einer `.env` eingerichteter Container tut, und für jeden
Schlüssel von `TAMXOS_AUTHORIZED_KEY` (rohe Ed25519-Schlüssel in Hex)
eine Zeile `key ssh-ed25519 <base64>` mit dem Schlüssel im Wire-Format
von SSH. Der erste Start schreibt die Schlüsselzeilen als
`<home>/.ssh/authorized_keys` des ersten Admins (tams Home ist `/`),
im Besitz des Systems, dem Anmeldungen vertrauen.

## Kernel-Updates

scp und sftp schreiben nur TamFS; eine nach `/boot` gesandte Datei
landet unter der Einhängung, verborgen. Ein Kernel geht über scp ins
TamFS, und `cp` der Shell, das das eingehängte `/boot` erreicht, legt
ihn auf die Karte:

```
scp -O build\tamxos-pi.img tam@<pi>:/tamxos-pi.img
ssh tam@<pi> cp /tamxos-pi.img /boot/tamxos-pi.img
```

## Tests

- `sntp_test`: die Zeit einer Antwort und die Antworten, die nicht
  zählen, die Zeit einmal weitergegeben.
- `dhcp_test`: Option 42 angefragt und behalten.
- `clock_test` 19: die Zeit des Netzes ohne Hardware-Uhr, die gewinnt.
- `live_test` 8: der Block einer Karte mit `access 1` und zwei
  Schlüsseln; der Setup-Block des Seeds mit einer Schlüsselzeile.
- `scripts/pi-net-test.ps1` gegen den echten Pi: SSH mit dem Schlüssel,
  Link und Lease von GENET, das Datum, 1 MiB über scp und sftp, der
  Web-Desktop in Edge und mit `-Kernel` der Kernel nach `/boot`.

## Auf dem echten Pi 400

```
genet: v5 revision 0x0 at 0xfd580000, phy 0 id 0x0022:0x1642, polled
net: nic genet v5 mac <mac> polled
genet: link up at 1000 Mbit/s full duplex
net: dhcp <address>/24 gateway <gateway> …
SELFTEST OK (20 checks)
```

Der Baum der Firmware nannte zur Laufzeit die PHY-Adresse 0, unter der
der PHY mit seiner ID antwortet; der Baum der Datei sagt 1. SSH meldet
sich in etwa einer halben Sekunde an, scp schiebt 1 MiB in etwa 5 s
hinauf und in etwa 1,5 s herunter, und der Web-Desktop kommt über HTTPS
in Edge; Windows' eigenes TLS (curl, .NET) bietet kein ChaCha20, das das
TLS 1.3 von TamXOs allein nimmt. Der Nutzer spielte TamX Invaders auf
einem Handy über den Web-Desktop des Pi per HTTPS, mit den Fingern und
dem Ton im Browser.
