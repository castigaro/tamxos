# A WebAssembly target in the seed

The seed compiler `tamxlc` writes a program as a WebAssembly module, so
that a program of TamXOs, unchanged, runs in a browser beside a runtime
that answers its services (ADR 0158). The target exists only
in the seed; the compiler in TamXL knows nothing of it, and no byte of
the x86 or AArch64 output changes. The first programs are the games of
the repository `tamxos-apps`; the runtime is the portal's.

This page holds the design of the target and, in
[The interface](#the-interface), what a runtime has to know: the
imports and exports, the memory, the records it reads, procedure values,
the faults and the services the games call.

## Files

| File | Holds |
| --- | --- |
| `seed/src/target.rs` | `Target::Wasm32`, `parse_cli` for the commands' `--target`; a manifest still takes only x86_64 and aarch64 |
| `seed/src/lang/sema.rs` | what the checker refuses for wasm32, and the aligned word of an atomic as on aarch64 |
| `seed/src/lang/codegen/wasm.rs` | the emitter: the recorded operations of each procedure, their structure into blocks and loops, and the function bodies |
| `seed/src/lang/codegen/mod.rs` | `generate_wasm`; `Output` names the offsets of the statics and blobs |
| `seed/src/wasm/mod.rs`, `code.rs` | the module writer: sections, LEB128, the instructions the emitter uses |
| `seed/src/build.rs`, `main.rs` | `build --target wasm32` and `check --target wasm32` |
| `seed/src/lang/wasm_tests.rs` | the module's interface, the memory's layout, the checker's refusals |
| `scripts/wasm/run.mjs` | the test runner: builds a program, runs `kmain(0)` with every service answering 0 and prints `result: N` |
| `scripts/wasm/run.test.mjs` | small programs under `tamxlc run` and as modules, which must give the same results |

## Commands

```
tamxlc build --target wasm32 <file.tmxl>... [-o <file.wasm>] [--unrestricted] [--stack <KiB>]
tamxlc check --target wasm32 [--restricted] [--listing] <file.tmxl>...
node scripts/wasm/run.mjs [--restricted] [--stack <KiB>] [--print] <file.tmxl>... | <file.wasm>
node --test scripts/wasm/run.test.mjs
```

- `build` runs from the root of the checkout, so that `use
  "/lib/..."` reads the checkout's library as under `tamxlc run`. It
  checks the program in the restricted mode of `start`
  ([checker.md](../language/checker.md#restricted-mode)) and generates
  it with the sandbox checks, as TamXOs starts a program; `--unrestricted`
  checks and generates as `test` and `tamxlc run` do. The module goes to
  `-o`, by default `build/<file>.wasm`, with a stack of 1024 KiB, the
  stack of a program on TamXOs; `--stack` takes 64 to 262144 KiB. It
  prints `wrote <file> (N bytes: P procedures, S statics, memory M bytes
  with a stack of K KiB, heap from 0x…)`.
- `check --target wasm32` checks and generates without writing and prints
  `checked for wasm32: P procedures, S statics, module N bytes, T trust
  casts`; with `--listing` the recorded operations of every procedure.
  `run --target wasm32` is refused, since a module runs in Node or a
  browser.
- The runner builds with `--unrestricted` and a stack of 8192 KiB, as
  `tamxlc run` maps 8 MiB, and runs the module in a worker thread with a
  stack of 256 MiB for deep recursion. Its output and exit code are
  those of `tamxlc run`: `result: N` and the result capped at 100, or
  `error: fault: …` and 1. `--print` shows what the program writes with
  `sys.write` on standard error.
- The runner's tests need the release build of the seed.

## What the target refuses

The checker refuses for wasm32, at the line of the construct, after the
rules of the restricted mode:

| Construct | Message |
| --- | --- |
| `port@` and `guest@` types | `port@ is x86-64 only; this build targets wasm32`, and so for `guest@` |
| `mmio@` and `phys@` types | `mmio@ is not available on wasm32` |
| `asm proc` | `asm procedures are not available on wasm32` |
| `handler` | `handlers are x86-64 only; this build targets wasm32` |
| every `cpu` intrinsic but `cpu.pause`, which does nothing | `cpu.hlt is not available on wasm32`, or `x86-64 only` for those of x86 |
| `float.flags`, `float.clear_flags` | `float.flags is not available on wasm32`: WebAssembly keeps no flags |
| an atomic on a field off its 8-byte boundary | `atomic.add needs an 8-byte aligned word on wasm32; this one lies at byte 4 of its record` |

`float.rounding()` gives 0, the only mode; `float.set_rounding(m)` does
nothing for a mode of 0 and faults for another. An atomic through a
pointer to a word off its boundary traps at run time, as on aarch64.

## The machine

The lowering (ADR 0129) drives the emitter as it drives the others. The
emitter records each procedure's operations and writes them after
`finish` has laid out the data, since only then the addresses of the
statics and strings are known. No emitter operation is new.

- Every procedure is a function of type `() -> i64` with the locals
  `acc` and `sec` (the accumulator and the second register), two scratch
  words, the frame base `fb`, the stack pointer `sp` and one `i64` per
  depth of the operand stack. A push that a call takes is an argument:
  it goes onto the stack in linear memory; every other push goes into
  the operand local of its depth, and its pop reads it back. The result
  is `acc`.
- The stack pointer lives in the global `sp` only at a call: the caller
  stores its `sp` there, the callee reads it at its entry. The frame
  lies below it: `fb = sp - frame`, locals at `fb + frame + d` for the
  lowering's displacement `d`, parameter `i` of `n` at `fb + frame +
  8 × (n - 1 - i)`, the last argument lowest. The caller drops the
  arguments. Every frame access is a load or store with a constant
  offset from `fb`.
- The prologue checks that the frame, the arguments the procedure
  pushes and 32 bytes for a fault's record fit above the stack's
  bottom, else it faults with kind 3.
- Values are `i64` and normalized as on x86: the same truncations and
  extensions after arithmetic, loads that extend by the type
  (`i64.load8_s` for `i8`, `i64.load32_u` for `u32`, and so on), and
  the big-endian views swapped after the load and before the store.
  `branch_zero` tests the low 32 bits, as `test eax, eax` does.
- A pointer is an `i64` whose low 32 bits address the memory
  (`i32.wrap_i64` before each access); the memory is 32-bit, not
  memory64.
- `f64` and `f32` values are bit patterns in `acc`, an `f32` with its
  upper half clear; an operation reinterprets them. Integers to floating
  point round to nearest, `u64` unsigned; floating point to integers
  truncates and saturates with NaN as 0 through
  `i64.trunc_sat_f64_s` (`_u` for `u64`) and a clamp to the type's
  bounds, as x86's sequence does.
- `mem.copy` calls a helper that copies forward byte by byte when the
  destination lies inside the source above its start, as `rep movsb`
  does, and uses `memory.copy` otherwise; `mem.set` is `memory.fill`;
  neither touches memory for 0 bytes. Atomics are the 64-bit atomics of
  WebAssembly, which also work on a memory that is not shared.
- `sys.call` calls the import `tamx.call`, `sys.write` the import
  `tamx.write` and gives the byte count, as TamXOs does for a range in
  the program's memory.
- A failed index check calls a helper that writes the record of the
  fault below the stack pointer and calls `tamx.fault`; in sandbox mode
  every access through a place, `mem.copy` and `mem.set` checks its range
  against the guard below and the memory's end above
  ([codegen.md](../language/codegen.md#sandbox-checks)). The bounds are
  not read from `sys_low` and `sys_high`, which stay 0 as the other
  built-in slots do.

### Control flow

The lowering's jumps become blocks and loops of WebAssembly, without a
dispatcher. A label that a jump reaches backwards opens a `loop` at its
place, which ends after the last such jump; a label reached forwards
ends a `block` that starts before the first such jump. Where two
regions overlap, the block starts earlier or the loop ends later until
they nest; a block that starts before a loop and ends inside it would
be a jump into the loop and is refused, but the lowering makes none:
every loop of TamXL is entered at its top. A jump is then `br` or
`br_if` to its region. The engine sees the program's loops as loops,
which a dispatcher with `br_table` would hide inside one loop around the
whole procedure.

### The module

| Part | Content |
| --- | --- |
| types | `() -> i64` for procedures, the types of the imports and helpers, `(i64) -> i64` for the entry |
| imports | `tamx.call`, `tamx.write`, `tamx.fault` |
| functions | the copy helper, the index helper, every procedure in declaration order, the entry |
| table | one `funcref` slot per procedure plus the empty slot 0 |
| memory | the initial pages up to `heap_base`, a maximum of 16384 pages (1 GiB), not shared |
| globals | `sp` (mutable `i32`), `heap_base` (constant `i32`) |
| exports | `memory`, `kmain`, `heap_base` |
| elements | the procedures from slot 1 on |
| data | the memory's image from the guard on, cut at runs of 64 zero bytes |
| custom `name` | the procedures' names, for the stack traces of a browser |

## The interface

What the runtime has to know. Numbers are little-endian, every `u64`,
pointer and procedure value is an 8-byte word, and records have no
padding ([types.md](../language/types.md#records)).

### Imports and exports

| Name | Type (JavaScript sees `i64` as `BigInt`) | Meaning |
| --- | --- | --- |
| import `tamx.call` | `(n, a, b, c: i64) -> i64` | every `sys.call(n, a, b, c)`; `a` is a pointer or a word, the result goes to the program, `SYS_FAIL` is `0xFFFFFFFFFFFFFFFF` |
| import `tamx.write` | `(p, len: i64)` | every `sys.write(p, len)`, the program's log; the program sees `len` |
| import `tamx.fault` | `(kind, at: i64)` | a fault, see below; the module executes `unreachable` right after it, so the call never returns to the program |
| export `memory` | memory | the program's memory, not shared |
| export `kmain` | `(u: i64) -> i64` | sets the stack pointer to the stack's top, calls the program's `kmain(u)` and gives its result; 0 for a program without `kmain` |
| export `heap_base` | `i32` global | the first byte above the stack, the end of the static part |

A service that blocks, such as `sys_sleep` or `sys_event` with wait,
blocks inside `tamx.call`: the runtime runs the module in a worker and
waits there, for example with `Atomics.wait` on a buffer of its own.

### Memory

| Range | Content |
| --- | --- |
| `0` to `0x10000` | the guard: nothing lies there; in sandbox mode an access below `0x10000` faults with kind 2, so a null pointer and its fields are caught |
| from `0x10000` | the strings and embedded files, each a `u64` length and the bytes on an 8-byte boundary, then the statics with an initializer |
| after them | the statics without one (zero at the start), each on an 8-byte boundary, ending on 16 |
| below `heap_base` | the stack, 1024 KiB unless `--stack` says otherwise, growing down from `heap_base` |
| from `heap_base` | free: the runtime serves `SYS_RESERVE`, `SYS_GROW` and `SYS_SHRINK` here and grows the memory with `memory.grow` up to 16384 pages |

The module's initial memory ends at `heap_base` rounded up to a page of
64 KiB. Areas the runtime grants must lie at or above `heap_base`; the
sandbox checks accept every address from the guard to the memory's
current end.

### Faults

| Kind | `at` | Text of the runner |
| --- | --- | --- |
| 1, index | the address of four words: the address of the file's name as a `str` (a `u64` length, then the bytes), the line, the array's length, the index | `fault: index <i> out of range <n> at <file>:<line>`, as `tamxlc run` |
| 2, bounds | the address that failed the sandbox check | `fault: bounds at 0x…` |
| 3, stack | the stack pointer of the call that found no room | `fault: stack overflow at 0x…` |
| 4, rounding | the mode `float.set_rounding` asked for | `fault: rounding mode <m> is not available on wasm32` |

Other errors trap in the engine without `tamx.fault` and reach the
runtime as a `WebAssembly.RuntimeError`: a division by zero, an atomic
on a word off its boundary, an access beyond the memory's end, the call
of a procedure value that is 0 or no procedure. `i64.rem_s` gives 0 for
the smallest `i64` modulo -1, where x86 faults.

### Records the runtime reads

| Record | Fields at their offsets | Service |
| --- | --- | --- |
| `WinReq`, 40 bytes | `pixels` @u32 +0, `width` +8, `height` +16, `title` @u8 +24, `title_len` +32 | `SYS_WINDOW` (`a`) |
| `Event`, 32 bytes | `kind` +0, `a` +8, `b` +16, `c` +24 | `SYS_EVENT` (`a`, wait in `b`) |
| `FileReq`, 40 bytes | `path` @u8 +0, `path_len` +8, `offset` +16, `buf` @u8 +24, `len` +32 | `SYS_READ`, `SYS_WRITE` (truncate in `b`) |
| `RenameReq`, 32 bytes | `old` @u8 +0, `old_len` +8, `new` @u8 +16, `new_len` +24 | `SYS_RENAME` (replace in `b`) |
| `Grant`, `UiPixels`, 16 bytes | the tag +0: 0 `granted`, 1 `refused`; the payload +8: the area's address or what may be taken now | `SYS_RESERVE`, `SYS_GROW` (`a`, the bytes in `b`) |
| `ThreadReq`, 16 bytes | `entry` +0, a procedure value; `arg` +8 | `SYS_THREAD` (`a`) |
| `str` | `len` +0, the bytes from +8 | the file's name of an index fault |

A union is its tag, the case's index in declaration order, as a `u64` at
+0 and the payload at +8, 16 bytes when a case has a payload
([types.md](../language/types.md#unions)). `lib/sys.tmxl` has every
record, wrapper and constant; `sys_flush(x, y, w, h)` packs `x << 32 |
y` into `b` and `w << 32 | h` into `c`.

### Procedure values

A procedure value is the index of its slot in the table: slot 0 stays
empty, so a value of 0 traps when it is called, and the procedure that
is the `k`-th of the program in declaration order (counted from 0) has
slot `k + 1`. Every slot holds a function of type `() -> i64` that reads
its arguments from the stack in linear memory, so the runtime does not
call a slot itself; a thread's entry goes through an export of its own
(below). A procedure value in a static or a record, such as
`ThreadReq.entry`, is that index as a word.

### Services of the games

The services each game's `kmain` can reach (through `lib/sys.tmxl`,
`lib/thread.tmxl` and `lib/ui/`), besides `tamx.write` for the log:

| Number | Name | TamX Invaders | TamX Puck | TamX Mars |
| --- | --- | --- | --- | --- |
| 2 | `SYS_YIELD` | yes | yes | yes |
| 3 | `SYS_SLEEP` | yes | yes | yes |
| 4 | `SYS_TIME` | yes | yes | yes |
| 5 | `SYS_WINDOW` | yes | yes | yes |
| 6 | `SYS_FLUSH` | yes | yes | yes |
| 7 | `SYS_EVENT` | yes | yes | yes |
| 8 | `SYS_READ` | yes | yes | yes |
| 9 | `SYS_WRITE` | yes | yes | yes |
| 13 | `SYS_REMOVE` | yes | yes | yes |
| 14 | `SYS_RENAME` | yes | yes | yes |
| 15 | `SYS_ERRNO` | – | yes | yes |
| 20 | `SYS_ARGS` | – | yes | yes |
| 21 | `SYS_FONT` | yes | yes | yes |
| 30 | `SYS_CWD` | – | – | yes |
| 37 | `SYS_RESIZABLE` | yes | yes | yes |
| 38 | `SYS_RESIZE` | yes | yes | yes |
| 39 | `SYS_RESERVE` | yes | yes | yes |
| 43 | `SYS_THREAD` | yes | yes | yes |
| 44 | `SYS_JOIN` | yes | yes | yes |
| 45 | `SYS_WAIT` | yes | yes | yes |
| 46 | `SYS_WAKE` | yes | yes | yes |
| 47 | `SYS_CORES` | yes | yes | yes |
| 51 | `SYS_WIN_ROOM` | yes | yes | yes |
| 58 | `SYS_AUDIO` | yes | yes | yes |
| 59 | `SYS_KEYS_RAW` | yes | yes | yes |
| 60 | `SYS_MOUSE_RAW` | yes | yes | yes |
| 61 | `SYS_FULLSCREEN` | yes | yes | yes |
| 62 | `SYS_PLACE` | yes | yes | yes |
| 63 | `SYS_TOUCH_RAW` | yes | yes | yes |
| 64 to 72 | `SYS_NET_LISTEN`, `SYS_NET_ACCEPT`, `SYS_NET_CONNECT`, `SYS_NET_SEND`, `SYS_NET_RECV`, `SYS_NET_CLOSE`, `SYS_NET_STATE`, `SYS_NET_INFO`, `SYS_NET_ADDR` | – | yes | – |

The table counts every `sys.call` with a constant service number in a
procedure that `kmain` reaches through calls and procedure values; no
game calls a service with a number computed at run time. `SYS_WRITE`,
`SYS_REMOVE` and `SYS_RENAME` come from `sys_save`, the services 43 to
47 from `par_for` and the threads of `lib/thread.tmxl`.

### The gamepad

No game asks for the gamepad yet; when one does, it calls `SYS_PAD` 73
with `b` 1 (on) or 0 (off) after `SYS_WINDOW`, and the runtime answers
0, or `SYS_FAIL` without a window, and delivers `EV_PAD` 15 through
`SYS_EVENT` as TamXOs does (ADR 0162,
[m125-design.md](m125-design.md#for-programs)). It builds the event's
words from `navigator.getGamepads()`, for each pad `g` of the standard
mapping (`g.mapping == "standard"`) whose index n is below 4:

| Word | Bits | From |
| --- | --- | --- |
| `a` | 0 to 17 | bit k set when `g.buttons[k].pressed`, k from 0 to 17 |
| `a` | 32 to 35 | the hat from the d-pad's buttons 12 to 15: 0 none, 1 up, 2 up and right, 3 right, 4 down and right, 5 down, 6 down and left, 7 left, 8 up and left; up and down together, or left and right, count as neither |
| `a` | 40 to 47 | n |
| `a` | 48 to 55 | 1 while the pad is connected; 2 once at `gamepaddisconnected`, every other bit of `a`, `b` and `c` 0 |
| `b` | 0 to 15, 16 to 31, 32 to 47, 48 to 63 | `g.axes[0]` to `g.axes[3]` (left x, left y, right x, right y), each `round(v * 32767)` clamped to -32767 to 32767, as a 16-bit two's complement |
| `c` | 0 to 15, 16 to 31 | `g.buttons[6].value` and `g.buttons[7].value` (L2, R2), each `round(v * 32767)` clamped to 0 to 32767 |

The runtime sends an event only when a pad's words changed since the
last one it sent, at most once per animation frame, and at `SYS_PAD` 73
with `b` 1 the words of every pad connected, as TamXOs sends them when
a program asks. A pad without the standard mapping is left out.
`lib/sys.tmxl`'s `pad_axis` reads the halves; `scripts/wasm/run.mjs`
answers `SYS_PAD`, like every service, with 0.

### Threads, a later step

The first run has no threads: the runtime answers `SYS_CORES` with 1
and `SYS_THREAD` with `SYS_FAIL`, and `par_for` returns false, after
which TamX Invaders and TamX Puck draw on the program's own thread.
Threads need these changes, all in the module the seed writes and the
runtime:

1. The memory is shared (limits flag 3, the maximum required) and
   imported as `tamx.memory`, so that every worker's instance uses the
   same memory; the main thread creates it.
2. The data segments are passive and an export `init` copies them once,
   called by the first instance only, since an active segment would be
   written again by every instance.
3. An export `thread(entry: i64, arg: i64, stack_top: i32) -> i64`
   stores `arg` below `stack_top`, sets the instance's `sp` there and
   calls the slot `entry` with `call_indirect`, giving its result for
   `SYS_JOIN`. The runtime takes a stack for each thread above
   `heap_base` (TamXOs gives a thread 256 KiB) and starts the thread in a
   worker with a new instance on the shared memory.
4. The stack's bottom becomes a global of each instance, which the
   prologue's check reads instead of a constant.
5. `SYS_WAIT` and `SYS_WAKE` become `Atomics.wait` and `Atomics.notify`
   on the 64-bit word, `SYS_CORES` the browser's
   `navigator.hardwareConcurrency`, at most 64.

The globals `sp` and the stack's bottom are per instance; the statics
lie in the shared memory, and the atomics the module already uses are
then real ones. The page needs cross-origin isolation for a shared
memory.

## Differences from x86

- The program lies low in memory: a host test whose result depends on
  its addresses, such as `pmm_test` with its low MiB and the kernel's
  load address, gives another result.
- NaN bit patterns follow the engine; V8 on x86-64 gives x86's.
- The sandbox checks bound the memory between the guard and its end,
  not objects, as on TamXOs.

## Tests

- `cargo test`: `wasm_tests` (the interface of the module, the layout,
  the refusals), the tests in `codegen/wasm.rs` (blocks and loops, the
  arguments in memory), `seed/src/wasm/` (LEB128, sections, data
  segments) and the build test of `build.rs`.
- `node --test scripts/wasm/run.test.mjs`: integers of every width,
  signed and unsigned division and shifts, floating point with NaN,
  saturation and `f32`, unions with big-endian fields, ranges, labelled
  loops, procedure values, atomics, overlapping `mem.copy`, arenas,
  strings and the faults, each against `tamxlc run`.
- `node scripts/wasm/run.mjs` over the host tests: all 11 tests of
  `tamxos-apps` give the result of `tamxlc run`, among them
  `game_test` of TamX Invaders, `puck_test` of TamX Puck and the six
  tests of TamX Mars, also with `--restricted`. Of the 175 host tests of
  this repository 82 give the same result; the others use `asm proc`,
  hardware spaces, handlers or x86's `cpu` intrinsics, which the target
  refuses, or run x86 code (`gen_test`), set another rounding mode
  (`math_test`), do an atomic off its boundary (`vmserial_test`) or
  depend on their addresses (`pmm_test`, `winmap_test`, `ept_test`).
- The x86 and AArch64 output stays the same: the listings of every
  program, test and lesson, restricted and not, for both machines, and
  the images of the three manifests are byte for byte those of the seed
  before the target.
