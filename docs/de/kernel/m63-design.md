# M63 – Die GTX 1650 im Gast

ADR 0090 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.50.0, der sechste Meilenstein von Roadmap 5: Die GTX 1650 des großen
Lenovo (`01:00.0`, `10de:1f82`, TU117) und ihre HDMI-Audiofunktion
(`01:00.1`, `10de:10fa`) gehen durch die Übergabe aus M62
(`docs/kernel/m62-design.md`) an einen Linux-Gast, NVIDIAs offenes
Kernelmodul mit der GSP-Firmware startet die Karte dort, und
`nvidia-smi` antwortet über den Connector aus M61 (`vm ask <id> run
nvidia-smi`). Die Karte braucht vier Dinge, die die e1000e und die NVMe
nicht brauchten: ein Fenster, das groß genug für ihr BAR von 256 MiB
ist, ihr Video-BIOS, einen eigenen Interruptweg neben ihrer
Audiofunktion und eine Antwort auf die Frage, was TamXOs zeigt, während
sein einziges Anzeigegerät einem Gast gehört.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/pci.tmxl` | `pci_bar_size`, `pci_claim_framebuffer`, `pci_display_index`; `pci_claim_class` bleibt für Host-Tests |
| `kernel/main.tmxl` | `pci_claim_framebuffer(info.fb_addr)` statt `pci_claim_class(3)`, die Boot-Zeile `kernel: display claimed by its framebuffer` |
| `kernel/virt/guest.tmxl` | `VM_PASS_MMIO_BASE` `0xC0000000`, `VM_PASS_VECTORS` 8, `VM_PASS_ROM_MAX` 0x200000; die Felder `pass_rom_size`, `pass_rom_host`, `pass_rom_bar`, `pass_rom_written`, `pass_rom_pages`, `pass_vec`, `pass_pending` von `VmPciDev` |
| `kernel/virt/vmpass.tmxl` | `vmpass_place`, das neue `vmpass_layout`; `vmpass_rom_probe`, `vmpass_rom_shadow`, `vmpass_rom_drop`, `vmpass_rom_dword`, der Hook `vmpass_rom_map` (`vmpass_rom_map_real`); `vmpass_free_vec`, die Handler `vmpass_irq0` bis `vmpass_irq7` auf 53 bis 60; ein Gerät ohne MSI, MSI-X und Interrupt-Pin geht ohne Interrupts hinüber |
| `kernel/fb.tmxl` | `fb_release`, `fb_released`, `fb_released_frames`, `FbInfo.released` |
| `kernel/virt/vm.tmxl` | der Hook `vm_display_release` (`vm_display_release_real`); `vm_pass_give` nimmt die Anzeigefunktion |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl` | ` rom <KiB>K` in der Liste von `vm`, `, released to a guest` auf der ersten Zeile von `screen` |
| `docker/guest/Dockerfile`, `docker/guest/make-guest.sh` | der zweite Image-Satz `gpu`: NVIDIAs offene Module, von DKMS gebaut, die GSP-Firmware, `nvidia-smi`, der GPU-Zweig von `/init` |
| `kernel/tests/fb_release_test.tmxl` | Host-Test der Freigabe des Bildschirms |
| `kernel/virt/tests/vmpass_test.tmxl`, `pci_test.tmxl`, `proc_test.tmxl`, `shell_test.tmxl` | die Ergänzungen der bestehenden Tests |
| `scripts/pass-test.ps1` | die Abschnitte 5a (das ROM unter SeaBIOS) und 5b (die Anzeige) |

## Das Beanspruchen der Anzeige

Bis 0.49.1 beanspruchte `kmain` jede Funktion der Klasse 3 für TamXOs,
da der Framebuffer von der Firmware kommt. Jetzt beansprucht es nur die
Funktion, die den Framebuffer hält: `pci_claim_framebuffer(phys)` geht
die Speicher-BARs jeder Funktion der Klasse 3 mit Header-Typ 0 durch,
misst ein BAR nur, wenn seine Basis bei oder unter `phys` liegt, und
beansprucht die Funktion, deren `[base, base + size)` `phys` enthält;
es merkt sich die Funktion in `pci_display_index` (ihr Index in
`pci_devices` plus eins) und protokolliert `kernel: display claimed by
its framebuffer`. Bei `phys` 0 oder ohne Treffer beansprucht es nichts
und antwortet falsch. Jede andere GPU bleibt `free`, sodass eine
Maschine, deren Firmware ihre Intel-Grafik eingeschaltet lässt, die
Karte übergäbe, ohne einen Bildschirm zu verlieren.

`pci_bar_size(d, b)` misst ein Speicher-BAR, während die
Speicherdekodierung der Funktion aus ist: lauter Einsen geschrieben, die
Maske gelesen, der Wert zurückgeschrieben, beide Hälften eines
64-Bit-BARs, danach das Befehlsregister zurückgestellt. Für ein I/O-
oder ein nicht vorhandenes BAR ist es 0. Ein Durchlauf, der die Basis
des nächsten BARs als Ende nimmt, wäre im Allgemeinen falsch, darum
misst die Probe jedes BAR selbst.

Auf dem Lenovo liegt der Framebuffer bei `0xf1000000`, im BAR3 der Karte
(`0xf0000000`, 32 MiB), sodass das Beanspruchen `01:00.0` nimmt; auf
`tamxos-next` nimmt es QEMUs VGA `00:01.0` (`1234:1111`).

## Das Fenster und die Anordnung der BARs

Das Fenster der übergebenen Geräte zieht von `0xE8000000` nach
`VM_PASS_MMIO_BASE` `0xC0000000` und endet bei `VM_SHM_BASE`
`0xE0000000`: 512 MiB über dem RAM jedes Gasts, das höchstens bei
1 GiB endet. Die BARs der Karte sind 16 MiB (BAR0, Register), 256 MiB
(BAR1, 64 Bit, die VRAM-Apertur) und 32 MiB (BAR3, 64 Bit); das BAR von
256 MiB ließ sich im alten Fenster nicht ausrichten, ohne die
virtio-Seiten bei `0xFEB00000` zu erreichen.

`vmpass_layout` legt die I/O-BARs an wie in M62, dann die Speicher-BARs
größtes zuerst, ein 64-Bit-BAR als eines: Jedes wird auf seine Spanne
(seine Größe, mindestens eine Seite) ausgerichtet, durch
`vmpass_place(next, span)`, das 0 antwortet, wenn die Spanne über
`VM_SHM_BASE` hinausginge; danach der Schatten des Erweiterungs-ROMs,
auf seine Spanne ausgerichtet. Ein BAR kleiner als eine Seite behält
seinen Versatz in seiner Seite. Kein BAR geht über 4 GiB.
`g.pass_mmio_next` geht in `vmpass_detach` auf 0 zurück, sobald der Gast
kein übergebenes Gerät mehr hält, sodass ein Gast, der seine Geräte
zurückgibt und wieder nimmt, am Anfang des Fensters beginnt. Für die
Karte ergibt das BAR1 bei `0xC0000000`, BAR3 bei `0xD0000000`, BAR0 bei
`0xD2000000` und das ROM dahinter.

## Der Schatten des ROMs

NVIDIAs Treiber und die GSP-Firmware lesen das Video-BIOS der Karte. Die
Firmware gab dem Erweiterungs-ROM der Karte eine Adresse bei
ausgeschalteter Dekodierung; das Modell kopiert es einmal beim
Anhängen und liefert die Kopie aus.

- **Probe** (`vmpass_rom_probe`): Register 0x30 bei ausgeschalteter
  Dekodierung, `0xFFFFF800` (`VMPASS_ROM_MASK`) geschrieben, die Maske
  gelesen, der alte Wert zurückgeschrieben. Ein Schatten entsteht nur,
  wenn die Adresse der Firmware nicht 0 ist, sich von der Maske selbst
  unterscheidet und die Größe höchstens `VM_PASS_ROM_MAX` (2 MiB)
  beträgt.
- **Kopie** (`vmpass_rom_shadow`): Speicherdekodierung und das
  Freigabebit des ROMs an, das ROM über den Hook `vmpass_rom_map`
  abgebildet (vorgegeben `vmpass_rom_map_real`, `pci_map_mmio`), eine
  Kopie Doppelwort für Doppelwort in Frames aus `ept_frame()`, jeder mit
  `ept_map` (ein gewöhnliches Blatt, kein `EPT_SHARED`, also gibt
  `ept_free` ihn frei) an der Gastadresse des Schattens abgebildet und
  in `g.frames` gezählt, danach Register und Befehlswort
  zurückgeschrieben.
- **Signatur**: Eine Kopie, die nicht mit `55 AA` beginnt, wird
  verworfen (`vmpass_rom_drop`), und das Gerät zeigt kein ROM.
- **Adresse**: Der Schatten sitzt direkt nach den Speicher-BARs des
  Geräts, auf seine Spanne ausgerichtet, und bewegt sich nie.
- **Register 0x30 für den Gast** (`vmpass_rom_dword`): 0 ohne Schatten;
  die Größenmaske mit gelöschtem Bit 0, wenn das letzte Schreiben des
  Gasts (`pass_rom_written`) die Bits 31:11 alle gesetzt hatte; sonst
  die feste Adresse mit dem Freigabebit des Gasts. Ein Schreiben
  speichert nur das; ein Gerät ohne ROM ignoriert es.
- **Abhängen**: `vmpass_rom_drop` hebt die Abbildung des Schattens auf
  und gibt seine Frames selbst frei, sodass ein Abhängen mit folgendem
  Anhängen funktioniert; nach einem Function-Level-Reset schreibt das
  Abhängen auch Register 0x30 zurück.
- `vm` zeigt ` rom <KiB>K` nach der Liste `pci` für jedes Gerät mit
  Schatten.

Ob es ein ROM zu lesen gibt, entscheidet die Firmware. OVMF lässt im
Register der `e1000e` seinen Probewert `0xFFFC0000` stehen, den die
Probe für keine Adresse hält, sodass der Gast unter OVMF bei 0x30 eine
0 liest; SeaBIOS vergibt `0xFEB40000`, und der Gast liest das ROM. Die
Live-Prüfung des Schattens läuft darum über SeaBIOS (Abschnitt 5a von
`pass-test`). Auf dem Lenovo hat das ROM der Karte die Adresse
`0xf7000000`. TamXOs vergibt selbst keine ROM-Adressen.

## Ein Vektor je Gerät

In M62 teilten sich zwei Geräte eines Gasts den Vektor `53 + Platz` des
Wirts, sodass jeder Treiber die Interrupts des anderen sehen konnte.
Jetzt hat jedes übergebene Gerät einen eigenen Vektor:
`VM_PASS_VECTOR_FIRST + Platz × VM_PASS_MAX + j`, `j` der erste Index (0
oder 1), den kein übergebenes Gerät des Gasts benutzt
(`vmpass_free_vec`, `VM_PASS_VECTORS` 8), gehalten in
`VmPciDev.pass_vec`; die Handler `vmpass_irq0` bis `vmpass_irq7` sitzen
auf 53 bis 60 (49 ist das Netz, 50 xHCI, 51 und 52 die IPIs).
`vmpass_irq` setzt `pass_pending` des passenden Geräts und die
Sammelmarke `Guest.pass_pending` des Gasts und weckt dann den Kern wie
bisher; `vmpass_poll` tauscht die Marke jedes Geräts aus und injiziert
nur den Vektor `pass_msi_data` dieses Geräts oder pulst nur seine
eigene 8259-Leitung. Die Zähler `irq <empfangen>/<injiziert>` von `vm`
bleiben je Gast summiert. Der Stellvertreter der Konfiguration und das
Poll benutzen nur Felder von `VmPciDev` und Atomics, da sie auf einem
Kern laufen.

Ein Gerät ohne MSI, MSI-X und Interrupt-Pin, etwa QEMUs VGA, wird ohne
Interrupts übergeben: Es wird keine MSI des Wirts programmiert. Ein
Gerät mit Interrupt-Pin, aber ohne beide Capabilities wird abgewiesen
wie bisher (`VM_START_NO_MSI`, `device has no msi`).

## Die Freigabe des Bildschirms

### Warum

Die Firmware des Lenovo betreibt ein Videogerät. Steht „Select Active
Video“ auf der Intel-Grafik, schaltet sie den Steckplatz der Karte ab;
der erste Weg der Roadmap, TamXOs auf der IGD und die Karte für den
Gast, ist auf dieser Firmware also verschlossen, und die Einstellung
bleibt auf Auto mit der Karte als Boot-Anzeige. Ein Gast, der die Karte
nimmt, nimmt darum TamXOs' Bildschirm.

### Der Weg

`vm_pass_give` nimmt die Anzeigefunktion an (`x + 1 ==
pci_display_index`), solange TamXOs sie besitzt. Nach den Prüfungen aus
M62 (am Bus, der Besitzer, die IOMMU, MSI oder kein Pin, ein freier
Platz) ruft es den Hook `vm_display_release` (vorgegeben
`vm_display_release_real`, `in any`), der `enter desk do fb_release()
end` ausführt und einmal über `klog_line` protokolliert: `desk: screen
released to a guest, the desktop continues in memory`. Dann wird der
Besitzer frei, und die Übergabe geht weiter wie bei jedem freien Gerät.
Eine abgelehnte Freigabe antwortet `VM_START_DEVICE_BUSY`. Die Anzeige
nimmt nie den Weg der NVMe, wird bei `vm_end` nicht zurückgeholt und
bleibt danach frei; ein späterer Start, der sie nennt, geht den
normalen Weg ohne zweite Freigabe.

Das Betreten geschieht direkt, nicht als Auftrag `DeskDo`:
Shell-Befehle laufen nie innerhalb von `desk` (die Tasten eines
Desktop-Fensters gehen über `desk_shell_key`, `in thread`, das
`shell_feed` außerhalb der Domain ruft, und SSH-Shells laufen in der
Hauptschleife). Der Hook wird über einen Prozedurwert gerufen, sodass
der Prüfer nicht beweist, dass das Betreten nicht verschachtelt ist;
dieses Argument ist es, was es sicherstellt.

### fb_release

`fb_release()` (`in desk`) nimmt zusammenhängende Frames von
`PMM_OWN_KERNEL` für die Zeilenlänge des Modus mal seine physische
Höhe, kopiert das Bild des Geräts Doppelwort für Doppelwort hinein und
richtet `fb_base` auf sie; Modus, Zeilenlänge, Skala und die RAM-Kopie
`fb_shadow` bleiben, wie sie sind, und `fb_released` und
`fb_released_frames` halten es fest. Ein zweiter Aufruf antwortet wahr
und ändert nichts; ohne Bildschirm oder Frames antwortet er falsch. Da
nur `fb_pixel` und `fb_read` `fb_base` berühren (M41), landet von da an
alles, was der Desktop zeichnet, in den Frames, und der Web-Desktop und
der native Viewer lesen wie bisher daraus. `fb_shadow_take`,
`fb_shadow_give` und `desk_shadow_poll` berühren `fb_base` nie und
funktionieren weiter. `FbInfo.released` ist angehängt, sodass `screen`
seine erste Zeile mit `, released to a guest` beendet; `screen <B>x<H>`
speichert nur den Modus des nächsten Starts und funktioniert weiter.

### Grenzen

- Die Freigabe liest den ganzen Framebuffer des Geräts einmal über
  ungecachten Speicher (Zeilenlänge × Höhe, etwa 8 MiB bei 1920×1080),
  was auf echter Hardware einen merklichen Moment dauern kann.
- Sie braucht eine zusammenhängende Folge von Kernel-Frames; bei
  4096×2400 (etwa 39 MiB) findet sie sich vielleicht nicht, und der
  Start antwortet dann `busy`.
- Vor einem Neustart gibt es keinen Weg zurück: TamXOs hat keinen
  Treiber, der auf der Karte einen Modus setzt, also bleibt der Monitor
  nach dem Gast dunkel und der Desktop im RAM, seine Frames belegt bis
  zum nächsten Start.
- Die lokale Tastatur und Maus gehören weiter TamXOs und bedienen den
  Desktop, den nur die Viewer zeigen.

## Das Gast-Image gpu

`docker/guest/make-guest.sh [linux|gpu] [out]` baut neben `linux` einen
zweiten Image-Satz: Ohne Argument schreibt es den Satz `linux` genau wie
bisher nach `/out` (Initramfs und Kommandozeile unverändert, die
Ausgabezeile auch, sodass `guest-test` und `pass-test` sie weiter
erkennen); `gpu` schreibt `/out/gpu/` für `/vm/gpu/` auf TamXOs.

### Die Pakete

Die zweite Schicht des Dockerfiles (die erste bleibt, wie sie war) fügt
Debian trixies Komponenten `contrib`, `non-free` und
`non-free-firmware` hinzu und installiert `linux-headers-<Version>` mit
der Version aus `/boot/vmlinuz-*`, sodass Header und Kernel immer
zusammenpassen (`6.12.113+deb13-amd64`), `dkms`,
`nvidia-open-kernel-dkms` 550.163.01-2, `firmware-nvidia-gsp`
550.163.01, `nvidia-smi` 550.163.01-2, `libnvidia-ml1` 550.163.01 und
`xz-utils`.

Debians Header 6.12.113 tragen einen Backport, der
`pci_resize_resource` ein viertes Argument gibt, `exclude_bars`, das
550.163.01 nicht übergibt; der erste DKMS-Bau scheitert darum in
`nvidia/nv-pci.c`. Das Dockerfile lässt dieses Configure scheitern,
übergibt `0` (kein BAR ausgenommen, das alte Verhalten) nur, wenn der
Header `exclude_bars` hat, führt `dpkg --configure -a` aus, verlangt
ein leeres `dpkg --audit`, führt `depmod` aus und prüft, dass
`modules.dep` `updates/dkms/nvidia-current-open.ko` und
`nvidia-current-open-uvm.ko` nennt. Der geänderte Aufruf läuft nur,
wenn die Karte ein größenveränderliches BAR anbietet und
`NVreg_EnableResizableBar` gesetzt ist, was beides im Gast keine Rolle
spielt.

### Die Module und Dateien

DKMS nennt die Dateien `nvidia-current-open*.ko.xz`; ihre Modulnamen
sind `nvidia`, `nvidia_uvm`, `nvidia_modeset` und `nvidia_drm`. Der
Auflöser aus M62 ermittelt die Liste aus `modules.dep`: `ecdh_generic`
(die weiche Abhängigkeit von nvidia), `drm`, `nvidia_current_open`,
`nvidia_current_open_uvm`, `wmi`, `video`,
`nvidia_current_open_modeset`, `drm_kms_helper`, `ttm`,
`drm_ttm_helper`, `nvidia_current_open_drm`. Daneben hält das Image
`/lib/firmware/nvidia/550.163.01/gsp_tu10x.bin` (die GSP-Firmware für
Turing), `/bin/nvidia-smi` (aus `/usr/lib/nvidia/current/`),
`libnvidia-ml.so.1`, das `nvidia-smi` zur Laufzeit öffnet, und die
Bibliotheken, die `ldd` für beide nennt, ohne die, die das Image schon
hat (`libdl.so.2`, `libm.so.6`, `libpthread.so.0`, `librt.so.1`), und
`mknod` von busybox. Die Ausgabezeile ist `make-guest: gpu vmlinuz-…
bytes, initrd … bytes, modules <die Liste von linux>, gpu modules …,
firmware nvidia/550.163.01/gsp_tu10x.bin, libraries …, tamxd … bytes`.

### /init

Nach den Modulen des Satzes `linux` sucht `/init` von `gpu` ein
`/sys/bus/pci/devices/*/vendor`, das `0x10de` liest. Mit einem lädt es
die elf Module in dieser Reihenfolge (`init: insmod <m> failed` bei
einem Fehler), legt die Gerätedateien mit `mknod -m 666` an:
`/dev/nvidiactl` (195:255), `/dev/nvidia0` (195:0) und `/dev/nvidia-uvm`
und `/dev/nvidia-uvm-tools` mit der Major-Nummer von `nvidia-uvm` aus
`/proc/devices` (Minor 0 und 1), und gibt `init: nvidia modules loaded`
aus; ohne eines gibt es `init: no NVIDIA GPU, nvidia modules skipped`
aus. Dann starten `tamxd` und die Shell wie im Satz `linux`, dessen
`/init` Byte für Byte unverändert ist.

### Die Kommandozeile und die Konsole

`cmdline` ist die von `linux` plus drei Parameter:

```
console=tty0 console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 rdinit=/init nokaslr noapic panic=-1 nvidia.NVreg_OpenRmEnableUnsupportedGpus=1 nvidia_drm.modeset=1 nvidia_drm.fbdev=1
```

`nvidia_drm.modeset=1` schaltet das Kernel-Modesetting des Treibers ein
und `nvidia_drm.fbdev=1` sein Framebuffer-Gerät; Debians Kernel hat
`FB`, `FRAMEBUFFER_CONSOLE`, `DRM_FBDEV_EMULATION` und `VT_CONSOLE` fest
eingebaut, sodass die Framebuffer-Konsole auf der Karte erschiene;
`console=tty0` vor `console=ttyS0` schickt die Meldungen des Kernels
auch dorthin, während `/dev/console`, die Shell und `vm output` die
serielle Schnittstelle bleiben, da das letzte `console=` dasjenige ist,
das die Shell bekommt. Auf dem Lenovo laden die beiden Module noch
nicht: `nvidia_modeset` braucht das ACPI-Modul `video`, das `wmi`
braucht, und beide verweigern das Laden in einem Gast ohne
ACPI-Tabellen (der Gast von M59 hat keine, `noapic`), sodass der
Monitor nichts zeigt, solange der Gast läuft; `/init` meldet das
gescheiterte `insmod` und macht weiter. ACPI-Tabellen für den Gast
sind der offene Punkt hinter der Konsole.
`NVreg_OpenRmEnableUnsupportedGpus=1` lässt das offene Modul eine GPU
nehmen, die es nicht als unterstützt führt, und schadet nicht, wenn
der TU117 geführt wird.

### Größen

Der Kernel ist der des Satzes `linux` (12154816 Bytes). Das Initramfs
ist mit xz gepackt (CRC32, wie es der Entpacker des Kernels will, und
ein Wörterbuch von 16 MiB): 22881632 Bytes, 74 MiB entpackt
(`nvidia.ko` etwa 23,5 MB, die Firmware 24,6 MB); gzip ergäbe etwa
29 MB. Ein Gast von 1024 MiB fasst es leicht. Der Satz braucht etwa
35 MB auf TamXOs' Platte, mehr, als das TamFS von 60 MiB auf
`tamxos-next` neben dem Satz `linux` frei hat; die Platte des Lenovo
hat Platz.

## Tests

- `kernel/tests/pci_test.tmxl` (25 bis 29): die BAR-Größen einer
  Modellkarte wie der des Lenovo (16 MiB, 256 MiB, 32 MiB, keine für das
  I/O-BAR), kein Beanspruchen für 0 oder eine Adresse außerhalb jedes
  BARs, ohne dass etwas beansprucht wird, das Beanspruchen der Funktion,
  die `0xF1000000` hält, und nicht der anderen, die Register nach der
  Probe zurückgestellt, ein Beanspruchen am Ende des BARs von 256 MiB.
- `kernel/virt/tests/vmpass_test.tmxl`: die Adressen nach `0xC0000000`
  verschoben; die Prüfungen 6, 11, 14 bis 17 und 20 für die Vektoren
  geändert; 22 das ROM gemessen (8 KiB), sein Register
  zurückgeschrieben, seine Dekodierung während der Kopie an, sein
  Schatten nach den Speicher-BARs auf seine Spanne ausgerichtet in zwei
  Frames des Gasts, die die Bytes des ROMs halten; 23 Register 0x30, wie
  der Gast es sieht (die Größenmaske nach lauter Einsen mit gelöschtem
  Bit 0, sonst die feste Adresse mit dem Freigabebit des Gasts); 24 ein
  Vektor eines anderen Platzes erreicht nichts von diesem Gast; 25 ein
  ROM ohne Signatur hinterlässt keinen Schatten, 0x30 liest 0, und seine
  Frames gehen zurück; 26 eine Funktion ohne MSI, MSI-X und Pin geht
  ohne Interrupts hinüber, ihre Seite abgebildet, ihr Befehl 0x407,
  nichts von einer MSI geschrieben. Modell 2 hat jetzt Pin A, sodass
  Prüfung 2 es weiter abweist.
- `kernel/tests/fb_release_test.tmxl` (1 bis 4; ein pmm auf einer
  Arena, der Test innerhalb von `enter desk`, eine geliehene RAM-Kopie):
  Die Basis zieht in 63 frische Frames, Modus und Pixel bleiben, und
  `FbInfo.released` ist gesetzt, `fb_pixel` und `fb_rect` landen in den
  Frames und der RAM-Kopie, während der Puffer des Geräts sein Bild
  behält, eine zweite Freigabe nimmt keine Frames.
- `kernel/tests/proc_test.tmxl` (454, `t_display_release`; eine
  vorgetäuschte IOMMU-Einheit, ein vorgetäuschter Konfigurationsraum,
  `vm_display_release` durch einen Zähler ersetzt): Eine abgelehnte
  Freigabe lässt die Anzeige bei TamXOs und belegt; eine angenommene
  macht sie frei, wonach das Anhängen abgewiesen wird, da der Testgast
  keine EPT hat; ein zweiter Start gibt nicht noch einmal frei; eine
  andere Funktion von TamXOs bleibt belegt.
- `kernel/tests/shell_test.tmxl`: die Versionstexte von 0.50.0.
- `scripts/pass-test.ps1` (nur `tamxos-next`) ergänzt die Abschnitte
  aus M62:
  - unter OVMF zeigt `vm` kein `rom` für die `e1000e`, und der Gast
    liest bei 0x30 eine 0;
  - 5b, die Anzeige: `pci` listet QEMUs VGA `1234:1111` als `tamxos`;
    `vm start linux 256 pci <vga>` erreicht den Prompt; das Protokoll
    nennt die Freigabe genau einmal, `pci` nennt den Gast, `screen` sagt
    `released to a guest`, `version` antwortet weiter; nach `vm stop`
    ist die VGA `free`, ein zweiter Gast nimmt sie ohne zweite
    Freigabezeile und gibt sie wieder frei; `iommu` zeigt keinen Fehler;
  - 5a, das ROM: ein zusätzlicher Start über SeaBIOS (`Restart-Boot`
    nimmt die Firmware) mit der IOMMU und der zweiten Karte; `vm` zeigt
    `rom <N>K` für die `e1000e`, und im Gast zeigt `echo 1 > $P/rom;
    busybox hexdump -C -n 4 $P/rom` `55 aa`; nach `vm stop` ist die
    Karte frei, und `iommu` zeigt keinen Fehler;
  - der schlichte Neustart am Ende protokolliert wieder `kernel: display
    claimed by its framebuffer` und `kernel: framebuffer …`.

  `desktop-test` lief einmal nach einer Freigabe im selben Start,
  während der Gast `00:01.0` noch hielt: Der Web-Desktop meldete sich an
  und schickte ganze Bilder und geänderte Kacheln aus den Frames im RAM.

## Bekannte Grenzen von M63

Zwei Geräte je Gast (die Karte und ihre Audiofunktion füllen sie),
Gäste bis 1024 MiB, der Schatten des ROMs einmal beim Anhängen genommen
(ein ROM, das die Firmware ohne Adresse ließ, wird nicht gelesen, und
ein Gast, der das ROM verschiebt, liest weiter die feste Adresse), kein
Interrupt-Remapping, kein Hot-Plug. Die Sicht des Gasts auf ein
übergebenes Gerät hat keine PCIe-Capability (seit M62 verborgen) und
keinen erweiterten Konfigurationsraum. Ein ohne Interrupts übergebenes
Gerät zeigt dem Gast weiter Pin A und die MSI-Capability des Modells,
die nie auslösen. Der Bildschirm bleibt nach der Freigabe bis zum
nächsten Start im RAM, und die Freigabe kann bei sehr großen Modi
mangels zusammenhängender Frames scheitern. Die Audiofunktion der Karte
bietet keinen Function-Level-Reset und bleibt ihrem Treiber überlassen,
wie das HD-Audio des PCH; ein Secondary-Bus-Reset über den Root-Port ist
nicht gebaut.

## Was als Nächstes kommt

M64, erste Anwendungen: ein Modellserver im Gast, den ein
TamXOs-Programm über den Connector fragt, und Video, das die Karte
dekodiert, mit den Bildern in einem TamXOs-Fenster.

## Auf dem Lenovo

07.11.2026, 0.50.0 auf dem Lenovo aus dem Branch gebaut. `vm start gpu
1024 pci 01:00.0 pci 01:00.1` gibt den Bildschirm frei (die
Protokollzeile, die Karte `free` und dann `guest 0`), übergibt die
Karte und ihre Audiofunktion mit übersetzender Einheit 1 und ohne
Fault, schattet ein ROM von 512 KiB (der Gast liest über sysfs ein
Abbild von 126 KiB mit der Signatur `55 aa`) und bootet in 5 Sekunden
bis zur Eingabeaufforderung; NVIDIAs Modul lädt und nennt die GTX 1650
(DMA 47 Bit, MSI, Busadresse `0000:00:05.0`), und `vm ask <id> run
nvidia-smi` antwortet `NVIDIA GeForce GTX 1650, 4096 MiB, 47 C,
550.163.01`, in zwei Starts in Folge; nach `vm stop` sind beide
Funktionen wieder frei. Der erste Lauf scheiterte in `RmInitAdapter`
am DMA-Selbsttest des GSP (`sysmemData == vidmemData`): jedes
EPT-Blatt für Gast-RAM war Write-Back mit „Ignore PAT“, also blieb eine
Seite, die der Gast uncached abbildete, gecacht, und die GPU las
anderes; seitdem (f523395) ehren die Blätter die PAT des Gasts, und die
PAT des Gasts geht in die VMCS, was das HD-Audio des PCH nie brauchte,
weil sein DMA snoopt. `objClInitPcieChipset: Unable to get PCI port
handles` bleibt eine Warnung des Treibers ohne PCIe-Capability im
Gast. Der Monitor zeigt nichts, solange der Gast läuft (die DRM-Konsole
oben).

Die Korrektur mit Namen: Jedes Blatt, das `ept_build` und `ept_map` für
Gast-RAM schreiben, ist `EPT_LEAF` 0x37 (Lesen, Schreiben, Ausführen,
Write-Back, ohne Ignore-PAT; `EPT_IGNORE_PAT` wird nicht mehr benutzt).
Die PAT des Gasts geht über `VMX_ENTRY_LOAD_PAT` und `VMCS_GUEST_PAT` in
die VMCS und wird mit `VMX_EXIT_SAVE_PAT` gesichert; die PAT des Hosts,
einmal in `VmxSetup.pat` gelesen, kommt über `VMX_EXIT_LOAD_PAT` und
`VMCS_HOST_PAT` zurück. Ein WRMSR der PAT setzt `Guest.pat_dirty`, das
`vmx_sync` vor dem nächsten Eintritt anwendet, und `vmmsr_pat_ok`
verwirft einen Wert mit einem reservierten Speichertyp, da ein Eintritt
damit scheitern würde.

## Hinweise aus späteren Runden

- Seit 0.61.0 (ACPI-Tabellen für den Gast, ADR 0098, und das `/init`
  des Images, das Modulparameter selbst übergibt) erreicht die Konsole
  des gpu-Gasts den Monitor am HDMI-Anschluss der Karte. Der Gast liest
  jeden Anschluss als getrennt, darum schaltet die Befehlszeile des
  gpu-Satzes den Anschluss mit `video=HDMI-A-1:1920x1080@60e` ein; der
  Gast kennt nur `DVI-D-1` und `HDMI-A-1`, also bleibt ein zweiter
  Monitor an DisplayPort dunkel.
