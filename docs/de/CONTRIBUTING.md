# An TamXOs arbeiten

TamXOs ist ein Betriebssystem, von Grund auf in einer eigenen
Sprache geschrieben (TamXL, gesprochen „TamX Language“, Dateien `.tmxl`;
der Compiler heißt `tamxlc`); das X steht für cross, wie bei
Cross-Plattform. Diese Seite enthält die Regeln des
Repositorys, seinen Aufbau, wie man es baut, testet und ausrollt, und die
Invarianten, die eine Änderung an anderer Stelle brechen kann. Jedes
Teilsystem hat eine Designseite; [kernel/index.md](kernel/index.md) nennt
sie mit ihren Dateien und Tests.

## Regeln

- **Sprache:** Code, Bezeichner, Schlüsselwörter, Kommentare,
  Commit-Nachrichten, PR- und Issue-Texte und die ADRs unter
  `docs/decisions/` sind englisch. Jede andere Seite unter `docs/`, diese
  Seite und die README entstehen zuerst auf Englisch und haben ein
  deutsches Gegenstück unter `docs/de/` mit demselben relativen Pfad (die
  README als `docs/de/README.md`, diese Seite als
  `docs/de/CONTRIBUTING.md`); eine Änderung an der einen Seite ist eine
  Änderung an beiden.
- **Von Grund auf:** Die einzige fremde Werkzeugkette ist Rust für den
  Seed-Compiler unter `seed/`, nur die Standardbibliothek, keine Crates.
  Kein Bootloader, Assembler, Linker, keine libc und keine Laufzeit von
  außen. Erlaubte Laufzeitbausteine: Docker, QEMU, SeaBIOS, OVMF
  (UEFI-Firmware für QEMU, ADR 0022), der Browser (als Laufzeit des
  Desktop-Clients) und Gastsysteme, die der Hypervisor ausführt (ein Linux
  mit Treiber und Firmware eines Herstellers, ADR 0081), außerhalb des
  Repositorys gebaut; fremde Treiber laufen nur in solchen Gästen.
- **Neues gehört in den Typprüfer**, nie in den Codegenerator. Ein
  Merkmal kommt erst in den Seed, wenn drei Aufrufstellen es brauchen,
  und es kommt mit einem Test (M80 wich auf Entscheidung des Nutzers von
  der Regel der drei Aufrufstellen ab, ADR 0111).
- **Keine versteckte Speicheranforderung.** Die Sprache fordert nie
  selbst Speicher an. Erzeugter Code nutzt SSE nur für `f64` und `f32`,
  nur `xmm0` und `xmm1` und nur innerhalb einer Operation; ein Build aus
  einem Manifest lehnt Gleitkomma ab, sodass Kernel und Interrupt-Stubs
  SSE nie berühren (ADR 0111).
- **Zeilenenden:** LF; `*.ps1` und `*.cmd` CRLF mit UTF-8-BOM
  (`.gitattributes` setzt das durch).
- **Git:** Arbeit auf Branches, PR nach `main`, Merge-Commits (kein
  Squash, kein Rebase). Commit-Nachrichten: eine kurze englische
  Betreffzeile, der Text sagt, warum.
- **Version:** `VERSION` in `kernel/main.tmxl`, dazu `SHELL_VERSION` in
  `kernel/shell.tmxl` und `DESKTOP_VERSION` in `kernel/desktop.tmxl`
  gleich; die mittlere Zahl steigt mit einer Runde, die Funktionen
  hinzufügt, die letzte mit einer, die nur Fehler behebt (die erste
  wurde 1 mit den Namen und der ersten Veröffentlichung, ADR 0112).
  Skripte lesen sie aus `kernel/main.tmxl`.
- **Entscheidungen** kommen als kurze ADRs nach `docs/decisions/`.
  `docs/roadmap.md` und ihre Nachfolger ändern sich, wenn sich ein
  Meilenstein ändert.
- **Die Doku bleibt in beiden Sprachen aktuell**, mit jeder Runde: das
  Benutzerhandbuch (`docs/guide/`, mit `install.md`), die Einführung, die
  Designseiten und die Roadmap. Der Kurs (`docs/course/`, achtzehn
  Lektionen) und die Reihe für Fortgeschrittene (`docs/advanced/`,
  Threads und Domänen) sind abgeschlossen: keine neuen Lektionen oder
  Videos. Eine Änderung, die ihnen widerspricht oder sie bricht, wird dort
  trotzdem behoben, und ein neues Sprachmerkmal wird im Sprachhandbuch
  (`docs/language/`) beschrieben und in der Übersicht der Reihe für
  Fortgeschrittene genannt. Beispiele und Lösungen des Kurses übersetzen
  weiter mit den Ergebnissen, die die Lektionen nennen; die Programme der
  Reihe für Fortgeschrittene liefern unter `tamxlc run --restricted` (ein
  Thread, da jeder Dienst 0 antwortet) und unter `start` dasselbe
  Ergebnis.
- **Code-Kommentare:** ein sachlicher Satz. Keine in öffentlich
  ausgelieferten Dateien (HTML, CSS und JavaScript des Web-Clients).
- **Keine persönlichen Daten:** keine echten Namen, Rechnernamen,
  Adressen eines Heimnetzes oder Pfade eines Rechners im Repository;
  Werte der Umgebung stehen in den nicht eingecheckten Dateien
  `scripts/site.env` und `.env`.
- **Lizenz:** TamXOs steht unter GPL-3.0-or-later (`LICENSE`); `lib/`
  und die Beispiele und Lösungen des Kurses und der Reihe für
  Fortgeschrittene stehen unter MIT (`LICENSE-MIT`), damit Programme
  jeder Lizenz sie benutzen können (ADR 0115). Code, der aus einem
  MIT-Teil ins System wandert, wird GPL; Code des Systems kommt nur
  durch die Entscheidung des Nutzers in einen MIT-Teil, und fremder Code
  kommt in keinen der beiden Teile.

## Aufbau

- `seed/` – der Seed-Compiler `tamxlc` in Rust: x86-Encoder, Assembler,
  TamXL-Frontend, Codegenerator, Image-Schreiber. `cargo test` führt
  alles ohne QEMU aus.
- `boot/` – Stufe 1 (MBR), Stufe 2 und der UEFI-Lader `uefi.asm` im
  eigenen Assembler-Dialekt des Projekts.
- `kernel/` – das Betriebssystem in TamXL; `kernel/tamxl/` ist der in
  TamXL geschriebene Compiler (M6b), eine Portierung des Seeds auf
  statischen Arenen; `kernel/tests/` und die `tests/`-Ordner neben den
  Teilsystemen enthalten die Host-Tests, `kernel/tests/data/` deren
  Testdaten.
- `lib/` – die Programmbibliothek, die der Kernel einbettet und an
  `use "/lib/..."` ausliefert, wenn die Platte keine Kopie hat:
  `sys.tmxl` (die Dienste hinter `sys.call`, M34), `ui/` (das Toolkit:
  `ui.tmxl`, `keys.tmxl`, `widgets.tmxl`, `utf8.tmxl`),
  `tamxl/lexer.tmxl` (die Kopie des Compiler-Lexers, mit der der Editor
  färbt), `alloc.tmxl` (Blöcke aus einer Zuteilung), `thread.tmxl` (das
  Schloss hinter `locked` und `enter`, ein Kanal, `par_for`),
  `guest.tmxl` (Anfragen an einen Gast), `audio/` (der Mischer `mix.tmxl`
  und der FM-Synthesizer `opl.tmxl`) und `math.tmxl` (die Funktionen von
  C99s `math.h` für `f64` und `f32`). Ein `use`-Pfad mit führendem
  Schrägstrich beginnt auf TamXOs an der Wurzel der Platte und unter
  `tamxlc` im Arbeitsverzeichnis.
- `programs/` – Programme für `start`. Im Kernel eingebettet und über
  Desktop-Icons gestartet: `files/` (Dateimanager), `edit/` (Editor),
  `view/`, `calc/`, `clock/`, und auf einem Stick `install/` (der
  Installer) und `guests/` (Gast-Sätze vom Stick). Von der Platte
  gestartet: `hello`, `pixels`, `keys`, `fm`, `mouse`, `floats`, `par`,
  `ask`, `stream`, `tone`, `fingers` und die Lastprogramme der Tests. Die
  Upload-Skripte kopieren jeden Ordner unter `programs/`, seine `*.tmxl`
  und die Bilder für Verknüpfungen (`*.ppm`). Spiele und Anwendungen
  über das System hinaus, etwa der Chat und der Videoplayer, liegen im
  Repository `tamxos-apps` (ADR 0114).
- `docs/` – Einführung (`docs/intro/`), Benutzerhandbuch (`docs/guide/`,
  `install.md` für einen echten PC), Sprachhandbuch (`docs/language/`),
  Kurs (`docs/course/`), Reihe für Fortgeschrittene (`docs/advanced/`),
  Bootprotokoll, Designseiten (`docs/kernel/`), Entscheidungen
  (`docs/decisions/`) und die Roadmaps (`docs/roadmap.md` bis M30,
  `roadmap2.md` M31 bis M37, `roadmap3.md` M38 bis M46, `roadmap4.md` M47
  bis M56, `roadmap5.md` M57 bis M66, `roadmap6.md` M67 bis M75,
  `roadmap7.md` ab M76).
- `docker/` – der Container, der TamXOs ausführt (`Dockerfile`,
  `compose.yml`, `run-qemu.sh`), `guest/` (der kleine Linux-Gast `linux`
  und sein Daemon `tamxd`) und `dualboot/` (der Helfer, der Debian-ähnliche
  Platten und die Testdaten der Dateisysteme baut).
- `scripts/` – Skripte für Deploy, Bootstrap, Stick und Tests
  (PowerShell 7); `course-video/` macht aus dem Kurs Videos mit
  Sprecherstimme.
- `clients/` – der Desktop-Client im Browser (`web/index.html`) und der
  native Viewer (`native/`, Rust nur mit Standardbibliothek,
  `tamxos-view.exe`).
- `tools/tamfs/` – das Host-Werkzeug `tamfs` (Rust nur mit
  Standardbibliothek): liest eine TamFS-Platte unter Windows oder Linux
  und stellt sie unter Linux über FUSE bereit.
- `editors/vscode/` – die VS-Code-Erweiterung für TamXL (Grammatik,
  Theme, Snippets, IntelliSense, Diagnosen aus `tamxlc check`), reines
  JavaScript ohne npm-Abhängigkeiten; `node --test editors/vscode/test`
  führt ihre Tests aus, `editors/vscode/install.ps1` installiert sie.

## Bauen

- `cd seed && cargo test` – Tests für Encoder, Assembler, Parser, Prüfer,
  Codegenerator und Ausführung auf dem Host (Windows und Linux, ohne
  QEMU).
- `cd seed && cargo build --release`, dann im Wurzelordner des
  Repositorys `seed/target/release/tamxlc build tamxos.toml` – schreibt
  `build/tamxos.img`, `build/tamxos.efi` (den UEFI-Lader, aus dem
  Abschnitt `[efi]` des Manifests), `build/tamxos.map` und
  `build/tamxos.lst` unter dem Arbeitsverzeichnis; `--no-kernel` baut nur
  den Bootcode.
- `tamxlc run <datei.tmxl>` führt ein Programm oder einen Host-Test auf
  dem Entwicklungsrechner aus; jeder Host-Test (`*_test.tmxl` unter
  `kernel/` und `lib/`) endet mit `result: 0`, und
  `docs/course/examples/10-buggy_test.tmxl` des Kurses scheitert mit
  Absicht.
- `tamxlc stick tamxos.toml [--size <MiB>] [--active] [--persistent]`
  schreibt das Image des Live-Sticks `build/tamxos-stick.img`;
  `scripts/write-stick.ps1` schreibt es aus einer PowerShell mit
  Administratorrechten auf einen USB-Datenträger, nachdem dessen Nummer
  zweimal eingegeben wurde.
- `scripts/bootstrap.ps1` – der Seed baut Bootstrap-Image und Lader nach
  `build/bootstrap/`; `-Publish` veröffentlicht beide auf GitHub als
  `bootstrap-…`.
- `clients/native` und `tools/tamfs`: `cargo build --release`, nur mit
  Standardbibliothek wie der Seed.

## Ausrollen auf einen Docker-Host

- `scripts/site.env.example` nach `scripts/site.env` kopieren (wird nie
  eingecheckt) und den SSH-Alias des Docker-Hosts, den Schlüssel für
  `tam` und die Bäume der Instanzen eintragen; `.env.example` nach `.env`
  kopieren oder `scripts/init-env.ps1` ausführen (siehe Geheimnisse).
- `scripts/deploy.ps1` kopiert den Baum, das Bootstrap-Image
  (`-Bootstrap <datei>` oder das neueste `bootstrap-`-Release des
  Repositorys) und die `.env` auf den Docker-Host, startet den Container
  und lässt TamXOs seinen eigenen Kernel bauen, installieren und starten
  (`-NoSelfBuild` lässt das aus, `-Reinstall` legt den Bootstrap wieder in
  den Bootbereich).
- Zwei Instanzen: `tamxos` (Ports 2222→22, 8080→80, 8444→443, 5900→5900,
  7007→7) und `tamxos-next` (2223, 8081, 8445, 5901, 7008;
  `docker/instance-next.env`: 3 GiB, 4 Kerne, UEFI, die Testplatten).
  Jedes Skript zielt auf `tamxos-next`, solange es nicht `-Instance ""`
  bekommt.
- Der Container führt QEMUs q35-Maschine aus (`TAMXOS_MACHINE`, `pc` für
  i440fx) mit `TAMXOS_MEM`, `TAMXOS_SMP`, `TAMXOS_FIRMWARE` (`bios` oder
  `uefi`), `TAMXOS_NIC`, `TAMXOS_USB`, `TAMXOS_STICK`, `TAMXOS_SCREEN` und
  `TAMXOS_TEST_DISKS`. Dateien in seinem Volume ändern einen Start:
  `/data/machine` (Speicher, Kerne, CPU-Flag), `/data/firmware`,
  `/data/nic`, `/data/usb`, `/data/stick`, `/data/screen`, `/data/iommu`,
  `/data/passnic`, `/data/hda` und `/data/boot-from`.
- QEMUs Bildschirm liegt auf VNC-Display `:10` an der Loopback-Adresse
  des Hosts (Port 5910, 5911 für `tamxos-next`), QMP auf
  `127.0.0.1:4444` im Container, das die Konsolentests über
  `docker exec` nutzen.
- Das Volume enthält eine GPT-Platte: schützender MBR mit Stufe 1, die
  GPT, eine BIOS-Boot-Partition 34–8191 (Stufe 2, Kernel, die Marke in
  8191), TamFS ab 8192, eine ESP von 36 MiB mit FAT32 und die
  Sicherungs-GPT; neue Platten haben 256 MiB. `run-qemu.sh` installiert
  das Bootstrap-Image, wenn es sich geändert hat, bei
  `TAMXOS_REINSTALL=1` oder wenn TamXOs nie seinen eigenen Build
  installiert hat.
- Auf dem Docker-Host gibt es keine CI und kein Rust: Der Seed baut das
  Bootstrap-Image auf dem Entwicklungsrechner, TamXOs baut jeden Kernel
  danach.

## Geheimnisse

Schlüsselmaterial kommt nie ins Repository. Die nicht eingecheckte `.env`
enthält `TAMXOS_HOST_SEED`, `TAMXOS_AUTHORIZED_KEY` (die öffentlichen
Ed25519-Schlüssel, die sich als `tam` anmelden dürfen, durch Leerzeichen
getrennt) und `TAMXOS_PASSWORD` (den PBKDF2-Hash
`pbkdf2-sha256$<iterationen>$<salt>$<hash>` von `tam`s Passwort, oder `*`
für keins; er füllt `/etc/users` nur, wenn TamXOs diese Datei anlegt),
wahlweise `TAMXOS_DISK_PASSPHRASE` (8 bis 128 druckbare ASCII-Zeichen; sie
entsperrt die verschlüsselte Platte beim Start und verschlüsselt eine
leere; ohne sie wartet eine gesperrte Platte an der lokalen Eingabe oder,
mit `tam`s Schlüssel in der `.env`, auf `unlock` über SSH). Das Image
trägt keine Schlüssel: `deploy.ps1` kopiert die `.env` auf den
Docker-Host, Compose bindet sie als Secret `tamxos_env` ein, und
`run-qemu.sh` gibt sie QEMU als fw_cfg-Datei `opt/tamxos/keys`, die der
Kernel beim Start liest. `scripts/init-env.ps1` erzeugt eine neue
(`-Password <text>` oder `-KeyOnly`; `-DiskPassphrase <text>`, nie von
selbst erzeugt).

## Testen

Die Skripte unter `scripts/*-test.ps1` prüfen vom Entwicklungsrechner aus
je einen Bereich auf einer laufenden Instanz; die erste Zeile jedes
Skripts sagt, was es prüft. Welche Tests eine Runde ausführt, in drei
Stufen:

1. **Immer:** `cargo test` in `seed/`, jeder `*_test.tmxl` über
   `tamxlc run` lokal, dann auf `tamxos-next` `smoke`, `dev-test` (jeder
   Host-Test auf TamXOs selbst) und `selfhost-test` (das auf TamXOs
   gebaute Image, Byte für Byte das des Seeds).
2. **Nach Bereich**, die Skripte dessen, was sich geändert hat:
   - Compiler-Frontend oder Prüfer (`seed/src/lang`, `kernel/tamxl`
     außerhalb des Codegenerators): `run-safety-test`, `proc-test`;
   - Prozesse, Dienste, Threads, `lib/sys.tmxl`, `lib/thread.tmxl`,
     geteilter Speicher: `proc-test`, `smp-test`, `threads-test`,
     `run-safety-test`, `files-test`, `edit-test`, `apps-test`,
     `share-test`, `guest-test`;
   - Desktop, Konsole, Eingabe, Zeichnen, Dialoge, `lib/ui`,
     `lib/audio`, `programs/`: `desktop-test`, `console-test`,
     `files-test`, `edit-test`, `apps-test`, `native-test`, `usb-test`,
     `desk-load-test`, `pass-test` für die Freigabe des Bildschirms und
     `guest-test` für die Programme, die einen Gast fragen;
   - USB: `usb-test`, `stick-test`;
   - der Live-Stick, der Setup-Block, Installationen vom Stick, Nutzer:
     `stick-test`, `dualboot-test`, `disk-test`, `install-test`,
     `users-test`, `console-test` und `installer-test` für den Installer;
   - Netzwerkstapel und Kartentreiber: `echo-test`, `ssh-test`,
     `sftp-test`, `net-load-test`, `tls-test`, `nic-test`, `native-test`,
     `desktop-test`, `net-cores-test` und `vm-linux-test` für
     `nic_promisc` und `vmtap`;
   - SSH, Nutzer, Schlüssel, Anmeldungen: `ssh-test`, `sftp-test`,
     `auth-test`, `users-test`, `unlock-test`;
   - TLS und der Web-Desktop: `tls-test`, `desktop-test`;
   - Dateisystem, Journal, Verschlüsselung: `storage-test`, `sftp-test`,
     `users-test`, `reboot-test`, `crypt-test`, `fs-threads-test`,
     `diskshare-test`, `tamfs-test`;
   - Plattentreiber, `blkdev`, Installation, GPT, ESP: `disk-test`,
     `storage-test`, `uefi-test`, `stick-test`, `install-test`,
     `reboot-test`, `pass-test`;
   - Partitionen, ext4, Mounts, NTFS, exFAT, Verkleinern: `mount-test`,
     `ntfs-test`, `ntfsw-test`, `ntfs-shrink-test`, `exfat-test`,
     `dualboot-test`, je nachdem, was die Änderung erreicht;
   - ACPI, Energie, Plattform: `platform-test`, `reboot-test`;
   - Virtualisierung, `virt.tmxl`, die IOMMU: `virt-test`;
   - der Hypervisor und die Gäste (`vmx`, `ept`, `vmexit`, `vm`, `vmpci`,
     `vmvirtio`, `vmblk`, `vmdisk`, `vmnet`, `vmtap`, `guestmem`,
     `vmvsock`, `vmshm`, `vmpass`): `vm-test`, `vm-linux-test`,
     `guest-test`, `pass-test`, `virt-test`, `smp-test`, `cores-test`,
     `proc-test` und `desktop-test`, wenn sich die Übergabe des
     Bildschirms ändert;
   - Speicher, Maschinengrößen, Programmfenster, die Speicherdienste,
     Seiten auf Anforderung, `winmap`, Swap, die Caches: `memory-test`,
     `windows-test`, `reserve-test`, `pages-test`, `swap-test`,
     `cache-test`;
   - Kerne, APICs, die MADT von ACPI: `cores-test`, `smp-test`;
   - der Scheduler, `sched.tmxl`, der Timer, Netzwerkringe: `sched-test`,
     `smp-test`, `threads-test`, `proc-test`;
   - Domänen, `kernel/compiler.tmxl`, Kernel-Jobs auf Kernen:
     `selfhost-test`, `build-load-test`, `fs-threads-test`,
     `run-safety-test`, `proc-test`, `smp-test`, `threads-test`;
   - Ton: `snd-test`;
   - nur Doku: Stufe 1 genügt.
3. **Die ganze Suite** (die Skripte der Stufen 1 und 2, die auf
   `tamxos-next` ohne einen Menschen laufen, mit `memory-test`,
   `cores-test` und `windows-test`), wenn eine Runde berührt, worauf jeder
   Test steht: `boot/`, den Startablauf in `kernel/main.tmxl`, Paging,
   `pmm`, `memory`, Interrupts und Timer (`idt`, `intr`, `lapic`,
   `ioapic`, `pit`, `hpet`), `smp`, den Scheduler und die Gates in
   `proc.tmxl`, den Codegenerator oder den Assembler eines der beiden
   Compiler, `tamxos.toml` oder `docker/`. Eine Änderung am Paging oder
   am frühen Start läuft einmal auch über SeaBIOS (`/data/firmware` mit
   `bios`): Unter UEFI ist der Bereich des Kernels reserviert, unter dem
   BIOS ist er nutzbarer Speicher.

Bedingungen der Skripte:

- `console-test` und `desktop-test` laufen nie gleichzeitig;
  `files-test`, `edit-test` und `apps-test` nie neben ihnen oder
  einander.
- `crypt-test` braucht `TAMXOS_DISK_PASSPHRASE` in der lokalen und der
  ausgerollten `.env` und lässt die Platte verschlüsselt zurück;
  `unlock-test` braucht diese verschlüsselte Platte.
- `sched-test` läuft mit `-Machines` aus PowerShell, nicht über
  `pwsh -File`.
- `chkdsk-test` und `chkdsk-shrink-test` laufen aus einer PowerShell mit
  Administratorrechten; ein Mensch bestätigt die UAC-Abfrage.
- `uefi-test` läuft vor jedem Ausrollen auf einen echten PC, gegen ein
  frisches `build/tamxos.efi` aus dem Wurzelordner des Repositorys.
- Tests, die den Web-Desktop, den Viewer oder das Echo brauchen, öffnen
  ihren Weg mit `scripts/access.ps1` und schließen ihn wieder;
  `tamxos-next` behält nur SSH.
- Ein Edge-Fenster, das am Anmeldeformular von `tamxos-next` stehen
  bleibt, belegt einen Viewer-Platz und lässt den Schritt mit vier
  Viewern von `desktop-test` scheitern.

## Invarianten

Regeln, die eine Änderung an einer Stelle anderswo brechen kann:

- **Beide Compiler erzeugen dieselben Bytes.** `selfhost-test` vergleicht
  das Kernel-Image; `kernel/tamxl/tests/gen_test.tmxl` enthält die Bytes
  des Seeds für jedes Schnipsel des Codegenerators (auch jede
  Gleitkommaform), daher erzeugt eine Änderung an der Codeerzeugung sie
  mit einem Hilfswerkzeug über die Seed-Bibliothek neu.
- **Feste Tabellen des selbst gehosteten Compilers**
  (`kernel/tamxl/strings.tmxl` 32768 Namen, `gen.tmxl` 16384 Symbole und
  8192 Prozeduren, `check.tmxl` 8192 Prozeduren und 131072 Aufrufe,
  `ast.tmxl` 524288 Knoten, `asm.tmxl` 32769 Namensplätze): Antwortet ein Deploy mit `too many …`, werden sie
  vergrößert und mit `-Bootstrap` aus `scripts/bootstrap.ps1`
  ausgerollt, denn der laufende Kernel baut mit seinen alten Grenzen.
- **Ein Bootstrap ist nötig**, wenn die Sprache oder einer der Assembler
  etwas lernt, das der laufende Kernel nicht kennt (neue Befehle,
  `domain`, eingefrorene Statics, `guest@`, `fxsave`, `sys_index` und
  Ähnliches): mit `-Bootstrap` ausrollen und auf einen echten PC zuerst
  das `build/bootstrap/tamxos.img` des Seeds installieren.
- **Bytes des Bootcodes:** Eine Änderung an `boot/stage2.asm` erzeugt die
  Bytes und Symbole in `kernel/tamxl/tests/asm_test.tmxl` aus dem
  `build/tamxos.img` des Seeds neu (Offset 34 × 512); eine Änderung an
  `boot/uefi.asm` ändert `UEFI_LOADER_FNV` in `seed/src/asm/tests.rs` und
  die Symbol-Offsets in `asm_test.tmxl`.
- **Zahl der Deklarationen:** `kernel/tamxl/tests/front_test.tmxl` zählt
  die Deklarationen von `kernel/ssh/ssh.tmxl` und `kernel/net/tcp.tmxl`.
- **Die Kopie des Lexers:** `lib/tamxl/lexer.tmxl` folgt
  `kernel/tamxl/lexer.tmxl`; `kernel/tests/edit_test.tmxl` hält beide
  gleich, daher ändert eine Änderung an Schlüsselwörtern, Satzzeichen
  oder Literalen beide. Auch `kernel/utf8.tmxl` und `lib/ui/utf8.tmxl`
  müssen gleich bleiben.
- **Uploads für einen Build auf TamXOs** enthalten
  `clients/web/index.html`, `docs/guide/shell.md` (das `help <befehl>`
  ausgibt), `lib/`, `programs/` und jede `boot/*.asm`, sonst bettet der
  neue Kernel alte Kopien ein oder hat kein `tamxos.efi`; `dev-test` lädt
  auch `kernel/tests/data/` hoch.
- **Platten werden nur formatiert, wenn sie leer sind:** TamXOs
  formatiert nur einen leeren Dateisystembereich (erster und letzter
  4-KiB-Block ganz null); eine Platte, die sich nicht einbinden lässt,
  bleibt unberührt. Eine leere SATA- oder NVMe-Platte wird nie von selbst
  eingerichtet oder beschrieben.
- **Plattenformate und Bootstraps:** Ein Kernel, der älter ist als das
  Format einer Platte, formatiert nichts, kann sie aber nicht lesen; vor
  einer Änderung des Plattenformats kommt ein neues Bootstrap-Release,
  und ein älteres Bootstrap-Image wird nie auf eine Instanz ausgerollt,
  deren Platte aufgerüstet wurde.
- **Nur `fb_pixel`, `fb_row` und `fb_read` berühren `fb_base`.** Die
  Freigabe des Bildschirms an einen Gast, die Kopie im RAM, der
  Telefonmodus und der lokale Anmeldebildschirm verlassen sich darauf;
  `fb_row` schreibt einen Lauf genau so, wie es ebenso viele Aufrufe von
  `fb_pixel` täten (M82).
- **Satzlayouts, die Assembler nutzt:** Die Reihenfolge der ersten Felder
  von `Core`, von `ProcCtx` und des Blocks `SmpBoot` bei `0x8F00` nutzen
  `asm`-Prozeduren und das Trampolin; Felder geteilter Sätze wie `Guest`,
  `VmNet`, `VmTap`, `RemoteViewer`, `Window` und `FbInfo` werden nur
  angehängt.
- **Host-Code macht nie Port-I/O:** Host-Tests stürzen bei `serial_*`,
  CMOS-Lesezugriffen und `users_init` ab; die testbaren Teile liegen
  hinter Hooks (`clock_source`, `ex_clock`, `hostname_read` und
  Ähnliches).
- **Das Host-Werkzeug folgt dem Plattenformat:** `tools/tamfs` liest
  TamFS und das verschlüsselte Volume (sein `crypto.rs` übernimmt
  SHA-256, HMAC und PBKDF2 aus `clients/native` und ergänzt
  ChaCha20-Poly1305), daher ändert eine Änderung eines der beiden Formate
  es mit; `scripts/tamfs-test.ps1` kopiert die Platte der Testinstanz mit
  ihren Schlüsseln nur in den Temp-Ordner und löscht sie danach.
- **Der Kernel nutzt nie Gleitkomma;** jeder Eintritt in ein Programm
  liegt in einem Paar aus Laden und Sichern der FPU
  (`fpu_load`/`fpu_save`, `core_fpu_load`/`core_fpu_save`).
- **Skripte erkennen die Eingabeaufforderung** an `^tamxos:\S*[$#] ` und
  brauchen den voreingestellten Rechnernamen.

### Regeln der Teilsysteme

Jede Regel erklärt die Designseite ihres Teilsystems.

- **Platten, die mit anderen Systemen geteilt werden:** TamXOs schreibt
  nur seine eigene Partition und deren Eintrag in Sektor 0, nie die
  Sektoren vor der ersten Partition; die ESP einer geteilten GPT-Platte
  wird nie formatiert und nimmt Schreibzugriffe nur unter
  `/boot/EFI/TamXOs` an (`kernel/parts.tmxl`, `kernel/gpt.tmxl`).
- **Dienste:** Ein neuer Dienst ändert `PROC_SYS_*` in `kernel/proc.tmxl`
  und `SYS_*` in `lib/sys.tmxl`, nie die Compiler. Jeder Dienst, der
  Programmspeicher berührt, prüft den Bereich zuerst mit `proc_range_ok`
  gegen `Process.low`/`high`, denn dieser Aufruf holt auch die Seiten
  zurück; Code, der schon in `fs` läuft, nimmt `proc_range_ok_fs`,
  `proc_path_fs` und `proc_req_done_fs`.
- **Grenzen der Domains:** Code einer Domain protokolliert über
  `kernel/klog.tmxl`, nie über `serial_*`; Code außerhalb von `fs`
  erreicht `/etc` nur über `kernel/etc.tmxl`, Code außerhalb von `net`
  das Netz nur über `kernel/net/sock.tmxl`.
- **Speicher:** Jede Anforderung bei `pmm` nennt einen Besitzer, und ihre
  Freigabe nennt denselben; die Speicherkarte wird nur über
  `boot_map_count` und `boot_map_at` gelesen; nur `pmm_alloc_promised_as`
  nimmt versprochene Frames. Wer Seitentabellen durchläuft, rechnet mit
  einem großen PDPT-Eintrag (`paging_split_giant`), und jede Änderung
  unterhalb der Programmfenster läuft über die Domain `win`
  (`kernel/winmap.tmxl`); deren Einträge mit `WIN_SHARED` gibt nur
  `share_unmap_at` mit dem letzten Fenster frei.
- **Jeder TamFS-Block** wird über `fs_take` genommen, sonst läuft der
  Anteil der Admins aus (`kernel/fs.tmxl`).
- **Schlafen und Schlösser:** Code, der nach Arbeit sieht und dann hält,
  tut das mit gesperrten Interrupts und `sti; hlt`; kein
  Interrupt-Handler nimmt das Schloss einer Warteschlange
  (`kernel/sched.tmxl`).
- **Entsperren:** Alles, was `kernel_after_unlock` ausführt, bleibt
  zweimal aufrufbar (`kernel/main.tmxl`).
- **Fremde Dateisysteme:** Der NTFS-Schreiber schreibt einen Index aus
  seiner sortierten Liste neu und teilt oder verbindet Indexblöcke nie an
  Ort und Stelle (`kernel/ntfsw.tmxl`); `fat_mount` wird neben der ESP nie
  ohne vorheriges `mounts_fat_release` aufgerufen.
- **Code ist schreibgeschützt:** Nichts schreibt in Code- oder
  String-Bytes; die Seiten unterhalb des ersten Strings sind unter
  `CR0.WP` schreibgeschützt (`kernel/paging.tmxl`).
- **Der Hypervisor:** Der erste Kern führt nie einen VMX-Befehl aus, und
  jede Zeitscheibe eines Gasts endet mit `vmclear` (`kernel/vmx.tmxl`).
  Nur `kernel/vmint.tmxl` entscheidet über die Interrupts eines Gasts,
  und nur `kernel/guestmem.tmxl` liest und schreibt Gastspeicher: ein
  `trust guest@` je Gastobjekt und Bearbeitung, nie zweimal für eine
  Adresse, eine Kette einmal mit `vmvq_chain` kopiert und als Ganzes
  geprüft. Unterhalb von 4 GiB verschiebt sich die Karte des Gasts nie
  (Geräte ab `0xC0000000`, der geteilte Speicher bei `0xE0000000`,
  MSI-X-Seiten bei `0xFEB00000`), und `shm`-Größen sind Zweierpotenzen.
  Der Hypervisor bleibt kompatibel zu den Gästen, die es gibt; eine
  Änderung, die sie bricht, kommt als Issue in das Repository
  `tamxos-apps`, wo die Gast-Sätze über `linux` hinaus liegen
  (`docs/de/kernel/m58-design.md`).
- **Geräte:** Jeder Treiber ruft `pci_claim` dort auf, wo er sein Gerät
  übernimmt; ein Gerät, das der PCI-Scan nicht gefunden hat, kann kein
  DMA mehr, sobald seine IOMMU-Einheit übersetzt; jeder Schreibzugriff
  auf `GCMD` ist `(GSTS & 0x96FFFFFF) | bit` (`kernel/iommu.tmxl`).
- **Taps:** Die Netzpumpe ist der einzige Erzeuger eines Tap-Rings und
  `vmtap_recv` sein einziger Verbraucher; `net_poll` ruft `vmtap_input`
  vor `net_rx_hook` auf; jeder Kartentreiber bringt eine Operation
  `promisc` mit (`kernel/net/vmtap.tmxl`, `kernel/net/nic.tmxl`).
- **vsock:** Ein Datenpaket wird auf den Platz der Empfangskette des
  Gasts zugeschnitten (`vmvsock_room`, `vmvsock_pick`), denn Linux bietet
  Puffer unter 4 KiB an (`kernel/vmvsock.tmxl`).
- **Weitergeleitete Ports:** Die eigenen Ports von TamXOs (22, 80, 443,
  5900, 7) werden nie in einen Gast weitergeleitet (`vmfwd_reserved` in
  `kernel/vmfwd.tmxl`).
- **Tasten:** Die Tastenkombinationen des Kernels (F12,
  Strg+Alt+Entf, Alt+Tab, Alt+F4, Strg+Alt+F9) werden vor
  `desktop_key_raw` genommen, und ein Fenster mit Rohtasten bekommt keine
  Tastenbytes (`kernel/console.tmxl`, `kernel/desktop.tmxl`).
- **Der Installer liest die Shell:** Eine Änderung an den englischen
  Antworten von `machine`, `disks`, `parts`, `pci`, `install-disk`,
  `install-part`, dem Dialog von `install-user` oder `ntfs info`/`ext4
  info` ändert auch `programs/install/probe.tmxl` und `apps_test` 15.
- **Boot-Tags:** `screen_apply` und `bootmenu` suchen `TXSM` und `TXBM`
  nur in den ersten 42 Sektoren und den ersten 64 KiB des Laders, denn
  auch der Kernel trägt die Tags (`kernel/install.tmxl`).

[kernel/index.md](kernel/index.md) nennt die Designseite jedes
Teilsystems; sie wird vor einer Änderung an diesem Teilsystem gelesen.
