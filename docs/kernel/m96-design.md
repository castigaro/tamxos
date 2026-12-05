# M96 – The Pi builds itself (1.17.0 to 1.17.2)

The thirteenth round of [roadmap 8](../roadmap8.md). M96a (1.17.0)
showed that the real Pi 400 builds every image byte for byte as the
seed does; M96b (1.17.1) is the performance pass of the AArch64 code
generator (ADR 0145); M96c brings the instance `tamxos-arm` (ADR 0146).
M96 is reached with M96c.

## M96a – The self-build on the Pi (1.17.0)

`selfhost-test -ServerHost <pi> -Port 22 -Instance ""` uploads the
sources to the real Pi and builds the x86 image, the UEFI loader, the
ARM image and the Pi's image there, each compared with the seed's. No
code changed; the README and the guide name the Pi.

## M96b – The top of the machine in registers (1.17.1)

### Files

| File | Holds |
| --- | --- |
| `seed/src/lang/codegen/a64.rs` | `At`, the register cache (`acc`, `sec`, `pend`), `settle`, `leaf`, `operands`, `acc_x`, `acc_d`, and every operation on the registers its operands lie in |
| `seed/src/lang/codegen/mod.rs` | `join`, which the lowering binds its labels with |
| `kernel/tamxl/gen_a64.tmxl` | the same as `ga_acc`, `ga_sec`, `ga_pend`, `ga_settle`, `ga_leaf`, `ga_operands`, `ga_acc_x`, `ga_acc_d`, `ga_index_reg` |
| `kernel/tamxl/gen_emit.tmxl`, `kernel/tamxl/gen.tmxl` | `ge_join` and the lowering's labels through it |
| `seed/src/lang/a64_tests.rs`, `kernel/tamxl/tests/gen_a64_test.tmxl` | the new sequences, the seed's bytes of every snippet |

### Where a value lies

Between two operations the emitter knows where the accumulator, the
second value and a held-back push lie:

| State | Meaning |
| --- | --- |
| nowhere | dead, or in x0 once settled |
| x0, x1 | an integer, a pointer or the bits of an `f32` |
| d0, d1 | an `f64` |
| on the stack | the accumulator after `pop_left`, still on top of the machine stack |

| Operation | With the registers |
| --- | --- |
| `push` | holds the value back while it lies in a register; one held back already is written first (`str x` or `str d`) |
| `imm`, `addr_sym`, `addr_frame`, `load_frame` | go to the register a held-back push leaves free, else x0; an `f64` local to a d register |
| `pop_left` | the held-back value becomes the left operand, or the left operand stays on the stack |
| `pop_second` | the held-back value becomes the address, else a pop into the free register |
| `binary`, `add_second` | `op x0, xl, xr`; a left operand on the stack is popped into the register the right one leaves free |
| `float_binary` | `f64`: `fop d0, dl, dr`, the result stays in d0; a left operand on the stack comes with `ldr d`; `f32` through s registers into x0 |
| `load`, `store`, `store_frame`, `store_payload`, `store_tag` | on the registers the address and the value lie in, an `f64` with `ldr d` and `str d` |
| `add_imm`, `scale`, `unary`, `normalize`, `check_index`, `check_addr` | in place; an index check's block moves the index into x0 when it lay in x1 |
| `float_convert`, `float_sqrt`, `float_neg` | in place; an integer becomes an `f64` with `scvtf d`, an `f64` an integer with `fcvtzs x, d`; `fneg` on a d register |

### Settling

`settle` writes a held-back push, pops an accumulator on the stack into
x0 (the second value first into x1), swaps x0 and x1 through x16 when
they lie the wrong way round, and moves d registers out with `fmov`.
It runs at `join` (every label of the lowering), `jump`,
`branch_zero`, `branch_nonzero`, `call` and every other operation of
the plain shape (calls of services, `for_test`, atomics, `mem.copy`,
arenas, unions' tags, `float_env`, `cpu`), and at `epilogue`. A second
value that is still live when a push comes forces a real push, so x1
stays as the plain machine leaves it. The prologue forgets the
registers.

### Example

`nx = x * 0.98 - y * 0.17 + 0.001` with `f64` locals:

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

24 instructions instead of 43: one push and pop instead of four, and three `fmov` for the constants instead of twenty.

### Tests

- The seed's listing tests take the new sequences, and
  `the_top_of_the_machine_stays_in_registers` checks an f64 loop over a
  pointer, an index check with its index in x1, a union's payload and
  tag, and a conversion between them.
- `gen_a64_test`: the compiler in TamXL gives the seed's bytes of all
  47 snippets.
- `arm-host-test`: 116 portable host tests on aarch64 and 212 course
  and series runs give their results.
- `cross-selfhost-test` compares the AArch64 image of every portable
  host test built on TamXOs with the seed's; `selfhost-test` builds
  every image on `tamxos-next` and on the real Pi.

### On the real Pi 400

| Loop of 20 million rounds | before, 600 MHz | after, 600 MHz | after, 1800 MHz | `tamxos-next` |
| --- | --- | --- | --- | --- |
| integer | 750 ms | 570 ms | 190 ms | 170 ms |
| `f64` | 4770 ms | 1300 ms | 430 ms | 260 ms |

The Pi's kernel image shrank from 3830976 to 3366384 bytes.

Corrected in 1.18.1: the first comparison put 600 MHz before beside the
firmware's start-up turbo of 1800 MHz after, and the Pi's build times of
7.4 s and 11 s were taken at an unknown clock. The Pi's firmware sets
the ARM clock to its least (600 MHz) and runs the most only for a while
after the start, until a system asks for more; since 1.18.1 the kernel
asks for the most at boot ([m91-design.md](m91-design.md)).

## M96c – The instance tamxos-arm

### Files

| File | Holds |
| --- | --- |
| `docker/run-qemu.sh` | the branch of `TAMXOS_ARCH=aarch64`: `qemu-system-aarch64` with the seed's kernel, a disk, the network, the keys, the ramfb screen and USB input |
| `docker/instance-arm.env` | the names, the ports, 2 GiB, 2 cores, no restart |
| `docker/compose.yml`, `docker/Dockerfile`, `.dockerignore` | `TAMXOS_ARCH`, `TAMXOS_RESTART`, the bootstrap files under `/bootstrap/` |
| `scripts/deploy.ps1` | `-Instance arm` builds `tamxos-arm.img` with the seed and starts the instance, `-Down` stops it |
| `scripts/site.ps1`, `scripts/site.env.example` | `TAMXOS_TREE_ARM` |
| `scripts/smoke.ps1`, `ssh-test.ps1`, `sftp-test.ps1`, `dev-test.ps1`, `selfhost-test.ps1`, `cross-selfhost-test.ps1`, `access.ps1` | `-Instance arm` |

### The machine

`qemu-system-aarch64 -machine virt,virtualization=on -accel tcg -cpu
cortex-a72` with 2 GiB and two cores, the kernel through `-kernel`
from `/bootstrap/tamxos-arm.img`, a virtio disk of 256 MiB in the
volume (`/data/tamxos-arm-disk.img`), virtio-net with the forwarded
ports 22, 80, 443, 7 and 5900, the keys through fw_cfg, ramfb on VNC
display 10, a USB keyboard and tablet on qemu-xhci, QMP on port 4444.
Without `-no-reboot` a reset reboots inside QEMU, so the container
stays up.

### dev-test on ARM

The portable host tests as `arm-host-test` picks them: without
`kernel/arch/x86/`, `kernel/virt/` and `gen_test`. A test that reaches
x86-only code counts as skipped; one that passes the 10 s of `test`
under emulation (`fs_dir_test`, `ntfsw_test`) runs again as a process
on a core, which has 120 s.

### Results

| Script | On `tamxos-arm` |
| --- | --- |
| `smoke` | the boot markers, `SELFTEST OK (20 checks)` after about 30 s |
| `ssh-test`, `sftp-test` | green |
| `dev-test` | 116 tests pass, 15 reach x86-only code |
| `selfhost-test` | x86 image in 20.7 s, ARM image in 13.8 s, Pi image in 14.4 s, each byte for byte as the seed |
| `cross-selfhost-test` | 117 portable host tests give the seed's AArch64 image |
