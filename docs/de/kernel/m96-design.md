# M96 – Der Pi baut sich selbst (1.17.0 bis 1.17.2)

Die dreizehnte Runde von [Roadmap 8](../roadmap8.md). M96a (1.17.0)
zeigte, dass der echte Pi 400 jedes Image Byte für Byte so baut wie der
Seed; M96b (1.17.1) ist der Leistungsdurchgang des AArch64-Codegenerators
(ADR 0145); M96c bringt die Instanz `tamxos-arm` (ADR 0146). M96 ist mit
M96c erreicht.

## M96a – Der Selbstbau auf dem Pi (1.17.0)

`selfhost-test -ServerHost <pi> -Port 22 -Instance ""` lädt die Quellen
auf den echten Pi und baut dort das x86-Image, den UEFI-Lader, das
ARM-Image und das Image des Pi, jedes verglichen mit dem des Seeds. Kein
Code änderte sich; README und Anleitung nennen den Pi.

## M96b – Die Spitze der Maschine in Registern (1.17.1)

### Dateien

| Datei | Enthält |
| --- | --- |
| `seed/src/lang/codegen/a64.rs` | `At`, den Registerspeicher (`acc`, `sec`, `pend`), `settle`, `leaf`, `operands`, `acc_x`, `acc_d` und jede Operation auf den Registern, in denen ihre Operanden liegen |
| `seed/src/lang/codegen/mod.rs` | `join`, mit dem die Absenkung ihre Marken bindet |
| `kernel/tamxl/gen_a64.tmxl` | dasselbe als `ga_acc`, `ga_sec`, `ga_pend`, `ga_settle`, `ga_leaf`, `ga_operands`, `ga_acc_x`, `ga_acc_d`, `ga_index_reg` |
| `kernel/tamxl/gen_emit.tmxl`, `kernel/tamxl/gen.tmxl` | `ge_join` und die Marken der Absenkung darüber |
| `seed/src/lang/a64_tests.rs`, `kernel/tamxl/tests/gen_a64_test.tmxl` | die neuen Folgen, die Bytes des Seeds für jedes Schnipsel |

### Wo ein Wert liegt

Zwischen zwei Operationen weiß der Emitter, wo Akkumulator, zweiter Wert
und ein zurückgehaltener Push liegen:

| Zustand | Bedeutung |
| --- | --- |
| nirgends | tot, oder nach dem Einrenken in x0 |
| x0, x1 | eine ganze Zahl, ein Zeiger oder die Bits eines `f32` |
| d0, d1 | ein `f64` |
| auf dem Stack | der Akkumulator nach `pop_left`, noch oben auf dem Stack der Maschine |

| Operation | Mit den Registern |
| --- | --- |
| `push` | hält den Wert zurück, solange er in einem Register liegt; ein schon zurückgehaltener wird zuerst geschrieben (`str x` oder `str d`) |
| `imm`, `addr_sym`, `addr_frame`, `load_frame` | gehen in das Register, das ein zurückgehaltener Push frei lässt, sonst nach x0; ein lokales `f64` in ein d-Register |
| `pop_left` | der zurückgehaltene Wert wird zum linken Operanden, oder der linke Operand bleibt auf dem Stack |
| `pop_second` | der zurückgehaltene Wert wird zur Adresse, sonst ein Pop in das freie Register |
| `binary`, `add_second` | `op x0, xl, xr`; ein linker Operand auf dem Stack wird in das Register geholt, das der rechte frei lässt |
| `float_binary` | `f64`: `fop d0, dl, dr`, das Ergebnis bleibt in d0; ein linker Operand auf dem Stack kommt mit `ldr d`; `f32` über s-Register nach x0 |
| `load`, `store`, `store_frame`, `store_payload`, `store_tag` | auf den Registern, in denen Adresse und Wert liegen, ein `f64` mit `ldr d` und `str d` |
| `add_imm`, `scale`, `unary`, `normalize`, `check_index`, `check_addr` | an Ort und Stelle; der Block einer Indexprüfung holt den Index nach x0, wenn er in x1 lag |
| `float_convert`, `float_sqrt`, `float_neg` | an Ort und Stelle; eine ganze Zahl wird mit `scvtf d` zum `f64`, ein `f64` mit `fcvtzs x, d` zur ganzen Zahl; `fneg` auf einem d-Register |

### Einrenken

`settle` schreibt einen zurückgehaltenen Push, holt einen Akkumulator
vom Stack nach x0 (den zweiten Wert zuvor nach x1), tauscht x0 und x1
über x16, wenn sie verkehrt herum liegen, und holt d-Register mit `fmov`
heraus. Es läuft bei `join` (jeder Marke der Absenkung), `jump`,
`branch_zero`, `branch_nonzero`, `call` und jeder anderen Operation der
einfachen Form (Aufrufe von Diensten, `for_test`, Atomics, `mem.copy`,
Arenen, Tags von Unions, `float_env`, `cpu`) und bei `epilogue`. Ein
zweiter Wert, der beim nächsten Push noch lebt, erzwingt einen echten
Push, damit x1 so bleibt, wie die einfache Maschine es lässt. Der Prolog
vergisst die Register.

### Beispiel

`nx = x * 0.98 - y * 0.17 + 0.001` mit lokalen `f64`:

```
ldr d0, [x29, #-8]
movz x1, #0x8F5C ... movk x1, #0x3FEF, lsl #48
fmov d1, x1
fmul d0, d0, d1
ldr d1, [x29, #-0x10]
str d0, [sp, #-0x10]!
movz x0, #0xF5C3 ... movk x0, #0x3FC5, lsl #48
fmov d0, x0
fmul d0, d1, d0
ldr d1, [sp], #0x10
fsub d0, d1, d0
movz x1, ... fmov d1, x1
fadd d0, d0, d1
str d0, [x29, #-0x30]
```

24 Befehle statt 43: ein Push und Pop statt vier und drei `fmov` für die
Konstanten statt zwanzig.

### Tests

- Die Listing-Tests des Seeds nehmen die neuen Folgen, und
  `the_top_of_the_machine_stays_in_registers` prüft eine f64-Schleife
  über einen Zeiger, eine Indexprüfung mit ihrem Index in x1, Nutzlast
  und Tag einer Union und eine Umwandlung dazwischen.
- `gen_a64_test`: Der Compiler in TamXL gibt für alle 47 Schnipsel die
  Bytes des Seeds.
- `arm-host-test`: 116 portable Host-Tests auf aarch64 und 212 Läufe
  von Kurs und Reihe geben ihre Ergebnisse.
- `cross-selfhost-test` vergleicht das AArch64-Image jedes portablen
  Host-Tests, auf TamXOs gebaut, mit dem des Seeds; `selfhost-test` baut
  jedes Image auf `tamxos-next` und auf dem echten Pi.

### Auf dem echten Pi 400

| Schleife mit 20 Millionen Runden | vorher, 600 MHz | nachher, 600 MHz | nachher, 1800 MHz | `tamxos-next` |
| --- | --- | --- | --- | --- |
| ganzzahlig | 750 ms | 570 ms | 190 ms | 170 ms |
| `f64` | 4770 ms | 1300 ms | 430 ms | 260 ms |

Das Kernel-Image des Pi schrumpfte von 3830976 auf 3366384 Bytes.

Korrigiert in 1.18.1: Der erste Vergleich stellte 600 MHz vorher neben
den Start-Turbo der Firmware mit 1800 MHz nachher, und die Bauzeiten des
Pi von 7,4 s und 11 s entstanden bei unbekanntem Takt. Die Firmware des
Pi setzt den ARM-Takt auf sein Minimum (600 MHz) und fährt das Maximum
nur eine Weile nach dem Start, bis ein System mehr verlangt; seit 1.18.1
verlangt der Kernel das Maximum beim Start
([m91-design.md](m91-design.md)).

## M96c – Die Instanz tamxos-arm

### Dateien

| Datei | Enthält |
| --- | --- |
| `docker/run-qemu.sh` | den Zweig für `TAMXOS_ARCH=aarch64`: `qemu-system-aarch64` mit dem Kernel des Seeds, einer Platte, dem Netz, den Schlüsseln, dem ramfb-Bildschirm und USB-Eingabe |
| `docker/instance-arm.env` | die Namen, die Ports, 2 GiB, 2 Kerne, kein Neustart |
| `docker/compose.yml`, `docker/Dockerfile`, `.dockerignore` | `TAMXOS_ARCH`, `TAMXOS_RESTART`, die Bootstrap-Dateien unter `/bootstrap/` |
| `scripts/deploy.ps1` | `-Instance arm` baut `tamxos-arm.img` mit dem Seed und startet die Instanz, `-Down` hält sie an |
| `scripts/site.ps1`, `scripts/site.env.example` | `TAMXOS_TREE_ARM` |
| `scripts/smoke.ps1`, `ssh-test.ps1`, `sftp-test.ps1`, `dev-test.ps1`, `selfhost-test.ps1`, `cross-selfhost-test.ps1`, `access.ps1` | `-Instance arm` |

### Die Maschine

`qemu-system-aarch64 -machine virt,virtualization=on -accel tcg -cpu
cortex-a72` mit 2 GiB und zwei Kernen, der Kernel über `-kernel` aus
`/bootstrap/tamxos-arm.img`, eine virtio-Platte von 256 MiB im Volume
(`/data/tamxos-arm-disk.img`), virtio-net mit den weitergeleiteten Ports
22, 80, 443, 7 und 5900, die Schlüssel über fw_cfg, ramfb auf dem
VNC-Display 10, eine USB-Tastatur und ein Tablet an qemu-xhci, QMP auf
Port 4444. Ohne `-no-reboot` startet ein Reset innerhalb von QEMU neu,
sodass der Container läuft.

### dev-test auf ARM

Die portablen Host-Tests, wie `arm-host-test` sie wählt: ohne
`kernel/arch/x86/`, `kernel/virt/` und `gen_test`. Ein Test, der
x86-eigenen Code erreicht, zählt als übersprungen; einer, der unter
Emulation die 10 s von `test` überschreitet (`fs_dir_test`,
`ntfsw_test`), läuft erneut als Prozess auf einem Kern, der 120 s hat.

### Ergebnisse

| Skript | Auf `tamxos-arm` |
| --- | --- |
| `smoke` | die Startmarken, `SELFTEST OK (20 checks)` nach etwa 30 s |
| `ssh-test`, `sftp-test` | grün |
| `dev-test` | 116 Tests bestehen, 15 erreichen x86-eigenen Code |
| `selfhost-test` | x86-Image in 20,7 s, ARM-Image in 13,8 s, Pi-Image in 14,4 s, jedes Byte für Byte wie der Seed |
| `cross-selfhost-test` | 117 portable Host-Tests geben das AArch64-Image des Seeds |
