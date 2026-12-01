# Teil 1 – Was TamXOs ist

TamXOs ist ein Betriebssystem, von Grund auf neu geschrieben.
„Von Grund auf“ ist wörtlich gemeint: Der Kernel, die Sprache, in der er
geschrieben ist, der Compiler für diese Sprache, der Assembler, der
Maschinencode-Encoder und der Bootloader gehören alle zum Projekt. Nichts
von Linux, keine C-Bibliothek und kein fremder Bootloader steckt darin.

Das X in den Namen steht für cross, wie bei Cross-Plattform oder
Cross-Compiler: TamXOs ist ein Cross Operating System, und TamXL, die
TamX Language, die Sprache, in der es geschrieben ist.

## Die Idee

Die meisten Betriebssysteme sind in C geschrieben und werden mit
Werkzeugen gebaut, die älter sind als die Systeme selbst. TamXOs fragt,
was passiert, wenn man mit einer Sprache neu anfängt, die für einen
Kernel gemacht ist. Diese Sprache ist **TamXL** (Dateien `.tmxl`). Ihre
Typprüfung weiß Dinge, die ein C-Compiler nicht weiß:

- ob ein Zeiger in den Speicher führt, in die Register eines Geräts oder
  zu einer physischen Adresse, die man nicht direkt lesen darf,
- ob eine Prozedur in einem Interrupt-Handler laufen darf,
- welche Werte geheim sind und keine Verzweigung entscheiden dürfen.

Neue Ideen kommen in die Typprüfung; der Codegenerator bleibt einfach.
Das [Sprachhandbuch](../language/overview.md) und der
[Kurs](../course/README.md) beschreiben TamXL.

## Wie es sich selbst baut

Ein System, das in seiner eigenen Sprache geschrieben ist, hat ein
Henne-Ei-Problem: Der erste Compiler kann noch nicht in dieser Sprache
geschrieben sein. TamXOs löst es in zwei Schritten:

1. **Der Seed-Compiler `tamxlc`**, in Rust geschrieben und nur mit dessen
   Standardbibliothek, übersetzt den Kernel auf deinem Rechner und
   schreibt ein Platten-Image.
2. **Der Kernel enthält einen eigenen Compiler**, in TamXL geschrieben.
   Auf einem laufenden TamXOs übersetzt der Shell-Befehl `build
   tamxos.toml` den Kernel noch einmal, und heraus kommt dasselbe Image,
   Byte für Byte. `install` setzt es ein, und der nächste Start läuft mit
   dem Kernel, den TamXOs selbst gebaut hat.

Nach dem ersten Image braucht TamXOs deinen Rechner also nicht mehr, um
neue Versionen von sich zu bauen.

## Was TamXOs kann

- **Eine Shell** mit Dateien, Verzeichnissen, Nutzern, Besitzern und
  Rechten, erreichbar am Bildschirm des PCs und über **SSH** von jedem
  normalen SSH-Client, mit `scp` und `sftp` für Dateien.
- **Einen Desktop** mit Terminalfenstern und Programmen – einem
  Dateimanager, einem Editor, einem Bildbetrachter, einem Rechner und
  einer Uhr – am Bildschirm des PCs und im Webbrowser über HTTP oder
  HTTPS (TLS 1.3 mit eigenem Zertifikat), und in einem kleinen eigenen
  Viewer.
- **Ein eigenes Dateisystem**, TamFS, mit Journal gegen Stromausfall und
  auf Wunsch mit Verschlüsselung per Passphrase.
- **Einen eigenen Netzwerk-Stack**: Ethernet, ARP, IPv4, ICMP, UDP, TCP,
  DHCP.
- **Treiber** für SATA- (AHCI) und NVMe-Platten, USB-Tastaturen, -Mäuse,
  -Tablets und -Sticks über xHCI, PS/2, die Netzwerkkarten Intel e1000
  und igb und Realtek RTL8111/8168 und RTL8125, und die Firmware des PCs:
  BIOS und UEFI, ACPI, APIC und HPET.
- **Partitionswerkzeuge**, mit denen es neben Linux oder Windows leben
  kann: `parts` listet die Platten, `ext4 info` und `ntfs info` prüfen
  ein Linux- oder ein Windows-Dateisystem, `shrink` schafft Platz,
  `install-part` zieht ein.

## Was es nicht kann

TamXOs ist kein Ersatz für Windows oder Linux. Es gibt kein WLAN, keinen
eigenen Treiber für Grafikkarten (der Bildschirm ist der Framebuffer, den
die Firmware einrichtet) und keinen Webbrowser. Seine eigenen Programme
sind TamXL-Programme, die `run` und `start` übersetzen und ausführen;
Programme anderer Systeme und Geräte, für die es keinen Treiber hat, etwa
eine Grafikkarte, laufen in einem Linux-Gast, den sein Hypervisor
startet.

## Was das Projekt enthält

| Ordner | Inhalt |
| --- | --- |
| `seed/` | der Seed-Compiler `tamxlc` in Rust: Encoder, Assembler, TamXL-Frontend, Codegenerator, Image- und Stick-Schreiber |
| `boot/` | Stage 1 (der erste Sektor), Stage 2 und der UEFI-Loader, im eigenen Assembler des Projekts |
| `kernel/` | das Betriebssystem in TamXL; `kernel/tamxl/` ist der Compiler im Kernel; `kernel/tests/` die Tests |
| `clients/` | die Webseite des Browser-Desktops und der eigene Viewer |
| `docker/` | der Container, in dem QEMU den PC spielt, für die Entwicklung |
| `scripts/` | Verteilen auf den Entwicklungsserver, die Tests, das Schreiben des Sticks |
| `docs/` | diese Einführung, das Benutzerhandbuch, das Sprachhandbuch, der Kurs, die Entwürfe und Entscheidungen, die Roadmap |
| `editors/` | eine VS-Code-Erweiterung für TamXL |

## Wo es läuft

Während der Entwicklung läuft TamXOs in einem Container auf einem Server,
in dem der Emulator QEMU den PC spielt. Auf einem echten PC läuft es von
einem **Live-Stick**: Der Stick enthält den Loader und den Kernel, die
Sitzung lebt im RAM, und die Platten des PCs bleiben unberührt. Von dort
kann es auf die Platte des PCs umziehen, auf eine eigene Platte oder
neben Linux.

Die [Roadmap](../roadmap.md) erzählt die Geschichte Meilenstein für
Meilenstein, vom ersten Start im Container bis zum PC.

## Was du jetzt hast

Du weißt, was TamXOs ist und was du davon erwarten kannst.

**Weiter:** [Teil 2 – Bauen und der Stick](02-build-and-stick.md).
