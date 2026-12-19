# Code generation

The code generator (`seed/src/lang/codegen/`, ported as
`kernel/tamxl/gen.tmxl` and `gen_x86.tmxl`) turns the checked program into
x86-64 machine code with the project's own encoder: a lowering walks the
program and drives an emitter of stack-machine operations (ADR 0129,
[m87-design.md](../kernel/m87-design.md)). It is deliberately simple (ADR 0002): every
expression goes through one accumulator, there is no register allocation and
no optimizer, and the whole program becomes one byte vector. The `secret`
label does not reach it: a `secret T` is generated exactly like `T`, so a
labeled program compiles to the same bytes as the unlabeled one (ADR 0013).
Named integer types do not reach it either: every decision on a type uses
the base type, so `type BlobIndex = u64` changes no byte (ADR 0015).
This page describes the calling convention, stack frames, loads and stores
per space, unions with `match` and `is`, arenas, the `sys.write` call, the
entry stubs, the image layout and the known issues.

## Expressions: accumulator plus stack

- Every expression leaves its value in `rax`.
- A binary operator evaluates the left operand, pushes it, evaluates the
  right operand, moves it to `rcx`, pops the left operand into `rax` and
  applies the instruction (`add`, `sub`, `imul`, `div`/`idiv`, `shl`,
  `shr`/`sar`, `and`, `or`, `xor`).
- The result is then normalized to its type: `movzx eax, al` for `u8`,
  `movzx eax, ax` for `u16`, `mov eax, eax` for `u32`, `movsx rax, al` for
  `i8`, `movsx rax, ax` for `i16`, `movsxd rax, eax` for `i32`; `u64`,
  `i64`, pointers and `bool` need nothing.
- Comparisons emit `cmp rax, rcx`, `setcc al` and `movzx eax, al`, with the
  signed condition codes for `i8` to `i64` and the unsigned ones otherwise.
- `and`/`or` test each operand with `test eax, eax` and jump; the result is
  materialized as 0 or 1.
- Unsigned `/` and `%` clear `rdx` and use `div`; signed ones use `cqo` and
  `idiv`. `%` takes the remainder from `rdx`.
- Constant expressions are emitted as one `mov rax, imm` (`xor eax, eax`
  for 0).

Compiled code uses `rax`, `rcx` and `rdx` as scratch registers, `rbp` as
frame pointer and `rsp` as stack pointer; block operations (zeroing a local
record or array, `mem.copy`, `mem.set`) also use `rdi` and `rsi`.
Floating point (ADR 0111) uses `xmm0` and `xmm1` only, and only inside one
operation: values live in `rax` and on the stack like every other value
([Floating point](#floating-point)). No x87 or MMX register is touched,
and the direction flag is assumed clear (the entry stubs execute `cld`).

## Floating point

`f64` and `f32` values are bit patterns in `rax`; an operation moves them
into `xmm0` and `xmm1`, computes and moves the result back. `movq` moves
an `f64` between `rax` and an xmm register, `movd` an `f32` (its upper
half stays zero). After `push rax; <right>; mov rcx, rax; pop rax` the
left operand is in `rax`, the right one in `rcx`:

| Operation | Code (`f64`; `f32` takes the `ss` forms and `movd`) |
| --- | --- |
| `a + b`, `-`, `*`, `/` | `movq xmm0, rax; movq xmm1, rcx; addsd xmm0, xmm1; movq rax, xmm0` (`subsd`, `mulsd`, `divsd`) |
| `a < b`, `a <= b` | `ucomisd xmm1, xmm0; seta al` (`setae`), then `movzx eax, al` |
| `a > b`, `a >= b` | `ucomisd xmm0, xmm1; seta al` (`setae`) |
| `a == b` | `ucomisd xmm0, xmm1; sete al; setnp cl; and al, cl` |
| `a != b` | `ucomisd xmm0, xmm1; setne al; setp cl; or al, cl` |
| `-a` | `mov rcx, 0x8000…; xor rax, rcx`; `xor eax, 0x80000000` for `f32` |
| integer `as` float | `cvtsi2sd xmm0, rax`; a `u64` from 2^63 on is halved with its lowest bit kept, converted and doubled with `addsd` |
| float `as` integer | NaN (`ucomisd xmm0, xmm0; jp`) gives 0, values at or beyond the type's bounds (`mov rcx, imm64; movq xmm1, rcx; ucomisd`) its smallest or largest value, the rest `cvttsd2si rax, xmm0`; a `u64` from 2^63 on is converted less 2^63 and its top bit set again |
| `f32` ↔ `f64` | `cvtss2sd` and `cvtsd2ss` |
| `float.sqrt(x)` | `sqrtsd xmm0, xmm0` |
| `float.flags()`, `float.rounding()` | `push rax; stmxcsr [rsp]; pop rax`, then the flag bits or `shr eax, 13; and eax, 3` |
| `float.set_rounding(m)` | the mode in bits 13 and 14 of MXCSR through `stmxcsr`, `and`, `or` and `ldmxcsr` on a stack slot |

A less-than compares the right operand with the left one, so an unordered
pair (a NaN) leaves the condition false; `==` and `!=` test the parity flag
for the same reason. Constants of floating point are folded and emitted as
`mov rax, imm64` of their pattern. Only `xmm0` and `xmm1` change, which the
Windows ABI of `tamxlc run` lets a callee change; the host thunk saves the
host's FPU state around a program, since a program may change MXCSR.

## Calling convention

| Item | Rule |
| --- | --- |
| Arguments | evaluated left to right, each pushed as a 64-bit word |
| Call | `call rel32` for a named procedure, `call rax` for a procedure value and for `sys.write` and `sys.call` |
| Cleanup | the caller removes the arguments with `add rsp, 8 * n` |
| Result | in `rax`, normalized to the result type |
| Preserved | only `rbp` and `rsp`; every other register may change |
| Stack alignment | 8 bytes; no 16-byte alignment is kept, since no SSE instruction takes a memory operand |

Inside the callee, after its prologue:

| Address | Content |
| --- | --- |
| `[rbp + 16 + 8 * (n - 1 - i)]` | parameter `i` of `n` (the last one at `[rbp + 16]`) |
| `[rbp + 8]` | return address |
| `[rbp]` | the caller's `rbp` |
| `[rbp - 8]` and below | locals |

An `asm proc` has no prologue, so on entry the last argument is at
`[rsp + 8]` and the first at `[rsp + 8 * n]`
([declarations.md](declarations.md#asm-proc)).

```
-- add3(1, 2, 3) compiles to:
mov rax, 1
push rax
mov rax, 2
push rax
mov rax, 3
push rax
call add3
add rsp, 0x18
```

## Stack frames

```
push rbp
mov rbp, rsp
sub rsp, frame        -- omitted when there are no locals
...                   -- every return jumps to the one epilogue
mov rsp, rbp
pop rbp
ret
```

- Each local, including the hidden limit of every `for` loop, the hidden
  address of every `match`, every `case` binding and every `is` binding,
  gets its own slot: its size rounded up to a multiple of 8, at least 8
  bytes. Slots are laid out downwards from `rbp` in the order the locals
  are declared and are never reused. The frame size is the sum, rounded
  up to 16.
- `name = expr` and `var name = expr` store the 64-bit `rax` into the slot.
- `var name: T` without a value stores a 64-bit zero for value types and
  clears the whole slot with `rep stosb` for records, unions and arrays.
- A read of a parameter is a 64-bit load (`mov rax, [rbp + d]`); the
  caller pushed it normalized. A read of a local loads with the local's
  type, in the forms of a load from memory: `movzx eax, byte [rbp + d]` for
  `u8` and `bool`, `movzx eax, word [rbp + d]` for `u16`,
  `mov eax, dword [rbp + d]` for `u32`, `movsx rax, byte [rbp + d]` for
  `i8`, `movsx rax, word [rbp + d]` for `i16`,
  `movsxd rax, dword [rbp + d]` for `i32` and `mov rax, [rbp + d]` for
  everything else.
- A store with `<-` to a local writes all 64 bits (`lea rax, [rbp + d]`,
  the value, `mov [rcx], rax`) whatever the local's type, so the slot holds
  the value normalized to its type. A store through a `frame@` pointer
  writes only the width of the type, which the typed read makes
  harmless.

## Places, loads and stores

The address of a place is computed into `rax`: `lea rax, [rbp + d]` for
locals and parameters, `lea rax, [rip + static]` for statics, the pointer
value for `p^`, plus a field offset (`add rax, offset`) for fields. An index
with a constant value adds `index * sizeof(T)` directly; otherwise the base
is pushed, the index is evaluated and multiplied (`imul rax, rax, size`)
and the base is added.

Loads take the address in `rax` and leave the value in `rax`; stores take
the address in `rcx` and the value in `rax`. The table holds for statics,
fields, elements and stores through pointers; `<-` to a local always uses
the 8-byte store (see [Stack frames](#stack-frames)).

| Space | Type | Load | Store |
| --- | --- | --- | --- |
| `mem`, `mmio`, `frame`, arenas | `u8`, `bool` | `movzx eax, byte [rax]` | `mov [rcx], al` |
| | `u16` | `movzx eax, word [rax]` | `mov [rcx], ax` |
| | `i8` | `movsx rax, byte [rax]` | `mov [rcx], al` |
| | `i16` | `movsx rax, word [rax]` | `mov [rcx], ax` |
| | `u16be` | `movzx eax, word [rax]`, `xchg al, ah` | `xchg al, ah`, `mov [rcx], ax` |
| | `u32` | `mov eax, [rax]` | `mov [rcx], eax` |
| | `u32be` | `mov eax, [rax]`, `bswap eax` | `bswap eax`, `mov [rcx], eax` |
| | `i32` | `movsxd rax, dword [rax]` | `mov [rcx], eax` |
| | 8-byte types | `mov rax, [rax]` | `mov [rcx], rax` |
| `port` | `u8` | `mov dx, ax`, `in al, dx`, `movzx eax, al` | `mov dx, cx`, `out dx, al` |
| | `u16` | `mov dx, ax`, `in ax, dx`, `movzx eax, ax` | `mov dx, cx`, `out dx, ax` |
| | `u32` | `mov dx, ax`, `in eax, dx` | `mov dx, cx`, `out dx, eax` |
| `phys` | | rejected by the checker | rejected by the checker |

A compound assignment `t op= e` (M105) needs no operation of its own:
the address of `t`, its address check (not for a local or static named
directly), `push rax`, the load of `t` (a local through its frame slot),
`push rax`, the value of `e`, the pop of the left operand, the operator
(`binary` or `float_binary`), the narrowing to the target's type, `pop
rcx` and the store; a store to a local writes all 64 bits, as with `<-`.
For `x += n` with `x` a `u8` local and `n` a `u8` parameter:

```
lea rax, [rbp - 8]         -- the address
push rax
movzx eax, byte [rbp - 8]  -- the value of x
push rax
mov rax, [rbp + 16]        -- n
mov rcx, rax
pop rax
add rax, rcx
movzx eax, al              -- narrowed to u8
pop rcx
mov [rcx], rax             -- the whole slot
```

So a `mmio@` place is loaded and stored once each, a `port@` place takes
one `in` and one `out`, and a big-endian field swaps on both. On AArch64
the same operations of the emitter run.

Without an optimizer every load and store in the source is emitted once
and in order, which is what `mmio@` requires; the space keeps that
guarantee should an optimizer appear. A union is never loaded or stored as
a value; reaching such a load is an internal error.

## Unions

A union occupies 8 or 16 bytes: the tag (`u64`, the case index in
declaration order) at offset 0 and the payload word at offset 8
([types.md](types.md#unions)). The seed and the compiler in TamXL emit
exactly these sequences, so both produce the same bytes.

`place <- U.Case(e)`:

```
...                       -- address of the place into rax
push rax
...                       -- the payload e into rax (only with a payload)
pop rcx
mov [rcx+8], rax          -- only with a payload: 48 89 41 08
mov qword [rcx], tag      -- 48 C7 01 imm32
```

`match` with the hidden slot `S` and a binding slot `B` per bound arm:

```
...                       -- a place: its address; a pointer: its value
mov [rbp-S], rax
-- for each arm in source order:
mov rax, [rbp-S]
cmp qword [rax], tag      -- always the imm32 form: 48 81 38 imm32
jne next                  -- 0F 85 rel32
mov rax, [rax+8]          -- only with a binding: 48 8B 40 08
mov [rbp-B], rax          -- only with a binding
...                       -- the arm's block
jmp end
next:
-- after the arms:
...                       -- the else block, if any
end:
```

Every arm ends with `jmp end`, the last one too, so without `else` the
last jump has a zero displacement and a tag no arm names falls through to
`end`. A binding is read like any local, extended from the payload type.

A single-case arm keeps the sequence above byte for byte. An arm with two
or more cases (`case A, B then`) compares every listed case and enters
its block on the first match:

```
mov rax, [rbp-S]
cmp qword [rax], tagA     -- for each listed case in arm order: 48 81 38 imm32
je body                   -- 0F 84 rel32
cmp qword [rax], tagB
je body
jmp next                  -- E9 rel32
body:
...                       -- the arm's block
jmp end
next:
```

`expr is Case`:

```
...                       -- a place: its address; a pointer: its value
cmp qword [rax], tag      -- 48 81 38 imm32
sete al
movzx eax, al
```

`if u is Case(x) then` (also as an `elif`) with the binding slot `B`
emits no `test eax, eax; je`:

```
...                       -- a place: its address; a pointer: its value
cmp qword [rax], tag      -- 48 81 38 imm32
jne next                  -- 0F 85 rel32
mov rax, [rax+8]          -- 48 8B 40 08
mov [rbp-B], rax
...                       -- the branch's block
jmp end
next:
```

## Arenas

An arena `A : [T; N] in L` becomes two statics at its position in the
list of statics: the counter `A.used`, a `u64`, and the elements `A`, a
`[T; N]` (ADR 0020). Both are zero-filled, so they lie in the bss, each
on a multiple of 8 like every static, and the map lists them as
`kernel.A.used` and `kernel.A`. They are never roots of a lifetime. A
pointer into an arena is generated exactly like a `@T`: loads, stores,
`match` and `is` through it, and `A[i]` and `&A[i]` like the elements of
a static array. The three intrinsics expand inline; the seed and the
compiler in TamXL emit exactly these sequences.

`arena.new(A, n)` evaluates `n` into `rax` first; `arena.new(A)` starts
with `mov rax, 1` (`48 C7 C0 01 00 00 00`) instead. `N` is the element
count, `S` the element size `sizeof(T)`:

```
lea rcx, [rip + A.used]   -- 48 8D 0D rel32
mov rdx, N                -- 48 C7 C2 imm32
sub rdx, [rcx]            -- 48 2B 11: the free elements
cmp rax, rdx              -- 48 39 D0
ja full                   -- 0F 87 rel32: unsigned, more than are free
mov rdx, [rcx]            -- 48 8B 11: the index of the first new element
add [rcx], rax            -- 48 01 01
imul rcx, rax, S          -- 48 6B C8 ib, or 48 69 C8 id for S above 127: the bytes to clear
imul rax, rdx, S          -- 48 6B C2 ib, or 48 69 C2 id: the offset of the first new element
lea rdi, [rip + A]        -- 48 8D 3D rel32
add rdi, rax              -- 48 01 C7
mov rdx, rdi              -- 48 89 FA
xor eax, eax              -- 31 C0
rep stosb                 -- F3 AA: zeroes n * S bytes
mov rax, rdx              -- 48 89 D0: the result
jmp done                  -- E9 02 00 00 00
full:
xor eax, eax              -- 31 C0: the result 0, nothing taken
done:
```

`arena.used(A)` loads the counter:

```
lea rax, [rip + A.used]   -- 48 8D 05 rel32
mov rax, [rax]            -- 48 8B 00
```

`arena.reset(L)` first zeroes every root of `L` completely, in the order
of the statics:

```
lea rdi, [rip + root]     -- 48 8D 3D rel32
mov rcx, size             -- 48 C7 C1 imm32: the root's size in bytes
xor eax, eax              -- 31 C0
rep stosb                 -- F3 AA
```

and then sets the counter of every arena of `L` to 0, in declaration
order:

```
lea rax, [rip + A.used]   -- 48 8D 05 rel32
mov qword [rax], 0        -- 48 C7 00 00 00 00 00
```

- The reset leaves the elements as they are; `arena.new` clears them as
  it hands them out. A reset therefore costs one store per arena plus
  the bytes of the roots, and an allocation the bytes it takes.
- Neither sequence is protected against interrupts (no `cli`): no
  interrupt handler can reach a lifetime.
- The sandbox mode of run programs changes none of the three sequences,
  which address the arena statics by name like the program's own words.
  Accesses through arena pointers and to `A[i]` get exactly the code and
  the checks of `@T` accesses and static array elements
  ([Sandbox checks](#sandbox-checks)).

## Control flow

All jumps are `jmp rel32` or `jcc rel32`; there are no short jumps.

- `if` and `while` evaluate the condition, `test eax, eax` and `je` past
  the branch or loop; an `if` or `elif` condition `u is Case(x)` compares
  the tag directly ([Unions](#unions)).
- `for` stores the start into the counter slot and the end into the hidden
  limit slot, then loops on `cmp rax, [limit]` with `jae` (unsigned) or
  `jge` (signed) to the exit and `inc qword [counter]` before the next test.
  `continue` jumps to the increment.
- A `for` with `..=`, `by` or `reverse` (M106) tests the range once and
  steps without overflow ([below](#stepped-and-reverse-for)).
- `match` compares the tag arm by arm with `cmp` and `jne`, a multi-case
  arm with one `cmp` and `je` per case ([Unions](#unions)); a value
  `match` compares the value ([below](#value-match)).
- `break` jumps to the loop exit, `return` to the epilogue. A labelled
  `break name` or `continue name` jumps to the exit or the continue
  target of the enclosing loop of that name; the lowering keeps a label
  with each loop it enters (M105).

The intrinsics are expanded inline ([intrinsics.md](intrinsics.md)).

### Stepped and reverse for

Upwards the counter slot `C` gets the start and the limit slot `L` the
end, reverse `L` gets the start and `C` the end. Then, with `low` and
`high` the slots of the start and the end:

```
mov rax, [rbp-low]
cmp rax, [rbp-high]
jge end                   -- jae unsigned; with ..= jg or ja
dec qword [rbp-high]      -- only for ..: high becomes the range's top
top:
...                       -- the body
next:                     -- continue jumps here
mov rax, [rbp-L]          -- up: the top minus the counter
sub rax, [rbp-C]          -- reverse: mov rax, [rbp-C]; sub rax, [rbp-L]
cmp rax, step             -- imm32, or mov rcx, imm64 and cmp rax, rcx
jb end                    -- fewer than step values left: done
add qword [rbp-C], step   -- reverse: sub
jmp top
end:
```

The distance is unsigned in 64 bits, so the counter never passes the
end of the range, also at the largest value of its type. AArch64 does
the same with x0 and x1 (`b.ge`, `b.hs`, `b.gt`, `b.hi`, `b.lo`).

### Value match

A `match` on an integer or a `bool` stores the value into its hidden slot
`S` and compares it per arm; every item jumps into the arm's block:

```
...                       -- the subject's value into rax
mov [rbp-S], rax
-- for each arm in source order:
mov rax, [rbp-S]
cmp rax, v                -- a value: imm32 sign-extended, else mov rcx, imm64; cmp rax, rcx
je body
mov rcx, rax              -- a range lo .. hi or lo ..= hi of width w
sub rcx, lo               -- omitted for lo = 0; rdx holds a 64-bit lo
cmp rcx, w                -- rdx holds a w above 31 bits
jb body
jmp next
body:
...                       -- the arm's block
jmp end
next:
-- after the arms: the else block, if any
end:
```

A range of every value of the type is a plain `jmp body`. AArch64
compares x0 with `#imm12` or through x17 and keeps the difference of a
range in x16.

## Atomics

The atomic intrinsics (M51) evaluate the pointer first and keep the value
in `rdx`; in sandbox mode the word is checked with the address check for
8 bytes, then `test al, 7` (`F6 C0 07`) and `jnz trap` (`0F 85 rel32`):

```
atomic.load(p):      p; [check]; mov rax, [rax]
atomic.store(p, v):  p; push rax; v; mov rdx, rax; pop rax; [check]; xchg [rax], rdx
atomic.swap(p, v):   as store, then mov rax, rdx
atomic.add(p, v):    as store with lock xadd [rax], rdx, then mov rax, rdx
atomic.cas(p, o, n): p; push rax; o; push rax; n; mov rdx, rax; mov rax, [rsp + 8];
                     [check]; mov rcx, rax; pop rax; add rsp, 8;
                     lock cmpxchg [rcx], rdx; sete al; movzx eax, al
```

`xchg` with memory is locked by the processor, and x86 keeps loads and
stores of aligned words whole, so no further fence is needed. `locked m
do ... end` is the call `lock_take(&m)`, the body and the call
`lock_give(&m)`, generated like any calls; the parser makes the two
calls, the checker checks them like others.

## Sandbox checks

In sandbox mode the generator checks every memory access the program
makes against `[sys_low, sys_high)`, two built-in statics the environment
fills with the bounds of the run buffer (ADR 0017). The mode is a flag of
the generator, not of the checker: `generate(..., sandbox: bool)` in the
seed, set by `tamxlc check` and `tamxlc run` with `--restricted` and false for
`tamxlc build`; the static `gen_sandbox` in the compiler in TamXL, set by
the shell's `run`. Without the flag no check and no trap block is
emitted, so the kernel and every unrestricted program carry nothing of
the mode but the three zero slots. The seed and the compiler in TamXL
emit exactly these sequences.

Address check, with the address in `rax`, for an access of `width` bytes:

```
lea rcx, [rip + sys_low]   -- 48 8D 0D rel32
cmp rax, [rcx]             -- 48 3B 01
jb trap                    -- 0F 82 rel32
lea rcx, [rip + sys_high]  -- 48 8D 0D rel32
mov rcx, [rcx]             -- 48 8B 09
sub rcx, width             -- 48 83 E9 ib: 1, 2, 4, 8, or 16 for a union
cmp rax, rcx               -- 48 39 C8
ja trap                    -- 0F 87 rel32
```

| Access | Where the check goes | Width |
| --- | --- | --- |
| load of a field, an element or `p^` | after the address, before the load | the loaded type's width (1, 2, 4 or 8) |
| `<-` to a field, an element or `p^` | after the address, before `push rax` | the stored type's width |
| compound assignment to a field, an element or `p^` | after the address, before `push rax`, once for the load and the store | the place's width |
| union literal to a field, an element or `p^` | after the address, before `push rax` | the union's size: 16, or 8 without payloads |
| `match` or `is` on a field, an element, `p^` or a pointer to a union | after the address or pointer, before the first `cmp` | the union's size |
| `mem.copy(dst, src, n)` | after `n`, on `[src, src + n)` and `[dst, dst + n)` | `n` |
| `mem.set(dst, v, n)` | after `n`, on `[dst, dst + n)` | `n` |

Not checked: locals, parameters and statics named directly, read or
written, also as a union subject or the target of a union literal – they
are the program's own words; `&place`, which computes an address without
an access; the tag compares and payload reads of `match` and `is`, which
the subject's check covers; `sys.write`, whose range the kernel
checks; and the sequences of `arena.new`, `arena.used` and `arena.reset`,
which reach only the arena statics they name ([Arenas](#arenas)).

`mem.copy` and `mem.set` check a range with the count in `rdx`, after
both pointers are pushed and the count is in `rax`:

```
mov rdx, rax               -- 48 89 C2: n
mov rax, [rsp]             -- 48 8B 04 24: src, mem.copy only
check_range
mov rax, [rsp + 8]         -- 48 8B 44 24 08: dst
check_range
mov rax, rdx               -- 48 89 D0, then the expansion as without checks
```

`check_range` is the address check with `sub rcx, rdx` (`48 29 D1`) in
place of `sub rcx, width`, followed by one more `jb trap` (`0F 82 rel32`)
for a count larger than `sys_high`.

Every check of a procedure jumps to one trap block, bound after the
epilogue's `ret` and emitted only when the procedure contains a check:

```
trap:
lea rcx, [rip + sys_trap]  -- 48 8D 0D rel32
call [rcx]                 -- FF 11
```

The faulting address is in `rax`. The call never returns; it keeps the
faulting procedure's frame intact for the kernel's `run_trap`, which
records the address and unwinds like a fault (`fault: bounds at 0x...`,
[tooling.md](tooling.md#the-compiler-on-tamxos)).

## Index checks

Every program, restricted or not, checks an index into an array that the
checker could not prove in range (ADR 0057,
[checker.md](checker.md#constants-layouts-and-initializers)). After the index is in `rax`:

```
cmp rax, n                 -- 48 83 F8 ib below 128, 48 3D id below 2^31,
                           -- else mov rcx, imm64 (48 B9 iq); cmp rax, rcx (48 39 C8)
jae check                  -- 0F 83 rel32; ja (0F 87) for an index under &
```

Each check jumps to a block of its own after the epilogue and the sandbox
trap block, and every block of a procedure ends in one tail:

```
check:
mov ecx, line              -- B9 id: the line of the index
mov rdx, n                 -- 48 C7 C2 id
jmp tail                   -- E9 rel32
tail:
push rax                   -- 50: the index
push rdx                   -- 52: the length
push rcx                   -- 51: the line
lea rax, [rip + file]      -- 48 8D 05 rel32: the file's base name, a str
push rax                   -- 50
lea rcx, [rip + sys_index] -- 48 8D 0D rel32
call [rcx]                 -- FF 11
```

The call never returns. Its target sees the four values as the
arguments of a procedure `(i: u64, n: u64, line: u64, file: str)`. The
name of a file is one blob, made at the file's first check. An index
through a pointer and into an array of length 0 is not checked.

## sys.write

`sys.write(p, n)` is the one intrinsic that calls code: an indirect call
through the built-in static `sys_services`, with the ordinary calling
convention. The seed and the compiler in TamXL emit exactly:

```
...                            -- p into rax
push rax                       -- 50
...                            -- n into rax
push rax                       -- 50
lea rax, [rip + sys_services]  -- 48 8D 05 rel32, a RIP fixup to the static
mov rax, [rax]                 -- 48 8B 00
call rax                       -- FF D0
add rsp, 16                    -- 48 83 C4 10
```

The result stays in `rax`. `sys_services` is resolved like every other
static; the code generator knows nothing about what the slot holds. The
loader fills it after loading: the host runner and the shell's `run`,
`test` and `start` ([Program image](#program-image)).

`sys.call(n, p, b, c)` is the same sequence with four arguments and the
slot `sys_call`: four pushes, `lea rax, [rip + sys_call]`, `mov rax,
[rax]`, `call rax`, `add rsp, 32`. The generator does not know the
service numbers; they are the kernel's business (ADR 0049).

## Entry stubs

The image starts with an entry stub at offset 0. `tamxlc build` and the shell's
`build` emit the boot stub; `tamxlc run`, the host tests and the shell's `run`
and `test` use the host stub.

Boot stub (the kernel, entered from stage 2 with `rdi` = boot-info address,
see `docs/boot/protocol.md`):

```
mov rbx, rdi              -- keep the boot-info pointer
cld
lea rdi, [rip + bss_start]
mov rcx, qwords           -- patched: size of bss plus stack in 8-byte words
xor eax, eax
rep stosq                 -- zero bss and the boot stack
lea rsp, [rip + stack_top]
push rbx                  -- kmain's single argument
call kmain
halt: hlt
jmp halt
```

Host stub (in-process tests): pushes `rbx`, `rbp`, `rdi`, `rsi` and
`r12`–`r15`, clears the direction flag, pushes 0 as the argument, calls
`kmain` (or returns 0 without one), pops the registers and returns with
`kmain`'s result in `rax`, following the host's C calling convention. The
stub does not touch the built-in slots `sys_services`, `sys_low`,
`sys_high` and `sys_trap`; the loader fills them before the call.

## Interrupt entry stubs

For each `handler` the compiler emits a stub directly before the handler's
body; it appears in the map as `name.stub`, and its absolute address goes
into `handler_stubs[vector]`.

```
push 0                    -- only for vectors without a CPU error code
push vector
push rax, rcx, rdx, rbx, rbp, rsi, rdi, r8 ... r15   -- one push each
mov rax, rsp
push rax                  -- argument: pointer to the frame
cld
call body
add rsp, 8
pop r15 ... rax           -- in reverse order
add rsp, 16               -- drop vector and error code
iretq
```

- The CPU pushes an error code for vectors 8, 10, 11, 12, 13, 14, 17, 21, 29
  and 30; for every other vector the stub pushes a zero, so the frame has
  one layout (ADR 0005).
- The frame, from the lowest address: `r15` ... `r8`, `rdi`, `rsi`, `rbp`,
  `rbx`, `rdx`, `rcx`, `rax`, `vector`, `error`, then the CPU's `rip`, `cs`,
  `rflags`, `rsp`, `ss`. `IrqFrame` in `kernel/arch/x86/ctx.tmxl` mirrors it.
- Registers are restored from the frame, so a handler that writes
  `f.rax` changes `rax` of the interrupted code.
- The stub does not realign the stack and saves no floating-point state:
  a kernel build refuses floating point, so no handler touches it, and the
  kernel saves a program's state when it switches (ADR 0111).

## Program image

The generator writes one blob: text, read-only data and data. The bss
follows in memory but is not part of the blob.

| Region | Content | Alignment |
| --- | --- | --- |
| text | entry stub at offset 0, then procedures in declaration order, each handler preceded by its stub | packed |
| read-only data | every string literal and `embed`: a `u64` length, the bytes, zero padding (`blob.N` in the map) | 8 |
| data | initialized statics in declaration order, including `handler_stubs` (2048 bytes) and `kernel_end` | 8 each; region ends on 16 |
| bss | statics without initializer, in declaration order – an arena as its counter and its elements at its position – then `sys_services`, `sys_low`, `sys_high` and `sys_trap` | 8 each, ends on 16 |
| stack | `stack_size` bytes (`tamxos.toml`, default 65536); `stack_top` is its end | |

- Code is position independent: statics, strings and procedures are
  reached with RIP-relative addresses and calls with `rel32`.
- Data that holds addresses is absolute: `str` and procedure statics,
  `handler_stubs`, `kernel_end` and `dq symbol` or `mov rax, symbol` in
  asm procs are computed from `load_address` (`tamxos.toml`, default
  `0x100000`). The host runner and the shell's `run` and `test` patch
  these 64-bit fields with the buffer's address before calling the stub.
- `kernel_end` is `load_address` plus the offset of `stack_top`: the first
  byte after bss and the boot stack.
- `sys_services`, `sys_low`, `sys_high` and `sys_trap` are the last bss
  statics and therefore zero in the image. The host runner
  (`seed/src/host.rs`) maps the blob, the bss, 4096 spare bytes and a
  stack of 8 MiB, writes the thunk `31 C0 C3` (`xor eax, eax; ret`) at the
  start of the spare bytes and the thunk `0F 0B` (`ud2`) right behind it,
  and fills the slots through the symbol table: `sys_services` with the
  first thunk, `sys_low` and `sys_high` with the start and the end of the
  mapping, `sys_trap` with the `ud2` thunk. It calls the stub through a
  third thunk that switches `rsp` to the end of the mapping, so the
  program's stack lies inside the checked range, as on TamXOs. The
  shell's `run` and `test` store the address of the kernel's `run_write`
  instead ([intrinsics.md](intrinsics.md#sys)), and `run` the bounds of
  the run buffer and the address of `run_trap`. The kernel image keeps
  the slots at 0.

`tamxlc build` also writes `build/tamxos.map`, one line per symbol with its
absolute address (`kernel.kmain`, `kernel.pit_tick.stub`, `kernel.blob.3`,
`kernel.bss_start`, `kernel.stack_top`, plus the labels of stage 1 and
stage 2), and `build/tamxos.lst`, the listing of all three parts. The
listing is produced before addresses are resolved, so call and jump
targets and RIP displacements show placeholders such as `$+5` and
`[rip]`.

The disk image puts stage 1 in sector 0, stage 2 in the next
`stage2_sectors` sectors and the kernel blob after them, padded to whole
sectors; the kernel's and stage 2's sector counts are patched into stage 1
at offsets `0x1F8` (`u32`) and `0x1FC` (`u16`). See `docs/boot/protocol.md`.

## AArch64

The seed's AArch64 emitter (M87b, ADR 0130, `seed/src/lang/codegen/a64.rs`)
drives the same lowering with x0 as the accumulator and x1 as the second
register; the compiler in TamXL has its port in
`kernel/tamxl/gen_a64.tmxl` (M87c, ADR 0131). Its machine, the
harness of `tamxlc run --target aarch64` and its tests are on the
design page [m87-design.md](../kernel/m87-design.md#m87b--the-seeds-aarch64-emitter-181).

- Every push takes 16 bytes; arguments go left to right, parameter `i`
  of `n` lies at `x29 + 16 + 16 × (n - 1 - i)`, the caller drops them,
  the result comes back in x0, and a procedure keeps sp and x29.
- A symbol's address is `adrp` and `add`, so an AArch64 image loads at
  a 4 KiB boundary.
- `mmio@` loads are followed by `dmb oshld`, `mmio@` stores preceded by
  `dmb oshst`; a division by zero reaches `brk #0xD1`.
- Floating point moves through d0 and d1 (s0 and s1); conversions into
  integers saturate and give 0 for NaN as on x86, and `float.flags` and
  `float.rounding` give MXCSR's numbers.
- Loads sign-extend `i8`, `i16` and `i32` with `ldrsb`, `ldrsh` and
  `ldrsw`, and the normalize is `sxtb`, `sxth` and `sxtw` (M107).
- Between operations of straight-line code the emitter keeps the top of
  the machine in registers (M96b, ADR 0145): a push is held back while
  its value lies in x0 or x1, a left operand stays on the stack until
  its operator pops it, and an `f64` stays in d0 or d1. Every label,
  jump and call settles into x0 and x1 first, so no value lies in a
  register across them.
- Atomics are `ldar`, `stlr` and `ldxr`/`stlxr` loops with `dmb ish`
  and need their word on an 8-byte boundary.
- The stepped `for` and the value `match` (M106) start from the plain
  shape; their frame slots beyond ±256 bytes go through x16.
- An `asm proc` body is assembled at its offset in the code, so `align`
  counts from the code's start (M88c, ADR 0134).

## Known issues

These are known seed issues, kept here so that code works around them
until they are fixed:

- **`0_x1F` reads as a hex literal**, because separators are removed before
  the prefix is examined ([lexical.md](lexical.md#integer-literals)).
- **Missing returns** are not detected; a procedure that falls off its end
  returns whatever `rax` holds ([checker.md](checker.md#what-the-checker-does-not-check)).

Closed in M9: an `i32` local whose sign changed through a `frame@` pointer
(`var x: i32 = 5`, `p = &x`, `p^ <- -1`) read back wrong, because a read of
a local loaded all 64 bits of the slot. Reads of locals now extend from the
local's type ([Stack frames](#stack-frames)), so `x == -1` holds.

Also closed: line numbers after an asm proc were one too low for the rest of
the file, because the lexer did not count the line feed of the closing `end`
line ([lexical.md](lexical.md#asm-proc-bodies)).

See also: [intrinsics.md](intrinsics.md) · [asm.md](asm.md) ·
[declarations.md](declarations.md) · [tooling.md](tooling.md) ·
`docs/decisions/0002-codegen-strategy.md` · `docs/decisions/0005-interrupt-model.md`
