# Teil 3 – Auf einem PC ausprobieren

In diesem Teil startest du einen PC vom Stick, öffnest eine Sitzung,
siehst dich um und meldest dich von einem anderen Rechner an. An den Platten des PCs ändert sich nichts; Stick abziehen und
neu starten bringt den PC zu seinem eigenen System zurück.

## Bevor es losgeht

- **Secure Boot aus.** Der Loader von TamXOs ist nicht signiert, also
  lehnt eine Firmware mit Secure Boot ihn ab. Die Einstellung liegt im
  Firmware-Setup (oft Entf, F2 oder F1 gleich nach dem Einschalten),
  meist unter „Security“ oder „Boot“.
- **Ein Netzwerkkabel**, wenn du SSH und den Desktop im Browser willst.
  TamXOs hat kein WLAN.
- Wirf einen Blick auf die Liste der
  [unterstützten Hardware](../guide/install.md#läuft-es-auf-meinem-pc).
  Nicht unterstützte Teile sind keine Gefahr, sie werden nur nicht
  genutzt.

## 1. Vom Stick starten

Steck den Stick ein, schalte den PC ein und öffne das Boot-Menü der
Firmware, oft mit F12, F11, F8 oder Esc gleich nach dem Einschalten.
Wähle den Stick; erscheint er zweimal, nimm den Eintrag mit „UEFI“.

Der Bildschirm zeigt das Boot-Protokoll Zeile für Zeile, bis der Desktop
erscheint. Schon das Protokoll verrät viel über den PC:

```
kernel: firmware uefi
kernel: pmm has 4162932 of 4180806 frames free
acpi: madt 4 cpus, lapic at 0xfee00000, 1 ioapics
pci: 02:00.0 10ec:8168 class 02/00 irq 11 pcie
usb: keyboard 046d:c31c on xhci0 port 8
ahci: port 0 disk SSD240G, 468862128 sectors
kernel: root disk ub0 (usb, …, boot disk)
kernel: live stick, the session lives in RAM, up to 983 MiB
net: nic rtl8168g mac 52:54:00:12:34:56 msi
net: dhcp 192.168.1.20/24 gateway 192.168.1.1 …
SELFTEST OK (23 checks)
```

`root disk ub0` sagt, dass TamXOs vom USB-Stick läuft, und `live stick`,
dass die Sitzung im RAM bleibt. Erscheint der
Stick nicht im Boot-Menü oder bleibt der Start stehen, hilft die
[Tabelle der Lösungen](../guide/install.md#wenn-etwas-schiefgeht).

## 2. Der erste Start

TamXOs richtet die Sitzung im RAM ein: Es formatiert dort ein
Dateisystem, legt den Admin `tam` an und erzeugt seinen eigenen
SSH-Host-Schlüssel und sein TLS-Zertifikat. Dann öffnet sich die
Sitzung von selbst als `tam`, ohne Passwort; du musst nichts tippen.

Kein Passwort wird abgefragt, und nichts wird auf den Stick geschrieben;
der nächste Start beginnt frisch. Die Tastaturbelegung ist deutsch;
`keymap us` wechselt zu einer US-Tastatur. Enter auf dem Desktop öffnet
ein Terminalfenster mit der Shell. F12 zeigt das Boot-Protokoll wieder.
Der Ausschaltknopf am rechten Ende der Statusleiste oder Strg+Alt+Entf
startet den PC neu oder fährt ihn herunter.

## 3. Umsehen

```
tamxos:/# disks
sd0 ahci 468862128 sectors 228936 MiB SSD240G mbr
ub0 usb 7821312 sectors 3819 MiB USB Stick root
tamxos:/# parts
sd0 ahci 228936 MiB mbr signature 1a2b3c4d
  sd0p1 2048-466862079 227953 MiB linux active ext4 label "" uuid 0f1e2d3c-…
  sd0p2 466864126-468860927 975 MiB extended
  sd0p5 466864128-468860927 975 MiB swap swap
  free primary slots: 3 4
…
tamxos:/# net
nic rtl8168g link up ip 192.168.1.20/24 gateway 192.168.1.1 dhcp
…
tamxos:/# usb
…
```

- `disks` listet jede Platte mit ihrem Zustand: `root` ist der Stick,
  `mbr` oder `gpt` eine Platte mit einem anderen System, `blank` eine
  leere.
- `parts` zeigt die Partitionen, Dateisysteme und freien Lücken jeder
  Platte. Es liest nur.
- `net` zeigt die Netzwerkkarte, ihre Verbindung und die Adresse, die
  sie bekommen hat.
- `stick` zeigt, wie viel RAM die Sitzung belegt.
- `help` listet alle Befehle; `help <befehl>` erklärt einen.

## 4. Von einem anderen Rechner anmelden

Ohne Passwort kann sich niemand von außen anmelden, also hält ein
Live-Stick jeden Zugang zu. Um es auszuprobieren, gib dem Admin des
Sticks mit `stick persist` einen Namen und ein Passwort. Das macht den
Stick auch beständig: Die Sitzung zieht aus dem RAM auf den Stick und
bleibt von nun an erhalten. Dann öffne SSH:

```
tamxos:/# stick persist
user name of the stick's admin (Enter to stop): bob
password for bob:
retype new password:
stick: persistent; the session goes on on the stick, and bob logs in with the password from now on
tamxos:/# access ssh on
access ssh on, web off, viewer off, echo off
```

Von jedem Rechner im selben Netz, mit der Adresse, die `net` zeigt:

```
ssh bob@192.168.1.20
```

und dem Passwort. Im Browser zeigt `http://192.168.1.20/` oder
`https://192.168.1.20/` den Desktop mit eigener Anmeldung, sobald `access
web on` ihn geöffnet hat; das Zertifikat ist das von TamXOs selbst, also
fragt der Browser einmal, ob du ihm vertraust
([login.md](../guide/login.md)). Vom nächsten Start an verlangt auch der
Bildschirm des PCs diese Anmeldung.

Um dich mit einem Schlüssel statt dem Passwort anzumelden, kopiere deinen
öffentlichen Schlüssel ins Home-Verzeichnis des Admins, das ist `/`:

```
ssh bob@192.168.1.20 "mkdir .ssh"
scp -O ~/.ssh/id_ed25519.pub bob@192.168.1.20:.ssh/authorized_keys
```

`stick live erase` macht den Stick wieder live: Sein nächster Start
löscht das Dateisystem des Sticks mit jedem Nutzer und jeder Datei darauf
([stick.md](../guide/stick.md)).

`-O` wählt das klassische scp-Protokoll; TamXOs spricht beide, die
Beispiele dieser Dokumentation nutzen es aber.

Behält der PC ein anderes System, das von deinem Router dieselbe Adresse
bekommt, lehnt dein SSH-Client den Schlüssel von TamXOs mit `Host key
verification failed` ab, weil die Adresse ihm vorher einen anderen
Schlüssel gezeigt hat. Gib TamXOs einen eigenen Namen für den Schlüssel:
`ssh -o HostKeyAlias=tamxos bob@<adresse>`.

## 5. Das Boot-Protokoll

`BOOTLOG.TXT` auf der FAT32-Partition des Sticks enthält das Protokoll
des letzten Starts. In TamXOs ist es `cat /boot/BOOTLOG.TXT`; an einem
anderen Rechner erscheint der Stick als kleines Laufwerk mit dieser
Datei. Wenn auf deinem PC etwas nicht geht – kein Netz, eine fehlende
Platte, ein Start, der stehen bleibt –, sagen diese Datei oder ein Foto
des Bildschirms, wo.

## Was du jetzt hast

TamXOs läuft auf deinem PC vom Stick, du weißt, was es gefunden hat, und
du erreichst es über das Netzwerk. Du kannst hier aufhören: Stick
abziehen, und der PC ist wie vorher.

**Weiter:** [Teil 4 – Installieren](04-install.md), wenn TamXOs von der
Platte des PCs starten soll.
