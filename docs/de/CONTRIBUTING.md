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
  Repositorys gebaut, und Boot-Firmware und Bootloader des Raspberry Pi
  in fester Version, geholt von `scripts/pi-firmware.ps1` und
  `scripts/pi-eeprom.ps1` und nie im Repository (ADR 0139, ADR 0141),
  wobei das herunterladbare Karten-Image des Pi die Boot-Firmware mit
  ihrer Lizenz enthält (ADR 0147), und der Patch des Bluetooth-Chips des
  Pi in fester Version, geholt von `scripts/pi-firmware.ps1`, nie im
  Repository, den die Karte mit seiner Lizenz für den Chip trägt, zu dem
  er gehört (ADR 0160); fremde Treiber laufen nur in solchen Gästen. Node führt die Tests der VS-Code-Erweiterung und des Ziels
  `wasm32` des Seeds aus (ADR 0158).
  Undokumentierte Hardware eines Herstellers darf aus den Quellen von
  Linux verstanden, nie kopiert werden, und die Designseite nennt sie
  (ADR 0119).
- **Neues gehört in den Typprüfer**, nie in den Codegenerator: Ein
  Sprachmerkmal ist eine Regel des Prüfers und eine Abbildung auf die
  Operationen der Emitter (ADR 0129). Eine neue Emitter-Operation kommt
  nur, wo sich ein Merkmal nicht auf die vorhandenen abbilden lässt, oder
  mit dem Optimierer, und immer in beiden Emittern beider Compiler.
- **Merkmale kommen vollständig.** Die Sprache wächst mit den Runden von
  Roadmap 9 (ADR 0155), nicht nach gezählten Aufrufstellen: Ein Merkmal
  kommt in einer Runde in beide Compiler, auf dem Stand der üblichen
  Systemsprachen (C, Rust, Go, Zig), mit seinen Tests, seinen Bytes in
  `gen_test` und `gen_a64_test` und seinen Seiten im Sprachhandbuch; was
  es auslässt, nennt sein ADR mit Grund. Code, der ein neues Merkmal
  nicht nutzt, ergibt dieselben Bytes wie vorher, die Runden des
  Optimierers ausgenommen. Ein Merkmal außerhalb von Roadmap 9 kommt auf
  Entscheidung des Nutzers.
- **Keine versteckte Speicheranforderung.** Die Sprache fordert nie
  selbst Speicher an. Erzeugter Code nutzt SSE nur für `f64` und `f32`,
  nur `xmm0` und `xmm1` und nur innerhalb einer Operation, auf AArch64
  nur d0, d1, s0 und s1, ein `f64` auch zwischen Operationen
  geradlinigen Codes, aber nie über eine Marke, einen Sprung oder einen
  Aufruf hinweg (ADR 0145); ein Build aus einem Manifest lehnt
  Gleitkomma ab, sodass Kernel und Interrupt-Stubs SSE nie berühren (ADR
  0111).
- **Dateinamen:** Keiner ist ein Gerätename von Windows (`con`, `prn`,
  `aux`, `nul`, `com1` bis `com9`, `lpt1` bis `lpt9`), mit oder ohne
  Endung; Windows verweigert das Kopieren einer solchen Datei.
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
- **Versionsnummern in Texten werden weniger:** Im Idealfall steht eine
  Versionsnummer an einer Stelle, den Konstanten oben. Doku, Kommentare,
  Tests und Skripte nennen eine Version nur, wo wirklich etwas davon
  abhängt, etwa ein Programm, das „TamXOs ab 1.4.0“ braucht. Eine
  Änderung fügt keine weiteren hinzu und streicht die in dem Text, den
  sie neu schreibt.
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

- `seed/` – der Seed-Compiler `tamxlc` in Rust: x86-Encoder,
  AArch64-Encoder (`seed/src/a64/`, M86), Assembler für beide,
  TamXL-Frontend, Codegenerator (eine Absenkung und ein Emitter je Ziel
  in `seed/src/lang/codegen/`, ADR 0129), Image-Schreiber, die
  Schreiber des Sticks und der SD-Karte des Pi (`seed/src/stick.rs`,
  `seed/src/sdcard.rs`), der QEMU-Rahmen von `tamxlc run --target aarch64` (`seed/src/qemu.rs`) und
  der WebAssembly-Emitter mit dem Modulschreiber für Programme in einem
  Browser (`seed/src/lang/codegen/wasm.rs`, `seed/src/wasm/`, ADR 0158).
  `cargo test` führt alles ohne QEMU aus.
- `boot/` – Stufe 1 (MBR), Stufe 2 und der UEFI-Lader `uefi.asm` im
  eigenen Assembler-Dialekt des Projekts und der aarch64-Lader `a64.asm`
  in dessen AArch64-Dialekt (M88a).
- `kernel/` – das Betriebssystem in TamXL; `kernel/tamxl/` ist der in
  TamXL geschriebene Compiler (M6b), eine Portierung des Seeds auf
  statischen Arenen; `kernel/tests/` und die `tests/`-Ordner neben den
  Teilsystemen enthalten die Host-Tests, `kernel/tests/data/` deren
  Testdaten; `kernel/arch/x86/` enthält die x86-Schicht (Deskriptortabellen,
  Interrupts und APICs, Timer, PS/2, CMOS, ACPI, die Ports von PCI, den
  Reset, die EFI-Laufzeit, fw_cfg, die gesicherten Register und den
  Interrupt-Frame, die Steuerung der MMU, Port-I/O) mit ihrem Lieferanten
  `arch.tmxl`, den Wechsel zu Prozessen, die Gates und die Aufrufe in den
  Run-Bereich in `switch.tmxl`, den Start der Kerne in `cores.tmxl`, den
  Lieferanten `kernel.tmxl`, der beide hinzunimmt, die x86-Schritte des
  Starts in `boot.tmxl`, die Wurzel des Kernels `root.tmxl` und ihre
  Host-Tests in `tests/`; `kernel/arch/test/arch.tmxl` enthält die
  Attrappen für Host-Tests und `kernel/arch/test/boot.tmxl` die der
  Schritte des Starts (M85, ADR 0120, ADR 0122 bis ADR 0124, ADR 0126);
  `kernel/arch/a64/` enthält die aarch64-Schicht (den PL011, das
  Kernwort, die MMU und das Eintragsformat in `pte.tmxl`, die Vektoren,
  den GIC, den Generic Timer, PSCI, die Kontexte, den PL031, das
  I/O-Fenster der PCIe-Host-Bridge in `pio.tmxl`, fw_cfg, die Mailbox
  des Pi in `mbox.tmxl` und was aarch64 fehlt), den Wechsel und die Kerne
  mit dem Lieferanten `kernel.tmxl`, die aarch64-Schritte des Starts in
  `boot.tmxl` mit der Host-Bridge, der PCIe-Brücke des Pi aus
  `pcie.tmxl` und den Bildschirmen von ramfb und der Firmware des Pi, die Wurzel `root.tmxl` des ARM-Kernels für QEMUs
  `virt`, die `tamxos-arm.toml` nennt, und `root_pi.tmxl` für den
  Raspberry Pi 400, die `tamxos-pi.toml` nennt, jede mit dem
  `KERNEL_LOAD` ihres Boards (`load_virt.tmxl`, `load_pi.tmxl`) (M88a,
  M89a, M90a, M91a, ADR 0132, ADR 0135, ADR 0138, ADR 0139);
  `kernel/virt/` enthält den Hypervisor (VMX, EPT, die Exits, die Geräte
  und den Speicher der Gäste, die Dienste der Gäste in `vmsys.tmxl`, den
  Desktop über einen Gast, die IOMMU, die Virtualisierungsfähigkeiten der
  Maschine, die Records von `guest.tmxl`) mit seinen Shell-Befehlen `vm`,
  `virt` und `iommu`, seinem Lieferanten `hyp.tmxl`, `none.tmxl` für
  keinen Hypervisor und seinen Host-Tests in `tests/` (M85d, ADR 0125,
  ADR 0126); `kernel/bt/` enthält die Domäne `bt`, den Stack von
  Bluetooth hinter einem Transport, mit H4 über die PL011 des Pi oder
  über die Transfers eines USB-Adapters (`usb.tmxl`, dessen
  Klassentreiber `kernel/usb/bthci.tmxl` ist, die Ringe zwischen beiden
  in `usbring.tmxl`), HCI, Koppeln, L2CAP, SDP und HID, und
  `kernel/btcore.tmxl` ihren Teil auf dem ersten Kern; `kernel/pad.tmxl`
  ist die Schicht der Gamepads für Programme und `kernel/hidpad.tmxl`
  liest die HID-Berichte eines Gamepads, beide unabhängig von Bluetooth
  (M125, ADR 0159, ADR 0161, ADR 0162, ADR 0163).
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
  `view/`, `calc/`, `clock/`, auf einem Stick `install/` (der
  Installer) und `guests/` (Gast-Sätze vom Stick) und auf einer Platine
  mit Bluetooth-Chip `bluetooth/`. Von der Platte
  gestartet: `hello`, `pixels`, `keys`, `fm`, `mouse`, `floats`, `par`,
  `ask`, `stream`, `tone`, `fingers`, `pad` (Gamepads), `pingpong`
  (TCP zwischen Programmen) und die Lastprogramme der Tests. Die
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
  `roadmap7.md` M76 bis M83, `roadmap8.md` M84 bis M104, `roadmap9.md`
  M105 bis M124, `roadmap10.md` ab M125).
- `docker/` – der Container, der TamXOs ausführt (`Dockerfile`,
  `compose.yml`, `run-qemu.sh`), `guest/` (der kleine Linux-Gast `linux`
  und sein Daemon `tamxd`) und `dualboot/` (der Helfer, der Debian-ähnliche
  Platten und die Testdaten der Dateisysteme baut).
- `scripts/` – Skripte für Deploy, Bootstrap, Stick und Tests
  (PowerShell 7); `course-video/` macht aus dem Kurs Videos mit
  Sprecherstimme; `wasm/` führt Programme als WebAssembly-Module in Node
  aus.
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
  QEMU) und `split_tests.rs`, der die Aufteilung des Kernels hält (ADR
  0124).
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
- `tamxlc check --target aarch64 <datei.tmxl>` prüft eine Datei für den
  ARM des Raspberry Pi 400 und erzeugt ihren AArch64-Code (ADR 0119, ADR
  0130); `tamxlc run --target aarch64` lässt ihn auf dem Entwicklungsrechner
  in QEMUs Maschine `virt` laufen (QEMU für Windows aus seinem
  Installer oder `TAMXLC_QEMU`). `tamxlc build tamxos-arm.toml` schreibt
  das aarch64-Image `build/tamxos-arm.img`, den Lader `boot/a64.asm` und
  den ARM-Kernel, den QEMU mit `-M virt -kernel` startet (ADR 0132). Eine
  portable Kernel-Datei prüft sich mit einem Lieferanten der
  `arch_*`-Namen als zweiter Wurzel: `tamxlc check --target aarch64
  kernel/fs.tmxl kernel/arch/test/arch.tmxl`. `kernel/main.tmxl` prüft
  sich mit der Wurzel `kernel/arch/x86/root.tmxl`, die `tamxos.toml`
  nennt.
- `tamxlc stick tamxos.toml [--size <MiB>] [--active] [--persistent]`
  schreibt das Image des Live-Sticks `build/tamxos-stick.img`;
  `scripts/write-stick.ps1` schreibt es aus einer PowerShell mit
  Administratorrechten auf einen USB-Datenträger, nachdem dessen Nummer
  zweimal eingegeben wurde.
- `scripts/pi-firmware.ps1` holt die Firmware des Raspberry Pi nach
  `build/pi-firmware`; `tamxlc sdcard tamxos-pi.toml [--firmware <dir>]
  [--size <MiB>] [--keys <.env>]` schreibt die SD-Karte des Pi
  `build/tamxos-sd.img`, mit `--keys` einen Setup-Block mit tams
  Passwort und dem Host-Schlüssel (ADR 0140),
  die `scripts/write-stick.ps1 -Image build\tamxos-sd.img` auf eine
  SD-Karte schreibt, ihre TamFS-Partition bis zum Ende der Karte
  vergrößert (ADR 0139, `docs/guide/pi.md`). `tamxlc netboot
  tamxos-pi.toml` schreibt dieselben Dateien nach `build/pi-boot`, die
  `scripts/pi-tftp.ps1` dem Start des Pi über das Netz liefert;
  `scripts/pi-eeprom.ps1` schreibt dafür die Konfiguration des
  Bootloaders (ADR 0141).
- `scripts/bootstrap.ps1` – der Seed baut Bootstrap-Image und Lader nach
  `build/bootstrap/`; `-Publish` veröffentlicht beide auf GitHub als
  `bootstrap-…`.
- `tamxlc build --target wasm32 <datei.tmxl> -o <datei.wasm>`, gestartet
  in der Wurzel des Repositorys, schreibt das WebAssembly-Modul eines
  Programms, geprüft und geschützt, wie `start` es ausführt (nur der
  Seed, ADR 0158,
  [wasm-design.md](kernel/wasm-design.md));
  `node scripts/wasm/run.mjs <datei.tmxl>` führt ein Programm oder einen
  Host-Test als Modul aus wie `tamxlc run`, und `node --test
  scripts/wasm/run.test.mjs` vergleicht beides an kleinen Programmen;
  beide brauchen den Release-Build des Seeds.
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
  den Bootbereich). Es, `selfhost-test`, `dev-test` und `install-test`
  senden nur die Dateien, deren SHA-256 von der Liste `/.tree.sha256`
  abweicht, die der letzte Upload auf TamXOs hinterlassen hat
  (`scripts/sendtree.ps1`); wird diese Datei gelöscht, sendet der nächste
  Upload alles.
- Zwei Instanzen: `tamxos` (Ports 2222→22, 8080→80, 8444→443, 5900→5900,
  7007→7, 7300→7300 für Programme) und `tamxos-next` (2223, 8081, 8445,
  5901, 7008, 7301;
  `docker/instance-next.env`: 3 GiB, 4 Kerne, UEFI, die Testplatten).
  Jedes Skript zielt auf `tamxos-next`, solange es nicht `-Instance ""`
  bekommt.
- Eine dritte, `tamxos-arm` (2224, 8082, 8446, 5902, 7009, 7302;
  `docker/instance-arm.env`: `TAMXOS_ARCH=aarch64`, 2 GiB, 2 emulierte
  Kerne, kein Neustart), führt den ARM-Kernel des Seeds in
  `qemu-system-aarch64` mit eigener Platte nur aus, während Tests laufen:
  `deploy.ps1 -Instance arm` baut `tamxos-arm.img` mit dem Seed und
  startet sie, `deploy.ps1 -Instance arm -Down` hält sie an, ihre Platte
  bleibt. `smoke`, `ssh-test`, `sftp-test`, `dev-test` (die portablen
  Host-Tests), `selfhost-test` und `cross-selfhost-test` nehmen
  `-Instance arm` (M96c).
- Ein zweiter Docker-Host auf dem Entwicklungsrechner führt eine Instanz
  wie `tamxos-next` für die Bahn local von `scripts/suite.ps1` aus: WSL2
  mit Docker Engine, systemd und einem sshd, der nur Schlüssel annimmt,
  benannt durch `TAMXOS_LOCAL_ALIAS`, `TAMXOS_LOCAL_HOST`,
  `TAMXOS_LOCAL_TREE` und `TAMXOS_LOCAL_WSL` in `scripts/site.env`. Jedes
  Skript erreicht ihn über `-RemoteAlias` und `-ServerHost`. WSL braucht
  das NAT-Netz mit `localhostForwarding`, weil das gespiegelte Netz die
  Ports, die Docker veröffentlicht, nicht durchreicht, und es beendet eine
  Distribution, sobald keine Sitzung offen ist; der Läufer hält deshalb
  eine offen und stoppt den Container danach. Seine Weiterleitung trägt
  nur TCP, deshalb bleiben die Tests des UDP-Echos (`echo-test`,
  `nic-test`) in der Bahn server.
- Der Container führt QEMUs q35-Maschine aus (`TAMXOS_MACHINE`, `pc` für
  i440fx) mit `TAMXOS_MEM`, `TAMXOS_SMP`, `TAMXOS_FIRMWARE` (`bios` oder
  `uefi`), `TAMXOS_NIC`, `TAMXOS_USB`, `TAMXOS_STICK`, `TAMXOS_SCREEN` und
  `TAMXOS_TEST_DISKS`. Dateien in seinem Volume ändern einen Start:
  `/data/machine` (Speicher, Kerne, CPU-Flag), `/data/firmware`,
  `/data/nic`, `/data/usb`, `/data/stick`, `/data/screen`, `/data/iommu`,
  `/data/passnic`, `/data/hda` und `/data/boot-from`. Das Image trägt
  außerdem `qemu-system-aarch64`, dessen Decoder `a64-decode-test`
  benutzt (M86).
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
   `tamxlc run` lokal, `node --test editors/vscode/test` (seine Tests
   zählen die `use` von Kerneldateien, also ändert ein neues `use` sie),
   dann auf `tamxos-next` `smoke`, `dev-test` (jeder
   Host-Test auf TamXOs selbst) und `selfhost-test` (das Image und das
   aarch64-Image, auf TamXOs gebaut, Byte für Byte die des Seeds).
2. **Nach Bereich**, die Skripte dessen, was sich geändert hat:
   - Compiler-Frontend oder Prüfer (`seed/src/lang`, `kernel/tamxl`
     außerhalb des Codegenerators): `run-safety-test`, `proc-test`;
   - Prozesse, Dienste, Threads, `lib/sys.tmxl`, `lib/thread.tmxl`,
     geteilter Speicher: `proc-test`, `smp-test`, `threads-test`,
     `run-safety-test`, `files-test`, `edit-test`, `apps-test`,
     `share-test`, `guest-test` und `sockets-test` für die
     Netzwerk-Dienste;
   - Desktop, Konsole, Eingabe, Zeichnen, Dialoge, `lib/ui`,
     `lib/audio`, `programs/`: `desktop-test`, `console-test`,
     `files-test`, `edit-test`, `apps-test`, `native-test`, `usb-test`,
     `desk-load-test`, `pass-test` für die Freigabe des Bildschirms und
     `guest-test` für die Programme, die einen Gast fragen;
   - USB: `usb-test`, `stick-test`; die PCIe-Brücke des Pi und DMA ohne
     Kohärenz (`kernel/arch/a64/pcie.tmxl`, `pci_dma_*`): `pi-boot-test`
     und ein Start des echten Pi über das Netz;
   - Bluetooth und Gamepads (`kernel/bt/`, `kernel/btcore.tmxl`,
     `kernel/shellbt.tmxl`, `kernel/pad.tmxl`, `kernel/hidpad.tmxl`,
     `a64_bt_boot`, `arch_fw_gpio`, `config.txt` und Patches der Karte):
     `pi-boot-test`, `pi-loop-test`, wenn sich der Netzboot-Ordner
     ändert, und der echte Pi 400 über `bt`, das Programm Bluetooth und
     `programs/pad.tmxl`; für den USB-Transport und seinen
     Klassentreiber (`kernel/bt/usb.tmxl`, `kernel/bt/usbring.tmxl`,
     `kernel/usb/bthci.tmxl`, `xhci_submit_bulk`) `usb-test` und der
     Lenovo mit seinem USB-Adapter über `usb` und `bt`;
   - der Live-Stick, der Setup-Block, Installationen vom Stick, Nutzer:
     `stick-test`, `dualboot-test`, `disk-test`, `install-test`,
     `users-test`, `console-test` und `installer-test` für den Installer;
   - Netzwerkstapel und Kartentreiber: `echo-test`, `ssh-test`,
     `sftp-test`, `net-load-test`, `tls-test`, `nic-test`, `native-test`,
     `desktop-test`, `net-cores-test`, `sockets-test` und `vm-linux-test` für
     `nic_promisc` und `vmtap`; GENET des Pi und die Zeit über das Netz
     (`kernel/net/genet.tmxl`, `kernel/net/sntp.tmxl`): `pi-net-test`
     gegen den echten Pi (`TAMXOS_PI_HOST`) und der Selbstbau auf dem Pi
     mit `selfhost-test -ServerHost <pi> -Port 22 -Instance ""`;
   - SSH, Nutzer, Schlüssel, Anmeldungen: `ssh-test`, `sftp-test`,
     `auth-test`, `users-test`, `unlock-test`;
   - TLS und der Web-Desktop: `tls-test`, `desktop-test`;
   - Dateisystem, Journal, Verschlüsselung: `storage-test`, `sftp-test`,
     `users-test`, `reboot-test`, `crypt-test`, `fs-threads-test`,
     `diskshare-test`, `tamfs-test`;
   - Plattentreiber, `blkdev`, Installation, GPT, ESP: `disk-test`,
     `storage-test`, `uefi-test`, `stick-test`, `install-test`,
     `reboot-test`, `pass-test` und `pi-boot-test` für `sdhci.tmxl` und
     die Karte;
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
     `cache-test`, und `arm-boot-test` für `paging.tmxl`, `winmap.tmxl`
     und das Eintragsformat;
   - Kerne, APICs, die MADT von ACPI: `cores-test`, `smp-test`;
   - der Scheduler, `sched.tmxl`, der Timer, Netzwerkringe: `sched-test`,
     `smp-test`, `threads-test`, `proc-test`;
   - Domänen, `kernel/compiler.tmxl`, Kernel-Jobs auf Kernen:
     `selfhost-test`, `build-load-test`, `fs-threads-test`,
     `run-safety-test`, `proc-test`, `smp-test`, `threads-test`;
   - Ton und USB-Soundkarten (`kernel/snd/`, `kernel/usb/uac.tmxl`, der
     isochrone Teil von `kernel/usb/xhci.tmxl`, `kernel/volume.tmxl`):
     `snd-test`, `usb-test`;
   - der AArch64-Encoder und -Assembler (`seed/src/a64`, `seed/src/asm`,
     `kernel/tamxl/a64.tmxl`, `kernel/tamxl/asm.tmxl`): `a64-decode-test`;
   - der Codegenerator (`seed/src/lang/codegen`, `kernel/tamxl/gen*.tmxl`):
     `arm-host-test` auf dem Entwicklungsrechner, der dort QEMU braucht,
     `cross-selfhost-test`;
   - der Start auf ARM (`boot/a64.asm`, `kernel/arch/a64/`,
     `kernel/fdt.tmxl`, `kernel/serterm.tmxl`, `tamxos-arm.toml`, das
     aarch64-Image in einem der Compiler, `tamxos-pi.toml`,
     `seed/src/sdcard.rs`): `arm-boot-test` und `pi-boot-test` auf dem
     Entwicklungsrechner, `arm-host-test` und `pi-loop-test` für `tamxlc
     netboot`, `pi-tftp.ps1` und `pi-eeprom.ps1`;
   - PCI und fw_cfg (`kernel/pci.tmxl`, `kernel/fwcfg.tmxl`, die
     `fwcfg.tmxl` beider Architekturen): `nic-test`, `disk-test`,
     `usb-test`, `pass-test`, `ssh-test`, `auth-test`, `arm-boot-test`;
   - die Instanz `tamxos-arm` (der aarch64-Zweig von
     `docker/run-qemu.sh`, `docker/instance-arm.env`, `deploy.ps1
     -Instance arm`): `smoke`, `ssh-test`, `sftp-test`, `dev-test`,
     `selfhost-test` und `cross-selfhost-test` mit `-Instance arm`,
     danach `deploy.ps1 -Instance arm -Down`;
   - nur Doku: Stufe 1 genügt.
3. **Die ganze Suite** (die Skripte der Stufen 1 und 2, die auf
   `tamxos-next` ohne einen Menschen laufen, mit `memory-test`,
   `cores-test` und `windows-test`) nur einmal je Meilenstein, auf seinem
   letzten Schritt vor dessen Merge; ein öffentliches Release und eine
   Korrekturrunde brauchen keinen weiteren Lauf. `scripts/suite.ps1`
   führt sie nach der Liste `scripts/suite.txt` in zwei Bahnen
   nebeneinander aus: die Bahn server auf `tamxos-next` und die Bahn local
   auf einem zweiten Docker-Host auf dem Entwicklungsrechner (siehe
   Ausrollen), der die Compiler- und Platten-Szenarien übernimmt; ohne
   diesen Host laufen alle Skripte auf `tamxos-next`. Jede Bahn rollt
   zuerst aus, die Zeitmessungen beenden die Bahn server, und die Logs,
   mit den Sekunden seit dem Start des Skripts in jeder Zeile, und
   `summary.txt` landen in `build/suite/<Zeit>/`; `-Only`, `-From` und
   `-SkipDeploy` führen einen Teil aus, und ein zweiter Lauf neben einem
   laufenden wird abgewiesen. `desk-load-test` führt `console-test` und
   `apps-test` unter Last aus, deshalb haben sie keine eigene Zeile in der
   Liste. Mit beiden Bahnen dauert sie etwa 45 Minuten, auf `tamxos-next`
   allein etwa zwei Stunden, und wird deshalb mit ihrer Zeit angekündigt,
   bevor sie startet. Sie enthält einen Start über SeaBIOS (`/data/firmware` mit `bios`): Unter UEFI
   ist der Bereich des Kernels reserviert, unter dem BIOS ist er nutzbarer
   Speicher. Ein Schritt innerhalb eines Meilensteins, der berührt,
   worauf jeder Test steht – `boot/`, den Startablauf in
   `kernel/main.tmxl` und `kernel/arch/x86/boot.tmxl`, Paging, `pmm`,
   `memory`, Interrupts und Timer (`idt`, `intr`, `lapic`, `ioapic`,
   `pit`, `hpet`), `smp` und `kernel/arch/x86/cores.tmxl`, den Scheduler
   in `proc.tmxl` und die Gates in `kernel/arch/x86/switch.tmxl`, den
   Codegenerator oder den Assembler eines der beiden Compiler,
   `tamxos.toml` oder `docker/` –, führt die Stufen 1 und 2 und den
   Kernsatz `memory-test`, `cores-test`, `smp-test`, `sched-test` und
   `reboot-test` aus.

Bedingungen der Skripte:

- `console-test` und `desktop-test` laufen nie gleichzeitig auf einer
  Instanz; `files-test`, `edit-test` und `apps-test` nie neben ihnen
  oder einander.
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
  `kernel/tamxl/tests/a64_test.tmxl` enthält jeden Vektor aus
  `seed/src/a64/tests.rs`, daher ändert eine Änderung am
  AArch64-Encoder beide, neu erzeugt von einem Hilfswerkzeug, und
  lässt `a64-decode-test` laufen.
  `kernel/tamxl/tests/gen_a64_test.tmxl` enthält die AArch64-Bytes des
  Seeds für die Schnipsel in `gen_snippets.tmxl`, geschrieben vom
  ignorierten Seed-Test `dump_gen_snippets` über einen Hilfsgenerator,
  und `cross-selfhost-test` vergleicht das AArch64-Image jedes
  portablen Host-Tests auf TamXOs mit dem des Seeds (ADR 0131).
- **Wörter für Atomics liegen auf 8-Byte-Grenzen.** Die exklusiven
  Ladebefehle von AArch64 lösen bei einem Wort neben seiner Grenze einen
  Fehler aus, und Records haben keine Polsterung; daher behält ein
  Record, dessen Wörter Atomics erreichen, seine Felder vom Typ `bool`
  und andere schmale Felder hinter den Wörtern (`Process`, `Core`); eine
  Prüfung für aarch64 weist ein Atomic auf ein Feld neben seiner Grenze
  ab (ADR 0130). Ein solcher Record ist ein Vielfaches von 8 Bytes lang,
  an seinem Ende aufgefüllt, denn Tabellen halten einen Eintrag nach dem
  anderen; `align_test` prüft es (ADR 0136).
- **Feste Tabellen des selbst gehosteten Compilers**
  (`kernel/tamxl/strings.tmxl` 32768 Namen, `gen.tmxl` 32768 Symbole,
  16384 Prozeduren, 8192 Statics, 16384 Blobs und 131072 Fixups,
  `check.tmxl` dieselben Prozeduren, Statics und Blobs, 32768 Parameter
  und 131072 Aufrufe, `ast.tmxl` 786432 Knoten, `asm.tmxl` 32769
  Namensplätze, `source.tmxl` 512 Dateien je Programm und 512 KiB je
  Datei): Antwortet ein Deploy mit `too many …` oder
  `file too large`, werden sie
  vergrößert und mit `-Bootstrap` aus `scripts/bootstrap.ps1`
  ausgerollt, denn der laufende Kernel baut mit seinen alten Grenzen.
  Ein Symbol ist eine Prozedur, ein Static, ein Interrupt-Handler oder
  ein String-Literal, jedes Literal ein eigenes und eine String-Konstante
  eines für alle ihre Verwendungen; der Host-Test mit den meisten
  Literalen, `shell_test`, erreicht die Grenze also zuerst; `dev-test`
  antwortete für ihn bei 16384 `too many symbols` (M103), was M106
  verdoppelte. Die Tabelle der Kapazitäten in
  [m6b-design.md](kernel/m6b-design.md) führt jede Tabelle mit ihrer
  Spitzenlast und dem Programm, das sie setzt; eine Runde hält sie
  aktuell und vergrößert eine Tabelle über 70 %, bevor sie voll läuft.
  Jedes MiB der Tabellen ist ein MiB mehr bss im Kernel und in jedem
  Host-Test, der den Kernel einbindet.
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
  eingerichtet oder beschrieben. Nur die leere TamFS-Partition einer
  markierten Karte am Ende ihres MBR wächst vorher bis zum Ende der
  Karte, und nur die GPT-Sicherung einer TamXOs-Platte zieht ans Ende des
  Mediums (ADR 0147).
- **Plattenformate und Bootstraps:** Ein Kernel, der älter ist als das
  Format einer Platte, formatiert nichts, kann sie aber nicht lesen; vor
  einer Änderung des Plattenformats kommt ein neues Bootstrap-Release,
  und ein älteres Bootstrap-Image wird nie auf eine Instanz ausgerollt,
  deren Platte aufgerüstet wurde.
- **Nur `fb_pixel`, `fb_row` und `fb_read` berühren `fb_base`.** Die
  Freigabe des Bildschirms an einen Gast, die Kopie im RAM, der
  Telefonmodus und der lokale Anmeldebildschirm verlassen sich darauf;
  `fb_row` schreibt einen Lauf genau so, wie es ebenso viele Aufrufe von
  `fb_pixel` täten (M82). Beide schreiben über `fb_mem()`, einen
  einfachen Zeiger, denn ein `mmio@`-Schreiben trägt auf aarch64 eine
  Barriere (M93b).
- **Satzlayouts, die Assembler nutzt:** Die Reihenfolge der ersten Felder
  von `Core`, von `ProcCtx` (`kernel/arch/x86/ctx.tmxl`), von `RunContext`
  und `IndexFault` (`kernel/tamxl/run.tmxl`) und des Blocks `SmpBoot` bei
  `0x8F00` nutzen die `asm`-Prozeduren von
  `kernel/arch/x86/switch.tmxl` und `cores.tmxl` und das Trampolin, die
  Reihenfolge aller Felder des aarch64-`IrqFrame` die Vektoren von
  `kernel/arch/a64/vectors.tmxl`, und die Reihenfolge des aarch64-`ProcCtx`,
  der Felder von `Core` bis `index`, von `RunContext` und von
  `A64CoreBoot` nutzen `kernel/arch/a64/switch.tmxl` und `cores.tmxl`
  (ADR 0136, ADR 0137); Felder geteilter Sätze wie `Guest`,
  `VmNet`, `VmTap`, `RemoteViewer`, `Window` und `FbInfo` werden nur
  angehängt.
- **Host-Code macht nie Port-I/O:** Host-Tests stürzen bei
  CMOS-Lesezugriffen, `users_init` und mit dem x86-Lieferanten bei
  `serial_*` ab; die testbaren Teile liegen hinter Hooks (`clock_source`,
  `ex_clock`, `hostname_read` und Ähnliches).
- **Ein Lieferant der `arch_*`-Namen je Programm:** Portable Dateien
  rufen `arch_*`-Prozeduren und die Namen des Hypervisors beim Namen und
  binden nie eine Datei unter `kernel/arch/` oder `kernel/virt/` per
  `use` ein; jeder Host-Test bindet einen Lieferanten ein: die Attrappen
  `kernel/arch/test/arch.tmxl`, die x86-Schicht
  `kernel/arch/x86/arch.tmxl` oder, wenn er `proc.tmxl`, `smp.tmxl` oder
  `tamxl/run.tmxl` erreicht, `kernel/arch/x86/kernel.tmxl`, der den
  Wechsel, die Kerne und den Hypervisor (`kernel/virt/hyp.tmxl`)
  hinzunimmt. `kernel/virt/none.tmxl` gibt die Namen des Hypervisors
  ohne einen. Die Wurzel des Kernels
  `kernel/arch/x86/root.tmxl` bindet `main.tmxl`, `kernel.tmxl` und
  `boot.tmxl` ein, ebenso die Wurzel des ARM-Kernels
  `kernel/arch/a64/root.tmxl` mit dem `kernel.tmxl` für aarch64, das den
  Wechsel, die Kerne und `kernel/virt/none.tmxl` hinzufügt (M89a). Außer
  den Lieferanten binden nur die Wurzeln, die Dateien unter
  `kernel/arch/x86/` und `kernel/arch/a64/` und ihre Tests eine Datei
  dort per `use` ein; ein Host-Test portablen Codes nimmt die Attrappen, wo seine
  `use`-Zeilen es erlauben, und erreicht dann nie eine x86-Datei, die
  einen `arch_*`-Namen definiert, ein Test von x86-Code liegt in
  `kernel/arch/x86/tests/`. `arch.tmxl` bleibt über einem kleinen Teil
  des Kernels geschlossen: x86-Code, der die Prozesstabelle, die Kerne
  oder den Run-Bereich liest, kommt nach `switch.tmxl` oder `cores.tmxl`
  hinter `kernel.tmxl`, was den ganzen Kernel erreicht, wie die Schritte
  des Starts, nach `boot.tmxl`. Portabler Code liest die gesicherten
  Register und den Interrupt-Frame nur über `arch_ctx_*` und
  `arch_frame_*`. `seed/src/split_tests.rs` schlägt fehl, wenn eine
  portable Datei eine Datei unter `kernel/arch/` oder `kernel/virt/` per
  `use` einbindet oder sich nicht zusammen mit
  `kernel/arch/test/arch.tmxl`, `kernel/arch/test/boot.tmxl` und
  `kernel/virt/none.tmxl` für aarch64 prüfen lässt (ADR 0120, ADR 0122
  bis ADR 0124, ADR 0126).
- **Das Host-Werkzeug folgt dem Plattenformat:** `tools/tamfs` liest
  TamFS und das verschlüsselte Volume (sein `crypto.rs` übernimmt
  SHA-256, HMAC und PBKDF2 aus `clients/native` und ergänzt
  ChaCha20-Poly1305), daher ändert eine Änderung eines der beiden Formate
  es mit; `scripts/tamfs-test.ps1` kopiert die Platte der Testinstanz mit
  ihren Schlüsseln nur in den Temp-Ordner und löscht sie danach.
- **Der Kernel nutzt nie Gleitkomma;** jeder Eintritt in ein Programm
  liegt in einem Paar aus Laden und Sichern der FPU
  (`arch_fpu_load`/`arch_fpu_save`,
  `arch_core_fpu_load`/`arch_core_fpu_save`).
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
  nimmt versprochene Frames. Einträge der Seitentabellen werden nur über
  die Prozeduren `arch_pte_*` mit den Flags aus `kernel/page_flags.tmxl`
  gelesen und geschrieben (ADR 0133). Wer Seitentabellen durchläuft, rechnet mit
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
  jede Zeitscheibe eines Gasts endet mit `vmclear` (`kernel/virt/vmx.tmxl`).
  Nur `kernel/virt/vmint.tmxl` entscheidet über die Interrupts eines Gasts,
  und nur `kernel/virt/guestmem.tmxl` liest und schreibt Gastspeicher: ein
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
  auf `GCMD` ist `(GSTS & 0x96FFFFFF) | bit` (`kernel/virt/iommu.tmxl`). Ein
  Treiber deklariert keinen `handler`: Er meldet seinen Interrupt beim
  Start mit `arch_irq_attach` an, bevor er ihn einschaltet, und der
  Arch-Teil schickt das EOI (`kernel/arch/x86/irqs.tmxl`, ADR 0121).
- **Taps:** Die Netzpumpe ist der einzige Erzeuger eines Tap-Rings und
  `vmtap_recv` sein einziger Verbraucher; `net_poll` ruft `vmtap_input`
  vor `net_rx_hook` auf; jeder Kartentreiber bringt eine Operation
  `promisc` mit (`kernel/net/vmtap.tmxl`, `kernel/net/nic.tmxl`).
- **vsock:** Ein Datenpaket wird auf den Platz der Empfangskette des
  Gasts zugeschnitten (`vmvsock_room`, `vmvsock_pick`), denn Linux bietet
  Puffer unter 4 KiB an (`kernel/virt/vmvsock.tmxl`).
- **Weitergeleitete Ports:** Die eigenen Ports von TamXOs (22, 80, 443,
  5900, 7) werden nie in einen Gast weitergeleitet (`vmfwd_reserved` in
  `kernel/virt/vmfwd.tmxl`, das `sock_reserved` aus
  `kernel/net/sock.tmxl` fragt).
- **Sockets der Programme:** Ein Programm erreicht TCP nur über die
  Dienste 64 bis 72 (`kernel/netsys.tmxl`) mit eigenen Handles, die sich
  an seinem Ende schließen; es horcht ab Port 1024, nie auf den eigenen
  Ports von TamXOs (`sock_reserved`), und alle Programme zusammen halten
  höchstens `TCP_PROG_MAX` TCP-Plätze; ein Paket an die eigene Adresse
  geht durch die Warteschlange der Schleife im IP-Teil und wird von der
  Pumpe ausgeliefert, nie innerhalb von `ip_send` (`kernel/net/ip.tmxl`).
- **Tasten:** Die Tastenkombinationen des Kernels (F12,
  Strg+Alt+Entf, Alt+Tab, Alt+F4, Strg+Alt+F9) werden vor
  `desktop_key_raw` genommen, und ein Fenster mit Rohtasten bekommt keine
  Tastenbytes (`kernel/console.tmxl`, `kernel/desktop.tmxl`).
- **Der Installer liest die Shell:** Eine Änderung an den englischen
  Antworten von `machine`, `disks`, `parts`, `pci`, `install-disk`,
  `install-part`, dem Dialog von `install-user` oder `ntfs info`/`ext4
  info` ändert auch `programs/install/probe.tmxl` und `apps_test` 15.
- **DMA ohne Kohärenz (der Pi):** Speicher, den ein Gerät liest oder
  schreibt, während die CPU läuft, wird mit `pci_dma_prepare`
  vorbereitet oder ist ein Puffer aus ganzen 64-Byte-Zeilen, die er mit
  nichts teilt, abgeglichen mit `pci_dma_sync`; auch der Mailbox-Puffer
  der Firmware belegt ganze Zeilen (`kernel/pci.tmxl`,
  `kernel/arch/a64/mbox.tmxl`).
- **Bluetooth:** Die Schichten über dem Transport erreichen den
  Controller nur über `bt_tr_send` und `bt_packet`, nie über eine UART,
  damit ein USB-Transport darunter passt; jedes Paket vom Funkchip wird
  erst gelesen, wenn seine Längen übereinstimmen; RTS bleibt aus, während
  der Chip hochfährt (`kernel/bt/bt.tmxl`, `kernel/bt/uart.tmxl`). Die
  Domänen `usb` und `bt` treffen sich nur in den Ringen und den Wörtern
  des Adapters von `kernel/bt/usbring.tmxl`, über Atomics, und keine
  betritt die andere (ADR 0163). HCI-Befehle gehen durch die
  Warteschlange (`bt_hcmd`); der Chip ist
  nur im Kopplungsfenster sichtbar und beantwortet nur dort ein Koppeln;
  ein HID-Kanal öffnet nur auf einer verschlüsselten Verbindung; Link
  Keys gehen nur nach `/etc/bt-bonds`, das der erste Kern schreibt, nie
  in ein Log (`kernel/bt/link.tmxl`, ADR 0161).
- **Gamepads:** Die Wörter von `EV_PAD` behalten ihre Plätze, denn die
  WebAssembly-Laufzeit des Portals bildet sie auch aus der Gamepad-API
  des Browsers; ein Feld kommt nur in Bits hinzu, die heute 0 sind. Ein
  Feld eines Berichts wird nur gelesen, wenn der Bericht alle seine Bits
  hält, und ein Pad erreicht nur das Programm des obersten Fensters,
  das mit `sys_pad` fragte (`kernel/pad.tmxl`, `kernel/hidpad.tmxl`, ADR
  0162).
- **Boot-Tags:** `screen_apply` und `bootmenu` suchen `TXSM` und `TXBM`
  nur in den ersten 42 Sektoren und den ersten 64 KiB des Laders, denn
  auch der Kernel trägt die Tags (`kernel/install.tmxl`).

[kernel/index.md](kernel/index.md) nennt die Designseite jedes
Teilsystems; sie wird vor einer Änderung an diesem Teilsystem gelesen.
