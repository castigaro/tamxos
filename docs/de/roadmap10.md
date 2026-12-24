# Roadmap 10 – Bluetooth und Gamepads

TamX-Spiele sollen am Raspberry Pi 400 mit einem Bluetooth-Gamepad
spielbar sein, einem Controller, der wie Sonys DualShock 4 spricht.
TamXOs kannte kein Bluetooth: Die Karte hielt den Bluetooth-Teil des
Funkchips aus und gab dessen UART der seriellen Konsole. Diese Roadmap
bringt einen eigenen Stack, vom Funkchip bis zum Gamepad als Eingabe für
Programme. Sie folgt auf [Roadmap 9](roadmap9.md), deren Meilensteine ab
M108 ruhen.

Der Nutzer hat entschieden: Bluetooth ist ab Werk an und lässt sich ein-
und ausschalten; die serielle Konsole zieht auf die Mini-UART; der Patch
des Chips kommt gleich mit und wird erst ohne, dann mit ihm erprobt.
Das ganze Bluetooth ist ein Meilenstein mit einer Version, 1.30.0,
dessen Teile nacheinander auf einem Zweig entstehen, mit der ganzen
Suite einmal vor seinem Merge.

## M125 – Bluetooth (in Arbeit)

### Funkchip und HCI (auf dem Zweig erreicht)

Der Bluetooth-Teil des Funkchips des Pi kommt hoch: seine PL011 an
GPIO 30 bis 33 mit CTS und RTS, sein Strom über die Leitung `BT_ON` der
Firmware, der Start des Chips aus seinem ROM mit HCI Reset, Read Local
Version, Read Local Name und Read BD_ADDR, der Patch des Herstellers,
wenn er auf der Karte liegt, 3 MBaud und die Adresse der Platine. Eine
Domäne `bt` hält den Stack hinter einem Transport, vorerst H4 über die
UART. `config.txt` gibt die PL011 dem Funkchip, eine frühere
`config.txt` einer Karte wird bei ihrem Start ersetzt, und `bt`, `bt on`
und `bt off` zeigen und schalten den Chip (ADR 0159, ADR 0160,
[m125-design.md](kernel/m125-design.md)).

### Koppeln und Geräte (auf dem Zweig erreicht)

Inquiry mit Namen und Geräteklassen, Koppeln mit Secure Simple Pairing
und der PIN 0000 als Rückfall, Link Keys in `/etc/bt-bonds`, jede
Verbindung authentisiert und verschlüsselt, L2CAP mit den Kanälen von
HID, ein SDP-Client für den Report-Deskriptor des HID-Dienstes und die
Device ID, Verbindungen hin und her hinter einer Warteschlange der
HCI-Befehle und den ACL-Puffern des Controllers; die Befehle `bt scan`,
`bt pair`, `bt connect`, `bt disconnect`, `bt forget` und `bt list` und
das Desktop-Programm Bluetooth mit seinem Symbol. Sichtbar ist der Pi
nur in einem Kopplungsfenster von zwei Minuten, verbindbar nur für
gekoppelte Geräte (ADR 0161,
[m125-design.md](kernel/m125-design.md#koppeln-und-geräte)).

### Das Gamepad (auf dem Zweig erreicht)

HID-Berichte auf dem Interrupt-Kanal, gelesen nach dem Report-Deskriptor
des Controllers aus SDP, die Belegung der Berichte 0x01 und 0x11 des
DualShock 4 als Rückfall; eine Pad-Schicht unabhängig von Bluetooth mit
den Knöpfen in der Reihenfolge des Standard-Gamepads der Browser, das
Ereignis `EV_PAD` und der Dienst `sys_pad`, mit dem das Programm des
obersten Fensters die Gamepads nimmt, wie bei Touch; `bt` nennt ein
verbundenes Gamepad, `bt hid` zeigt Deskriptor und letzten Bericht eines
Geräts; das Testprogramm `programs/pad.tmxl` (ADR 0162,
[m125-design.md](kernel/m125-design.md#das-gamepad)).

### USB-Geräte, die beim ersten Mal hochkommen (auf dem Zweig erreicht)

Eine Korrektur für USB-Geräte, die ein xHCI-Port nennt, deren erste
Einrichtung aber scheitert, wie am Lenovo, damit ein Bluetooth-Adapter
an USB beim ersten Versuch gefunden wird: eine Verbindung, die 100 ms
hielt, bevor ihr Port zurückgesetzt wird, der erste Deskriptor von der
Standardadresse gelesen, die Erholzeiten von USB 2.0
([m22-design.md](kernel/m22-design.md#hinweise-aus-späteren-runden)).

### Bluetooth über USB (auf dem Zweig erreicht)

Ein zweiter Transport hinter derselben Schnittstelle: HCI über USB,
Befehle auf dem Steuerendpunkt, Ereignisse auf dem Interrupt-Endpunkt,
ACL-Daten auf Bulk, für einen Bluetooth-Adapter an einem PC wie dem
Lenovo. Ein Klassentreiber in der Domäne `usb` und der Transport in
`bt` treffen sich in Ringen von Datensätzen, ohne dass einer den
anderen betritt; Bulk-Transfers warten auf Daten, ohne die
Hauptschleife festzuhalten; der Start überspringt `BT_ON` und die Rate,
`bt off` sendet HCI Reset, und ein Adapter mit den IDs von CSR wird
nach den Regeln von Linux von den Nachbauten unterschieden, die sie
tragen. Am Lenovo kommt ein CSR8510 mit dem Rest von M125 hoch wie am
Pi (ADR 0163, [m125-design.md](kernel/m125-design.md#bluetooth-über-usb)).

## Wie die Teile laufen

Ein Meilenstein auf einem Zweig: Jeder Teil bringt seinen Abschnitt der
Designseite in beiden Sprachen, seine Host-Tests und seinen Test auf den
echten Rechnern, dann baut der nächste Teil darauf auf. Stufen 1 und 2
laufen für jeden Teil, die ganze Suite einmal vor dem Merge, danach der
Lenovo und der Pi.
