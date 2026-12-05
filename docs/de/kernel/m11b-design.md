*Deutsche Fassung von [docs/kernel/m11b-design.md](../../kernel/m11b-design.md); das englische Original ist maßgeblich.*

# M11b-Entwurf – begrenztes Ausführen

M11b fügt eingeschränkten Programmen Speicherbereichsprüfungen hinzu (ADR 0017),
in beiden Compilern, dazu die Trap-Prozedur und die Meldung des Kernels und
eine Prüfung konstanter Indizes zur Übersetzungszeit. Die Grundregeln von M11
gelten; die Sequenzen sind hier festgelegt, damit der Seed und der Port
byte-identisch bleiben.

## Eingebaute Statics

Drei weitere reservierte Namen nach `sys_services`, in dieser Reihenfolge:
`sys_low : u64`, `sys_high : u64`, `sys_trap : u64` (alle null, bss). Regel 6
des eingeschränkten Checkers deckt sie wie die anderen eingebauten Statics ab.
Der Kernel füllt `sys_low` mit `run_base`, `sys_high` mit `run_base +
run_cap` und `sys_trap` mit der Adresse von `run_trap` (seit M85c in `kernel/arch/x86/switch.tmxl`, seine Adresse von `arch_gate_run_trap`); der Host-Harness füllt
`sys_low`/`sys_high` mit Anfang und Ende der Abbildung und `sys_trap` mit einem
zweiten Thunk, der ... zurückgibt (siehe unten).

## Code-Generierung im eingeschränkten Modus (beide Compiler)

- Der Generator erhält ein Flag `sandbox` (Seed: `generate(..., sandbox:
  bool)`, von `run_host` gewählt, wenn `--restricted` angegeben ist, und von
  `compile_kernel` als false; Port: `static gen_sandbox : bool`, vom Runner
  neben `check_restricted` gesetzt).
- Bereichsprüfung der Adresse in `rax` gegen `[sys_low, sys_high)` für einen
  Zugriff von `width` Byte, genau so erzeugt:
  ```
  lea rcx, [rip + sys_low]
  cmp rax, [rcx]
  jb trap
  lea rcx, [rip + sys_high]
  mov rcx, [rcx]
  sub rcx, width          -- width = 1, 2, 4 or 8 (imm32 form 48 83 E9 ib)
  cmp rax, rcx
  ja trap
  ```
  wobei `trap` ein Label je Prozedur ist, am Ende der Prozedur hinter dem
  Epilog gebunden: `lea rcx, [rip + sys_trap]; call [rcx]` (der Trap kehrt
  nie zurück; der `call` lässt den Frame der fehlerhaften Prozedur für den
  Unwinder unversehrt). Enthält eine Prozedur keine Prüfungen, wird der
  Trap-Block nicht erzeugt.
- Wo die Prüfung steht: in `gen_expr` für Ladevorgänge von
  `Field`/`Index`/`Deref`, nach `gen_addr(e)` und vor `load`, mit der Breite
  des geladenen Typs; in `gen_stmt` bei Assign auf einen Place, der kein
  lokaler Name ist, nachdem `pop rcx` `rcx` überschreiben würde – die Prüfung
  läuft also direkt nach `gen_addr(target)`, vor `push rax`, mit der Breite
  des gespeicherten Typs; bei der Zuweisung eines Union-Literals nach
  `gen_addr(place)` mit Breite 16 (8, wenn die Union keinen Payload hat); bei
  `match`/`is`-Subjekten, nachdem die Adresse des Subjekts in `rax` steht, mit
  Breite 16 (8); bei `mem.copy` und `mem.set`, nachdem die Länge in `rax`
  steht und die beiden Zeiger auf dem Stack liegen: Die Prüfung wird zu einer
  Bereichsprüfung `[p, p + n)` für jeden Zeiger:
  ```
  (after gen_expr(len): rax = n)
  mov rdx, rax
  mov rax, [rsp]          -- src for copy, value for set is not a pointer: for set only dst
  check_range(rax, rdx)
  mov rax, [rsp + 8]      -- dst
  check_range(rax, rdx)
  mov rax, rdx
  ```
  mit `check_range(addr, n)`: `lea rcx, [rip + sys_low]; cmp rax, [rcx];
  jb trap; lea rcx, [rip + sys_high]; mov rcx, [rcx]; sub rcx, rdx; jb
  trap (n larger than the buffer); cmp rax, rcx; ja trap`. Ladevorgänge von
  Lokalen, Parametern und Statics über den Namen brauchen keine Prüfung (sie
  sind die eigenen Worte des Programms); `&place` berechnet eine Adresse ohne
  Zugriff und braucht keine; `sys.write` wird vom Kernel geprüft.
- Port und Seed erzeugen identische Bytes; `jb`/`ja`/`jmp` benutzen wie jeder
  andere Sprung die 32-Bit-Formen.

## Checker (beide Compiler, beide Modi)

Das Indizieren eines Arrays `[T; N]` (ein Static, Lokal, Feld oder Element von
Array-Typ) mit einem konstanten Index `i >= N` ergibt „index i is out of range
for [T; N]“ in der Zeile des Index. Das Indizieren über Zeiger wird nicht
geprüft.

## Kernel

- `run.tmxl`: füllt die drei neuen Slots (`sys_low`, `sys_high`, `sys_trap`,
  wie `sys_services` über den Namen gefunden, der Trap-Slot mit dem Wort eines
  Statics vom Prozedurtyp, das `run_trap` hält). Der Trap wird durch einen
  `call` mit der fehlerhaften Adresse in `rax` erreicht, daher ist `run_trap`
  eine asm-Prozedur, die die Adresse und das Ergebnis festhält und genau wie
  bei einem Fault über `run_ctx` zurückspult:

  ```
  asm proc run_trap()
      lea rcx, [rip + run_fault_addr]
      mov [rcx], rax
      lea rcx, [rip + run_outcome]
      mov qword [rcx], 3
      lea rcx, [rip + run_ctx]
      mov rsp, [rcx]
      jmp [rcx + 8]
  end
  ```

  (`run_fault_addr` und `run_outcome` sind die vorhandenen `u64`-Statics;
  `RUN_BOUNDS` ist 3; `run_program` löscht `run_active`, nachdem `run_call` (seit M85c `arch_run_call`)
  zurückgekehrt ist, was über `.recover` geschieht.) Die Shell gibt `fault:
  bounds at 0x<addr>` aus.
- `scripts/run-safety-test.ps1` erhält `oob.tmxl` (schreibt über einen Index weit
  außerhalb eines Static-Arrays) und erwartet `fault: bounds at 0x...` und
  danach `version`; `dev-test.ps1` bleibt unverändert (`test` ist
  uneingeschränkt).

## Host-Harness

`host.rs` füllt `sys_low` und `sys_high` mit Anfang und Ende der Abbildung und
`sys_trap` mit einem zweiten Thunk `0F 0B` (`ud2`): Der Harness kann nicht
zurückspulen, daher beendet eine Grenzverletzung den Host-Prozess mit einem
Fault wegen ungültiger Instruktion. Host-Tests prüfen deshalb nur die erzeugten
Bytes und führen eingeschränkte Programme aus, die in den Grenzen bleiben; das
Verhalten außerhalb des Bereichs wird auf TamXOs durch das Safety-Skript
geprüft.

## Tests und Doku

- Seed: Codegen-Tests für die exakten Sequenzen (Laden, Speichern,
  Union-Literal, `match`-Subjekt, `mem.copy`, `mem.set`, der Trap-Block einmal
  je Prozedur, kein Block ohne Prüfungen), ein Host-Test, der ein
  eingeschränktes Programm ausführt, das in den Grenzen bleibt und seinen Wert
  zurückgibt, Sema-Tests für die Regel zu konstanten Indizes; `cargo test`;
  das Kernel-Image bleibt bis auf die drei bss-Statics (+24, Ausrichtung wie
  zuvor) unverändert.
- Port: Bytes aus `gen_test.tmxl` vom Seed, `check_test.tmxl`, `run_test.tmxl` (das
  Sandbox-Flag wird von `run_program(..., true)` gesetzt), der Differenzvergleich
  in beiden Modi (eine eingeschränkte Wurzel hinzufügen).
- Handbuch: `codegen.md` (die Sandbox-Sequenzen), `checker.md` (die
  Indexregel, Regel 6 erweitert), `tooling.md` (`fault: bounds`),
  `declarations.md` (sechs Built-ins), `overview.md`; Lektion 15 erhält einen
  Absatz; die deutschen Seiten folgen.

## Ergebnis

Wie festgelegt umgesetzt, mit diesen Anpassungen: Für keinen Place, der ein
einfacher Name ist (Lokal, Parameter oder Static), wird eine Prüfung erzeugt,
nicht nur für Lokale; `match`, `is` und die is-Bindung prüfen ihr Subjekt
einmal, mit der Größe der Union, vor dem Tag-Vergleich; `mem.copy` prüft die
Quelle vor dem Ziel. Die Trap-Prozedur schreibt die Statics `run_fault_addr_`
und `run_outcome_` (die Namen ohne den Unterstrich sind ihre Getter). Der
Host-Harness führt Programme auf einem eigenen Stack von 8 MiB am Ende der
Abbildung aus, sodass lokale Arrays auch dort im geprüften Bereich liegen. Beide
Compiler stimmen bei allen Wurzeln mit und ohne Sandbox-Flag überein.

Ein Fund änderte die Aussagen von ADR 0017: Die Grenz-Slots, der Stack mit
seinen Rücksprungadressen und der Code liegen im geprüften Bereich, sodass ein
Schreibzugriff im Bereich die Grenze erweitern oder den Kontrollfluss umlenken
kann und ein Programm, das darauf angelegt ist auszubrechen, es kann. Die
Prüfungen machen `run` daher robust gegen Fehler, sind aber keine Verteidigung
gegen ein feindliches Programm; die Slots und den Code aus dem Bereich zu
nehmen, indirekte Aufrufziele zu prüfen und Rücksprungadressen zu schützen ist
offene Arbeit.
