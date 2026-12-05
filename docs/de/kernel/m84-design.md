# M84 – Das Ziel in beiden Compilern (1.5.0)

Die erste Runde der [Roadmap 8](../roadmap8.md): Jeder Build nennt die
Maschine, für die er ist, und beide Checker weisen zurück, was dieser
Maschine fehlt. Die Entscheidung ist ADR 0119; die Regeln der Sprache
stehen in [checker.md](../language/checker.md#ziele) und
[tooling.md](../language/tooling.md).

## Dateien

| Datei | Enthält |
| --- | --- |
| `seed/src/target.rs` | `Target` (`X86_64`, `Aarch64`), `Target::parse`, `Target::name`, `no_code_generator` |
| `seed/src/lang/sema.rs` | das `target` des Checkers, `check_for`, `check_kernel_for`, `X86_ONLY_CPU`, `x86_only` und die Absagen |
| `seed/src/build.rs` | `[kernel] target` in `produce`, `--target` in `run_host` |
| `seed/src/manifest.rs` | `string_or` für optionale Zeichenketten |
| `kernel/tamxl/check.tmxl` | `check_target`, `TARGET_X86_64`, `TARGET_AARCH64`, `target_name`, `ck_x86_only` und die Absagen |
| `kernel/tamxl/build.tmxl` | `build_target`, `build_read_kernel`, `build_check_only` |

## Das Ziel

- Ein Manifest ohne `[kernel] target` zielt auf `x86_64`; ein anderer
  Name als `x86_64` oder `aarch64` ergibt „unknown target 'arm64'; use
  x86_64 or aarch64“.
- `tamxlc check --target aarch64` prüft für aarch64 und gibt `checked for
  aarch64: …` aus; `tamxlc run --target aarch64` hört nach der Prüfung mit
  „no code generator for aarch64 yet; this build only checks“ auf.
- Ein Manifest-Build für aarch64 liest nur `[kernel]`: Er lädt die
  Quellen, prüft sie als Kernel (Gleitkomma verboten) für das Ziel und
  hört mit derselben Meldung auf. Der Compiler in TamXL tut dasselbe in
  `build_check_only`, sodass ein TamXOs, das ein ARM-Manifest baut,
  meldet, was der Seed meldet.
- Auf TamXOs bleiben `check` und `run` der Shell bei x86-64; sie haben
  kein `--target`.

## Die Absagen

An den Stellen, an denen der eingeschränkte Modus seine Konstrukte
zurückweist, nach dessen Regeln:

- der Typ eines Zeigers in `port@` oder `guest@`, in der Zeile seiner
  Verwendung;
- ein `asm proc` oder ein `handler`, in seiner Zeile;
- `cpu.lgdt`, `cpu.lidt`, `cpu.invlpg`, `cpu.cr2`, `cpu.cr3`,
  `cpu.set_cr3`, `cpu.rdtsc`, `cpu.rdmsr` und `cpu.wrmsr`, nachdem der
  Name gefunden ist, in der Zeile des Aufrufs (in TamXL die
  Intrinsic-Nummern `INTR_LGDT` bis `INTR_WRMSR`).

Die Meldung lautet `<was> x86-64 only; this build targets aarch64`.
`cpu.hlt`, `cpu.cli`, `cpu.sti` und `cpu.pause` bleiben, denn AArch64 hat
`wfi`, die DAIF-Maske und `yield`. `mmio@` und `phys@` bleiben ebenfalls.

## Für später

- Der Codegenerator bleibt bis M87 ein Stück; dort gibt der
  AArch64-Emitter der Aufteilung in Absenkung und Emitter die Form.
- Atomics nur auf 8-Byte-ausgerichteten Feldern: mit M87.
- `tamxlc check --target aarch64` scheitert heute an einer Kernel-Datei
  am ersten x86-Teil, den es erreicht, oft `domain.tmxl` mit seinem MSR;
  M85 teilt den Kernel so, dass portable Dateien durchkommen.

## Tests

- `seed/src/target.rs`: beide Namen, ein falscher, der Standard.
- `seed/src/lang/sema_tests.rs` `aarch64_refuses_what_only_x86_64_has`:
  jede Absage in ihrer Zeile, die portablen Intrinsics sowie `mmio@` und
  `phys@` angenommen, der eingeschränkte Modus meldet sich zuerst.
- `seed/src/build.rs` `an_aarch64_manifest_checks_its_kernel_and_stops`:
  das Ende nach sauberer Prüfung, eine Absage aus dem Kernel, ein
  falscher Name.
- `kernel/tamxl/tests/check_test.tmxl` 5201 bis 5211: die Fälle des
  Seeds im Compiler in TamXL.
- Ohne die Absage für `port@` scheitert der Test jedes der beiden
  Compiler.
- Stufe 1 mit `selfhost-test` auf `tamxos-next`: das auf TamXOs gebaute
  Image gleicht dem des Seeds Byte für Byte.

## Hinweise aus späteren Runden

- M86b (1.7.1, ADR 0128): `asm proc` wird für aarch64 nicht mehr
  abgewiesen; beide Checker assemblieren seinen Rumpf im Dialekt aus
  [asm-a64.md](../language/asm-a64.md) und melden seine Fehler.
