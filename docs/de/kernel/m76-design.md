# M76a – Geführte Installation vom Stick (0.69.0)

Der Installer des Live-Sticks: Die Entscheidung ist ADR 0106; diese
Seite beschreibt, wie er gebaut ist.

## Der Teil des Kernels

- **Text aus einem Bereich.** `kernel/pterm.tmxl` hängt jedes Byte, das
  die Shell eines Bereichs ausgibt, neben dem Terminal an `PTerm.text`
  an (`PTERM_TEXT` 16 KiB, Byte n bei `n % PTERM_TEXT`, `t_total`).
  `pterm_read` kopiert die Bytes seit `t_read` (die ältesten, die der
  Ring noch hält, zuerst) und löscht `told`, damit die nächste Ausgabe
  wieder `EV_SHELL` schickt. `proc_sys_shell` beantwortet
  `PROC_SHELL_READ` (6, `SHELL_OP_READ` in `lib/sys.tmxl`) über den Hook
  `proc_pshell_read`, den `kmain` auf `pterm_read` setzt; ein Puffer
  von höchstens 64 KiB, geprüft mit `proc_range_ok`.
- **`machine`.** `kernel/shellmachine.tmxl` gibt `firmware: uefi|bios`
  aus (`machine_uefi`, in `kmain` aus der BootInfo gesetzt), `cores: N`
  (`smp_online`), `memory: N MiB` (`pmm_total_frames`), `vmx: ready`,
  `off in the firmware`, `no ept or unrestricted guests` oder `no`
  (`virt_cpu`, `vmx_ready`) und `iommu: N units ready` oder `none`
  (`iommu_ready_n`).
- **Die Partitionen des Sticks.** `setup_counts(k)` in
  `kernel/setup.tmxl` ist auf einem laufenden System jede Art und,
  solange `live_mode` einen Stick nennt, nur `GPT_KIND_BIOS`, `TAMFS`
  und `ESP`; `setup_source_end` (das Ende der Kopie und
  `setup_needed`), `setup_grown_esp` und `setup_table` (die die
  ausgelassenen Einträge nullt) richten sich danach.
- **BitLocker.** `parts_bitlocker(i, first)` liest `-FVE-FS-` bei
  Offset 3 des ersten Sektors der Partition; `shell_shrink_allowed`
  lehnt mit `the partition is encrypted with BitLocker; turn BitLocker
  off in Windows first` ab.
- **Das Symbol.** `desk_install_icon` (in `desk`) setzt
  `kernel_stick_console` auf einem Stick; `desk_fixed_icons` ist dann
  `DESK_ICONS + 1`, das Symbol an Index `DESK_ICONS` zeichnet
  `desk_draw_install`, `desk_start` startet es als
  `programs/install/main.tmxl` (Name `install`), und die Verknüpfungen
  zählen ab `desk_fixed_icons`. Der Kernel bettet die drei Dateien von
  `programs/install/` ein wie die anderen Programme des Desktops.

## Das Programm

`programs/install/main.tmxl` öffnet einen Bereich von 120 × 40, den es
nie zeichnet, wartet auf den ersten Prompt der Shell und fragt
nacheinander `machine`, `disks`, `parts` und `pci` (`ST_*`);
`probe.tmxl` liest sie in ein `PrInfo` (`pr_machine`, `pr_disks`,
`pr_parts`, `pr_pci`) und die Zeilen einer laufenden Installation
(`pr_smallest`, `pr_percent`, `pr_confirm_word`, `pr_boot_entry`,
`pr_prompt`, `pr_ends`). Ein Befehl endet am nächsten Prompt: einer
letzten Zeile mit einem Doppelpunkt, die auf `# ` oder `$ ` endet. Der
Kernel bekommt keinen Installationsdienst: Das Programm lebt von den
englischen Antworten der Befehle, und `apps_test` 15 hält Beispiele
davon, also ändert eine geänderte Formulierung von `machine`, `disks`,
`parts`, `pci`, `install-disk`, `install-part`, dem Dialog von
`install-user`, `ntfs info` oder `ext4 info` auch `probe.tmxl` und
diesen Test.

Die Seiten (`PG_*`): Sprache und Tastatur (`keymap de|us`, sobald die
Prüfung fertig ist), dieser PC (Firmware, Kerne und Speicher, VT-x und
VT-d mit der BIOS-Einstellung zum Einschalten, die Grafikcontroller),
die Platte (jede Platte außer dem Stick, mit Größe, Modell und dem, was
`parts` darauf nennt), der Weg (ganze Platte, oder daneben, wenn
`in_beside_why` nichts im Weg findet: UEFI, GPT mit einer ESP, kein
BitLocker, kein ruhender Swap, eine freie Lücke von 2 GiB oder eine
NTFS- oder ext-Partition), der Platz für TamXOs (nach `ntfs info` oder
`ext4 info` der größten solchen Partition: bis zu ihrer Größe weniger
ihrer kleinsten Größe weniger 1 GiB, in Schritten von 4 GiB), der
Besitzer (Name, Passwort zweimal, Verschlüsselung, SSH), die
Zusammenfassung mit ihrem Haken, der Fortschritt und das Ende. Eine
Installation neben einem System auf einem BIOS-PC und eine von Hand
gewählte Partition bietet es nicht an; die Seite verweist dann auf die
Anleitung „Neben Debian“. Die Schrift zeigt Latin-1, darum nutzen die deutschen und
englischen Texte von `text.tmxl` einfache Striche und Anführungszeichen.

Die Installation: `install-user <name>`, dessen Dialog das Programm
beantwortet (das Passwort zweimal, `y` oder `n`, `s` oder `none`);
dann `install-disk <disk> erase`, oder `shrink <part> <MiB>M <part>`,
wenn keine Lücke frei war, `install-part <disk> rest` für das
bestätigende Wort und `install-part <disk> rest <wort>`, und
`bootnext <eintrag>` mit dem Firmware-Eintrag, den `install-part`
nennt, damit der nächste Start einmal TamXOs nimmt. Die letzte Seite
startet mit `reboot` neu. Jeder Befehl und das Ergebnis gehen ins Log
des Programms (`install: <befehl>`, `install: done`, `install: failed:
<letzte Zeilen>`).

Die Tastatur erreicht jede Seite: Enter geht weiter, Esc zurück, die
Pfeile wählen Platte, Weg und Platz, Tab wandert durch die Felder und
Kästchen der Besitzer-Seite, die Leertaste setzt einen Haken.

## Tests

- `setup_test` 57 bis 59 und 131 bis 140: Ein Stick mit einer
  Basic-Data-Partition hinter seiner ESP installiert sich ohne sie auf
  eine große Platte.
- `parts_test` 520 und 521: `parts_bitlocker`.
- `shell_test` 6 (88 Hilfezeilen) und 265: `machine`.
- `proc_test` 42b: Ein Programm liest den Text seines Bereichs.
- `desktop_test` 63b: das siebte Symbol auf einem Stick.
- `apps_test` 15: wie der Installer jede Antwort liest.
- `scripts/installer-test.ps1` (`tamxos-next`): Der Stick bootet, QMP
  startet den Installer über das siebte Symbol (acht Tabs am
  Ein-Aus-Knopf und den sechs Symbolen vorbei, dann Enter) und geht
  seine Seiten bis `nvme0` durch, das danach mit dem Besitzer als Admin
  startet. Der Installer setzt `keymap de`, das y und z vertauscht,
  darum enthalten die Geheimnisse des Tests keines von beiden.

# M76b – Gäste vom Stick (0.70.0)

Die Entscheidung ist ADR 0107.

## Der Stick

`scripts/write-stick.ps1 -GuestsFrom <ordner>` prüft vor dem Schreiben,
dass der Ordner `vm` enthält, legt dann nach dem Image und der
verschobenen Backup-GPT eine Partition über den Rest des Sticks an
(`New-Partition -UseMaximumSize`, Microsofts Typ Basic Data),
formatiert sie als exFAT mit dem Label `TAMXGUEST` und kopiert den
Ordner mit `Copy-Item` darauf (`vm\<name>\…` und alles daneben).
`setup_counts` (M76a) hält eine
Installation vom Stick von ihr fern. Für den Test im Container legt
`docker/dualboot/make-disk.sh stick-guests <img> <dir>` dieselbe
Partition mit `sgdisk` an und füllt sie über den exFAT-Treiber von
Linux.

## Der Teil des Kernels

- `parts_fs` nennt eine Partition, deren Bootsektor bei Offset 3
  `EXFAT` trägt, `exfat`.
- `setupblock_apply` schreibt `/etc/guests-icon`
  (`SETUPBLOCK_GUESTS_ICON`) als Datei des Systems; `kernel_guests_icon`
  liest sie nach dem Einhängen, auch nach einem Entsperren über SSH, und
  setzt `desk_guests_icon`, das den Platz des Installers an Index
  `DESK_ICONS` einnimmt (`desk_fixed_icons`, `desk_draw_guests`);
  `desk_icon_open` bittet `desk_start` um `DESK_START_GUESTS` (7),
  `programs/guests/main.tmxl` mit dem Namen `guests`. Der Kernel bettet
  `programs/guests/main.tmxl` und `about.tmxl` ein.

## Das Programm

`programs/guests/main.tmxl` nutzt `programs/install/probe.tmxl` mit und
fragt nacheinander `keymap` (Deutsch, wenn die Belegung `de` ist),
`machine`, `pci`, `disks` und `parts`, dann `ls /mnt/guests/vm`; ohne
Antwort mit Einträgen hängt es jede exFAT-Partition einer USB-Platte,
die nicht die Wurzel ist, unter `/mnt/guests` ein und fragt erneut,
eine Partition ohne `vm` hängt es wieder aus. Jedes Verzeichnis der
Liste ist ein Set; `cat /mnt/guests/vm/<name>/about` liest `about.tmxl`
(`gs_parse`, `gs_fits`, `gs_wants_gpu`, `gs_start_words`). Ein Set
passt, wenn es keine Karte nennt oder einen der Grafikcontroller aus
`pci`; die passenden sind vorgewählt. Enter kopiert: `mkdir /vm`, dann
je Set `cp -r /mnt/guests/vm/<name> /vm/<name>` (fertig bei `copied …`),
`vm default <name> <wörter>` mit `@gpu` als Funktion der Karte und
`@gpu-audio` als Funktion 1 ihres Steckplatzes, wenn `pci` sie nennt
(sonst entfällt dieses `pci`-Wort), und am Ende `umount guests`. Sein
Log enthält `guests: <befehl>`, `guests: done` und `guests: failed: …`.

`docker/guest/make-guest.sh` schreibt die Datei `about` neben jedes Set:
Zeilen `title de|en <text>`, `text de|en <text>`, `ram <MiB>`, `needs
vtd`, `gpu <vvvv:dddd[-dddd]>…` (die Hersteller- und Geräte-Ids, zu
denen es passt) und `start <wörter>`, wobei `@gpu` und `@gpu-audio` für
die Karte dieses PCs stehen. Das gpu-Set nennt nur die Ids von Turing,
da es nur `gsp_tu10x.bin` mitbringt.

## Tests

- `parts_test` 522: `exfat`.
- `desktop_test` 63c: das Symbol Guests.
- `apps_test` 16: die about-Datei, die Karten, die Startwörter mit und
  ohne Sound-Funktion und eine exFAT-Partition in `parts`.
- `scripts/installer-test.ps1` (`tamxos-next`): Das linux-Set wird auf
  dem Server gebaut, und das Stick-Image bekommt eine Partition
  `TAMXGUEST` damit (`make-disk.sh stick-guests` im dualboot-Helfer);
  nach der Installation startet nvme0 mit QEMUs USB-Satz (`/data/usb`),
  `/etc/guests-icon` ist da, QMP steckt eine Kopie des Sticks,
  `/data/guests.img`, ein (`blockdev-add` und `device_add`), testuser
  meldet sich an der Konsole an, das siebte
  Symbol startet Guests, das das Set kopiert und `vm default linux 512`
  schreibt, und `vm start linux` bootet den Kernel des Gasts bis zu
  seinem init.
