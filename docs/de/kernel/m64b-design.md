# M64b – Video von der Karte

ADR 0092 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.52.0, die zweite Hälfte von M64 „Erste Anwendungen“ und der letzte
Meilenstein von Roadmap 5: Der Gast dekodiert ein Video mit der
Videoeinheit der Karte, die Bilder kommen über den gemeinsamen Speicher
des Gasts aus M61 (`docs/kernel/m61-design.md`) in ein TamXOs-Fenster,
und damit laufen die Kursvideos in TamXOs. Ein Stream aus M64a
(`docs/kernel/m64a-design.md`) trägt Rahmen bis 64 KiB, ein Bild von
1280x720 hat 3686400 Bytes, also gehen die Bilder durch einen Ring im
Share, und der Stream trägt daneben nur kurze Textrahmen. Diese Runde
bringt darum die Größe des Shares als Wort von `vm start`, eine Anfrage
`video` des Dienstes, die den Ring aus ffmpeg oder einer Testquelle
füllt, ffmpeg auf dem gpu-Platten-Image und das Programm
`programs/video/`. TamXOs kennt weder H.264 noch CUDA: Der Dienst
dekodiert, der Ring trägt Pixel, das Programm taktet sie, und der Kernel
liest den Ring nie.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/virt/vmshm.tmxl` | `vmshm_mib_ok`: eine Zweierpotenz von 1 bis `VM_SHM_MAX` (64 MiB) |
| `kernel/virt/vm.tmxl` | die angehängten `VmStartDevs`-Felder `shm_mib` (0 für `VM_SHM_MIB` 4) und `shm_bad`; `vm_linux_extra(mib, shm_mib)`; `vm_start_linux` prüft die Größe und legt den Share mit ihr an |
| `kernel/virt/shellvm.tmxl` | `vm start <name> [<MiB>] [pci <bdf>]... [shm <MiB>]` (`shell_vm_start_devs`), `SHELL_VM_SHM_SIZES`, die Usage-Zeile |
| `kernel/main.tmxl`, `kernel/shell.tmxl`, `kernel/desktop.tmxl` | Version 0.52.0 |
| `docker/guest/tamxd.c` | die Anfrage `video <w> <h> <source>` (`do_video`, die Funktionen `video_*` und `ring_*`), `resource2_wc`, der Testmodus `TAMXD_SHM=<Datei>` |
| `docker/guest/Dockerfile`, `docker/guest/make-guest.sh` | `ffmpeg` und `libnvcuvid1` im Image; `libnvcuvid.so.1` in der gpu-initramfs, `/ffmpeg/` auf dem gpu-Platten-Image |
| `programs/video/main.tmxl` | das Programm: Argumente, der Stream und sein Lese-Thread, das Fenster, der Takt |
| `programs/video/ring.tmxl` | das Lesen und Prüfen des Kopfs, reine Prozeduren ohne Statics: `vr_read`, `vr_why`, `vr_slot`, `vr_head`, `vr_set_tail`, `vr_due`, `vr_newest` |
| `kernel/tests/shell_test.tmxl`, `vmshm_test.tmxl`, `vmpci_test.tmxl`, `proc_test.tmxl`, `apps_test.tmxl` | die Host-Tests des Worts `shm`, des Shares von 64 MiB und des Rings |
| `scripts/guest-test.ps1` | Abschnitt 2 lädt `programs/video/` hoch, Abschnitt 6d spielt 60 Testbilder |

## Die Größe des Shares

`vm start <name> [<MiB>] [pci <bdf>]... [shm <MiB>]` nimmt ein Wort
`shm` irgendwo zwischen den `pci`-Wörtern, auch direkt nach dem Namen.
Die Größe ist 1, 2, 4, 8, 16, 32 oder 64 MiB (`vmshm_mib_ok`), 4, wenn
das Wort fehlt. BAR2 des Share-Geräts dekodiert eine Zweierpotenz ab
den Seiten des Shares aufwärts (`kernel/virt/vmpci.tmxl`); mit einer
Zweierpotenz sind BAR und Share gleich groß, also erreicht der Gast nie
eine gastphysische Adresse im BAR, hinter der keine Seite liegt. Eine
fehlende Zahl, eine Zahl außer den sieben oder ein zweites `shm`
antwortet `vm: shm 1, 2, 4, 8, 16, 32 or 64 MiB` (`SHELL_VM_SHM_SIZES`,
`shm_bad` vom Parsen gesetzt) und startet nichts; jedes andere
überzählige Wort bekommt die Usage-Zeile. `vm_start_linux` prüft die
Größe noch einmal und antwortet `VM_START_MEM` für eine, die es nicht
nimmt, was die Shell nie schickt.

`vm_linux_extra(mib, shm_mib)` zählt `shm_mib * 256` Seiten für den
Share und `shm_mib / 2 + 2` für die Tabellen, die ihn abbilden, sodass
`proc_mem_avail` den ganzen Gast sieht, bevor etwas genommen wird. `vm`
zeigt die Größe wie bisher (`shm 32M id <id>`). Der Share bleibt bei
`VM_SHM_BASE` `0xE0000000`; 64 MiB enden bei `0xE4000000`, weit unter
den virtio-Seiten.

## Der Ring

Die erste Seite des Shares ist der Kopf, die Bilder folgen in Plätzen.
Alle Zahlen sind Little-Endian. Der Gast schreibt alles außer `tail`,
TamXOs schreibt nur `tail`; jede Seite behandelt die Wörter der anderen
als nicht vertrauenswürdig, liest jedes einmal je Verwendung und prüft
jede Größe gegen die echte Größe des Shares.

| Versatz | Größe | Feld | Schreibt |
| --- | --- | --- | --- |
| 0 | 4 | `magic`: die Bytes `J` `X` `V` `R`, 0x52565854 | Gast |
| 4 | 4 | `version`: 1 | Gast |
| 8 | 4 | `width` in Pixeln | Gast |
| 12 | 4 | `height` in Pixeln | Gast |
| 16 | 4 | `stride`: Bytes je Zeile, `width * 4` | Gast |
| 20 | 4 | `format`: 1, BGRA, B an der niedrigsten Adresse (die Bytes eines TamXOs-Pixels `0x00RRGGBB`) | Gast |
| 24 | 4 | `fps_num` | Gast |
| 28 | 4 | `fps_den`; Bild k ist fällig bei `t0 + k * 1000 * fps_den / fps_num` ms | Gast |
| 32 | 4 | `slots`: `min(64, (size - 4096) / slot_bytes)`, mindestens 2 | Gast |
| 36 | 4 | `slot_bytes`: `stride * height`, auf 4096 aufgerundet | Gast |
| 40 | 8 | `slot0`: Versatz von Platz 0, 4096 | Gast |
| 48 | 8 | `head`: erzeugte Bilder; gespeichert nach den Bytes des Bilds, hinter einem `sfence` | Gast |
| 56 | 8 | `tail`: verbrauchte Bilder; gespeichert, nachdem das Bild herauskopiert ist | TamXOs |
| 64 | 8 | `total`: Bilder der Quelle, wenn bekannt, sonst 0; am Ende `head` | Gast |
| 72 | 4 | `state`: 0 nicht begonnen, 1 läuft, 2 beendet, 3 Fehler | Gast |
| 76 | 4 | reserviert, 0 | – |
| 80 | 128 | `message`: UTF-8, mit NUL aufgefüllt: `test`, `software h264 128x96`, `cuda h264 1920x1080`, der Fehlertext oder `stopped` | Gast |
| 208 | bis 4096 | reserviert | – |

Bild k liegt in Platz `k % slots` bei `slot0 + (k % slots) *
slot_bytes`, `height` Zeilen von je `stride` Bytes. Der Erzeuger wartet,
solange `head - tail == slots`. Ein Ring mit weniger als zwei Plätzen
ist ein Fehler: `share too small, N MiB needed`.

| Share | Plätze bei 1280x720 (je 3686400 Bytes) |
| --- | --- |
| 4 MiB | keiner (`share too small, 8 MiB needed`) |
| 8 MiB | 2 |
| 16 MiB | 4 |
| 32 MiB | 9 |
| 64 MiB | 18 |

## Der Dienst

### Die Anfrage

`video <w> <h> <source>` ist eine Stream-Anfrage (M64a): `<w>` und `<h>`
je 16 bis 4096, die Größe, auf die der Dienst skaliert, `<source>` der
Rest der Zeile. Der Dienst bildet den Share über `resource2_wc` im sysfs
ab, wenn Linux es anbietet (das BAR ist prefetchable), sonst über
`resource2`; `sum` und `fill` aus M61 nutzen dieselbe Abbildung. Er
schreibt den Kopf als Zustand 0, dann die Felder, dann Zustand 1 (`tail`
geht auf 0 zurück, solange der Zustand 0 ist), und kopiert jedes Bild
mit schlichtem `memcpy` in seinen Platz; `head` wird nach einem `sfence`
mit einem Release-Store gespeichert, da die Abbildung write-combining
ist, und `tail` mit einem Acquire-Load gelesen. Solange der Ring voll
ist, fragt er `tail` jede Millisekunde ab.

### Die Textrahmen

| Rahmen | Wann |
| --- | --- |
| `video <w>x<h> <fps_num>/<fps_den> <total> <slots> <how>` | zuerst, nach dem Kopf; `<how>` ist `test`, `software` oder `cuda` |
| `at <head>` | immer wenn 5 s seit dem letzten Textrahmen vergangen sind: nach jedem Bild und bei jeder Abfrage eines vollen Rings |
| `end <frames>` | am Ende, nach `state` 2 und `total` = `head`; dann der Endrahmen |
| `error: <text>` | stattdessen, nach `state` 3 mit dem Text in `message`; dann der Endrahmen |

Die `at`-Rahmen halten den Stream innerhalb der Leerlaufgrenze des
Kernels von 30 s (`VM_STREAM_IDLE_MS`), während der Leser pausiert oder
langsam ist. Sie gehen nicht hinaus, solange der Dienst auf die ersten
Bytes von ffmpeg wartet.

Schließt TamXOs den Stream (`peer_gone` oder ein gescheitertes Senden),
beendet der Dienst ffmpeg und setzt `state` 3 mit `stopped`; die nächste
Anfrage wird wie gewohnt beantwortet.

### Die Fehler

`usage: video <w> <h> <source>, 16 to 4096 pixels each`, `usage: video
<w> <h> test:<n>[:<fps>]`, `no shared memory`, `share too small`, `share
too small, N MiB needed`, `no ffmpeg`, `no ffprobe`, `cannot start
ffmpeg`, die letzte Zeile, die ffprobe oder ffmpeg schrieb (oder `ffmpeg
failed`), `tail beyond head` (TamXOs schrieb ein `tail` über `head`) und
`no frames`.

### Die Quellen

- **`test:<n>[:<fps>]`**: n künstliche Bilder (bis 100000000) mit fps
  (1 bis 1000, sonst 30), so schnell geschrieben, wie der Ring sie
  nimmt; `total` ist n. Jedes Bild ist ein Verlauf mit einem weißen
  Balken, der je Bild 4 Pixel weiterrückt, und der Bildnummer als
  8x8-Blöcke entlang der Oberkante, Bit 0 links, sodass ein Bild
  festgelegt ist. ffmpeg ist nicht beteiligt, also spielt das
  `linux`-Image sie ab.
- **Alles andere** ist die Eingabe von ffmpeg: ein Pfad im Gast
  (`/mnt/disk/…`) oder eine `http://`-URL, die ffmpeg selbst liest.
  `ffprobe -v error -select_streams v:0 -show_entries
  stream=r_frame_rate,nb_frames,codec_name,width,height -of
  default=noprint_wrappers=1` liefert die Bildrate (eine fehlende oder
  Null-Rate wird 30/1; `30000/1001` bleibt ein Bruch), die Bilder (`N/A`
  ergibt `total` 0) und die Beschreibung für `message`. Dann `ffmpeg
  -nostdin -loglevel error [-hwaccel cuda] -i <source> -an -sn -fps_mode
  cfr -vf scale=<w>:<h> -pix_fmt bgra -f rawvideo pipe:1`, mit
  `-hwaccel cuda`, wenn `/dev/nvidiactl` existiert; der Dienst liest je
  Bild `stride * height` Bytes aus der Pipe in den nächsten Platz. Ein
  Kommentar in `tamxd.c` nennt die Kette, die auch auf der Karte
  skaliert (`-hwaccel_output_format cuda -vf scale_cuda=…,hwdownload`),
  falls der eine Prozessor des Gasts die Grenze ist. ffmpeg und ffprobe
  werden in `/mnt/disk/ffmpeg/bin/` mit
  `LD_LIBRARY_PATH=/mnt/disk/lib:/mnt/disk/ffmpeg/lib` gesucht, dann im
  `PATH`.

### Der Testmodus

`TAMXD_SHM=<Datei>` lässt den Dienst diese gewöhnliche Datei statt des
BARs abbilden, ihre Größe die des Shares; mit `tamxd -t <port>` aus M64a
lässt sich der Ring in einem Container ohne Gast prüfen.

## Das Programm

`start /programs/video/main.tmxl <source> [<guest> [<w>x<h>]]`, sonst
der Gast `gpu` und die Größe 1280x720, von 16x16 bis 1280x720. Es
startet von der Platte wie der Chat.

### Der Ablauf

1. `guest_find(name)`; keiner ist `video: no guest <name>`, Exit 1.
2. `guest_shm(id)` und zweimal `SYS_SHARE_MAP` dieses Shares,
   beschreibbar: als `@u64` für den Kopf, `head` (`atomic.load`) und
   `tail` (`atomic.store`), und als `@u8` als Quelle der Kopie;
   abgelehnt ist `video: no shared memory`, Exit 2. Die Größe, die die
   Abbildung antwortet, ist die echte Größe des Shares.
3. Das Fenster `Video` von `w` × (`h` + `VIDEO_BAR` 20): seine Pixel
   sind ein eigener Share des Programms (`SYS_SHARE_MAKE` mit
   `SHARE_WRITE`), als `@u32` für das Fenster und noch einmal als `@u8`
   für die Kopie abgebildet. `mem.copy` nimmt nur `@u8`, ein Programm im
   eingeschränkten Modus hat kein `trust`, und `share_allowed` lässt
   selbst den Ersteller einen Share nur dann ein zweites Mal
   beschreibbar abbilden, wenn er `SHARE_WRITE` ist. So belegt das
   Programm 4 seiner 8 Share-Plätze. Ohne Desktop-Sitzung wird das
   Fenster abgelehnt, und das Programm spielt blind: `video: no window,
   playing blind`.
4. `guest_open` mit `video <w> <h> <source>`; abgelehnt ist `video: open
   refused: <code>`, Exit 4. Ein Lese-Thread (`vid_reader`, in `worker`)
   liest die Textrahmen und reicht sie unter `rx_lock` herüber: Der
   erste Rahmen `video …` startet die Wiedergabe, `end` oder das Ende des
   Streams beendet sie, `error: …` beendet sie mit dem Fehler,
   `at`-Rahmen werden übergangen.
5. Beim ersten Textrahmen protokolliert das Programm ihn als `video:
   <Rahmen>` und liest den Kopf einmal (`vr_read`): jedes Wort einmal,
   abgelehnt in dieser Reihenfolge: ein Share unter 4096 Bytes, die
   Magic, die Version, das Format, Breite oder Höhe nicht die erbetene
   Größe (oder 0, oder über 4096), der Stride, eine Bildrate von 0 oder
   über 1000000, weniger als 2 Plätze, `slot_bytes` unter `stride *
   height`, `slot0` unter 4096 oder jenseits des Shares, `slots *
   slot_bytes` jenseits des Shares abzüglich `slot0`. Eine Ablehnung
   protokolliert `video: bad ring: <Grund>` und endet mit Exit 3.

### Der Takt

`t0` ist die Zeit des ersten gezeigten Bilds. Jede Runde liest `head`
einmal; ein `head` unter `tail` oder mehr als `slots` voraus ist `video:
bad ring: head N against tail M`, Exit 3. Ist Bild `tail` fällig, nimmt
das Programm das jüngste fällige Bild `k` unter `head` (`vr_newest`),
zählt die übersprungenen Bilder als verworfen, kopiert Bild `k` mit
einem `mem.copy` von `stride * h` Bytes unter die Statuszeile (der
Stride des Bilds ist der des Fensters), gibt das Fenster aus und
speichert `tail` = `k + 1`. Sonst schläft es, bis das nächste Bild
fällig ist, höchstens 5 ms (`VIDEO_WAIT_MAX`); `sys_sleep` arbeitet in
Schritten von 10 ms. Leertaste pausiert: Die Statuszeile sagt `paused`,
und das Fortsetzen verschiebt `t0` um die Pausenzeit. Blind ist der
Takt derselbe, ohne die Kopie in ein Fenster.

Hat der Leser das Ende gesehen und `tail` `head` erreicht, bleibt das
letzte Bild ein weiteres Intervall stehen, die Statuszeile sagt `ended`,
und das Programm protokolliert die Schlusszeile und endet mit 0; das
Fenster schließt mit ihm.

### Fenster, Statuszeile und Tasten

Die Statuszeile oben lautet `<guest> <w>x<h> <fps> fps · <how> · frame
<k>/<total> · <mm:ss> · dropped <n>`, die Bildrate mit zwei
Nachkommastellen, wenn sie ein Bruch ist (`29.97`), gefolgt von `·
paused`, `· ended` oder `· <Fehler>`. Das Bild füllt den Rest; die
Fenstergröße lässt sich nicht ändern.

| Taste | Tut |
| --- | --- |
| Leertaste | pausiert und setzt fort |
| F10, Esc, `q`, Schließen des Fensters | beenden |

Beenden schließt den Stream (`guest_close`), sodass der Dienst ffmpeg
beendet, und protokolliert die Schlusszeile; der Exit-Code ist 0.

### Das Protokoll und die Exit-Codes

- `video: <erster Textrahmen>`, etwa `video: video 320x180 30/1 60 17
  test`.
- `video: <w>x<h> <fps_num>/<fps_den> fps <how>, <shown> shown,
  <dropped> dropped of <head> in <ms> ms`, die Zeit vom ersten gezeigten
  Bild bis zum Ende des Intervalls des letzten (0, wenn nichts gezeigt
  wurde).
- Fehler: `video: no guest <name>`, `video: no shared memory`, `video:
  bad ring: <why>`, `video: open refused: <code>`, `video: error: …`,
  `video: the stream ended before its first frame`, `video: no thread`,
  `video: usage: <source> [<guest> [<w>x<h>]]`, `video: the size is
  <w>x<h>`, `video: sizes from 16x16 to 1280x720`, `video: source too
  long`.

| Code | Bedeutung |
| --- | --- |
| 0 | das Ende oder eine Taste zum Beenden |
| 1 | kein Gast |
| 2 | kein gemeinsamer Speicher |
| 3 | ein fehlerhafter Ring |
| 4 | der Stream abgelehnt oder durch einen Fehler beendet |
| 5 | falsche Argumente |

## Das Gast-Image

- **Dockerfile**: eine Schicht nach denen von Ollama installiert
  `ffmpeg` 7:7.1.5-0+deb13u1 und `libnvcuvid1` 550.163.01-2 aus Debian.
- **Die initramfs** (gpu-Satz): `libnvcuvid.so.1` neben `libcuda.so.1`
  und dem PTX-Compiler, in derselben Schleife mit derselben
  Versionsprüfung, da der cuda-Weg von ffmpeg sie öffnet und sie zum
  Kernelmodul passen muss. Die initramfs hat 34685608 Bytes.
- **Das Platten-Image** (`/out/gpu/disk`, für `/vm/gpu/disk`):
  `/ffmpeg/bin/` mit `ffmpeg` und `ffprobe` und `/ffmpeg/lib/` mit 205
  Bibliotheken (213 MB), die `ldd` über die im `/lib` der Platte, die
  C-Bibliothek, den Lader, `libcuda*`, `libnvidia-*` und `libnvcuvid*`
  hinaus nennt. Die Bibliotheken von ffmpeg sind mit ihren
  Abhängigkeiten etwa 450 MB groß, zu groß für eine initramfs. Das Image
  ist scheinbar 2596274176 Bytes groß, 2086907904 davon belegt; seine
  Ausgabezeile nennt `ffmpeg 7.1.5-0+deb13u1`.
- `/init` ist unverändert: Der Dienst startet ffmpeg, wenn eine Anfrage
  kommt. Das Programm des Dienstes ist in beiden Sätzen dasselbe
  statische `tamxd`, und der `linux`-Satz ist unverändert.

## Tests

- `kernel/tests/shell_test.tmxl`: `vm start linux shm 3`, `shm 0`, `256
  shm 65`, `shm 128`, `shm` allein, `shm x` und `shm 4 shm 4` antworten
  mit der Zeile der Größen; `shm 32`, `512 shm 64` und `pci 00:05.0 shm
  8` bestehen das Parsen und scheitern auf dem Host wie `vm start
  linux`; `shm 16 x` bekommt die Usage-Zeile; die Usage-Zeile mit `[shm
  <MiB>]` und die Versions-Strings von 0.52.0.
- `kernel/virt/tests/vmshm_test.tmxl` 8 (`vmshm_mib_ok`) und 9 (ein Share
  von 64 MiB: 16384 Seiten, 33 Tabellenrahmen, alle zurückgegeben).
- `kernel/virt/tests/vmpci_test.tmxl` 13c: BAR2 liest die Größenmaske
  `0xFC000008` für 16384 Seiten.
- `kernel/tests/proc_test.tmxl` 451: `vm_linux_extra(256, 64)`.
- `kernel/tests/apps_test.tmxl` 8: ein Ring in einem statischen Puffer;
  ein guter Kopf, die Plätze der Bilder 0 bis 3, `head` und `tail`, die
  Fälligkeiten, das jüngste fällige Bild und jede Ablehnung von
  `vr_read`.
- `tamxlc check --restricted programs/video/main.tmxl`: 206 Prozeduren,
  kein `trust`.
- Der Dienst im Helfer-Container (`TAMXD_SHM` mit einer Datei von
  4 MiB, `tamxd -t` und ein kleiner Client): `video 64 48 test:5`
  antwortet `video 64x48 30/1 5 64 test` und `end 5` mit dem Kopf wie
  oben; `test:200` hält `head` bei 64, solange der Client pausiert;
  `test:200:10`, mit 10 Bildern je Sekunde gelesen, schickt `at 110`
  nach 5006 ms und `at 159` nach 10015 ms; ein während `test:100000`
  beendeter Client hinterlässt Zustand 3 `stopped`; `video 1920 1080
  test:5` auf 4 MiB antwortet `error: share too small, 16 MiB needed`;
  ffmpeg in Software auf einem Clip von 128x96 mit 25 fps, aus einer
  Datei und über `http://`, antwortet `video 64x48 25/1 50 64 software`
  und `end 50`; ein Clip mit 30000/1001 behält seinen Bruch; `sum` und
  `fill` antworten weiter.
- `scripts/guest-test.ps1` (`tamxos-next`): Abschnitt 2 lädt
  `programs/video/main.tmxl` und `ring.tmxl` hoch; Abschnitt 6d führt
  `start /programs/video/main.tmxl test:60 linux 320x180` blind aus und
  erwartet `video: video 320x180 30/1 60 \d+ test`, die Schlusszeile mit
  gezeigten und verworfenen Bildern, die zusammen 60 ergeben, in 1900
  bis 2600 ms, und `done 0` in `ps`.

## Bekannte Grenzen von M64b

- Das Fenster des Programms ist höchstens 1280x720 groß (der Dienst
  nimmt bis 4096x4096); 1280x720 braucht `shm 8` oder mehr, `shm 16` für
  vier Plätze.
- Ein Video zur Zeit je Gast, da der Dienst eine Verbindung zur Zeit
  bedient; kein Spulen, kein Ton.
- Kein Lebenszeichen, während ffmpeg startet: Eine Quelle, die länger
  als 30 s bis zu ihrem ersten Bild braucht, beendet den Stream.
- Der cuda-Weg und `resource2_wc` wurden ohne die Karte nicht probiert.
- Solange der Gast die Karte hält, gehört der Monitor dem Gast (M63),
  also sieht man das Fenster über den Web-Desktop oder den nativen
  Viewer.

## Auf dem Lenovo

08.11.2026, der Branch auf dem Lenovo gebaut (0.52.0) und das neue
gpu-Set hochgeladen (die 2,6 GB der Platte in 999 s). `vm start gpu 4096
pci 01:00.0 pci 01:00.1 shm 32` startet in 1 s, `vm` zeigt `shm 32M`;
Ollama startet wie zuvor von der Platte. Das erste Kursvideo (H.264
1920x1080 mit 30 fps, 592 s; über HTTP aus einem Container auf dem
Home-Server mit busybox httpd, die Datei mit `-movflags +faststart`
umgepackt) spielt blind über SSH durch `start
/programs/video/main.tmxl http://<server>:8090/kurs-01-fast.mp4 gpu
1280x720`: Der Dienst antwortet `video 1280x720 30/1 17797 9 cuda`,
ffmpeg dekodiert also auf der Karte, der Kern des Gasts zeigt 22 % und
das Programm schläft zwischen den Bildern; der Stream blieb dank der
Keep-alive-Rahmen über die Leerlaufgrenze von 30 s hinaus offen. Ein
Clip von 60 s bis zum Ende protokolliert `video: 1280x720 30/1 fps cuda,
1801 shown, 0 dropped of 1801 in 60180 ms`, bei 960x540 (16 Plätze)
`video: 960x540 30/1 fps cuda, 1801 shown, 0 dropped of 1801 in 60040
ms` mit dem Gast bei 16 %. Nach `vm stop` sind beide Funktionen frei
und der Speicher wie vorher. Unterwegs gefunden: Der Dienst bedient
eine Verbindung zur Zeit, also antwortet `vm ask` während eines Videos
mit `vm: timeout`; ein per ssh gestarteter `python3 -m http.server`
starb mit seiner Sitzung, daher liefert ein Container die Datei; das
Fenster selbst wurde nicht betrachtet, da der Test blind läuft, was der
Nutzer über den Web-Desktop tut.
