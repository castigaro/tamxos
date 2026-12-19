*Deutsche Fassung von [README.md](../../README.md); das englische Original ist maßgeblich.*

<p align="center"><img src="../assets/logo.svg" width="288" alt="TamXOs"></p>

# TamXOs

TamXOs ist ein Betriebssystem, das von Grund auf neu gebaut wird:
eigener Kernel, eigene Systemsprache (TamXL, Dateien `.tmxl`), eigener
Assembler und Maschinencode-Encoder, eigener Bootloader. Von außen kommen nur
Rust für den Seed-Compiler, Docker und QEMU als Maschine, SeaBIOS und OVMF
als Firmware und ein Browser als Remote-Desktop-Client.

Das X in den Namen steht für cross, wie bei Cross-Plattform oder
Cross-Compiler: TamXOs ist ein Cross Operating System, und TamXL, die
TamX Language, die Sprache, in der es geschrieben ist. Es läuft auf
x86-64-PCs und auf der Raspberry-Pi-4-Familie (Pi 4 Model B und Pi 400,
aarch64; auf echter Hardware bisher nur am Pi 400 getestet), und jeder baut die
Images beider Byte für Byte so wie der Seed-Compiler.

Es wird als Docker-Container ausgeliefert, der den Kernel in QEMU bootet,
und installiert sich von einem USB-Stick auf einem PC, allein oder neben
Linux oder Windows, und von einer SD-Karte auf einem Pi der Pi-4-Familie
([guide/pi.md](guide/pi.md)). Jedes Release führt fertige Images für
beide, `tamxos-pi4-sd.zip` und `tamxos-pc-stick.zip`, die Raspberry Pi
Imager, balenaEtcher, Rufus oder `dd` schreiben; sie enthalten keine
Schlüssel und kein Passwort, und TamXOs nimmt beim ersten Start die ganze
Karte. Der Fernzugriff ist Aufgabe des Kernels selbst: Ein
SSH-kompatibler Server und ein Browser-Desktop über HTTP und WebSocket
laufen auf dem kerneleigenen Netzwerkstack.

## Was TamXOs kann

TamXOs läuft in einem Docker-Container, auf PCs, allein oder neben
Linux und Windows, und auf der Raspberry-Pi-4-Familie mit der Tastatur des Pi 400,
USB, Ethernet und einer USB-Soundkarte. In Kürze:

- **Kernel in TamXL** mit Interrupts, Paging über den ganzen RAM, einer
  Frame-Tabelle nach der Größe der Maschine mit einer Reserve für das
  System (`mem`), Programmspeicher, der bei der Anfrage verbucht und beim
  ersten Zugriff gefüllt wird, einer versiegelten Auslagerungsdatei neben
  dem RAM, Caches nach der Größe des RAMs, die unter Druck zurückgehen,
  Speicher, den Programme teilen, Bildschirmen bis 4K, PCI, ACPI, APICs,
  HPET und MSI-X auf QEMUs q35 und auf echten PCs, Speicher oberhalb von
  4 GiB, `reboot` und `poweroff`.
- **Eigener Netzwerkstack** über virtio-net, Intel e1000/e1000e/igb und
  Realtek RTL8111/8168/8125: Ethernet, ARP, IPv4, ICMP, UDP, TCP, DHCP.
- **SSH-Server** auf Port 22 (2222 im Container) mit Schlüsseln und Passwörtern, vier
  Sitzungen zugleich, `scp`, `scp -r` und `sftp`.
- **Desktop** mit einem Terminalfenster im Browser (HTTP auf Port 80,
  HTTPS mit TLS 1.3 auf 443; 8080 und 8444 im Container), im nativen
  Viewer `clients/native` (5900) und
  auf dem eigenen Bildschirm der Maschine mit PS/2- oder USB-Tastatur und
  -Maus; eine gemeinsame Sitzung mit Anmeldung.
- **Fernzugang nach Wahl**: SSH, der Web-Desktop und der Viewer lauschen
  nur, wie `/etc/access` und der Befehl `access` es sagen; ein Stick öffnet
  ohne Passwort keinen, und eine Installation von ihm fragt, welche sie
  öffnen soll, mit SSH als Empfehlung.
- **TamFS 3**: Verzeichnisse, Eigentümer, Rechte-Bits, ein Journal und
  ein verschlüsseltes Volume (ChaCha20-Poly1305), beim Start entsperrt;
  Nutzer mit Rollen und PBKDF2-Passwörtern in `/etc/users` und ein für
  Admins freigehaltener Anteil der Platte.
- **Boot** über BIOS und UEFI von derselben GPT-Platte mit eigener
  Stage 1, Stage 2 und `BOOTX64.EFI`; virtio-, AHCI-, NVMe- und
  USB-Platten; `install-disk` klont das System auf eine andere Platte.
- **Der Live-Stick** startet einen PC, ohne dessen Platten anzufassen
  oder etwas auf sich selbst zu hinterlassen – die Sitzung lebt im RAM,
  außer der Stick wurde mit `--persistent` geschrieben oder `stick
  persist` behält sie –,
  und die Partitionswerkzeuge installieren TamXOs neben Linux oder
  Windows: ext4 und NTFS werden geprüft und an Ort und Stelle
  verkleinert, GRUB oder die Firmware bootet beides
  ([docs/guide/dualboot.md](guide/dualboot.md)).
- **Mounts** lesen ext2/3/4, NTFS (auch komprimierte Dateien) und exFAT
  und schreiben ext4, NTFS, exFAT und FAT32 unter `/mnt`.
- **Self-Hosting**: Der in TamXL geschriebene TamXL-Compiler läuft auf
  TamXOs (`build tamxos.toml`), erzeugt Byte für Byte dasselbe Image wie
  der Rust-Seed und installiert es (`install tamxos.img`); `run` und
  `test` führen Programme und die Tests des Kernels auf TamXOs aus.
- **Härtung**: nicht ausführbare Daten, schreibgeschützter Code,
  Fuzz-Tests für Netz, Webserver und SSH.
- **Desktop mit Fenstern**: Shell-Fenster mit Zurückblättern, ein
  Startbildschirm mit Logo und Anmeldedialog und Programme als Prozesse
  (`start`, `ps`, `kill`, `top`, `log`) in Zeitscheiben mit eigenem
  Speicher, Diensten über `sys.call` und eigenen Fenstern
  ([docs/roadmap2.md](roadmap2.md)).
- **Ein Toolkit und ein Dateimanager**: `lib/ui/` zeichnet Listen,
  Felder, Menüs und Dialoge mit der Schrift des Kernels in das Fenster
  eines Programms, und `Files` ist ein Zwei-Fenster-Manager über `/`,
  `/boot`, die Mounts und das Home
  ([docs/guide/filemanager.md](guide/filemanager.md)).
- **Ein Editor**: `Edit` schreibt TamXL-Programme auf TamXOs mit Baum,
  Tabs, Rückgängig, den Farben des Compilers, Prüfen, Starten und Testen
  mit der Zeile des Fehlers und einer Terminal-Ansicht
  ([docs/guide/editor.md](guide/editor.md)).
- **Ein Betrachter, ein Rechner und eine Uhr**: `View` zeigt Texte und
  BMP-, PPM- und PGM-Bilder, `Calc` rechnet dezimal ohne Gleitkomma,
  `Clock` zeigt die Zeit, die Zone und eine Stoppuhr
  ([docs/guide/programs.md](guide/programs.md)).
- **Mehrere Kerne**: Jeder Kern plant Programme und ihre Threads, und der
  Kernel zieht Teil für Teil auf die Kerne: Die Domains des Typprüfers
  sagen, welche Daten jeder Teil erreicht; der Compiler baut auf einem
  eigenen Kern, das Dateisystem mit den Platten bedient die Dateiaufrufe
  von Programmen auf deren eigenen Kernen, jeder Kern treibt das Netz,
  seine Karten und TLS, sodass Übertragungen ihr Tempo halten, während
  alle Kerne Programme ausführen, und der Desktop zeichnet
  Programmfenster auf deren Kernen und liest Tastatur und Maus auf jedem
  Kern.
- **Gleitkommazahlen**: Programme rechnen mit `f64` und `f32` wie in C
  und Rust, die beiden Compiler falten gleich, der Kernel hält den
  SSE-Zustand jedes Programms, und `lib/math.tmxl` bringt die Funktionen
  von `math.h` aus C
  ([docs/language/types.md](language/types.md#gleitkommazahlen)).
- **Programme für Spiele**: Rohtasten, die rohe Maus und ein Baukasten
  für Klang in `lib/audio/` (ein Mischer und ein FM-Synthesizer) lassen
  Programme auf jede Taste reagieren und Klang spielen.
- **Netzwerk für Programme**: Programme horchen, verbinden sich und reden
  TCP über IPv4, ohne zu warten, zwei auf einer Maschine über 127.0.0.1,
  mit eigenen Sockets, die sich an ihrem Ende schließen
  ([docs/guide/programs.md](guide/programs.md)).
- **Ton** über einen eigenen Treiber von TamXOs für Intel HD Audio.
- **Ein eigener Hypervisor** auf VT-x mit EPT und der IOMMU: `vm`
  startet Linux-Gäste mit virtio-Platten, Netz und vsock, gibt ihnen
  echte Geräte wie eine Grafikkarte, leitet Ports in sie weiter, und
  Programme sprechen über `lib/guest.tmxl` mit einem Gast (ADR 0081).
  Der kleine Gast `linux` kommt aus `docker/guest/`; das Programm Guests
  holt weitere Gast-Sätze von einem Stick.
- **Verknüpfungen auf dem Desktop** mit Symbolen, Menü und Raster, und
  ein Handy-Modus, der den Desktop an den Bildschirm eines Handys
  anpasst.
- **Eine geführte Installation**: Das Programm Install auf dem Stick
  richtet TamXOs Schritt für Schritt auf einem PC ein.
- **Werkzeuge und Doku**: `tools/tamfs` liest eine TamXOs-Platte unter
  Windows oder Linux und hängt sie unter Linux über FUSE nur lesend ein; die [Einführung](intro/README.md), das
  [Benutzerhandbuch](guide/README.md), das Sprachhandbuch
  `docs/language/`, den Kurs `docs/course/` und seine Fortsetzung für
  Fortgeschrittene, `docs/advanced/`, gibt es auf Englisch und Deutsch
  (`docs/de/`).

Die Roadmaps, [docs/roadmap.md](roadmap.md) bis
[docs/roadmap8.md](roadmap8.md), halten fest, wie TamXOs Meilenstein für
Meilenstein dorthin kam.

TamXOs liefert nur, was ein Betriebssystem braucht (ADR 0114). Spiele
und Anwendungen darüber hinaus, etwa der Chat mit einem Sprachmodell
und der Videoplayer mit dem Gast für die Grafikkarte, den sie benutzen,
liegen im Repository `tamxos-apps`; jedes hat eine Seite, die sagt, was
es braucht und wie man es installiert.

## Build

Der Seed-Compiler braucht Rust 1.98 oder neuer und sonst nichts. Der
SSH-Host-Schlüssel, die Anmeldeschlüssel und der Passwort-Hash stammen aus einer
nicht versionierten `.env`; sie wird einmalig mit `scripts/init-env.ps1`
erzeugt (oder `.env.example` kopieren). Sie erreichen den Kernel beim Booten
und gelangen nie ins Image.

Anmeldung: Die Nutzer stehen in `/etc/users` auf der TamXOs-Platte; der
erste Start legt die Datei mit dem Admin `tam` an, dessen Home `/` ist
(eine Installation vom Stick benennt ihren Admin selbst). Die
Ed25519-Schlüssel in `TAMXOS_AUTHORIZED_KEY` (mehrere, durch Leerzeichen
getrennt) melden sich als `tam` an, und jeder Nutzer darf sich mit den
`ssh-ed25519`-Zeilen der Datei `~/.ssh/authorized_keys` im eigenen Home
anmelden; ein neuer Schlüssel wird daher mit
`scp -O ~/.ssh/id_ed25519.pub tam@<host>:.ssh/authorized_keys` hinzugefügt
(vorher mit einer vorhandenen Datei zusammenführen). `TAMXOS_PASSWORD` enthält
den PBKDF2-Hash-String des Passworts von `tam`
(`scripts/init-env.ps1 -Password <text>`) oder `*` für keines (`-KeyOnly`).
Er initialisiert `/etc/users` nur, wenn TamXOs die Datei anlegt; danach ändert
`passwd` in der Shell die Passwörter, und Admins legen Nutzer mit `useradd` an
([docs/de/guide/users.md](guide/users.md)). Der Desktop braucht einen Nutzer
mit Passwort.

```
cd seed
cargo test
cargo run --release -- build ../tamxos.toml
```

Das schreibt `build/tamxos.img` (rohes Disk-Image), `build/tamxos.efi` (den
UEFI-Loader mit dem Kernel), `build/tamxos.map` (Symbolkarte) und
`build/tamxos.lst` (Listing).

## Run

Der Container braucht kein Rust. Er bootet mit KVM ein Bootstrap-Image, das
der Seed baut und das als Anhang eines GitHub-Release mit dem Tag
`bootstrap-…` veröffentlicht wird, und reicht die `.env` als
Firmware-Konfigurationsdatei `opt/tamxos/keys` von QEMU an den Kernel weiter.
`scripts/deploy.ps1` kopiert den Baum, das Bootstrap-Image und die `.env` auf
den Docker-Host, startet den Container, lädt die Quellen auf TamXOs hoch, lässt
es seinen eigenen Kernel bauen und installieren und startet es neu, sodass
der laufende Kernel der ist, den TamXOs gebaut hat (ADR 0021):

```
scripts/bootstrap.ps1
scripts/deploy.ps1 -Bootstrap build/bootstrap/tamxos.img
```

Die erste Zeile lässt den Seed `build/bootstrap/tamxos.img` bauen. Ohne
`-Bootstrap` lädt das Deploy-Skript das neueste Bootstrap-Release mit `gh`
herunter; `scripts/bootstrap.ps1 -Publish` legt eines an. Das Image enthält
keine Schlüssel, daher dient dasselbe Image jeder Installation.
`scripts/smoke.ps1` prüft die Boot-Marker.

`scripts/site.env` (eine Kopie von `scripts/site.env.example`) nennt den
Docker-Host und die Bäume. Dort können zwei Instanzen laufen: Jedes Skript
zielt auf `tamxos-next` (Ports 2223, 8081, 8445 und 5901), auf der eine
neue Runde zuerst läuft, außer es bekommt `-Instance ""` für `tamxos`
(2222, 8080, 8444 und 5900).

## Layout

Verzeichnislayout, Projektregeln, Bauen und Testen stehen in [CONTRIBUTING.md](CONTRIBUTING.md), die
Benutzung von TamXOs beschreibt `docs/guide/README.md`, die Sprache
`docs/language/overview.md`.

## Lizenz

TamXOs ist freie Software unter der GNU General Public License, Version 3
oder (nach Ihrer Wahl) jeder späteren Version; siehe
[LICENSE](../../LICENSE). Die Lizenz gilt für Code, Doku und Kurs
gleichermaßen, außer für die Teile unten. Wer TamXOs oder eine
geänderte Fassung weitergibt, gibt den Quellcode unter derselben Lizenz
mit.

Worauf Programme aufbauen, steht stattdessen unter MIT, damit Programme
jeder Lizenz es benutzen können: `lib/` und die Beispiele und Lösungen
des Kurses und der Reihe für Fortgeschrittene; siehe
[LICENSE-MIT](../../LICENSE-MIT) und ADR 0115.

Copyright © 2026 The TamXOs Authors.
