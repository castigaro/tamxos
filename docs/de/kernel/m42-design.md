# M42 – Bereichsprüfungen in der Sprache

ADR 0057 legt die Form fest; diese Seite hält die Einzelheiten. Version 0.19.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `seed/src/lang/sema.rs` | `index_proven`, `file_blob`, `loop_bounds`; `Checked.index_checks` (Datei-Blob, Zeile, Ende erlaubt) und `index_proven`; `sys_index` in `SANDBOX_STATICS` |
| `seed/src/lang/codegen.rs` | `check_index` nach dem Index, `emit_index_blocks` nach dem Trap-Block |
| `seed/src/host.rs` | der Stack-Thunk hält Register und Stack des Hosts im Speicher; `INDEX_THUNK` kopiert den Fehler und kehrt durch ihn zurück; `run` gibt `fault: index …` als Fehler zurück |
| `kernel/tamxl/check.tmxl` | `ck_index_proven`, `ck_file_blob_of`, `ck_bound_*`; ein geprüftes `N_INDEX` hält seinen Datei-Blob plus eins in `c` und das Ende-Flag in `d` |
| `kernel/tamxl/gen.tmxl` | `gen_check_index`, `gen_index_blocks`, `GEN_SYS_INDEX` |
| `kernel/tamxl/run.tmxl` | `IndexFault`, `run_index_trap` (seit M85c in `kernel/arch/x86/switch.tmxl`), `run_index_info`, `RUN_INDEX`; `run_load_into` nimmt das Ziel für `sys_index` |
| `kernel/proc.tmxl` | `proc_index_trap`, `proc_index_gate`, `PROC_WHY_INDEX` (9), `PROC_END_INDEX` |
| `kernel/main.tmxl` | `kernel_index_fault`, als Erstes in `kmain` als `sys_index` gesetzt |
| `kernel/shell.tmxl` | die Zeile von `run` und `test` für `RUN_INDEX`, `index` in `ps` |
| `seed/src/lang/index_tests.rs` | Beweise, Prüfungen, die Ende-Regel, die Fehlerzeile, der eingeschränkte Name |
| `kernel/tamxl/tests/gen_test.tmxl` | die Bytes des Seeds für jedes Schnipsel; `test_index_run` |

## Die Beweise

Der Checker hält je `for`-Anweisung die Lokale des Zählers und das
konstante Ende, während er den Rumpf prüft, wenn der Zähler nicht unter
0 beginnen kann: Sein Typ ist vorzeichenlos, oder der Anfang ist eine
Konstante von mindestens 0. Ein Index, der einen solchen Zähler nennt,
ist bewiesen, wenn das Ende höchstens die Länge des Arrays ist. Die
übrigen Regeln sehen nur auf den Index:

| Index | Bewiesen, wenn |
| --- | --- |
| Typ `u8` | die Länge über 255 liegt |
| Typ `u16`, `u16be` | die Länge über 65535 liegt |
| Typ `u32`, `u32be` | die Länge über 4294967295 liegt |
| `e & C`, `C & e` (vorzeichenlos) | `C` unter der Länge liegt |
| `e % C` (vorzeichenlos) | `C` von 1 bis zur Länge reicht |

Der Code hält schmale Werte schmal (Laden erweitert mit Nullen,
Arithmetik und Casts normalisieren), ein `u8`-Wert liegt also wirklich
unter 256.

## Der Code

```
...                      -- die Adresse des Arrays, gepusht
...                      -- der Index nach rax
cmp rax, N               -- 48 83 F8 ib unter 128, 48 3D id unter 2^31, sonst mov rcx, imm64; cmp rax, rcx
jae check_k              -- 0F 83 rel32; ja (0F 87) für &a[i]
...
ret                      -- das Ende der Prozedur, dann ihr Sandbox-Trap-Block
check_k:
mov ecx, line            -- B9 id
mov rdx, N               -- 48 C7 C2 id
jmp tail                 -- E9 rel32
tail:
push rax                 -- der Index
push rdx                 -- die Länge
push rcx                 -- die Zeile
lea rax, [rip + file]    -- der Grundname der Datei, ein str
push rax
lea rcx, [rip + sys_index]
call [rcx]               -- kehrt nie zurück
```

Das Ziel sieht die vier Werte als Argumente einer Prozedur, den Index
zuerst: `kernel_index_fault(i, n, line, file)`. Die asm-Ziele lesen sie
bei `[rsp + 8]` (Datei) bis `[rsp + 32]` (Index) und halten sie in einem
`IndexFault`-Record dieser Anordnung.

## Wer antwortet

| Wo | Ziel | Ausgang |
| --- | --- | --- |
| der Kernel | `kernel_index_fault` | `kernel: fault: index I out of range N at F:L` auf der seriellen Schnittstelle, der Kern hält an |
| `run`, `test` | `run_index_trap` | `fault: index I out of range N at F:L` anstelle von `result:` |
| `start`, erster Kern | `proc_index_trap` | die Zeile im Log, `ps` zeigt `index` |
| `start`, anderer Kern | `proc_index_gate` | `ret` des Briefkastens hält die Adresse der gepushten Werte, `why` ist 9; der erste Kern protokolliert wie oben |
| `tamxlc run` | `INDEX_THUNK` | die Zeile als Fehler des Befehls, Exit-Code 1 |

Die Werte eines Prozesses bleiben auf seinem eigenen Stack, bis der erste
Kern sie protokolliert hat, denn die Region wird erst vom nächsten
`start` wieder benutzt.

## Größe und Tempo

| | M41 | M42 |
| --- | --- | --- |
| Kernel-Sektoren | 4145 | 4333 (+4,5 %) |
| Indexprüfungen / bewiesen | – | 2313 / 378 |
| `build tamxos.toml` auf TamXOs | 4,0 bis 4,4 s | 4,1 bis 4,5 s |
| die 107 Host-Tests auf TamXOs (`dev-test`) | 168,8 s | 169 s |

## Tests

- `index_tests` im Seed: jede Beweisregel und ihre Grenzen, die
  Fehlerzeile mit einem negativen Index, die Ende-Regel, das Array eines
  Records hinter einem Zeiger, Zeiger und `str`-Bytes ungeprüft,
  `sys_index` im eingeschränkten Modus abgelehnt, ein Blob je Datei.
- `gen_test`: die Bytes des Seeds für jedes Schnipsel (neu erzeugt), die
  Symboltabelle mit `sys_index`, `test_index_run` mit einem Thunk, der
  den Index zurückgibt; die Sandbox-Schnipsel, die hinter ein Array
  griffen, gehen nun durch einen Zeiger, denn die Indexprüfung hielte sie
  zuerst an.
- `run_test` 38: `run_index_trap` mit dem, was die Prüfung gepusht hat.
- `run-safety-test`, `proc-test` und `smp-test` beenden ein Programm bei
  einem Index hinter seinem Array unter `run`, `test`, `start` und auf
  einem Kern.
- Die Beispiele und Lösungen des Kurses behalten ihre Ergebnisse.

## Hinweise aus späteren Runden

- Jeder berechnete Index in `[T; N]` mit `N` über 0 wird geprüft, außer
  der Prüfer beweist ihn; `&a[i]` darf `i` = `N` nehmen. `sys_index` ist
  der achte eingebaute Static.
- Regel: Beide Compiler müssen dieselben Bytes liefern
  (`selfhost-test`), und `kernel/tamxl/tests/gen_test.tmxl` hält die
  Bytes des Seeds für jedes Schnipsel; sie werden bei einer Änderung des
  Codes mit einem Hilfswerkzeug über die Bibliothek des Seeds neu
  erzeugt.
- Ein Bootstrap von vor M42 kennt `sys_index` nicht: mit `-Bootstrap`
  deployen oder nach einem neuen `bootstrap-`-Release.
