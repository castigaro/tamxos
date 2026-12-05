# M53b – Das Dateisystem mit den Platten

ADR 0070 legt die Form fest; diese Seite enthält die Einzelheiten. Version
0.31.0. M53b ist die zweite von vier Runden „der Kernel auf allen
Kernen“: Nach dem Compiler (M53) wird das Dateisystem mit den Platten
eine Domain, die Dateidienste laufen auf dem Kern ihres Aufrufers, und
der Compiler liest und schreibt ohne den ersten Kern. Netz (M53c) und
Desktop (M53d) folgen.

## Die Domains

```
domain mem                          der Rahmen-Allokator (pmm)
domain rand                         der Zufallsvorrat
domain efi                          die UEFI-Laufzeitdienste
domain usb after mem                xHCI, die Hubs, HID, die Übergabe der Speicher
domain fs after mem, rand, usb, efi die Platten und jedes Dateisystem
domain compile after fs, mem        der Compiler (M53)
```

Alle sechs stehen in `kernel/domain.tmxl`, sodass die Reihenfolge an
einer Stelle steht. Eine Domain darf nur die hinter ihrem `after`
betreten; der Code des ersten Kerns (`boot`, `thread`, unmarkierte
Statics) betritt jede.

| Domain | Statics | Wo |
| --- | --- | --- |
| `mem` | 21 | `kernel/pmm.tmxl`: `pmm_alloc_as` und die anderen betreten sie um `_in`-Prozeduren |
| `rand` | 4 | `kernel/ssh/random.tmxl` |
| `efi` | 15 | `kernel/arch/x86/efirt.tmxl`: die Variablen, `efirt_call` |
| `usb` | 70 | `kernel/usb/xhci.tmxl`, `usb.tmxl`, `hid.tmxl`; `kernel/input.tmxl` holt Tasten- und Mausereignisse heraus |
| `fs` | 1096 | `blk`, `blkdev`, `ahci`, `nvme`, `virtio_blk`, `usb/msc`, `gpt`, `mbr`, `fs*`, `crypt`, `vfs`, `mounts`, `mnt`, `ext4*`, `fat`, `exfat`, `ntfs*`, `shrink*`, `live`, `path`, `users`, `parts`, `install`, `setup`, `setupblock` |
| `compile` | 252 | `kernel/tamxl/`, wie in M53 |

## Die Teile

| Datei | Was |
| --- | --- |
| `seed/src/lang/sema.rs`, `kernel/tamxl/check.tmxl` | eingefrorene Statics: `collect_frozen`, `frozen_type`, `note_written_*`; `ck_note_written`, `ck_note_asm_words`, `ck_mark_frozen`, `ck_frozen_type` |
| `kernel/klog.tmxl` | der Log-Ring: `klog_bytes`, `klog_line`, `klog_take`, `klog_pending`, `klog_dropped` |
| `kernel/etc.tmxl` | `/etc` für Code außerhalb von `fs`: `etc_mounted`, `etc_read`, `etc_read_full`, `etc_write`, `etc_dir` |
| `kernel/main.tmxl` | `KernelDisk`, `kernel_disk_boot`, `kernel_disk_mount`, `kernel_users_init`, `kernel_fs_poll` (`KFS_BUSY`, `KFS_UNLOCKED`, `KFS_WIPING`); die vertrauten Hooks |
| `kernel/shell.tmxl` | `Shell.obuf`, `shell_flush`, `shell_execute_fs`, `shell_need_fs`, `shell_no_fs`; `cores` zählt `files` |
| `kernel/ssh/scp.tmxl`, `sftp.tmxl` | Antworten in einer Warteschlange (`q`, `scp_flush`; `pending`, `sftp_flush`) |
| `kernel/usb/usb.tmxl`, `kernel/usb/msc.tmxl` | `UsbStorage`, `usb_storage_take`, `usb_storage_done`, `usb_storage_gone`; `msc_poll`, `msc_usb_bulk`, `msc_usb_clear`, `msc_usb_control` |
| `kernel/compiler.tmxl` | `compile_setup`, `compile_reader`, `compile_embedder`, `compile_writer`, `compile_fallback`, `compile_disk_read`, `compile_disk_embed`, `compile_disk_write` |
| `kernel/proc.tmxl`, `kernel/smp.tmxl`, `kernel/sched.tmxl` | `proc_file_number`, `proc_file_service`, `proc_core_service`, `proc_away_now` (seit M85c `arch_away` in `kernel/arch/x86/switch.tmxl`), `proc_files_away`, `proc_at_gate`, `proc_core_may`; `Process.stacks`, `tstack`, `tmax`, `away`; `Core.files` |
| `kernel/domain.tmxl` | die Reihenfolge; `domain_first_waits` |
| `kernel/tests/fs_outside.tmxl` | RAM-Platten-Helfer für Host-Tests außerhalb von `fs`: `ram_format`, `ram_write_file`, `ram_read_file`, `ram_stat`, `ram_delete`, … |
| `programs/fsload.tmxl`, `scripts/fs-threads-test.ps1` | der Test der Roadmap |

## Eingefrorene Statics

```
static table : [u32; 4] = [1, 2, 3, 4]
static name : str = "fs"
proc pick(i: u64) -> u64 in any
    return table[i & 3] as u64 + name.len    -- sicher in jeder Domain, core und worker
end
```

Ein Static ist eingefroren, wenn sein Typ eine Ganzzahl, `bool`, `str`
oder ein Array davon ist, nichts ihm zuweist (`<-`, auch einem Element),
seine Adresse nur als `&name.bytes[...]` genommen wird und keine
`asm`-Prozedur es nennt. Der Prüfer ermittelt das über das ganze Programm
vor den Rümpfen, sodass die Reihenfolge der Dateien keine Rolle spielt;
eine `any`-Prozedur, die nur eingefrorene Statics liest, erreicht nichts.
Ein Static mit Prozedurtyp oder Zeiger friert nie ein. Beide Compiler
geben dieselbe Antwort; die erzeugten Bytes ändern sich nicht.

## Das Log

`klog_bytes` und `klog_line` schreiben in einen Ring von 16 KiB unter
`klog_lock`; eine Zeile, die ihn voll vorfindet, wird gezählt
(`klog_dropped`). `serial_putc` leert den Ring zu Beginn jeder eigenen
Zeile, und die Hauptschleife leert ihn jede Runde, sodass Zeilen ganz und
in Reihenfolge bleiben. Code in einer Domain nutzt die Prozeduren `fsl_*`
und `fs_klog`, die nach `klog` gehen.

## Der Start

```
kmain (boot)                         in fs
  PCI-Teil der Treiber, Map, MSI       ahci_init/nvme_init/virtio_blk_init: Einrichtung
  blkdev-Wurzel                        kernel_disk_boot(d): GPT, Fenster, Stick, Setup-Block
  unlock_boot (Abfrage, fw_cfg)        –
  enter fs                             kernel_disk_mount(): einhängen oder formatieren, ESP, Shrink-Logs
  kernel_users_init                    users_init mit dem Hash aus der .env
```

`unlock_boot` bleibt draußen, da es auf den Bildschirm zeichnet und die
Tastatur liest; die Passphrase erreicht `fs` als Argument. Nach `unlock`
über SSH führt die Hauptschleife `kernel_after_unlock` wie bisher aus,
nun über `enter fs`.

## Die Hauptschleife des ersten Kerns

`kernel_fs_poll` (in `fs`) treibt die Aufgaben des Dateisystems voran –
das Löschen des Live-Sticks, die Kopie von `install-disk`, ein Shrink
ohne seine Shell, die Wiederholungen der Mounts – und antwortet
`KFS_BUSY`, solange eine läuft, `KFS_WIPING` während des Löschens und
`KFS_UNLOCKED`, sobald `unlock` die Platte geöffnet hat. Die Hauptschleife
betritt es alle 10 Ticks, oder jede Runde, solange etwas läuft.

## Die Shell und die Übertragungen

- Ein Shell-Befehl, der das Dateisystem braucht (`shell_need_fs`), läuft
  in `shell_execute_fs`, innerhalb eines `enter fs` mit
  `users_enter(s.uid, s.admin)` und `mnt_allowed <- s.admin`; jedes
  Betreten setzt die Berechtigungen neu, da ein anderer Kern dazwischen
  seine eigenen gesetzt haben kann. Befehle, die es nicht brauchen,
  bleiben draußen (`shell_no_fs`).
- Die Ausgabe geht in `Shell.obuf` (64 KiB) und verlässt ihn über
  `shell_flush` an den Einstiegspunkten der Shell, außerhalb der Domain;
  `shell_run_write` leert ihn, wenn er halb voll ist.
- scp und SFTP verarbeiten ihre Pakete innerhalb von `enter fs`, bis eine
  Antwort ansteht, und senden sie dann draußen.

## USB-Speicher

```
usb (in usb)                        fs (in fs)
Aufzählung: Massenspeicher ──► msc_wait   blkdev_add_plugged ── msc_poll
UsbStorage {slot, din, dout, gen}         usb_storage_take ──► msc anhängen, ub0 …
                                          msc_usb_bulk/clear/control ── enter usb ──► xhci
gezogen ──► FIFO der Abgezogenen ─────►   usb_storage_gone ──► blkdev entfernt ubN
```

## Dateidienste auf den Kernen

```
Programm auf Kern k            Programm auf dem ersten Kern
sys.call → Gate (Postfach)     sys.call → Gate → proc_service
core_run: CORE_WHY_SERVICE     proc_file_number(n) und ein Kern nimmt Programme:
proc_core_service:               proc_away_now: ctx.rip = Gate, rsp wie das Gate ihn hatte,
  Argumente vom Stack            PROC_WHY_AWAY → proc_after: bereit, away
  enter fs: proc_file_service    proc_place: Warteschlange eines Kerns, nie die des ersten
  rax, rip = Rücksprung, rsp + 8 Kern k setzt am Gate fort → linke Spalte
  die Zeitscheibe läuft weiter
```

- `proc_file_number` umfasst read, write, stat, list, mkdir, remove,
  rename, errno, dir, die Stream-Dienste, space, chmod und chown.
- `proc_away_now` nimmt den Stack des Gates aus dem Rahmen von
  `proc_service` (`rbp + 8`) und das `rbp` des Programms aus `[rbp]`; es
  verlässt sich darauf, dass `proc_service` mit `push rbp; mov rbp, rsp`
  beginnt, wie beide Compiler jede Prozedur erzeugen.
- `Process.away` unterscheidet einen Prozess, der auf einen Kern wartet,
  von einem, den ein Kern für einen Dienst des ersten Kerns zurückgab und
  der am selben Gate wartet; der erste Kern stiehlt keinen Eintrag mit
  `away` aus der Warteschlange eines Kerns, und `core_run` und
  `proc_poll` löschen es.
- `Process.stacks`, `tstack` und `tmax` kopieren, was die Bereichsprüfung
  eines Dienstes braucht, sodass `proc_range_ok` keine Tabelle des ersten
  Kerns liest.
- `cores` zeigt je Prozessor `files N`: die Dateidienste, die er ausführte.

## Der Compiler

`compile_setup(uid, admin, cwd, cwd_len)` folgt in jedem `enter compile`
auf `arena.reset(compile)`; die Leser betreten `fs` mit diesen Rechten
(`users_enter`), eine auf der Platte fehlende Datei fällt auf die Kopie
zurück, die der Kernel einbettet (`compile_fallback`, das `kmain` auf
`kernel_embed_fallback` setzt), und der Schreiber ersetzt die Datei mit
ihrem ersten Stück von 64 KiB und schreibt die anderen an ihren
Versatz. Ein Build auswärts braucht den ersten Kern nur noch für Beginn
und Ende.

## Die vertrauten Hooks

| Hook | Gesetzt auf | Warum das Vertrauen hält |
| --- | --- | --- |
| `ahci_map`, `nvme_map` (`fs`) | `pci_map_uncached` | läuft beim Start, bevor ein Kern startet |
| `xhci_map`, `xhci_msi` (`usb`) | `pci_map_uncached`, `xhci_msi_or_msix` | ebenso |
| `fs_halt_line` (`fs`) | `serial_line` | gibt die letzte Zeile aus, bevor das Dateisystem die Maschine anhält |

## Gemessen auf tamxos-next

| | im Leerlauf | unter Last |
| --- | --- | --- |
| TCP-Echo, Median von 20, sechzehn Datei-Threads | 2,56 ms | 2,18 ms |
| Dateidienste von sechzehn Threads auf den Kernen | – | 8256 von 8256 |
| ein Dateidienst von 4 KiB, gepollte virtio-Platte mit Journal | – | etwa 7 ms |
| TCP-Echo während Builds | 2,43 ms | 1,9 ms |
| scp-Hin-und-Zurück von 4 MiB während vier Builds | 17,7 s | 29,9 s |

Bevor der erste Kern seine Dateidienste den Kernen überließ, hielten
dieselben sechzehn Threads das Echo bei 190 ms, und die Hauptschleife
wartete bis zu 467 ms.

## Grenzen

- `fs` ist eine Sperre; die Dienste aller Kerne wechseln sich darin ab.
  Kleinere Domains darin (ein Mount, eine Platte) bleiben für später.
- Wenn der erste Kern `fs` selbst betritt – ein Shell-Befehl, eine
  Übertragung, das Pollen –, wartet er auf den laufenden Aufruf auf einem
  Kern.
- Dienste dürfen Programmspeicher auf einem anderen Kern nur berühren,
  weil Programme ihren ganzen Speicher auf einmal abbilden; M54 heftet
  stattdessen Seiten an.

## Tests

- `seed/src/lang/domain_tests.rs` (eingefrorene Statics, darunter die
  Bytes eines Strings) und `kernel/tamxl/tests/check_test.tmxl` (4939 bis
  4944).
- Host-Tests außerhalb von `fs` arbeiten über
  `kernel/tests/fs_outside.tmxl`; `kernel/tests/domain_test.tmxl` liest
  eine Quelle und schreibt eine Ausgabe von 70000 Bytes über die eigenen
  Hooks des Compilers; `proc_test` legt einen am Gate wartenden Prozess in
  die Warteschlange eines Kerns.
- `scripts/fs-threads-test.ps1` auf `tamxos-next`: `fsload 16 256 4`
  (sechzehn Threads, je 256 KiB, vier Runden) endet ohne falsches Byte,
  das Echo antwortet höchstens 25 ms langsamer als im Leerlauf, eine
  andere Shell antwortet, die Dateidienste liefen auf mindestens zwei
  Kernen, und keine Datei bleibt zurück.

## Hinweise aus späteren Runden

- Regel: Code in einer Domain protokolliert über `kernel/klog.tmxl`
  (`fsl_*`, `fs_klog`), nie über `serial_*`; Code außerhalb von `fs`
  liest und schreibt `/etc` nur über `kernel/etc.tmxl`.
- Eingefrorene Statics werden in jedem Kontext gelesen, in beiden
  Compilern.
- `domain_enter` lässt den ersten Kern vor: `domain_first_waits` nennt
  die Domain, auf die der erste Kern wartet und die die Kerne ihm dann
  überlassen.
- Host-Tests außerhalb einer Domain setzen deren Hooks mit `trust` auf
  ihre Attrappen.
- Ein Bootstrap von vor M53b kennt keine eingefrorenen Statics: mit
  `-Bootstrap` deployen oder nach einem neuen `bootstrap-`-Release.
