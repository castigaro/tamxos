*Deutsche Fassung von [docs/kernel/m11-design.md](../../kernel/m11-design.md); das englische Original ist maßgeblich.*

# M11-Entwurf – sicheres Ausführen

M11 lässt `run` Faults und Endlosschleifen überleben, prüft Run-Programme in
einem eingeschränkten Modus und gibt ihnen einen Ausgabekanal (ADR 0016). Die
Compiler ändern sich wie immer im Gleichschritt; der Kernel-Teil ist das
Run-Modul, zwei Hooks und die Shell.

## Sprache und Compiler (Seed: Agent A; Port: Agent B)

- Intrinsic `sys.write(p: @u8, n: u64) -> u64`: ein dritter Namensraum `sys` neben
  `cpu` und `mem` (Verdeckungsregel wie bei den anderen). Die Übersetzung, genau:
  `gen_expr(p)`; `push rax`; `gen_expr(n)`; `push rax`; `lea rax, [rip +
  sys_services]` (ein rip-Fixup auf das eingebaute Static); `mov rax, [rax]`;
  `call rax`; `add rsp, 16`. Das Ergebnis steht wie bei jedem Aufruf in `rax`.
- Eingebautes Static `sys_services : u64`, in `collect_statics` hinter
  `kernel_end` angehängt (reservierter Name wie bei den anderen beiden), mit null
  initialisiert (bss). Der Code-Generator löst `Sym::Static` dafür wie für jedes
  Static auf; der Host-Harness und der Kernel füllen den Slot nach dem Laden.
- Eingeschränkter Modus: Der Checker erhält ein Flag (Seed `check_with(prog, dir,
  require_entry, restricted)`, Port `static check_restricted : bool`, vom Aufrufer
  vor `check_program` gesetzt). Mit dem Flag sind diese Fälle Fehler mit den
  Texten wörtlich: `trust` → „trust is not allowed in a run program“ (in der
  Zeile des `trust`); ein Zeigertyp mit dem Space `port`, `mmio` oder `phys`, wo
  immer ein Typ aufgelöst wird → „port@, mmio@ and phys@ are not allowed in a run
  program“ (in der Zeile der Verwendung des Typs); ein `asm proc` → „asm
  procedures are not allowed in a run program“ (in der Zeile der Prozedur); ein
  `handler` → „handlers are not allowed in a run program“; jedes `cpu.*`-Intrinsic
  außer `cpu.pause` → „cpu intrinsics are not allowed in a run program“ (in der
  Zeile des Aufrufs); jeder Name, der zu `handler_stubs`, `kernel_end` oder
  `sys_services` aufgelöst wird (lesen, schreiben, `&`) → „the built-in statics
  are not available in a run program“ (in der Zeile des Namens, geprüft dort, wo
  der Name aufgelöst wird, bevor sein Typ festgehalten wird); ein anderes
  Ganzzahl-Literal als 0 an einer Zeigerstelle, auch in Static- und
  Konstanten-Initialisierern → „integer literals cannot become pointers in a run
  program“ (in der Zeile des Literals, vor der bestehenden Regel für Prozeduren).
  `mem.copy`, `mem.set`, `sys.write`, `embed` und `secret` bleiben erlaubt. Die
  Prüfungen geschehen dort, wo das Konstrukt geprüft wird, vor seinen anderen
  Regeln (sodass ein eingeschränktes Programm mit `trust` die Einschränkung meldet,
  nicht einen Typfehler darin).
- Kommandozeile des Seeds: `tamxlc check --restricted <file>` und `tamxlc run
  --restricted <file>`; der Host-Harness füllt `sys_services` mit der Adresse eines
  Thunks, den er in die freien 4096 Bytes der Abbildung schreibt (`31 C0 C3`: `xor
  eax, eax; ret`), sodass `sys.write` dort 0 zurückgibt und nichts ausgibt. Die
  Host-Tests des Seeds führen ein Programm aus, das `sys.write` aufruft und 0
  zurückbekommt.
- Tests: Sema-Tests des Seeds für jede eingeschränkte Regel (ohne das Flag
  akzeptiert, mit ihm abgelehnt) und für die Signatur von `sys.write`; ein
  Host-Test für die Bytes der Übersetzung und den Thunk; im Port `check_test.tmxl`,
  `gen_test.tmxl` (Bytes aus dem Seed), `run_test.tmxl` (eingeschränkter Modus über
  `run_set_restricted`, siehe unten), die Differenzprüfung.
- Handbuch: `intrinsics.md` (`sys.write`), `tooling.md` (`--restricted`, was `run`
  auf TamXOs tut: eigener Stack, Faults, das Zeitlimit, die Ausgabe),
  `checker.md` (die eingeschränkten Regeln und Texte), `codegen.md` (die
  Übersetzung, das eingebaute Static), `declarations.md` (das dritte Eingebaute),
  `overview.md`; die deutschen Seiten folgen.

## Kernel (Agent C)

### Hooks

- `kernel/arch/x86/exceptions.tmxl`: `static exception_recover : proc(@IrqFrame) -> bool in
  irq = exception_recover_unset`; `exception_report` ruft ihn zuerst auf und kehrt
  zurück, wenn er mit true antwortet (der Handler kehrt dann zurück, und das
  `iretq` des Stubs setzt im angepassten Frame fort). Alles andere bleibt.
- `kernel/arch/x86/pit.tmxl`: `static pit_watchdog : proc(@IrqFrame) in irq =
  pit_watchdog_unset`, vom Tick-Handler nach dem Zählen und vor dem EOI
  aufgerufen.

### Run-Modul (`kernel/tamxl/run.tmxl`)

- Layout des Laufpuffers: der Blob am Anfang, dahinter das bss des Programms, ein
  Wächter von 4096 Bytes und der Stack des Programms von `RUN_STACK_SIZE` (1 MiB)
  am oberen Ende des Puffers; `run_program` lehnt ein Programm ab, dessen Blob +
  bss + Wächter + Stack den Puffer übersteigen („the program needs N bytes, the
  run buffer holds M“).
- `record RunContext kernel_rsp: u64 recover_rip: u64 stack_top: u64 end` in
  `static run_ctx`, und die Asm-Prozedur, die das Programm aufruft:

  ```
  asm proc run_call(entry: u64) -> u64
      push rbx
      push rbp
      push r12
      push r13
      push r14
      push r15
      lea rcx, [rip + run_ctx]
      mov [rcx], rsp
      lea rax, [rip + .recover]
      mov [rcx + 8], rax
      mov rax, [rsp + 56]
      mov rsp, [rcx + 16]
      call rax
      lea rcx, [rip + run_ctx]
      mov rsp, [rcx]
      pop r15
      pop r14
      pop r13
      pop r12
      pop rbp
      pop rbx
      ret
  .recover:
      pop r15
      pop r14
      pop r13
      pop r12
      pop rbp
      pop rbx
      ret
  end
  ```

  (`[rsp + 56]` ist das Argument nach sechs Pushes und der Rücksprungadresse; die
  TamXL-Konvention übergibt es auf dem Stack.) `run_program` setzt
  `run_ctx.stack_top` auf das auf 16 Bytes ausgerichtete obere Ende des Puffers,
  füllt `sys_services` (gefunden über `gen_symbol_name`/`gen_symbol_value`: Der
  Slot enthält die Adresse von `run_write`), setzt `run_active <- true`,
  `run_deadline <- arch_ticks() + RUN_TIME_LIMIT` (1000 Ticks = 10 s), ruft
  `run_call(base)` (seit M85c `arch_run_call` in `kernel/arch/x86/switch.tmxl`) auf, löscht `run_active` und meldet: Ergebnis, Fault
  (`run_fault_vector`, `run_fault_error`, `run_fault_rip`, `run_fault_addr` bei
  Seitenfehlern) oder Timeout (`run_outcome`: `RUN_OK`, `RUN_FAULT`,
  `RUN_TIMEOUT`).
- `run_recover(f)`: Wenn `run_active` gilt und `f.rip` in `[run_base, run_base +
  run_cap)` liegt: den Fault festhalten (Vektor, Fehlercode, rip, `cpu.cr2()` bei
  Vektor 14), `run_outcome <- RUN_FAULT` setzen, `run_active` löschen, den Frame
  anpassen (`f.rip <- run_ctx.recover_rip`, `f.rsp <- run_ctx.kernel_rsp`,
  `f.rflags <- f.rflags | 0x200`) und true zurückgeben; sonst false. Die
  Callee-saved-Register kommen über die Pops bei `.recover` zurück, sodass die
  Registerfelder des Frames keine Änderung brauchen.
- `run_watchdog(f)`: Wenn `run_active` gilt, `arch_ticks() >= run_deadline` ist und
  `f.rip` im Laufpuffer liegt: `run_outcome <- RUN_TIMEOUT`, `run_active`
  löschen, den Frame ebenso anpassen. Ein Programm, das in einem
  Kernel-Dienstaufruf steckt, wird beim nächsten Tick abgebrochen, der es in
  seinem eigenen Code antrifft.
- `run_write(p: @u8, n: u64) -> u64`: die Kernel-Seite von `sys.write`; akzeptiert
  nur `[p, p + n)` innerhalb des Laufpuffers (sonst gibt es 0 zurück), begrenzt
  `n` auf 65536 und leitet an `static run_output : proc(@u8, u64) =
  run_output_unset` weiter (die Shell setzt es auf den Schreib-Hook der Sitzung).
- `run_program(root, len, restricted: bool)` führt den Checker mit
  `check_restricted <- restricted` aus (und setzt es danach zurück); der
  Shell-Befehl `run <file>` übergibt true, der neue Befehl `test <file>` übergibt
  false für die eigenen Tests des Kernels (sie benutzen `trust`, Hardware-Spaces
  und `cpu`-Intrinsics, weil sie Kernel-Module testen); Fault-Wiederherstellung
  und Zeitlimit gelten für beide. `check` und `build` bleiben uneingeschränkt.
- `main.tmxl` installiert die Hooks nach `run_set_buffer`:
  `exception_recover <- run_recover`, `pit_watchdog <- run_watchdog`.

### Shell

- `run <file>` und `test <file>` (gleiche Mechanik, `test` uneingeschränkt): Vor
  dem Aufruf `run_output <- s.write`-artige Weiterleitung (eine Prozedur, die an
  den Ausgabe-Hook der aktuellen Shell anhängt); danach `result: N` oder `fault:
  #PF at 0x... (address 0x...)` (Vektornamen für 0, 6, 13, 14, andere als `#<n>`)
  oder `timeout after 10 s`. Ausgabe, die das Programm schrieb, erscheint vor der
  Ergebniszeile.
- Der `help`-Text von `run` erwähnt die Grenzen.

### Test (`scripts/run-safety-test.ps1`, Agent C)

Lädt vier Programme unter `tests/run/` auf die Disk hoch (vom Skript in einem
Staging-Verzeichnis erstellt, nicht im Kernel-Baum des Repositorys): `hello.tmxl`
(schreibt „hello from TamXOs\n“ mit `sys.write` und gibt 7 zurück), `fault.tmxl`
(dereferenziert einen Nullzeiger, nachdem es „before\n“ geschrieben hat),
`loop.tmxl` (läuft endlos), `forbidden.tmxl` (benutzt `trust`); führt jedes mit `run`
über SSH aus und erwartet: den Hello-Text und `result: 7`; `before` und `fault:
#PF`; `timeout after 10 s` innerhalb von etwa 12 s; den Text des
Einschränkungsfehlers. Nach jedem muss `version` noch antworten. Das Skript tritt
der Server-Suite bei; `dev-test.ps1` wechselt für die Tests des Kernels zu `test
<file>` (sie sind Kernel-Code und benutzen `trust`), und alle 34 müssen weiter
bestehen.

## Kurs (Agent D, nach A)

Lektion 15 „Ausgabe und Grenzen“: `sys.write`, was bei einem Fault und einem
Timeout geschieht (mit den echten Shell-Texten), der eingeschränkte Modus und die
Fehlertexte, warum die Sandbox bei den Grenzen aufhört, und ein kleines,
interaktiv wirkendes Programm, das eine Tabelle ausgibt; drei Übungen mit
Lösungen. Die README und der Anhang folgen; die deutschen Seiten folgen.
