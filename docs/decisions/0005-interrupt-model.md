# ADR 0005 – Interrupt model: language-level handlers with a uniform frame

Status: accepted (M1)

## Context

M1 needs exceptions and hardware interrupts. On x86-64 the CPU pushes an error
code for only some exceptions, and every handler must save and restore the
general registers by hand. Writing that per handler in assembler is error
prone and invisible to the checker.

## Decision

Interrupt handlers are declared in the language:

```
handler name at vector (f: @IrqFrame)
    ...
end
```

- The compiler emits the entry stub: it saves all general registers, pushes
  the vector number and a zero error code where the CPU pushes none, calls the
  body with a pointer to the uniform `IrqFrame`, restores the registers and
  returns with `iretq`.
- The compiler fills a provided static `handler_stubs: [u64; 256]` with the
  stub address per vector (0 if none); `idt.tmxl` installs these.
- Handler bodies run `in irq` and may only call `in any` procedures.
- No floating point or SSE state exists to save, because generated code never
  uses it. The kernel still uses none; programs may since ADR 0111, and the
  kernel saves their state when it switches, not in the stubs.
- The 8259 PIC is remapped to vectors 32–47 in M1; the APIC follows later.

## Consequences

- One frame layout serves exceptions and IRQs, and the error-code difference
  is hidden from handler code.
- Nested interrupts are not enabled inside handlers.
- A handler cannot call `in boot` or `in thread` code; the checker rejects it.
- Adding the APIC later changes only the controller code and the vector map,
  not the handler mechanism.
