# Tooling

TamXL has two compilers that accept the same language and report the same
errors: the seed compiler `tamxlc`, written in Rust, which runs on the
developer machine and in the Docker build, and the compiler in TamXL,
which is part of the kernel and is driven from the TamXOs shell. Both
produce the same image byte for byte. This page describes their commands,
the build manifest `tamxos.toml`, the host tests and the editor support.

## tamxlc on the developer machine

Each release since 1.19.0 carries `tamxlc` ready: `tamxlc-windows.zip`
and `tamxlc-linux.zip` hold the program, `lib/` and the course's
examples. Run it from that folder, since a `use` path with a leading
slash starts at the working directory: `tamxlc run
examples/01-first-program.tmxl`.

`tamxlc` lives in `seed/` and needs only Rust (standard library, no crates).
Run it from `seed/` through cargo or as `seed/target/release/tamxlc`:

```
cd seed
cargo test                                          # all seed tests, no QEMU
cargo run --release -- build ../tamxos.toml         # boot code + kernel -> build/
cargo run -q --release -- check ../kernel/tests/pci_test.tmxl
cargo run -q --release -- run ../kernel/tests/pci_test.tmxl
```

| Command | Effect |
| --- | --- |
| `tamxlc build <manifest.toml> [--out <dir>] [--no-kernel]` | assembles stage 1 and stage 2, writes the `[generated]` files, compiles the kernel with the boot entry stub and writes the disk image, the map and the listing into `<dir>` (default `build`); with an `[efi]` section also the UEFI loader |
| `tamxlc check [--restricted] [--target <name>] <file.tmxl>...` | parses, checks and generates code with the host entry stub for the given root files and everything they use; does not run anything; `kmain` is optional |
| `tamxlc run [--restricted] [--target <name>] <file.tmxl>...` | like `check`, then loads the code into executable memory of the `tamxlc` process, fills the built-in slots, calls `kmain(0)` on a stack of its own and prints `result: N`; for aarch64 it runs the code in QEMU |
| `tamxlc build --target wasm32 <file.tmxl>... [-o <file.wasm>] [--unrestricted] [--stack <KiB>]` | checks a program for WebAssembly in the restricted mode of `start` and writes its module with the sandbox checks, by default `build/<file>.wasm` with a stack of 1024 KiB; `--unrestricted` checks and generates as `test` does (ADR 0158, proposed, [wasm-design.md](../kernel/wasm-design.md)) |

- `--no-kernel` builds an image with the boot code alone ("note: building
  without a kernel"). The Docker build passes extra flags through the
  `MYC_FLAGS` build argument.
- `check` and `run` accept `--listing`, which prints the generated code to
  standard error.
- `--target x86_64` (the default) or `--target aarch64` names the machine
  the program is checked for ([checker.md](checker.md#targets), ADR 0119);
  for aarch64 `check` generates AArch64 code and prints `checked for
  aarch64: …, image H` with a hash of the image, as the shell's `check
  --target aarch64` does on TamXOs (ADR 0131), and `run` runs it in QEMU's `virt` machine (ADR 0130):
  `TAMXLC_QEMU` names `qemu-system-aarch64`, else the path or, on
  Windows, `C:\Program Files\qemu` is searched. A failed index check, a
  failed sandbox check, a division by zero and every other exception
  end the run with a fault message.
- `--target wasm32` exists only in the seed (ADR 0158, proposed): `check`
  generates the module and prints `checked for wasm32: …, module N
  bytes`, `build` writes it, and `run` is refused, since a module runs in
  a browser or in Node: `node scripts/wasm/run.mjs <file.tmxl>` builds it
  unrestricted from the repository's root, answers every service with 0
  as `run` does and prints `result: N`. The checker refuses for it what
  a module cannot have, such as `asm proc`, `mmio@` and every `cpu`
  intrinsic but `cpu.pause`; the design page
  [wasm-design.md](../kernel/wasm-design.md) has the list and the
  interface to the runtime.
- `--restricted` checks in the restricted mode that `run` on TamXOs uses:
  no `trust`, no `port@`, `mmio@` or `phys@` types, no `asm proc`, no
  `handler`, no `cpu` intrinsic but `cpu.pause`, no use of the built-in
  statics `handler_stubs`, `kernel_end`, `sys_services`, `sys_low`,
  `sys_high` and `sys_trap`, and no integer literal but 0 as a pointer,
  not even in initializers ([checker.md](checker.md#restricted-mode)) –
  and generates the code with the sandbox checks of `run`
  ([codegen.md](codegen.md#sandbox-checks)). A program meant for `run`
  can be tried here first. Without the flag `check` and `run` are
  unrestricted and unchecked, as `test` on TamXOs is.
- `run` maps the blob, the bss, 4096 spare bytes and a stack of 8 MiB,
  writes the thunks `xor eax, eax; ret` and `ud2` into the spare bytes,
  stores the first in `sys_services`, so `sys.write` prints nothing on the
  developer machine and returns 0 ([intrinsics.md](intrinsics.md#sys)),
  the start and the end of the mapping in `sys_low` and `sys_high` and
  the `ud2` thunk in `sys_trap`, and calls `kmain(0)` on the stack at the
  end of the mapping, so the program's locals lie inside the checked
  range as on TamXOs. The harness cannot unwind: a failed sandbox check
  ends the `tamxlc` process with an illegal-instruction fault, and so does
  any other fault in the program; there is no time limit.
- Errors are printed as `error: file:N: message` and end `tamxlc` with exit
  code 1; a wrong command line prints the usage and exits with 2. `run`
  exits with the result, capped at 100, so 0 means success.

Output of a successful build:

```
kernel: N procedures, N statics, text N bytes, blob N bytes, bss N bytes, N trust casts
checker: N frame@ pointers handed to mem@ parameters
checker: N arena pointers handed to mem@ parameters
wrote build/tamxos.img (N bytes: stage1 512, stage2 8 sectors, kernel N sectors)
```

Each `checker:` line appears only when its count is not zero: the
`frame@` pointers and the arena pointers handed to `@T` parameters, and
a third line for the hand-overs of secret values
([checker.md](checker.md#how-it-reports)).

`check` and `run` print `checked: N procedures, N statics, text N bytes,
N trust casts`. The statics include the eight built-ins. `build` also
prints `checker: N index checks, N indexes proven in range`. Under `tamxlc
run` a failed index check ends the command with `error: fault: index <i>
out of range <n> at <file>:<line>` and exit code 1. A manifest with a
`[generated]` section first prints one `generated <path> from <VAR> (N bytes)`
line per file.

`cargo test` runs the encoder, assembler, parser, checker, code generator
and host-execution tests of the seed on Windows and Linux.

## tamxos.toml

The manifest is a small TOML subset: `[section]` headers, `key = value`
lines, values that are strings in double quotes, integers (decimal or `0x`,
with `_`) or lists of strings, and `#` comments. Paths are relative to the
manifest's directory.

```
[image]
out = "tamxos.img"
stage1 = "boot/stage1.asm"
stage2 = "boot/stage2.asm"
stage2_sectors = 8

[kernel]
load_address = 0x100000
entry = "kmain"
stack_size = 65536
sources = ["kernel/arch/x86/root.tmxl"]

[efi]
out = "tamxos.efi"
loader = "boot/uefi.asm"
```

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `image.out` | string | required | image file name; its stem names the `.map` and `.lst` files |
| `image.stage1`, `image.stage2` | string | required | boot code, assembled at `0x7C00` and `0x7E00` |
| `image.stage2_sectors` | integer | 8 | sectors reserved for stage 2 |
| `kernel.load_address` | integer | `0x100000` | address the kernel runs at; absolute data addresses are computed from it |
| `kernel.stack_size` | integer | 65536 | size of the boot stack behind the bss |
| `kernel.target` | string | `"x86_64"` | the machine, `x86_64` or `aarch64` (ADR 0119); a build for aarch64 reads `image.out`, `image.loader` and `image.base` instead of the stages and `[efi]` (ADR 0132) |
| `image.loader` | string | required for aarch64 | the aarch64 loader, assembled at `image.base`; its label `kernel` must be `kernel.load_address`, its label `image_size` takes the image's size with the kernel's bss and stack |
| `image.base` | integer | required for aarch64 | the address the image runs at, `0x40200000` in QEMU's `virt` machine |
| `kernel.sources` | list of strings | required | root files; the compiler on TamXOs takes exactly one |
| `kernel.entry` | string | – | not read; the entry is always `kmain` |
| `[generated]` | `"path" = "VAR"` | – | before compiling, writes the hex-decoded value of `VAR` to `path` |
| `efi.out` | string | required in `[efi]` | file name of the UEFI loader, a PE32+ application with the kernel inside it, written next to the image |
| `efi.loader` | string | required in `[efi]` | loader source, assembled at `0x1000` in 64-bit mode; it must define `efi_main`, `kernel_offset`, `kernel_size` and `kernel_memory` |

A `[generated]` variable is taken from the process environment, else from
the untracked `.env` next to the manifest. TamXOs's own manifest no longer
has the section: since M15 the kernel reads its keys at boot, and the image
carries none (ADR 0021).

The `[efi]` section is optional (M19, ADR 0029). With it, `build` also
writes the loader under `efi.out`, adds its symbols to the map as
`efi.<name>` and its listing to the listing, and the summary line ends
with `and tamxos.efi (N bytes)`. A missing loader file is reported as
`[efi] loader <path> does not exist`. Without the section there is no
second output.

## The compiler on TamXOs

The compiler in TamXL (`kernel/tamxl/`) is a port of the seed with the
same procedures, decision order and error texts (ADR 0011). The shell runs
it on files of the TamFS disk with the rights of the logged-in user
([files.md](../guide/files.md#permissions) of the user guide), so a source
the user may not read is reported as `cannot read <file>`. File names are
paths relative to the shell's working directory, or absolute with a
leading `/`, such as `kernel/tests/pci_test.tmxl` for `tam`, whose home is
`/`; `use` and `embed` resolve relative to the using file. Files reach the
disk with `scp`, `sftp` or `write`.

| Command | Effect | Prints |
| --- | --- | --- |
| `parse <file>` | lexes and parses the file and everything it uses | `parsed F files: T tokens, N nodes, R records, C consts, S statics, P procs` |
| `check <file>` | parses and checks; `kmain` is required | `checked: P procedures, S statics, T trust casts` and the `checker:` lines of `tamxlc build` |
| `build <manifest>` | the whole build of `tamxlc build`: boot code, kernel, image and, with `[efi]`, the UEFI loader | `kernel: ...`, the `checker:` lines and `wrote tamxos.img (...) and tamxos.efi (N bytes)` |
| `install <image>` | copies an image into the boot area of the disk; admins only | `installed tamxos.img: N sectors; the next boot runs it` |
| `run <file>` | checks a host-style program in restricted mode, compiles it and runs it inside the kernel on its own stack | `checked: ...`, the program's output, then `result: N`, `fault: ...` or `timeout after 10 s` |
| `test <file>` | like `run`, but checked unrestricted; for the kernel's host tests; admins only | like `run` |

- Every command needs a mounted file system ("no file system") and an
  argument ("usage: check <file>"). A compile error is printed as
  `file:N: message`.
- `install` and `test` answer other users with `install: permission
  denied: for admins only` and `test: permission denied: for admins only`;
  `parse`, `check`, `build` and `run` work for every user.
- `build` writes only the image, under the name in `image.out` relative to
  the working directory: `/tamxos.img` for `tam`, whose home is `/`, and
  with an `[efi]` section the loader under `efi.out` next to it,
  `/tamxos.efi`, byte for byte the same as the seed's. A user
  who may not write there gets `cannot write tamxos.img`. `build` writes no map
  or listing and ignores `[generated]`. A file the kernel embeds
  (`clients/web/index.html`) is read from the disk or, when the disk lacks
  it, from the running kernel's own copy.
- `install` accepts images from 512 bytes to 4 MiB that end their first
  sector with `55 AA`, writes them from sector 0 and marks the boot area as
  written by TamXOs; the next boot runs the installed kernel.
- `run` checks the program in restricted mode
  ([checker.md](checker.md#restricted-mode)): no `trust`, no `port@`,
  `mmio@` or `phys@` types, no `asm proc`, no `handler`, no `cpu`
  intrinsic but `cpu.pause`, no use of the built-in statics, and no
  integer literal but 0 as a pointer. A violation is reported like any
  compile error, as `file:N: message`, and nothing runs. `run` also
  generates the program with the sandbox checks
  ([codegen.md](codegen.md#sandbox-checks)). `test` skips the restriction
  and the checks and is otherwise the same: many of the kernel's host
  tests use `trust`, hardware spaces or `cpu` intrinsics because they test
  kernel modules. `check` and `build` stay unrestricted.
- Both generate the program with the host entry into a window of its
  own (M49), as large as the RAM rounded up to a power of two, of which
  the kernel maps only what the program uses: the blob at the start with
  the code on read-only, executable pages, the program's bss behind it,
  a guard of 4096 bytes, and the program's own stack of 1 MiB at the top
  of the window, with nothing mapped below it. A program whose blob,
  bss, guard and stack exceed the window is "the program needs N bytes,
  the run buffer holds M"; one whose memory the RAM cannot give is "not
  enough memory for the program's N bytes". The kernel patches the absolute
  addresses, zeroes the bss, stores the address of its output procedure in
  `sys_services`, the start and the end of the window in `sys_low` and
  `sys_high` and the address of its trap procedure `run_trap` in
  `sys_trap`, saves a return context and calls `kmain(0)` on the
  program's stack with interrupts enabled. The program has its own
  statics and no way to name the kernel's.
- Output: `sys.write(p, n)` appends the bytes to the session, at most
  65536 per call, when `[p, p + n)` lies inside the run buffer; any other
  range is refused with 0 ([intrinsics.md](intrinsics.md#sys)). The shell
  shows the output as it arrives, writes a line feed as CR LF, stops
  after 64 KiB per run with `[output truncated]`, and prints the result
  line after a line break when the output did not end with one.
- Faults: an exception whose faulting instruction lies in the run buffer
  unwinds to the saved context instead of halting. The shell prints
  `fault: #PF at 0x... (address 0x...)` – the vector as `#DE` (0), `#UD`
  (6), `#GP` (13), `#PF` (14) or `#<n>`, the faulting instruction's
  address, and for a page fault the address accessed – and the kernel
  goes on. An exception elsewhere, in the kernel or in a kernel service
  the program called, still reports and halts the whole kernel.
- Bounds: a failed sandbox check calls `run_trap`, which unwinds the same
  way; the shell prints `fault: bounds at 0x...` with the address that
  failed the check, and the kernel goes on.
- Index: a failed index check (M42) calls `run_index_trap`, which unwinds
  the same way; the shell prints `fault: index <i> out of range <n> at
  <file>:<line>`, in restricted and unrestricted programs alike, and
  the kernel goes on. A process started with `start` ends with that line
  in its log, and `ps` shows `index`.
- Time limit: a program runs for at most 10 seconds (1000 timer ticks). A
  timer tick that finds the program in its own code after the limit
  unwinds it the same way, and the shell prints `timeout after 10 s`; a
  program caught inside a kernel service call is stopped at the next tick
  that finds it in its own code.
- The sandbox: the restriction takes away privilege (ADR 0016), and the
  checks keep every access through a place, `mem.copy` and `mem.set`
  inside the run buffer (ADR 0017), so an index out of range ends the
  program with `fault: bounds` instead of writing over the kernel. Its
  limit: the checks bound memory, not objects. An index that lands on
  another of the program's objects inside the run buffer – another array,
  its stack, its code or the slots `sys_services`, `sys_low`, `sys_high`
  and `sys_trap` themselves – is not caught; object bounds need slices, a
  later round of the language. A program that
  overwrites its own control data with such an index – the slots
  `sys_high` or `sys_trap`, a return address on its stack, a procedure
  value, or its code – can switch the checks off and then reach any
  address. The checks therefore protect the development loop against
  mistakes, not against a hostile program. Since M16 every user may `run`
  programs while only admins may `install` a kernel or `test` unrestricted
  code, so such a program is a way for any user to reach the kernel's
  rights; logins belong only to people trusted with the whole system.
- A file without `kmain` compiles and prints `result: 0`, on both
  machines. Over SSH the command runs as an exec request, for example
  `ssh -p 2222 tam@host "run t.tmxl"`: the shell runs that one line and
  ends. The banner and the prompt with the echoed line come before the
  `checked:` line, the output and the result line, and no `bye` follows.

The compiler's tables have fixed capacities, reported as errors when
exceeded: among them 512 source files, 512 KiB of source per file, 131072
tokens per file, 786432 syntax nodes, 32768 distinct names, 2 MiB of string
data, 4 MiB for the kernel blob and 4 MiB and 128 KiB for the image. The
design page of the compiler lists every table with its peak use
([m6b-design.md](../kernel/m6b-design.md)).

## Host tests

A host test is a TamXL program that exercises kernel modules without
hardware and reports through its result.

- It lives in a `tests/` directory under `kernel/` and is named
  `*_test.tmxl`.
- It uses the modules under test with relative paths and declares
  `proc kmain(u: u64) -> u64 in boot`.
- It returns 0 when every check passes and a distinct non-zero number for
  the first failed check, so the number identifies the failure.
- It must not touch ports or device memory. Tests replace hardware with
  static arrays (`desktop_test.tmxl` draws into `trust mmio@u32 &pixels[0]`)
  and stand-in modules (`pmm_stub.tmxl`), and they point the kernel's hook
  statics at capturing procedures (`shell_test.tmxl`).

```
-- Host test of the address that pcicfg.tmxl writes to port 0xCF8.
use "../pcicfg.tmxl"

proc kmain(u: u64) -> u64 in boot
    if pci_address(0, 0, 0, 0) != 0x80000000 then return 1 end
    if pci_address(1, 2, 3, 0x3C) != 0x80011300 | 0x3C then return 2 end
    if pci_address(0, 31, 7, 0xFF) != 0x8000FFFC then return 3 end
    return 0
end
```

Running tests:

| Where | How |
| --- | --- |
| developer machine | `cd seed` and `cargo run -q --release -- run ../kernel/tests/pci_test.tmxl`; `result: 0` and exit code 0 mean success |
| TamXOs, one test | `test kernel/tests/pci_test.tmxl` in the shell, as an admin such as `tam` |
| TamXOs, all tests | `scripts/dev-test.ps1` uploads `tamxos.toml`, the boot files and every `.tmxl` under `kernel/` with `scp`, then runs `test` over SSH as `tam` for each test (`-Only <pattern>` selects tests, `-SkipUpload` reuses the uploaded tree, `-Instance next` targets `tamxos-next`) |

Host tests run with `test`, not `run`, because they are kernel code: many
of them use `trust`, hardware spaces or `cpu` intrinsics, which the
restricted mode of `run` rejects. On the developer machine `tamxlc run`
without `--restricted` is the counterpart of `test`.

## Editor support

`editors/vscode/` holds a VS Code extension for TamXL, plain JavaScript
without npm dependencies or a build step. A release since 1.19.0
carries it as `tamxl-vscode.vsix` for `code --install-extension
tamxl-vscode.vsix`:

- highlighting of TamXL and of `asm proc` bodies, and the theme
  "TamXOs Dark" in the colours of the course videos;
- snippets for a program (`kmain`), a host test (`test`) and the usual
  blocks;
- IntelliSense from an index of the declarations of the open file, of the
  files it reaches through `use` and of the other open files: outline,
  workspace symbols, completion (record fields after `x.`, intrinsics after
  `cpu.`, contexts after `in`), hover with the signature and the comment
  above a declaration, go to definition (also on `use` paths) and signature
  help;
- diagnostics from `tamxlc check` on open and save. The extension looks for
  `seed/target/release/tamxlc` in the workspace unless `tamxl.compilerPath`
  names another one; an error in a used file appears on that file.

`editors/vscode/install.ps1` copies the extension into the VS Code
extensions folder of the current user (`-Uninstall` removes it), and
`node --test editors/vscode/test` runs its tests. The details and the
limits of the index are in `editors/vscode/README.md`.

See also: [declarations.md](declarations.md#kmain) · [codegen.md](codegen.md) ·
[style.md](style.md) · `docs/decisions/0011-compiler-in-TamXL.md` ·
`docs/decisions/0016-safe-run.md` · `docs/kernel/m7-design.md` ·
`docs/kernel/m11-design.md`
