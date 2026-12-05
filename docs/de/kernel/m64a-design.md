# M64a – Sprachmodelle im Gast

ADR 0091 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.51.0, die erste Hälfte von M64 „Erste Anwendungen“ aus Roadmap 5: Ein
TamXOs-Programm schickt einen Prompt über den Connector aus M61
(`docs/kernel/m61-design.md`) an den Modellserver Ollama in einem
Linux-Gast und zeigt die Antwort, während sie kommt. Die zweite Hälfte,
von der Karte dekodiertes Video in einem TamXOs-Fenster, ist M64b
(0.52.0). Der Connector beantwortete eine gerahmte Anfrage mit einer
gerahmten Antwort binnen zwei Sekunden; ein Modell lädt viele Sekunden
lang und schreibt seine Antwort dann Token für Token. Diese Runde gibt
dem Connector darum Streams, dem Dienst einen Befehl, der HTTP als
Stream weiterreicht, ein Platten-Image mit Ollama und einem Modell,
Gäste bis 16 GiB und zwei Programme. TamXOs selbst kennt weder HTTP
noch JSON noch CUDA: Der Kernel bewegt Rahmen, der Dienst reicht weiter,
das Programm parst.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/virt/vm.tmxl` | `VmStream`, `vm_streams` (`VM_STREAMS` 8), `VM_STREAM_FIRST_MS`, `VM_STREAM_IDLE_MS`, `VM_ASK_NO_STREAM` 7, `VM_STREAM_WAIT`, `VM_STREAM_SHELL`; `vm_stream_open`, `vm_stream_step`, `vm_stream_sent`, `vm_stream_read`, `vm_stream_fail`, `vm_stream_close`, `vm_stream_close_pid`, `vm_stream_owned`, `vm_stream_at`, `vm_guest_find`; `VM_LINUX_MIB_MAX` 16384; der Name des Gasts, in `vm_start_linux` vermerkt |
| `kernel/virt/guest.tmxl` | `VM_RAM_LOW_TOP` `0xC0000000`, `VM_RAM_HIGH_BASE` `0x100000000`; die angehängten `Guest`-Felder `name` und `name_len` |
| `kernel/virt/ept.tmxl` | `EPT_MAX_BYTES` 16 GiB, `ept_ram_gpa`, `ept_build_split`; `ept_build` bildet den RAM unter 3 GiB und ab 4 GiB ab |
| `kernel/virt/vmboot.tmxl` | `vmboot_low`; `vmboot_layout` hält die initrd im unteren RAM, `vmboot_e820` schreibt einen fünften Eintrag für RAM über 4 GiB |
| `kernel/proc.tmxl` | die Dienste 54 bis 57 (`PROC_SYS_GUEST_OPEN`, `_READ`, `_CLOSE`, `_FIND`), die Records `ProcGuestOpenReq`, `ProcGuestReadReq`, `ProcGuestFindReq`, `proc_guest_wait` (seit M85d `vmsys_wait` in `kernel/virt/vmsys.tmxl`), `proc_sys_guest_open` (seit M85d `virt_sys_guest_open`), `proc_sys_guest_read` (seit M85d `virt_sys_guest_read`), `proc_sys_guest_find` (seit M85d `virt_sys_guest_find`); `proc_end` schließt die Streams eines Programms |
| `lib/sys.tmxl` | `SYS_GUEST_OPEN` 54, `SYS_GUEST_READ` 55, `SYS_GUEST_CLOSE` 56, `SYS_GUEST_FIND` 57 |
| `lib/guest.tmxl` | `GUEST_E_NO_STREAM` 7, `GuestOpenReq`, `GuestReadReq`, `GuestFindReq`, `guest_open`, `guest_open_str`, `guest_read`, `guest_close`, `guest_find`, `guest_http` |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl` | `vm stream <id> <request>` (`SHELL_JOB_STREAM` 6, `Shell.vm_stream`, `shell_vm_stream`, `shell_vm_stream_step`, `shell_vm_stream_text`), `vm: no free stream`, `SHELL_VM_DISK_MAX` 65536, die Usage- und Hilfezeilen |
| `docker/guest/tamxd.c` | die Befehle `stream <n> <ms>` und `http <METHOD> <port> <path>`, der Testmodus `tamxd -t <port>` |
| `docker/guest/Dockerfile`, `docker/guest/make-guest.sh` | `libcuda1` und `libnvidia-ptxjitcompiler1` in der gpu-initramfs; Ollama und `qwen2.5:0.5b`, im Image geholt, das Platten-Image `/out/gpu/disk` mit `/ollama/start.sh`; `/init` des gpu-Satzes hängt es ein und startet Ollama |
| `programs/stream.tmxl` | liest für `guest-test` einen Stream des Testbefehls des Dienstes |
| `programs/llm.tmxl` | ein Prompt an das Modell, die Antwort ins Protokoll |
| `programs/chat/main.tmxl`, `programs/chat/json.tmxl` | das Chat-Fenster und die JSON-Helfer, die sich beide Programme teilen |
| `kernel/tests/shell_test.tmxl`, `ept_test.tmxl`, `vmboot_test.tmxl`, `apps_test.tmxl` | die Host-Tests der Streams, der größeren Gäste und des JSON |
| `scripts/guest-test.ps1` | die Abschnitte 3 (ein Stream zu einem fehlenden Gast), 5b, 6b und 6c |

## Streams

### Die Maschine

Ein Stream ist eine vsock-Verbindung zum Dienst `tamxd` auf Port 5000,
die offen bleibt: Die Anfrage geht als ein Rahmen hinaus, wie bei `vm
ask`, und der Dienst antwortet mit Rahmen, sobald er sie hat. Ein Rahmen
ist weiterhin eine Länge von 4 Bytes in Little-Endian und ihre Bytes;
ein Rahmen der Länge 0 beendet den Stream, und der Dienst schließt dann
die Verbindung. Da das Ende ein Rahmen der Länge 0 ist, ist ein Rahmen
der Länge 0 nie Daten, und der Dienst schickt nie eine leere Zeile als
Rahmen.

`kernel/virt/vm.tmxl` hält `VM_STREAMS` 8 Streams in `vm_streams`, für alle
Programme und Shells zusammen. Ein `VmStream` hält, ob er vergeben ist,
seinen Besitzer (die Prozess-Id des Programms oder `VM_STREAM_SHELL` 0
für eine Shell), einen `VmAsk` mit Platz, Gast, Verbindung, Phase,
Frist und der Länge des Rahmens, die gerahmte Anfrage (`msg`, 4096
Bytes, `msg_n`), die genommenen Rahmen, die Bytes des laufenden Rahmens
im Puffer des Lesers (`fgot`), ob dieser Rahmen für den Leser zu groß
ist (`big`), ob der letzte Schritt einen Rahmen beendete (`frame_end`)
und ob sich beim letzten Lesen etwas bewegte (`moved`). Die Maschine
verwendet die Anfragemaschine aus M61 weiter: `vm_ask_begin` verbindet,
`vm_ask_frame` rahmt die Anfrage, `vm_ask_step` verbindet und sendet,
`vm_ask_end` schließt.

- `vm_stream_open(owner, pid, uid, admin, req, n, out)` nimmt einen
  freien Stream, rahmt die Anfrage (bis `VM_ASK_MAX` 4092 Bytes, sonst
  `VM_ASK_TOO_BIG`) und beginnt die Verbindung zum Gast mit dieser
  Prozess-Id, den der Nutzer erreichen darf; der Index geht nach `out`.
  Kein freier Stream ist `VM_ASK_NO_STREAM`.
- `vm_stream_step(st, buf, max)` ist der Schritt der unteren Ebene: In
  den Phasen Verbinden und Senden schreitet er `vm_ask_step`; danach
  liest er die Länge eines Rahmens und bis zu `max` seiner Bytes nach
  `buf`, Teilrahmen eingeschlossen, und setzt `frame_end`, wenn ein
  Rahmen vollständig ist. Die Shell nutzt ihn, um Bytes auszugeben,
  sobald sie kommen.
- `vm_stream_sent(s)` schreitet, bis die Anfrage hinaus ist:
  `VM_STREAM_WAIT`, solange er verbindet oder sendet, `VM_ASK_OK`,
  sobald er auf Rahmen wartet, sonst der Code, mit dem er endete.
- `vm_stream_read(s, buf, cap, got)` gibt nur ganze Rahmen heraus: Der
  Aufrufer behält denselben Puffer, bis ein Rahmen vollständig ist, da
  der Rahmen dort über mehrere Aufrufe gesammelt wird. Er antwortet
  `VM_ASK_OK` mit der Länge in `got`, `VM_ASK_OK` mit `got` 0 am Ende,
  `VM_ASK_TOO_BIG` für einen Rahmen größer als `cap` (über eine Senke
  von 512 Bytes geleert, der Stream geht weiter), `VM_STREAM_WAIT`
  (0xFF, nie an ein Programm gegeben), solange kein Rahmen vollständig
  ist, oder den Code, mit dem der Stream endete.
- `vm_stream_fail(s, code)` beendet einen Stream mit einem Code, während
  er vergeben bleibt, sodass sein Leser erfährt, warum;
  `vm_stream_close(s)` schließt die Verbindung und gibt den Eintrag
  frei; `vm_stream_close_pid(pid)` schließt jeden Stream eines Programms
  und nie einen von `VM_STREAM_SHELL`.
- `vm_stream_owned(s, owner)` und `vm_stream_at(s)` prüfen und erreichen
  einen Eintrag; `vm_guest_find` steht unten bei den Diensten.

### Das Ende

- Ein Rahmen der Länge 0 beendet den Stream mit `VM_ASK_OK`.
- Schließt der Dienst die Verbindung zwischen zwei Rahmen, nach
  mindestens einem Rahmen, endet er ebenfalls mit `VM_ASK_OK`; so endet
  ein einfacher Befehl aus M61 (`uname`) als Stream aus einem Rahmen.
- Ein Schließen vor dem ersten Rahmen oder mitten in einem Rahmen ist
  `VM_ASK_NO_DAEMON`, ebenso ein Gast, der inzwischen endete
  (`vm_guest_alive`).
- Ein Rahmen über `VM_ASK_ANSWER_MAX` (64 KiB) beendet den Stream mit
  `VM_ASK_TOO_BIG`.

### Die Fristen

Verbindung und Senden haben 2 s (`VM_ASK_MS`) wie in M61. Ist die
Anfrage hinaus, ist die Frist `VM_STREAM_FIRST_MS` (120000 ms), da ein
Modellserver zuerst sein Modell laden mag; jeder Schritt, der sich
bewegt, setzt sie von da an auf `VM_STREAM_IDLE_MS` (30000 ms). Eine
abgelaufene Frist beendet den Stream mit `VM_ASK_TIMEOUT`.

### Wie ein Stream angetrieben wird

Ein Stream wird nur von seinem Leser geschritten: von der Dienstschleife
von `guest_read` auf dem ersten Kern oder von der Pumpe der Shell für
`vm stream`, wie `vm ask`; ein eigenes Pollen in der Hauptschleife gibt
es nicht. Was der Dienst inzwischen schickt, wartet im `in_buf` der
Verbindung (16 KiB), und der Kredit des vsock hält den Dienst zurück,
sobald er voll ist, sodass ein langsamer Leser den Dienst bremst, statt
Daten zu verlieren.

### proc_end

`proc_end` ruft im Zweig eines Programms `vm_stream_close_pid(p.pid)`
auf, neben dem Beenden seiner Threads, sodass ein beendetes oder
abgeschossenes Programm keinen Stream und keine Verbindung hinterlässt,
die den Dienst festhält. Den Stream einer Shell schließt
`shell_vm_ask_abort`, das ein Zurücksetzen der Shell und das Ende einer
SSH-Sitzung ausführen.

## Die Dienste 54 bis 57

Die Nummern sind `PROC_SYS_*` in `kernel/proc.tmxl` und `SYS_*` in
`lib/sys.tmxl`; die Compiler blieben unverändert. Jeder Zeiger geht
durch `proc_range_ok`, jeder Anfrage-Record wird zuerst nach `me.req`
kopiert (`proc_req_in`, `proc_req_done`), wie bei den anderen Diensten.
Die Codes sind die von `vm ask` und `lib/guest.tmxl`: 0 OK, 1 kein
Gast, 2 kein Dienst, 3 Zeitüberschreitung, 4 zu groß, 5 belegt, 6
falsches Argument, 7 kein Stream.

| Nummer | Dienst | Anfrage | Antwort |
| --- | --- | --- | --- |
| 54 | `guest_open` | `ProcGuestOpenReq { id, req, n, handle }` | der Code; das Handle in `handle` |
| 55 | `guest_read` | `ProcGuestReadReq { handle, out, cap, got }` | der Code; die Länge des Rahmens in `got` |
| 56 | `guest_close` | das Handle in `b` | `VM_ASK_OK` oder `VM_ASK_NO_STREAM` |
| 57 | `guest_find` | `ProcGuestFindReq { name, n }` | die Prozess-Id des Gasts, 0 für keinen |

- **54** (`proc_sys_guest_open`) lehnt eine Anfrage über 4092 Bytes ab,
  öffnet den Stream für die Pid des Programms und gibt ab, bis die
  Anfrage hinaus ist (`vm_stream_sent`), sodass es `no daemon` oder eine
  Zeitüberschreitung selbst meldet; bei Erfolg ist das Handle der Index
  des Streams plus eins.
- **55** (`proc_sys_guest_read`) gibt ab wie `guest_ask`, bis ein ganzer
  Rahmen oder das Ende da ist: `proc_guest_wait` macht den Thread für
  die ersten `PROC_ASK_SPINS` leeren Runden wieder bereit und lässt ihn
  danach je Runde einen Tick schlafen. Es schreibt den Rahmen direkt
  nach `r.out`, in jeder Runde mit `proc_range_ok` geprüft; ein Puffer,
  der ungültig wurde, beendet den Stream mit `VM_ASK_ARG` und antwortet
  `SYS_FAIL`.
- **56** schließt den Stream, auch vor seinem Ende, sodass der Dienst
  aufhört zu senden.
- **57** (`proc_sys_guest_find`, `vm_guest_find`) antwortet die
  Prozess-Id des neuesten laufenden Linux-Gasts, der aus `/vm/<name>/`
  gestartet wurde (Namen von 1 bis `VMBOOT_NAME_MAX` 32 Bytes) und den
  der Nutzer des Programms erreichen darf, als sein Besitzer oder als
  Admin. `vm_start_linux` vermerkt den Namen in den angehängten
  `Guest`-Feldern `name` und `name_len`.

Handles gehören der Pid des Programms, sodass seine Threads sie teilen;
ein Handle eines anderen Programms oder eines, das schon geschlossen
ist, ergibt `VM_ASK_NO_STREAM`.

## lib/guest.tmxl

Eingebettet wie bisher, jede Prozedur `in any`:

- `guest_open(id, req: @u8, n, handle: @u64) -> u64` und
  `guest_open_str(id, s: str, handle) -> u64` öffnen einen Stream und
  warten, bis die Anfrage hinaus ist.
- `guest_read(handle, out: @u8, cap, got: @u64) -> u64` wartet auf den
  nächsten Rahmen; `GUEST_OK` mit `got` 0 ist das Ende,
  `GUEST_E_TOO_BIG` ein Rahmen größer als `cap` (übersprungen, der
  Stream geht weiter).
- `guest_close(handle)` gibt nichts zurück.
- `guest_find(name: str) -> u64`, 0 für keinen.
- `guest_http(id, method: str, port, path: str, body: @u8, n, handle)
  -> u64` baut die Anfrage `http <METHOD> <port> <path>`, ein
  Zeilenende und den Rumpf in `static guest_http_buf [4092]` und öffnet
  den Stream; eine Anfrage, die nicht passt, ist `GUEST_E_TOO_BIG`. Der
  Dienst antwortet mit dem Statuscode als erstem Rahmen, danach mit
  jeder Zeile des Rumpfs der Antwort.
- `GUEST_E_NO_STREAM` 7; `guest_code_text` antwortet `no stream`.
- Die Records `GuestOpenReq`, `GuestReadReq`, `GuestFindReq` haben die
  Anordnung derer des Kernels.

## vm stream und die Anführungszeichen

`vm stream <id> <request>` (jeder Nutzer, der diesen Gast mit `vm ask`
fragen darf) schickt den Rest der Zeile als Anfrage und läuft als Job
`SHELL_JOB_STREAM` 6 der Shell, mit dem Index des Streams plus eins im
angehängten `Shell.vm_stream`. `shell_vm_stream_step` gibt die Bytes
eines Rahmens aus, sobald sie kommen, nach jedem Rahmen ein Zeilenende,
außer er endet auf eines, und schließt mit `vm: stream ended, <n>
frames` oder dem Text des Codes (`vm: no guest`, `vm: no daemon`, `vm:
timeout`, `vm: answer too big`, `vm: busy`, neu `vm: no free stream`).
Eine Shell, die sich selbst schreitet, die des Desktops, wartet
synchron und stößt den Gast an (`vm_ask_nudge`), wie `vm ask`.

Die Shell nimmt die doppelten Anführungszeichen aus einer Zeile und
markiert die Bytes, die zwischen ihnen standen (`Shell.quoted`). Ein
JSON-Rumpf verlöre seine Anführungszeichen, darum setzt
`shell_vm_stream_text` sie zurück: ein Anführungszeichen an jedem
Wechsel dieser Markierung und eines am Ende, wenn die Zeile innerhalb
endet. Zwei gequotete Wörter hintereinander oder ein leeres Paar werden
nicht unterschieden. Die Anfrage wird in einem Puffer von 520 Bytes
gesammelt, mehr als die Zeile der Shell von 256. So erreicht `vm stream
1 http POST 11434 /api/generate {"model":"qwen2.5:0.5b","prompt":"Say
hello","stream":true}` den Dienst so, wie es getippt wurde. Eine
Shell-Zeile kann kein Zeilenende enthalten, darum nimmt der Dienst den
Rumpf von `http` nach dem Pfad auf derselben Zeile, wenn die Anfrage
kein Zeilenende hat.

## Größere Gäste

`VM_LINUX_MIB_MAX` ist 16384 und `EPT_MAX_BYTES` 16 GiB; `vm disk`
macht Images bis `SHELL_VM_DISK_MAX` 65536 MiB, die größte Datei von
TamFS. Unter 4 GiB hält der physische Adressraum eines Gasts ab
`VM_RAM_LOW_TOP` `0xC0000000` das Fenster der übergebenen Geräte
(`VM_PASS_MMIO_BASE`, dieselbe Adresse), den gemeinsamen Speicher bei
`VM_SHM_BASE` `0xE0000000`, die MSI-X-Seiten von virtio bei
`0xFEB00000` und den APIC bei `0xFEE00000`. RAM über 3 GiB geht darum
bei `VM_RAM_HIGH_BASE` 4 GiB weiter, und keine dieser Adressen bewegt
sich.

### Die e820-Tabelle

| Bereich | Art |
| --- | --- |
| 0 bis `0x9FC00` | RAM |
| `0x9FC00` bis zum Ende der EBDA | reserviert |
| `0xF0000` bis 1 MiB | reserviert (die MP-Tabelle) |
| 1 MiB bis zum Ende des RAMs, höchstens 3 GiB (`vmboot_low`) | RAM |
| 4 GiB, der RAM weniger 3 GiB | RAM, nur für einen Gast über 3 GiB |

Ein Gast bis 3 GiB hat die vier Einträge aus M59a, ein größerer fünf.

### Die EPT

`ept_build(bytes, frames)` ist `ept_build_split(bytes, VM_RAM_LOW_TOP,
frames)`: Byte `off` des RAMs liegt bei `ept_ram_gpa(off, low_top)`,
`off` unter der unteren Grenze, `VM_RAM_HIGH_BASE + (off - low_top)`
darüber. Die geteilte Form nimmt eine andere untere Grenze (ein
Vielfaches einer Seite, höchstens 4 GiB), sodass Host-Tests den oberen
Bereich mit wenig Speicher erreichen. `ept_host_frame` und die
`gm_*`-Leser aus M61 gehen jede Gastadresse durch und brauchten keine
Änderung; die Kopie der IOMMU aus M62 geht die Tabellen allgemein
durch.

### Die initrd

Das 32-Bit-Bootprotokoll von Linux will die initrd unter 4 GiB, solange
die `xloadflags` des Kernels nicht mehr erlauben. `vmboot_layout` legt
sie oben in den unteren RAM, begrenzt durch `initrd_max` aus dem
Header, sodass sie immer unter 3 GiB liegt. Die Zero Page bei 0x10000,
die Kommandozeile bei 0x20000 und die MP-Tabelle bei 0xF0000 bleiben,
wo sie waren.

### Die Zahlen

Für einen Gast von 8 GiB ist `vm_linux_extra(8192)` 5129 Seiten, die
`proc_mem_avail` zu den Bytes zählt; `mem` gibt `guests: N MiB` aus und
`vm` die Rahmen in KiB (etwa 8,4 Millionen K); jede Zahl ist ein `u64`,
und nichts läuft über. Der Aufbau der EPT eines Gasts von 16 GiB nullt
etwa 4 Millionen Rahmen auf dem ersten Kern innerhalb von `vm start`,
was Sekunden dauert. Die Kopie der IOMMU für einen großen Gast (etwa
0,5 % seines RAMs, in Rahmen des Kernels) zählt wie bisher nicht in
`vm_linux_extra`.

## Der Dienst

`docker/guest/tamxd.c` nimmt die erste Zeile der Anfrage als Befehl;
die Bytes nach dem ersten Zeilenende sind der Rumpf von `http`. Beide
neuen Befehle antworten mit Rahmen bis zum Endrahmen und schließen die
Verbindung. Die Leerlaufgrenze von 10 s gilt zwischen Anfragen, nicht
innerhalb eines Streams; ein Senden an TamXOs darf 30 s stocken
(`TAMXD_SEND_SECONDS`, die Sendefrist des Sockets). Alles, was TamXOs
während eines Streams schickt, oder sein Schließen beendet den Stream.
Fehler sind ein Rahmen `error: <text>` und der Endrahmen.

### stream

`stream <n> <ms>` schickt n Rahmen `line 1` bis `line <n>`, ms
Millisekunden auseinander, danach den Endrahmen; n bis 1000000, ms bis
60000, sonst `error: usage: stream <n> <ms>`. Es ist der Test des
Stream-Wegs ohne Modell.

### http

`http <METHOD> <port> <path>` (die Methode in Großbuchstaben, der Pfad
mit `/` am Anfang, der Port 1 bis 65535, sonst `error: usage: http
<METHOD> <port> <path>`) verbindet sich mit `127.0.0.1:<port>` im Gast
und schickt die Anfrage mit `Host`, `Content-Type: application/json`,
`Content-Length`, `Accept: */*` und `Connection: close`. Der Rumpf ist
alles nach dem ersten Zeilenende der Anfrage oder, ohne eines, alles
nach dem Pfad auf derselben Zeile, wie es `vm stream` der Shell
schickt.

- **Statusrahmen**: Der Statuscode der Antwort in Dezimalziffern
  (`200`) ist der erste Rahmen.
- **Rumpf**: Jede Zeile des Rumpfs ist ein Rahmen, sobald sie ankommt,
  ohne ihr CR LF; eine leere Zeile wird nicht geschickt, da ein Rahmen
  der Länge 0 den Stream beendet, und eine Zeile über 64 KiB geht in
  Stücken von 64 KiB. So kommen die NDJSON-Zeilen von Ollama ganz an,
  eine je Rahmen.
- **Chunked Transfer Encoding** wird dekodiert; sonst läuft der Rumpf
  über `Content-Length` Bytes oder bis der Server schließt. Der
  Header-Block darf 16 KiB umfassen (`TAMXD_HEAD_MAX`).
- **Fristen**: Das erste Byte des Servers darf 120 s dauern
  (`TAMXD_FIRST_MS`), spätere 30 s (`TAMXD_NEXT_MS`).
- **Fehler**: `error: cannot connect`, `error: cannot send the request`,
  `error: no HTTP status line`, `error: response ends in its header`,
  `error: header too long`, `error: timeout before the first byte`,
  `error: timeout between bytes`, `error: bad chunk size`, `error: bad
  chunk end`, `error: response ends inside a chunk`, `error: response
  shorter than its length`, jeweils gefolgt vom Endrahmen.

### Der Testmodus

`tamxd -t <port>` lauscht auf diesem TCP-Port von `127.0.0.1` statt auf
vsock-Port 5000, sodass sich der Dienst außerhalb eines Gasts
ausprobieren lässt (B prüfte den Befehl `http` so in einem Container
gegen Ollama).

## Das gpu-Image und das Platten-Image

### Die initramfs

Der CUDA-Runner von Ollama öffnet `libcuda.so.1`, das
`libnvidia-ptxjitcompiler.so.1` öffnet; beide müssen zur Version des
Kernelmoduls passen, darum kommen sie aus Debians `libcuda1` und
`libnvidia-ptxjitcompiler1` (550.163.01) in die gpu-initramfs unter
`/lib/x86_64-linux-gnu/`, mit den Bibliotheken, die `ldd` für sie nennt.
Die initramfs hat 33208004 Bytes (xz). Der Satz `linux` ist
unverändert.

### Das Platten-Image

`make-guest.sh gpu` schreibt `/out/gpu/disk`, ein ext4-Image (Label
`ollama`, mit `mkfs.ext4 -d` aus einem Baum gemacht, die Größe des Baums
und ein Viertel mehr, dünn belegt), das die Sitzung nach `/vm/gpu/disk`
legt:

- `/ollama/`: Ollama v0.40.15, die neueste Version am 2026-11-07, als
  `ARG OLLAMA_VERSION` im Dockerfile festgelegt, damit die Download-Schicht
  im Cache bleibt, und als `/ollama/VERSION` ins Image geschrieben;
  das `ollama-linux-amd64.tar.zst` der Version, ihr Runner `cuda_v12`
  behalten, `cuda_v13` und `vulkan` entfernt (der Gast hat kein
  `libvulkan.so.1`).
- `/models/`: die Modelle aus `ARG OLLAMA_MODELS_PULL` (0.51.0:
  `qwen2.5:0.5b`, ein GGUF von 397807936 Bytes; seit 0.53.0 auch
  `qwen3.5:4b` und `nemotron-3-nano:4b`, 3,3 und 2,8 GB), beim Bau des
  Images über ein `ollama serve` im Hintergrund geholt, dessen
  `OLLAMA_MODELS` auf den Baum zeigt; die Platten-Zeile nennt sie als
  `models <name:tag> …`.
- `/videos/` (0.53.0): die regulären Dateien eines Verzeichnisses, das
  als `/videos` in den Container des Helfers eingehängt ist, sodass die
  Kursvideos im Gast unter `/mnt/disk/videos/` liegen; die Platten-Zeile
  sagt `videos <n> <MiB>M` oder `videos none`. Der Spielraum des Images
  ist ein Viertel des Baums, gedeckelt auf 1024 MiB, plus 64 MiB, weil
  ein Viertel von mehreren GB Videos verschenkter Platz wäre.
- `/lib/`: jede gemeinsame Bibliothek, die `ldd` für das Programm von
  Ollama und seine Runner nennt, außer dem Lader, der C-Bibliothek und
  den Bibliotheken des Treibers (`libstdc++` und dergleichen).
- `/ollama/start.sh`: exportiert `OLLAMA_MODELS=/mnt/disk/models`,
  `OLLAMA_HOST=127.0.0.1:11434`, `OLLAMA_KEEP_ALIVE=30m`,
  `LD_LIBRARY_PATH=/mnt/disk/lib:/mnt/disk/ollama/lib/ollama:/mnt/disk/ollama/lib/ollama/cuda_v12`
  und `HOME=/root` und startet `ollama serve` mit seinem Protokoll in
  `/var/log/ollama.log`.

Die scheinbare Größe des Images ist 2318401536 Bytes, davon sind etwa
1,74 GiB belegt; `e2fsck -fn` findet es sauber. Offline, in einem chroot
des Images, listet `/api/tags` das Modell, und `/api/generate`
streamte sechs Token auf dem Prozessor in 1,4 s. Die Ausgabezeile ist
`make-guest: gpu disk <bytes> bytes, <bytes> allocated, ollama
<version>, models … libraries …`.

### /init

Nach den NVIDIA-Modulen hängt das gpu-`/init` `/dev/vda` unter
`/mnt/disk` ein, wenn es ext4 enthält; gibt es
`/mnt/disk/ollama/start.sh`, bringt es `lo` hoch, startet das Skript im
Hintergrund und gibt `init: ollama started` aus. Ohne Platte oder ohne
Skript gibt es nichts Neues aus. Der Gast braucht für das Modell kein
Netz, und 2 GiB Speicher oder mehr.

## Die Programme

Beide werden von der Platte gestartet, nicht eingebettet und ohne Icon;
das Benutzerhandbuch beschreibt sie in `docs/guide/programs.md`.

### json.tmxl

`programs/chat/json.tmxl` hält, was beide Programme parsen, ohne
Statics, sodass Threads es teilen dürfen:

- `json_str_field(line, n, key, out, cap) -> u64`: der String-Wert von
  `key` in einer JSON-Zeile, wobei Strings bei der Suche nach dem
  Schlüssel ganz übersprungen werden; es entschlüsselt `\n`, `\t`,
  `\r`, `\b`, `\f`, `\"`, `\\`, `\/` und `\uXXXX` mit Surrogatpaaren
  nach UTF-8 (ein einzelnes Surrogat wird U+FFFD), schreibt nur ganze
  Zeichen und antwortet 0 für einen fehlenden Schlüssel, einen Wert,
  der kein String ist, oder eine abgeschnittene Zeile.
- `json_bool_field(line, n, key) -> u64`: 1 für `true`.
- `json_put_escaped(out, cap, at, p, n) -> u64`: die Bytes als Inneres
  eines JSON-Strings, Steuerzeichen als `\u00XX`; `cap + 1`, wenn sie
  nicht passen.

### llm.tmxl

`start /programs/llm.tmxl <guest> <model> <prompt…>` (ohne Angabe der
Gast `gpu`) findet den Gast über `SYS_GUEST_FIND` an seinem Namen,
schickt `{"model":…,"prompt":…,"stream":true,"think":false,"options":{"num_gpu":99}}`
(der Chat ergänzt seit 0.56.0 `system`, `temperature` und `num_predict`
aus seinen Einstellungen und nimmt `think` von dort,
`programs/chat/settings.tmxl`, und fragt seit 0.57.0 `/api/chat` mit
dem Gespräch, siehe unten; `think` false seit 0.53.0, damit ein
hybrides Modell sofort antwortet;
`num_gpu` 99 seit 0.53.1, weil Ollamas eigene Schätzung auf der GTX
1650 1,4 GB von `qwen3.5:4b` im RAM ließ und mit 2,6 Token pro Sekunde
antwortete statt mit 30, wenn jede Schicht auf der Karte liegt) mit
`guest_http` an Port 11434, Pfad `/api/generate`, und liest Rahmen: zuerst den Status
(ein anderer Status als 200 wird als `llm: status <code>`
protokolliert), dann jede NDJSON-Zeile, deren `"response"` es über
`sys.write` in sein Protokoll schreibt, bis `"done":true`. Ein
`error:`-Rahmen des Dienstes wird als `llm: <frame>` protokolliert, das
Feld `"error"` von Ollama ebenso. Die letzte Zeile ist `llm: <frames>
frames, <bytes> bytes in <ms> ms`. Es endet mit 0, wenn fertig, mit 1
ohne Gast oder mit falschen Argumenten, mit 2, wenn das Öffnen
abgelehnt wurde, mit 3, wenn ein Lesen abgelehnt wurde oder ein Fehler
kam.

### chat

`start /programs/chat/main.tmxl [<guest> [<model>]]` (ohne Angabe der
Gast `gpu` und das Modell `qwen3.5:4b`, vor 0.53.1 `qwen2.5:0.5b`)
öffnet ein Fenster von 640 ×
480: eine Ansicht des Gesprächs (64 KiB, bei 78 Spalten umbrochen, die
ältere Hälfte fällt weg, wenn sie voll ist, folgt dem Ende, außer man
hat hochgescrollt), ein Feld für den Prompt, einen Knopf `send` (Enter
schickt auch) und eine Statuszeile (Gast und Modell, `thinking...`,
danach Bytes und Zeit der letzten Antwort oder warum sie scheiterte).
Der Hauptthread öffnet den Stream mit `guest_http` und startet einen
Lesethread (`thread_start(chat_reader, h)`, in `worker`), der Rahmen
nach `rx_frame` liest, den Text herauszieht und ihn in `rx_buf` unter
der Sperre `rx_lock` übergibt (`rx_push`, `rx_finish`); die
Hauptschleife nimmt ihn zwischen den Ereignissen (`chat_take`),
zeichnet und schläft 25 ms, sodass das Fenster weiter zeichnet, während
die Antwort strömt. Hoch, Runter, Bild hoch, Bild runter und das
Mausrad scrollen, Esc leert das Feld, F10 oder Strg+Q beendet. Es
protokolliert `chat: prompt …` und `chat: answer N bytes in M ms`.

Seit 0.56.0 hat der Chat Einstellungen in `programs/chat/settings.tmxl`,
rein und ohne Statics: `ChatSettings` hält das Modell, den
Systemprompt, die Temperatur, die Grenze der Antwort und ob das Modell
nachdenkt; `cs_init` setzt die Vorgaben (ein kurzer Systemprompt, der
knappe Antworten in der Sprache der Frage verlangt, Temperatur 0.4, 600
Tokens, Nachdenken aus). `cs_command` nimmt eine Zeile, die mit einem
Schrägstrich beginnt: `/model <name>`, `/models` (die Modelle des
Gasts, die `cs_names` aus der einzeiligen Antwort von `GET /api/tags`
liest), `/system <text>|off`, `/temp <0..2>`, `/max <n>|off`, `/think
on|off`, `/settings` und `/help`; jede andere Zeile ist ein Prompt.
`cs_body` setzt `system`, `temperature` und `num_predict` in die
Anfrage. `apps_test.tmxl` 9 prüft die Befehle, ihre Ablehnungen und die
genauen Bodies.

Seit 0.57.0 schickt der Chat das Gespräch mit. `ChatHistory`
(`programs/chat/settings.tmxl`) ist ein Puffer von `CH_CAP` 8 KiB aus
Paaren, je eine 16-Bit-Länge, der Prompt, eine Länge und die Antwort,
ein Prompt auf `CH_Q_MAX` 512 Bytes gekürzt und eine Antwort auf
`CH_A_MAX` 2048 (`ch_add`, das die ältesten Paare fallen lässt, bis das
neue passt; `ch_pair` läuft zu Paar i, `ch_drop_oldest`, `ch_init`).
`cs_body(s, h, prompt, n, out, cap)` baut den Rumpf für `/api/chat`:
`messages` mit dem System-Prompt, den Paaren als `user` und
`assistant` und dem Prompt als letzter `user`-Nachricht, dann `stream`,
`think` und die Optionen wie bisher; `cs_body_fit` lässt die ältesten
Paare fallen, bis der Rumpf in `BODY_CAP` 4000 passt, sodass die
Anfrage unter den 4092 Bytes des Dienstes bleibt, und nur ein Prompt
allein darüber ist `prompt too long`. Der Leser nimmt aus jeder
NDJSON-Zeile `"content"` statt `"response"`; `chat_take` sammelt die
Antwort in `chat_answer` (2048 Bytes) und fügt, wenn der Stream ohne
Vermerk endete, das Paar mit dem in `chat_q` behaltenen Prompt an; die
Statuszeile zeigt `ctx N` mit den Paaren. `/clear` (`CS_CLEAR`) ist der
eine Befehl, den der Aufrufer ausführt, mit `ch_init`; `/model` behält
den Verlauf. `apps_test.tmxl` 10 prüft die Paare, den Rumpf, das
Fallenlassen und die Grenzen.

## Tests

- `kernel/tests/shell_test.tmxl` (250 bis 259, `test_vm_stream`; der
  Dienst direkt auf den Puffern der Verbindung gespielt): ein Rahmen,
  über mehrere Lesevorgänge im selben Puffer gesammelt, ein zu großer
  Rahmen übersprungen, der Endrahmen; die Frist für den ersten Rahmen
  und die Leerlauffrist auf den Tick genau; das Schließen durch den
  Dienst als Ende, vor jedem Rahmen oder mitten in einem als
  `NO_DAEMON`; ein Gast, der endete, ein unbekannter Gast, kein freier
  Stream, eine zu große Anfrage; `vm_guest_find` sowie
  `proc_sys_guest_find` und `proc_sys_guest_read` mit einem
  nachgebildeten Programm, Handles anderer eingeschlossen; `proc_end`
  schließt die Streams des Programms und nicht die der Shell; Ausgabe
  und Ablehnungen von `vm stream`, eine Zeitüberschreitung und ein
  Zurücksetzen der Shell mitten in einem Stream; 259 die
  zurückgesetzten Anführungszeichen. Die Erwartungen an die Usage- und
  Hilfezeile, an die Größengrenzen (32768 und 65537 abgelehnt) und die
  Versionszeichenketten von 0.51.0 änderten sich.
- `kernel/virt/tests/ept_test.tmxl` (20, 21): der obere Bereich mit einer
  unteren Grenze von 64 KiB, 26 Rahmen, PDPT-Eintrag 4, nichts im Loch,
  die Ablehnungen, die Grenze von 16 GiB.
- `kernel/virt/tests/vmboot_test.tmxl` (18, 19): 3136 MiB ergeben fünf
  e820-Einträge, genau 3 GiB vier; die initrd bleibt in einem Gast von
  16 GiB mit `initrd_max` `0xFFFFFFFF` unter 3 GiB.
- `kernel/tests/apps_test.tmxl` (7): die JSON-Helfer – ein einfacher
  Wert, die Escapes, `ä` und ein Surrogatpaar nach UTF-8, ein
  einzelnes Surrogat, ein Schlüssel innerhalb eines Werts, ein fehlender
  Schlüssel, ein Wert, der kein String ist, eine abgeschnittene Zeile,
  ganze Zeichen an der Grenze, die Booleschen Werte, der escapte Prompt
  und sein Überlauf.
- `scripts/guest-test.ps1` (`tamxos-next`) ergänzt die Abschnitte aus
  M61: Es lädt auch `stream.tmxl`, `llm.tmxl` und `chat/json.tmxl`
  hoch; 3: `vm stream 99999 stream 5 100` nennt einen fehlenden Gast;
  5b: `vm stream <id> stream 5 100` gibt fünf `line`-Rahmen und `vm:
  stream ended, 5 frames` aus, `vm stream <id> uname` einen Rahmen, den
  das Schließen durch den Dienst beendet; 6b: `programs/stream.tmxl`
  liest 20 Rahmen im Abstand von 20 ms bis zum Ende, ein geschlossenes
  Handle liest `no stream`, und das Programm endet als `done 0`; 6c:
  `llm.tmxl` findet den Gast am Namen `linux` und protokolliert `llm:
  error: cannot connect`, da dieser Gast keinen Modellserver hat. 48
  Prüfungen bestehen.

`vm-test`, `vm-linux-test` und `pass-test` bestehen unverändert. Ein
Gast von 2048 MiB startet auf `tamxos-next` (MemTotal 2021372 kB); einer
von 4096 MiB antwortet auf dessen 3 GiB `vm: not enough memory`, sodass
RAM über 4 GiB nur von den Host-Tests abgedeckt ist, bis ein Gast von
mehr als 3 GiB auf dem Lenovo läuft.

## Bekannte Grenzen von M64a

- Eine Anfrage von bis zu 4092 Bytes (65532 seit M72, 0.63.0): Seit 0.57.0 schickt der Chat das
  Gespräch mit und lässt die ältesten Wechsel weg, wenn die Anfrage
  nicht passen würde, sodass ein Modell von einem langen Gespräch nur
  die letzten paar Kilobyte sieht; davor ging jeder Prompt allein.
- Rahmen bis 64 KiB, acht Streams gleichzeitig für alle Programme und
  Shells zusammen, je Dienst eine Verbindung zur Zeit.
- Ein Stream lässt sich im Chat nicht abbrechen; erst das Ende des
  Programms schließt ihn.
- Der Chat zeigt von einer Antwort mit anderem Status als 200 nur den
  Statuscode und Zeichen jenseits von U+00FF als `?` (die Schrift aus
  M41).
- Der Runner cuda_v12 von Ollama ist für CUDA 12.8 gebaut, gegen den
  Treiber 550 (CUDA 12.4), und braucht den sm_75-Code der Karte; ob er
  auf der Karte läuft oder auf den Prozessor ausweicht, zeigt sich erst
  auf dem Lenovo. Ollama versucht bei seinem Start ollama.com zu
  erreichen, was in einem Gast ohne Netz nur eine Warnung ergibt.
- Keine Authentifizierung über den Besitzer des Gasts hinaus; die
  Konsole des Gasts auf dem Monitor bleibt dunkel (ACPI, M63).
- RAM über 4 GiB lief noch nicht live.

## Was als Nächstes kommt

M64b (0.52.0): Video, das die Videoeinheit der Karte im Gast dekodiert,
die Bilder über gemeinsamen Speicher zurück in ein TamXOs-Fenster
gebracht, sodass die Kursvideos in TamXOs laufen.

## Auf dem Lenovo

07.11.2026, der Branch auf dem Lenovo gebaut (der Kernel von 0.50.0
mit dem Code der Runde, 0.51.0 nach der Versionsänderung). `vm start
gpu 4096 pci 01:00.0 pci 01:00.1` startet in 2 s; die e820-Karte des
Gasts zeigt RAM bis 3 GiB und von 4 GiB bis 5 GiB; `/init` hängt die
Disk ein und meldet `init: ollama started`; Ollama 0.40.15 findet die
Karte als CUDA-Gerät (`library=CUDA compute=7.5 driver=12.4
total="3.6 GiB"`, der für CUDA 12.8 gebaute Runner `cuda_v12` läuft
also mit dem Treiber 550), und `nvidia-smi` zeigt 527 MiB belegten
Grafikspeicher, solange das Modell geladen ist. `vm stream <id> http
GET 11434 /api/tags` listet das Modell in zwei Rahmen; `vm stream <id>
http POST 11434 /api/generate {"model":"qwen2.5:0.5b","prompt":"Say
hello to TamXOs in one sentence.","stream":true}` gibt 29 Rahmen in
9 s samt dem Laden des Modells aus, die Token etwa 6 ms auseinander
(„Hello, TamXOs! Welcome to our community…“). `start
/programs/llm.tmxl gpu qwen2.5:0.5b Name three colours, one word each,
separated by commas.` protokolliert `Red, Yellow, Blue` und `llm: 6
frames, 17 bytes in 8810 ms`; eine zweite Anfrage bei geladenem Modell
zwei Sätze über Hypervisoren, `llm: 66 frames, 366 bytes in 440 ms`;
`stream.tmxl` liest 20 Rahmen in 410 ms. Nach `vm stop` sind beide
Funktionen frei und der Speicher wie vorher. Zwei Dinge fanden sich
unterwegs: Die Shell nimmt doppelte Anführungszeichen aus jeder Zeile,
sodass der in `vm stream` getippte JSON-Rumpf Ollama ohne sie
erreichte (`invalid character 'm'`), was `shell_vm_stream_text` nun
rückgängig macht; und eine Shell-Zeile trägt keinen Zeilenumbruch, also
nimmt der Dienst den Rumpf auch nach dem Pfad. Das Chat-Fenster ist
noch nicht live gelaufen; der Nutzer probiert es über den Web-Desktop.
