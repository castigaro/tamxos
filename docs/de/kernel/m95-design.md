# M95 – Ton über USB (1.17.0)

Die zwölfte Runde von [Roadmap 8](../roadmap8.md) spielt den Ton von
TamXOs über eine USB-Soundkarte der Audio-Klasse: die Razer-Karte des
Nutzers am Raspberry Pi 400 und QEMUs `usb-audio` auf `tamxos-next`
(ADR 0143).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/usb/uac.tmxl` | die Deskriptoren der Audio-Klasse, gelesen in `UacChoice` |
| `kernel/usb/xhci.tmxl` | `xhci_open_isoch`, `xhci_iso_put`, `xhci_iso_queued`, `xhci_iso_misses`, die isochronen Ringe in `xhci_transfer_event` |
| `kernel/usb/usb.tmxl` | die Art `audio`, `usb_setup_audio`, `usb_audio_pump`, `usb_audio_hook`, `usb_audio_line` |
| `kernel/main.tmxl` | `kernel_audio_hook` und `kernel_audio_can` mit der Karte |
| `kernel/shellsnd.tmxl` | die Zeile der Karte in `snd` |
| `seed/src/sdcard.rs` | `--timezone` |
| `docker/run-qemu.sh`, `scripts/snd-test.ps1` | QEMUs `usb-audio` für einen Start |

## Die Deskriptoren

`uac_parse` geht durch die Konfiguration:

| Deskriptor | Genommen |
| --- | --- |
| Interface, Klasse 1, Unterklasse 1 | das Steuer-Interface |
| klassenspezifisch 0x24, Untertyp 1 | seine Version: 0x100 für UAC1 |
| klassenspezifisch 0x24, Untertyp 6 | die erste Feature Unit |
| Interface, Klasse 1, Unterklasse 2, Einstellung nicht 0 | eine Streaming-Einstellung |
| klassenspezifisch 0x24, Untertyp 2 | das Format: PCM, 2 Kanäle, 2 Byte, 16 Bit, 48000 Hz in seiner Liste oder seinem Bereich |
| Endpunkt, isochron, OUT | der Endpunkt, seine Paketgröße und sein Intervall |
| klassenspezifisch 0x25 | Bit 0: der Endpunkt nimmt die Abtastrate |

Die erste Einstellung mit dem Format und dem Endpunkt gewinnt.

## Der Endpunkt

`xhci_open_isoch` nimmt einen freien Ring des Slots (Ringe 1 und 2, wie
Interrupt-Endpunkte), der seit 1.17.2 auf den einen isochronen Ring des
Controllers mit 256 TRBs in einer eigenen Seite zeigt (ein zweiter Slot
bekommt keinen, solange der erste ihn hält, und der Ring kommt mit
seinem Slot zurück), und richtet den Endpunkt ein: Typ 1 (isochron
OUT), Fehlerzähler 0, das Intervall aus `xhci_interval` (3 für eine
Millisekunde bei Full Speed), die Paketgröße, eine mittlere TRB-Länge
und eine Nutzlast je Intervall in Paketgröße.

`xhci_iso_put` reiht einen TD ein: ein TRB vom Typ 5 mit dem Puffer,
seiner Länge, ISP und SIA (Bit 31: so bald wie möglich nach dem TD
davor), IOC auf jeder achten Position des Rings (seit 1.17.3), dann die
Doorbell. `iso_q` zählt die TDs, die der Controller hält;
`xhci_transfer_event` nimmt ein Event auf einem isochronen Ring als Ende
jedes TDs bis zu dem TRB, den es nennt (`iso_done` hält die nächste
Position), einen Ring-Underrun als leeren Ring, und zählt die Codes, die
weder Erfolg, kurz noch Underrun sind, in `iso_misses`. Mit einem
Interrupt je TD gaben 160 eingereihte TDs 1000 Events je Sekunde; als
die Hauptschleife des Pi 170 ms wartete, lief der Event-Ring mit 64
Einträgen über, der Controller verwarf Events, und Tastatur und Maus,
deren Abschlüsse darunter waren, standen still (1.17.2). Seit 1.17.3 hat
der Event-Ring 256 Einträge, und eine Karte gibt 125 Events je Sekunde,
und ein Gerät, dessen Einrichtung scheitert, bekommt eine zweite Zeile
mit dem Schritt, an dem sie stehen blieb (die Adresse, ein Deskriptor,
die Paketgröße, die Konfiguration oder SET_CONFIGURATION), da die Karte
auf dem Pi später ihre Einrichtung wieder und wieder nicht schaffte. Der Ring von 256 TRBs nimmt höchstens 248.

## Die Karte

`usb_parse_config` ruft `uac_parse`; ein Gerät mit einer Auswahl und
ohne Tastatur oder Boot-Maus wird `audio`, Klasse 1, seine
HID-Interfaces bleiben liegen. `usb_setup_audio` nach
SET_CONFIGURATION:

1. SET_INTERFACE auf die Einstellung;
2. `xhci_open_isoch`;
3. SET_CUR der Abtastrate (Request-Typ 0x22, Request 1, Wert 0x0100,
   Index der Endpunkt, drei Byte 48000), wenn der Endpunkt sie nimmt;
4. SET_CUR der Stummschaltung der Feature Unit (Request-Typ 0x21, Wert
   0x0100, Index Unit und Steuer-Interface, ein Byte 0);
5. ein TD von 192 Byte bei Full Speed, bei High Speed für die Periode
   des Intervalls, höchstens die Paketgröße;
6. die TD-Puffer einmal über `xhci_dma_prep` vorbereitet.

## Der Weg des Tons

Der Hook des Audiodienstes gibt einen Start (1) mit Rate und Zielen,
Samples (2) und einen Stopp (3). `usb_audio_hook` spielt einen Start
der Lautsprecher bei 48 kHz Stereo und legt die Samples nach Position
in `usb_audio_ring` (256 KiB); ein überholter Ring springt auf einen
halben Ring zurück. `usb_audio_pump` aus `usb_poll` hält 160 TDs
eingereiht (160 ms bei Full Speed), solange ein Strom spielt oder Ton
übrig ist, jeden aus dem Ring oder mit Stille, in 256 Puffern, sodass
kein Puffer neu gefüllt wird, den der Controller noch liest. Bis 1.17.2
waren es 32: `usb_poll` läuft in der Hauptschleife des ersten Kerns, die
auf die Domäne `desk` wartet, während ein anderer Kern das Bild eines
Programms zeichnet, und auf dem Pi lief die Schlange bei TamX Invaders
leer, sodass der Ton undeutlich kam (mit F12, wenn nichts zeichnete,
klar). Die Pumpe zählt, wie oft sie die Schlange leer fand, und die
längste Wartezeit zwischen zwei Pumpvorgängen, während Ton fließt;
`snd` nennt beides. `kernel_audio_can` nennt die
Lautsprecher, wenn HD Audio oder eine Karte da ist; mit beiden geht der
Ton an beide.

## Tests

- `uac_test`: die Deskriptoren von QEMU gelesen in die Auswahl; 44,1 kHz
  allein und Mono zählen nicht, ein durchgehender Bereich und eine
  Liste zweier Raten schon.
- `snd-test`: ein Start mit `usb-audio` (die Einmal-Datei `usbaudio` von
  run-qemu.sh fügt es an einem eigenen xHCI-Controller hinzu), die
  Startzeile und `snd`, und der Ton über es gespielt.
- Der Setup-Block des Seeds mit `TAMXOS_TIMEZONE`.
- `xhci_test` (1.17.2): der isochrone Ring von 256 TRBs mit seinem
  Link-TRB, höchstens 248 TDs, ein zweiter Slot bleibt draußen, der Ring
  kommt mit seinem Slot zurück; seit 1.17.3 IOC auf jedem achten TD, ein
  Event, das die TDs bis zu seinem TRB beendet, ein verpasster gezählt,
  ein Underrun, der die Zählung leert, und der Event-Ring mit 256;
  `snd-test` liest, wie oft die Schlange leer lief, und die längste
  Wartezeit.

## Auf dem echten Pi 400

```
usb: audio 1532:050f on xhci0 port 1.2, 48000 Hz stereo
snd: usb audio 1532:050f 48000 Hz stereo, played 1545600 bytes, missed 3
```

Mit 1.17.1 und 32 eingereihten TDs sagte `snd` nach einer Runde TamX
Invaders auf dem Pi `missed 654` von rund 41000 TDs.

`programs/tone.tmxl` schickte 1545600 Byte in 8 s, 3 TDs verpasst am
Anfang.
