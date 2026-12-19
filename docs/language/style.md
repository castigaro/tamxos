# Style

This page collects the conventions the TamXOs sources follow. The compiler
enforces none of them; they keep the kernel readable and testable and
match what the existing modules do. The project-wide rules in
[CONTRIBUTING.md](../../CONTRIBUTING.md) apply as well: English everywhere, LF line endings, one factual sentence
per comment.

## Files

- One module per file, named after its subject: `serial.tmxl`, `pci.tmxl`,
  `net/tcp.tmxl`. Tests are `tests/<module>_test.tmxl` next to the code they
  test.
- Every file starts with a one-line comment that says what the module is:

  ```
  -- PCI configuration space through ports 0xCF8/0xCFC and a bus scan into a fixed device table.
  ```

- Then, in this order: the `use` lines, constants, records, statics,
  procedures. A module `use`s what it calls; since every file is read once,
  repeated uses cost nothing.

## Comments

- A comment is one factual sentence. It says why or what a reader cannot
  see from the code, not what the next line does.
- Procedures that need an explanation get a comment directly above them;
  so do statics and record fields with a non-obvious meaning:

  ```
  -- Records one present function in the table; returns false when no function answers.
  proc pci_scan_function(bus: u8, dev: u8, func: u8) -> bool in boot
  ```

## Names

| Kind | Convention | Examples |
| --- | --- | --- |
| procedures, statics, locals, fields | `snake_case`, procedures and statics prefixed with the module | `serial_putc`, `pci_devices`, `tcp_now` |
| constants | `UPPER_SNAKE_CASE` with the module prefix | `PCI_MAX_DEVICES`, `TCP_MSS`, `LSR_THR_EMPTY` |
| records | `PascalCase` | `PciDevice`, `TcpConn`, `IrqFrame` |
| handlers | the vector's purpose | `pit_tick`, `exc_page_fault` |

Because all global names share one namespace, the module prefix is what
keeps them apart.

## Layout

- Indentation is four spaces; blocks close with `end` at the indentation of
  the statement that opened them.
- Statics and record fields put spaces around the colon, and fields of one
  record align their colons; parameters and locals do not:

  ```
  static pci_device_count : u64

  record GdtPointer
      limit : u16
      base  : u64
  end

  proc pci_read16(bus: u8, dev: u8, func: u8, offset: u8) -> u16 in any
  ```

- Short guards stay on one line: `if n == 0 then break end`,
  `if shell_need_fs(s) then return end`.
- Long expressions are broken inside parentheses, the only place where a
  newline does not end the statement.
- New code changes a value in place with a compound assignment, `n += 1`
  and `flags |= BIT`, instead of `n <- n + 1`; existing code keeps its
  form, since a round does not rewrite code for a new feature (ADR 0155).
- A label names a loop only where `break` or `continue` needs it, in
  lower case like a local: `outer: for i in 0 .. n do`.

## Types and values

- `u64` is the default for counts, sizes, indices and loop counters:
  literals and `for` ranges with a literal start are `u64`, so other types
  need conversions.
- Narrow types (`u8`, `u16`, `u32`, `u16be`, `u32be`) describe storage:
  record fields, buffers, hardware registers. Convert with `as` at the
  boundary, as in `d.device <- (id >> 16) as u16`.
- Do not write to a narrow signed local through a `frame@` pointer and
  then read the local (the remaining known code-generation issue,
  [codegen.md](codegen.md#known-issues)); plain `<-` is fine.
- Magic numbers become constants: `const PCI_REG_BAR0: u8 = 0x10`.
- "No value" is a named sentinel constant (`TCP_NONE`, `SRC_NONE`, both
  `0xFFFFFFFFFFFFFFFF`) or the null pointer `0`.
- Keep `trust` at the boundary where an address enters or leaves the typed
  world (`fb_init_raw(trust mmio@u32 info.fb_addr, ...)`), not spread
  through the code. Every `trust` is counted by the build.

## Memory: static buffers

The language never allocates implicitly. Modules own their memory as
statics sized by constants, and small scratch arrays are locals:

```
const PCI_MAX_DEVICES: u64 = 32
static pci_devices : [PciDevice; 32]
static pci_device_count : u64

proc serial_put_dec(v: u64) in any
    var digits: [u8; 20]            -- scratch on the stack, zeroed when declared
    ...
end
```

- A table is a static array with a count static; running out of room is
  reported, never silently overwritten (`if pci_device_count >=
  PCI_MAX_DEVICES then return true end`).
- Strings built at run time are a pointer and a length (`p: @u8, n: u64`);
  `str` is for literals and embedded files and is passed on as
  `&s.bytes[0], s.len`.
- Results that do not fit the return value go through out-parameters:
  `out_len^ <- n` with `out_len: @u64`.
- Success is a `bool` result; the caller propagates `false`.

## Contexts

- Start-up code is `in boot` and usually named `<module>_init`; `kmain`
  calls it.
- Everything a handler might reach, and all library code, is `in any`.
  Since `in any` code can only call `in any` code, utilities such as the
  serial output are `in any` from the start.
- Handlers stay short: count, acknowledge, hand the work to `in any`
  procedures (`irq_default`, `exception_report`).

## Diagnostics: _print and _selftest

- `<module>_print()` writes a module's state to the serial console in a
  fixed, greppable format (`pci_print`, `net_print`); `main.tmxl` calls them
  during start-up.
- `<module>_selftest() -> bool` checks the module on the running system;
  `selftest_run` in `main.tmxl` reports each result, and `scripts/smoke.ps1`
  reads the markers from the container log.

## Hooks for tests

Dependencies that a test must replace are reached through procedure-typed
statics with a harmless default named `<name>_unset`:

```
proc tcp_output_unset(dst: u32, seg: @u8, len: u64) -> bool in any
    return false
end

-- Source of initial sequence numbers; net_init points it at the random pool.
static tcp_random : proc() -> u32 = tcp_random_unset
```

The kernel points the hooks at the real implementations during
initialization (`tcp_random <- net_random_u32`); a host test points them at
capturing or in-memory stand-ins (`shell_test.tmxl` installs `cap_write` as
the shell's output and a RAM disk as the block device). Objects with
several instances carry their hooks as record fields (`Shell.write`).

## Host tests

- `kmain(u: u64) -> u64 in boot` returns 0 on success and a distinct number
  per failed check: `if pci_address(0, 0, 0, 0) != 0x80000000 then return 1
  end`.
- Tests never touch hardware; they draw into static arenas, read from RAM
  disks and replace allocators with stubs (`tests/pmm_stub.tmxl`).
- Each test checks one module and runs on the developer machine
  (`tamxlc run`) and on TamXOs (`run`) unchanged
  ([tooling.md](tooling.md#host-tests)).

See also: [tooling.md](tooling.md) · [declarations.md](declarations.md) ·
[types.md](types.md) · [CONTRIBUTING.md](../../CONTRIBUTING.md)
