# Roadmap

Every milestone ends with a state that boots in the container on the home
server. Nothing is "done" until `scripts/smoke.ps1` confirms it there.

## M0 – First boot in the container

Seed compiler (x86 encoder, assembler, TamXL v0, image writer), stage 1 and
stage 2, kernel writes the banner to COM1 and draws a test pattern into the
framebuffer. Done when `docker logs tamxos` shows `TamXOs 0.0.1 booted`.
Reached: the container on the home server boots to the banner, the
framebuffer is set up and drawn, the self-test is still to come in M1.

## M1 – Kernel basics

GDT/IDT, exceptions, PIC and PIT, physical frame allocator from the E820 map,
paging, kernel heap, PCI scan, timers, self-test framework over serial
(`SELFTEST OK`), QEMU exit through `isa-debug-exit`. Language: `handler ... at
vector N`, `frame@` pointers.

Reached: the kernel loads its own GDT and an IDT with 48 handlers, runs
with interrupts enabled and a 100 Hz PIT tick, manages physical frames,
kernel-owned page tables and a heap, scans PCI (the virtio-net device for
M2 is found) and passes eight self-tests on the home server. The QEMU exit
through `isa-debug-exit` is deferred because the deployed container must
keep running after the self-test; `frame@` pointers move to M2.

## M2 – Network

virtio-net driver, Ethernet, ARP, IPv4, ICMP, UDP, TCP (handshake,
retransmission, windows). Done when a TCP echo on a forwarded port answers
`nc` from the developer machine. Language: `u16be`/`u32be` field types,
tagged unions and `match`, named arenas.

Reached: a polled virtio-net driver and the stack in TamXL (Ethernet, ARP,
IPv4, ICMP, UDP, TCP with stop-and-wait and retransmission) answer ICMP
from inside and TCP and UDP echo from the developer machine through the
container; `scripts/echo-test.ps1` passes. Deferred to later milestones:
tagged unions and `match`, arenas, `frame@` pointers, congestion control,
a persist timer and random initial sequence numbers.

## M3 – SSH server

SHA-256/512, HMAC, X25519, Ed25519 host key, ChaCha20-Poly1305, SSH transport
(RFC 4253), user authentication (RFC 4252, public key), connection protocol
(RFC 4254: session, pty-req, shell) and a kernel shell. Done when
`ssh -p 2222 user@<homeserver>` gives the TamXOs shell. Language: `secret@`
space, `mul_wide` and `add_carry` intrinsics.

Reached: an unmodified OpenSSH client logs into the kernel shell through
the kernel's own stack with curve25519-sha256, ssh-ed25519 and
chacha20-poly1305@openssh.com, written in TamXL after TweetNaCl and the
RFCs; `scripts/ssh-test.ps1` passes for exec commands and an interactive
session. The `mul_wide` and `add_carry` intrinsics were not needed. Deferred:
public-key authentication, rekeying, several sessions, `secret@`.

## M4 – Browser desktop

Compositor (windows, terminal, pointer), minimal HTTP server, WebSocket
(SHA-1, Base64, framing), the project's own frame protocol (tile updates,
input events), embedded client page. Done when `http://<homeserver>:8080`
shows the desktop and mouse and keyboard work.

Reached: the kernel serves the viewer page and upgrades `/ws` on port 80; the
desktop (status bar, terminal window with the shell, pointer) is mirrored as
RLE tiles of 32×32 pixels into a browser canvas, keys and mouse go back,
and `scripts/desktop-test.ps1` passes. One viewer at a time; the SSH and
desktop terminals share one shell. Deferred: a second shell instance,
windows beyond the terminal, line spacing in the terminal font.

## M5 – Native client

The same protocol over raw TCP, a Rust client for Windows.

Reached: the kernel listens on port 5900 with length-prefixed messages and
`clients/native` (Rust, standard library only, Win32 through hand-declared
FFI) shows the desktop in a window, sends keys and mouse, and offers
`--probe` and `--snapshot` for tests; `scripts/native-test.ps1` passes with
full tile coverage. TCP gained a Go-Back-N send window with fast
retransmit (ADR 0009) and the framebuffer a RAM shadow for reads.

## Cleanup after M5

Done before M6: public-key login (`ssh-ed25519`, key from the untracked
`.env`), the research-mode `none` login switched off, client-initiated
rekeying, random TCP initial sequence numbers, `frame@` pointers in the
checker (479 hand-overs counted in the kernel, one escape made explicit
with `trust`), one shell instance per owner, flow control for shell output
over SSH, and 10 px terminal rows. Still open: `secret@`, tagged unions and
`match`, arenas, several SSH sessions, congestion control.

## M6 – Self-hosting

virtio-blk and a file system, the TamXL compiler written in TamXL and
running on TamXOs. The Rust seed is retired. The milestone runs in steps.

### M6a – Storage

A polled virtio-blk driver on a 64 MiB raw disk in the Docker volume
`tamxos-data`, the flat file system TamFS (4 KiB blocks, 256 inodes, twelve
direct block numbers and one indirect block per file, write-through), an
scp sink and source on the SSH session channel (`scp -O`), and the shell
commands `ls`, `cat`, `rm`, `write`, `df` and `hexdump`. Done when
`scripts/storage-test.ps1` copies a file in, reads it back through the
shell and scp, and finds it again after a container restart.

Reached: the container keeps its disk in the volume `tamxos-data`; the
kernel formats it on first boot and mounts it afterwards (also across image
rebuilds), `scp -O` moves files in both directions (1 MiB in about three
seconds up and under two down), the shell lists, prints, dumps, writes and
removes files, and `scripts/storage-test.ps1` passes including the restart.
Still open: directories, SFTP, a block cache, more than one file per scp
session, a resumable `cat` instead of the 80 KiB SSH output buffer.

### M6b – The compiler in TamXL

Lexer, parser, checker, code generator and x86 encoder of TamXL written in
TamXL, built by the seed and running on TamXOs over the file system: the
compiler on the kernel reads the kernel sources from the disk and writes a
new image. Done when an image built on TamXOs boots in the container and
passes the self-test.

Reached in round 1: the front end (lexer, parser, source loader) and the
x86 encoder are ported to TamXL under `kernel/tamxl/` on static arenas
(ADR 0011); the port was checked against the seed over all kernel files
and 1200 mutated variants, the encoder against all 250 seed vectors. The
kernel tree reaches the disk with `scp -O -r`, and the shell command
`parse kernel/main.tmxl` on TamXOs loads the whole kernel source in the
seed's order and reports its declarations. Open: checker (round 2), code
generator, assembler, image writer and manifest (round 3), the byte-for-byte
comparison and the install path (round 4).

Reached in round 2: the checker (interned types, record layouts, the
seed's phases and error texts), the assembler, the manifest reader and
the image writer are ported; the checker agrees with the seed on every
kernel and test file, the assembler reproduces both boot files byte for
byte and agreed with the seed on 11,500 random programs. On TamXOs `check
kernel/main.tmxl` reports the seed's numbers (931 procedures, 377 statics,
59 trust casts, 499 frame@ hand-overs); embedded files come from the disk
or from the running kernel's own copies. Open: code generator and build
driver (round 3), the image comparison and the install path (round 4).

Reached in round 3: the code generator and the build driver are ported;
`build tamxos.toml` on TamXOs assembles the boot files, compiles the
kernel from the sources on its disk and writes `tamxos.img` in 1.5 s, and
`scripts/selfhost-test.ps1` confirms that this image is byte for byte the
image the seed builds from the same tree (463360 bytes). Since the compiler
is part of the kernel sources, it has compiled itself. Open: the install
path (boot from the self-built image), and a seed quirk the port had to
reproduce: a narrow local assigned with `<-` keeps stale upper bytes in
its slot, so an `i32` local that changes sign compares wrongly (fix in
the seed and the port together).

### M6c – Booting the self-built image

The container boots from the virtio disk; the first 4 MiB are the boot
area, TamFS follows (ADR 0012). `install <image>` copies a built image
into the boot area and marks it, and `run-qemu.sh` keeps a self-installed
boot area across restarts while a new deploy or `TAMXOS_REINSTALL=1`
puts the seed image back. Done when `scripts/install-test.ps1` builds a
kernel with the version `0.0.4-self` on TamXOs, installs it, restarts the
container and sees that banner, then restores the original the same way.

Reached: TamXOs builds, installs and boots its own kernel; the seed is
needed only for the first image of a container and as the reference the
port is compared against. Stage 2 loads kernels of up to 1136 sectors
(568 KB; the kernel with the compiler has 901). Open: several SSH sessions (a
second client is refused at once while one is active, and the test
scripts retry), the i32 local quirk of the seed, and the language features the compiler
would profit from (tagged unions, `match`, arenas).

## M7 – Developing on TamXOs

The daily loop moves onto the system: `run <test.tmxl>` compiles a
host-style test from the disk with the compiler in TamXL and executes it
in the kernel, `scripts/dev-test.ps1` runs every test under
`kernel/**/tests/` on TamXOs, the SSH server takes four sessions at a time,
and the language gets a reference manual under `docs/language/` with a
German counterpart under `docs/de/` (every documentation page except the
ADRs is bilingual from here on).

Reached: all 34 host tests pass on TamXOs in about 40 seconds including
the upload and the logins (the kernel reserves 192 MiB of frames for the
programs it runs; the machine has 512 MiB), four SSH sessions run side by
side with a fifth refused at once, and the manual covers lexical structure,
grammar, types, declarations, statements, expressions, the checker, the
code generator, intrinsics, the assembler dialect, the tooling and the
style rules. The Rust seed remains the bootstrap and the reference for
the byte comparison; development no longer depends on it.

## M8 – Secret values

The third nominal label (ADR 0013): `secret T` and `secret@T` follow
values through arithmetic and typed parameters, and the checker rejects
a secret condition, loop bound, index or division operand. The code
generator ignores the label, so the seed and the port stay byte-identical;
the narrow-local store is fixed in both. The course under `docs/course/`
teaches the language from the first program to a shell command built on
TamXOs, with a German version under `docs/de/course/`.

Reached, and the research result: labeling the crypto modules and the
key exchange produced nine checker messages. Two were real timing leaks
– the Poly1305 tag was compared with an early-exit loop, and the
all-zero check of the X25519 shared secret branched on every byte – and
both are fixed with constant-time code; two were helpers that had to
declare a secret parameter (the swap masks of the ladders), five were
hand-overs resolved with `trust` (public values into secret parameters,
the embedded host seed). The kernel reports 2 declassifications, 2 secret
stores and 36 secret pointers handed to plain helpers. The label is lost
where secret data is written into unlabeled memory, so field arithmetic
stays unchecked, and hand-overs are counted rather than rejected: the
mpint encoding of the shared secret in `wire_write_mpint` still branches
on its leading bytes (an accepted leak, as in other implementations).
Open: a pointer parameter that accepts plain and secret buffers so the
hand-over rule can become an error; the remaining narrow-store case
through `frame@` pointers; tagged unions and `match`, arenas.

## M9 – Tagged unions and match

`union`, `match` and `is` in the seed and the port (ADR 0014): a tag and
one payload word, literals assigned to places, exhaustive `match` with
payload bindings. Loads of narrow locals now extend to 64 bits like loads
from memory, which closes the last narrow-store case. Lesson 13 of the
course teaches unions.

Reached, and the observations: the port is identical to the seed on every
root; the first three call sites (the checker's constant values, the
static initializer kinds, the scp session state) converted without a
single checker message, and deliberate mistakes on copies were caught as
expected – a missing case, a payload on a case without one, a misspelled
case, a leftover comparison of a union with a number. What the checker
cannot see is the meaning of a `u64` payload: swapping two word-sized
payloads or using a blob index as a procedure index compiles and is only
caught by the tests. Readability improved where kinds carried implicit
payload fields; costs are the empty arms needed for exhaustiveness and
the `match`/`else return` guard to take a payload out in straight-line
code. Open: multi-case arms (`case A, B then`), an `if let`-like form,
distinct index types for payloads, arenas, and the secret-pointer
parameter from M8.

## M10 – Index types and two match forms

`type Name = IntType` (distinct integer types), `case A, B then` and
`if u is Case(x) then` in both compilers (ADR 0015), identical on every
root; the image is unchanged by named types. Lesson 14 teaches `secret`
and index types, lesson 13 the two forms.

Reached, and the measurement, which is a negative result: giving the
compiler's blob, procedure, static and type indices distinct types
raised 168 checker messages and found no real mix-up; 47 of the messages
needed a new `as` (indices computed from counters, shared `u64` fields
such as node operands and fixup indices, index-plus-one encodings), 48
retargeted an existing widening, 73 were signatures that had to follow.
Node and name ids were measured on copies and not applied: hundreds of
edits for nothing caught, because almost every procedure touches them.
Arrays carry no index type, so a raw `table[i]` is never checked; the
protection comes from typed accessors around the tables, and the
compiler's tables already had them. Conclusion for the research
question: a nominal index type pays off where indices cross module
boundaries through accessors and union payloads, not inside a module
whose indices live in shared word-sized fields; the cost is an `as` at
every computed index. The two match forms removed the empty arms of
`scp_feed` and the guard of `scp_pump` as intended. Open: index-typed
arrays (`[T; N] by BlobIndex`) if the cost is to be worth it, arenas,
and the secret-pointer parameter from M8.

## M11 – Safe run: the checker as the sandbox

A program started with `run` runs on its own stack inside the run
buffer with a saved return context (ADR 0016): an exception whose
faulting address lies in the buffer, or a timer tick past the 10 s limit
that finds the program in its own code, unwinds to the shell, which
reports `fault: #PF at 0x... (address 0x...)` or `timeout after 10 s`.
`run` checks in the restricted mode of both compilers – no `trust`, no
`port@`/`mmio@`/`phys@`, no `asm proc`, no `handler`, no `cpu` intrinsic
but `pause`, no literal pointer, no access to the built-in statics –
while `test` runs the kernel's own tests unrestricted with the same
recovery. `sys.write` gives programs an output channel through the
built-in slot `sys_services`; page 0 is unmapped so null accesses fault.
Lesson 15 teaches output and the limits.

Reached: `scripts/run-safety-test.ps1` shows a null dereference and an
endless loop ending in the shell with the kernel alive, the restriction
texts, and `test` running the same program unrestricted; all 34 kernel
tests pass through `test`, the image stays byte-identical between the
compilers. Two sandbox gaps the seed's author found while implementing
the rules became rules of their own (writing `sys_services` would have
called any address; literal pointers in initializers forged pointers),
which is the kind of catch the research question is about: the escape
hatches are nominal and enumerable, so closing them is a checker rule
each. What remains open is out-of-range indexing, because v0 has no
bounds; slices or fat pointers are the language round that would close
it. Open besides: a program caught inside a kernel service call is
aborted only at the next tick that finds it in its own code.

## M11b – Bounded run

Programs started with `run` are generated in sandbox mode by both
compilers (ADR 0017): every access through a place, `mem.copy` and
`mem.set` is checked against the run buffer through the built-in slots
`sys_low` and `sys_high`, and a violation calls `sys_trap`, which the
kernel points at `run_trap`; the shell reports `fault: bounds at 0x...`.
A constant index past the end of an array is a compile error in both
modes. The kernel image without the flag is unchanged apart from three
bss words; the kernel compiled with the flag grows from 461 KB to 629 KB
of text, which is the cost of the checks.

Reached, and a correction of the claim: stray indices far outside the
buffer end in the shell, as `scripts/run-safety-test.ps1` shows. But the
bound slots, the program's stack and its code lie inside the checked
range, so a program that overwrites its own control data with an
in-range index can widen the bound or redirect control – the
implementer of the seed found this while testing. The sandbox therefore
makes `run` robust against mistakes, not a defence against a hostile
program; on the home server that is acceptable, since everyone who may
log in may also build and install a kernel. Open: slots and code outside
the checked range, checks on indirect call targets, protected return
addresses – or object bounds through slices, which would make most of
it unnecessary.

## M12 – Storage and transfer

An SFTP version 3 server on the session channel (ADR 0018), so `scp`,
`scp -r` and `sftp` work with their defaults; a directory view over the
flat TamFS (directories are name prefixes, `mkdir` keeps empty ones in
memory, trees rename and remove as a whole); the shell commands
`ls <prefix>`, `rm -r <dir>` and `mv <old> <new>`; a write-through cache
of 256 blocks; login keys from the `.env` (several) and from
`.ssh/authorized_keys` on the disk; the password as a SHA-256 in the
`.env` instead of a constant in the source, with zeros for key-only
login; and the random pool seeded from `rdrand` or timing jitter and
reseeded before every key exchange.

Reached: `scripts/sftp-test.ps1` copies files and a tree up and down
with the stock `scp` and runs an `sftp` batch (mkdir, put, ls, rename,
ls -l, get, rm, rmdir); `scripts/auth-test.ps1` shows a fresh key refused,
accepted after uploading it to `.ssh/authorized_keys`, and refused again
after removing the file; the container seeds from `rdrand` under KVM.
The build of the image on TamXOs takes 1.4 s instead of 1.8 s with the
cache, for a larger kernel. Open: SFTP output still leaves in 1 KiB
channel packets, so large downloads are slow; directories created with
`mkdir` are not persistent; symbolic links and SFTP extensions are not
offered.

## M13 – Network robustness

TCP measures its retransmission timeout (RFC 6298 in ticks, Karn's
rule, backoff), runs Reno congestion control with fast recovery, probes
a closed window, keeps out-of-order data in up to eight ranges, and
repeats the announced window on duplicate ACKs (ADR 0019). The shell
command `netloss <n>` drops TCP segments with probability n per mille
for testing, because QEMU's user-mode network terminates the guest's
TCP and cannot drop. SSH channel packets grow to 16 KiB, client packets
to 32 KiB, TCP rings to 16 and 64 KiB, connections to sixteen. Four
desktop viewers watch at once. The main loop halts only after a round
without progress.

Reached, with numbers (2 MiB with `scp`, SFTP mode, on the home server):

| | upload | download |
| --- | --- | --- |
| before M13, no loss | 2.5 s | 1.6 s |
| after M13, no loss | 2.0 s | 1.4 s |
| 2 % loss, before the receiver fixes | 74 s | 2.1 s |
| 2 % loss, after them | 16 s | 2.1 to 9 s |

About one second of every transfer is the Windows client's connection
setup – the stock OpenSSH server on the same machine takes as long – so
the transfers themselves run at about 2 MB/s up and 5 MB/s down. Under
loss the upload was limited by slirp's BSD-derived TCP, which counts an
ACK as a duplicate only when the window is unchanged; repeating the
window and keeping out-of-order data cut a simulated lossy upload from
2379 to 163 ticks and the real one by a factor of four to five. What
remains is slirp's own one-second timeout after losses it cannot repair
with three duplicate ACKs (a loss at the end of a burst, or replies that
reset its duplicate count). `scripts/net-load-test.ps1` checks the
transfers with and without loss; `scripts/desktop-test.ps1` opens two and
four viewers and has a fifth refused. The echo service had passed slot
numbers instead of handles since M5; fixed.

## M14 – Arenas

Arenas with lifetimes (ADR 0020): `arena nodes : [AstNode; 262144] in
compile` declares static storage with a fill counter that belongs to the
lifetime `compile`; a pointer into it has the type `nodes@AstNode`;
`arena.new`, `arena.used` and `arena.reset` take elements, count them and
empty the lifetime. The lifetime is a context: only procedures `in
compile` allocate and touch the lifetime's roots, `any` procedures may hold
arena pointers handed to them, `thread` and `boot` procedures reset and
cannot hold them, and `irq` code cannot reach a lifetime at all. When a
reset runs, no procedure that holds a pointer into the lifetime is active,
and the reset clears every static that could keep one. Both compilers
implement it alike, and lesson 16 of the course teaches it.

The research question was whether a nominal lifetime label stays cheap
when the checker must refuse pointers that escape into a static or an
interrupt handler. The compiler's own tables answered it:

| | before | after |
| --- | --- | --- |
| compiler tables that are arenas | – | 35 |
| procedures `in compile` (tests) | 0 | 444 (76) |
| procedures `in thread` (tests) | 0 | 20 (119) |
| trust casts | 75 | 75 |
| arena pointers handed to `@T` parameters | – | 30 |
| image | 574976 bytes | 575488 bytes |
| host-test loop on the developer machine | 2.70 s | 1.99 s |
| `build tamxos.toml` on TamXOs | 1.4 s | 1.4 s |

For the checker the answer is yes: one space kind, one context kind and a
handful of rules cost about 370 lines in the seed's checker and 780 lines
in the port, and the generated code gains only the bump allocation and the
reset, no checks at run time. Allocating through arenas costs nothing
measurable; the test loop got faster because zeroing moved from element
loops to `rep stosb`. The labels cost more than the checker: the
conversion raised 459 refusals, all of them consequences of the labels
(156 arena uses outside `compile`, 288 calls into `compile` from `any`, 15
calls into `thread`), and none of them pointed at a real escape – the
compiler had kept its pointers disciplined by hand. In the tests the rule
caught one dangling pattern: a `boot` procedure that held a node pointer
across a reset. The `thread` label spread into the SSH and desktop code
that leads to the shell. What the rules cannot express: lifetimes do not
nest, so tables emptied per file, per assembly, per procedure or per line
stay plain arrays; writing first and committing later (the blob table);
and the order "reset, then take the reserved slots again", which only the
tests catch. The 30 hand-overs to generic byte routines stay unchecked,
like the `frame@` hand-overs.

## M15 – The seed as an archive

The container builds without Rust (ADR 0021). The SSH keys left the image:
the `.env` reaches the container as a Compose secret and the guest as
QEMU's firmware configuration file `opt/tamxos/keys`, which the kernel
reads at boot through the ports 0x510 and 0x511 (`kernel/arch/x86/fwcfg.tmxl`,
`kernel/keys.tmxl`); without it the kernel draws a random host key. The
image is therefore the same for every installation and can be published.
The Docker build copies a bootstrap image that the seed built
(`scripts/bootstrap.ps1`; `-Publish` releases it as
`bootstrap-<date>-<commit>`, which `scripts/deploy.ps1` downloads by
default, and `-Bootstrap <file>` takes a local one). The deploy starts the
bootstrap, uploads the sources, lets TamXOs build and install its own
kernel and restarts the container, so the running kernel is always the one
TamXOs built. The seed stays in the repository as the reference –
`scripts/selfhost-test.ps1` compares every self-built image with the
seed's byte for byte – and as the record of how the language was
bootstrapped. A new bootstrap is needed only when the sources use a
language feature that the installed compiler does not know yet.

Reached: from a boot area without a self-built kernel the deploy installs
the bootstrap (583680 bytes), TamXOs builds the same image from the
uploaded sources, installs it and boots it. No key is in the image, in the
image's history or in the container's environment, and the whole suite
passes against the self-built kernel.

## M16 – Users and login

Users live in `/etc/users` with a role, a home and a PBKDF2 password
(40000 iterations, about 0.24 s per check on the home server); SSH logins
name a user and use that user's keys; every session acts with its user's
rights, which TamFS 2 enforces itself (ADR 0023). TamFS 2 has real
directories, an inode table that grows as a file, extents for files of up
to 64 GiB and an owner and permission bits per file; a flat TamFS 1 disk
is upgraded in place when it is mounted. The host key lives in
`/etc/ssh/host_key` when fw_cfg gives none. The browser and the native
viewer ask for a login and prove the password hash with an HMAC over a
challenge, so the password never crosses the network; the first user who
logs in owns the desktop. New shell commands: `whoami`, `users`,
`useradd`, `userdel`, `passwd`, `chmod`, `chown`, `mkdir`, `rmdir`, `cd`,
`pwd` and `ls -l`; `install`, `netloss`, `test` and the user commands are
for admins. A second container, `tamxos-next`, runs new rounds before
`tamxos` gets them. Stage 2 now copies the kernel above 1 MiB chunk by
chunk, because the M16 kernel (1299 sectors) outgrew the 568 KiB below
640 KiB.

Reached: on `tamxos-next` the running M15 kernel built the M16 kernel from
the uploaded sources, and its first boot upgraded the 64 MiB disk (132
files, 11 directories). The whole suite passes there, with the new
`scripts/users-test.ps1` (a user with its own key and password, its
rights, `passwd` without echo, refusals that do not reveal which names
exist) and the login in `desktop-test.ps1` and `native-test.ps1`. The
image grew from 583680 to 669696 bytes. Found on the way: a kernel built
on TamXOs embedded the web page of the kernel that built it, so the
scripts now upload the page with the sources. A kernel from before M16
does not know TamFS 2 and formats such a disk, so the bootstrap release is
renewed before `tamxos` gets M16.

## The language gets its name

After M16 the language left its placeholder name: mylang became TamXL,
spoken "TamX Language", with source files ending in `.tmxl` and the
compiler `tamxlc` (ADR 0024). Every file moved with `git mv`; the seed and
the compiler on TamXOs still build the same image byte for byte.

## M16b – Local screen and input

A round inserted before M17 brings the machine's own screen into use
(ADR 0025):
- A PS/2 driver for the i8042 controller, with keyboard and mouse on IRQ 1
  and IRQ 12. PS/2 moves here from M18.
- Key maps `us` and `de` from scan code set 1 to ASCII, kept in
  `/etc/keymap`.
- A local console that logs in on a line in the status bar.
- One desktop session shared by the remote viewers and the local console.
- A terminal window that can be moved by its title bar and resized by a
  bar below the text, from 20×5 up to what fits the screen.
- New shell commands: `reboot` (a reset through the reset control
  register, the 8042 or a triple fault; in the container QEMU then ends
  and Docker restarts it), `keymap` and `logout`. `logout` ends the
  desktop session for everybody; the browser and the native viewer learn
  it from a new LOGIN_FAIL reason and do not log in again by themselves.
- QEMU's VNC display stands in for the PC's monitor, on the server's
  loopback only. The new `scripts/console-test.ps1` types and moves the
  mouse through QMP; `scripts/reboot-test.ps1` checks the restart.

Reached: on `tamxos-next` the running kernel built the M16b kernel, and
the result matched the seed's byte for byte; the image grew from 669696
to 696320 bytes. All 16 scripts pass there:
- `console-test` logs in through QEMU's emulated PS/2 keyboard, types a
  command, moves and resizes the window with the emulated mouse, and logs
  out.
- `desktop-test` drags the window through the browser protocol.
- `reboot-test` finds the container back after 6 s with its files
  intact.

## M17 – Encryption and a journal

The disk becomes safe on a real PC (ADR 0026):
- An optional encrypted volume under the block hooks seals every 4 KiB
  block with ChaCha20-Poly1305 (a new `kernel/crypto/aead.tmxl` after RFC
  8439). A tag table with the current and the previous tag of each block
  and a header with the master key, wrapped by PBKDF2-HMAC-SHA256 with
  160000 iterations, sit at the end of the area. A changed block is an
  I/O error (`fs: block N failed authentication`), and a crash between
  the tag and the block write still reads the old block.
- The choice is made when a blank disk is set up: with
  `TAMXOS_DISK_PASSPHRASE` in the `.env`, or on a real PC at a prompt on
  the local screen. A plain disk is encrypted later, in place and
  resumable, with `encrypt`.
- At boot the disk is unlocked from the `.env` through fw_cfg or from a
  prompt typed on the PS/2 keyboard; `diskpass` changes the passphrase.
- TamFS 3 adds a metadata journal in ordered mode. Every change is one
  transaction of descriptor, block images and a commit block with a
  SHA-256. A mount replays a record that did not reach its home blocks,
  and a TamFS 2 disk is upgraded in place.
- Only a blank disk is formatted; an unknown or locked one is left alone.
- New shell commands for admins: `disk`, `disk check`, `encrypt` and
  `diskpass`. The new `scripts/crypt-test.ps1` encrypts, reboots, kills
  the container during an upload and changes the passphrase there and
  back.

Reached: on `tamxos-next` the running kernel built the M17 kernel byte for
byte like the seed; the image grew from 696320 to 814592 bytes. The
first boot upgraded the 64 MiB disk to TamFS 3 with a journal of 256
blocks. All 17 scripts pass there; `crypt-test` encrypted the disk in
place over SSH, the reboot unlocked it from the `.env`, an 8 MiB upload
killed with `docker kill` left `disk check` clean, and `diskpass` changed
the passphrase and back. The key tests ran again on the encrypted disk.
Found on the way: the journal's SHA-256 checksums made small writes
slow, so `sha256_block` was unrolled and became three times faster, and
an `encrypt` over SSH could stop when the client closed its input.

## M17b – TLS for the desktop

The browser desktop gets HTTPS and WSS (ADR 0027):
- TLS 1.3 only, in `kernel/net/tls.tmxl` with HKDF in
  `kernel/crypto/hkdf.tmxl`: the cipher suite
  `TLS_CHACHA20_POLY1305_SHA256` and the group `x25519`. Other versions
  and offers get an alert.
- ECDSA with P-256 and SHA-256 (RFC 6979 nonces) in
  `kernel/crypto/p256.tmxl`, because browsers refuse Ed25519
  certificates, and a self-signed X.509 certificate in
  `kernel/net/x509.tmxl` (ten years, `subjectAltName`, `keyUsage`,
  `extKeyUsage` serverAuth).
- The key and the certificate live in `/etc/tls/key` and
  `/etc/tls/cert.der` (`kernel/tlskeys.tmxl`) and are made at the first
  boot. The boot log shows `tls: new certificate` or `tls: certificate
  from disk` and the SHA-256 fingerprint to compare with the browser's.
- `kernel/net/remote.tmxl` listens on guest port 443 with one TLS context
  per viewer slot (host ports 8444 for `tamxos`, 8445 for `tamxos-next`;
  8443 is taken on the home server). Plain HTTP on 80 stays, serves the
  certificate as `/tamxos.crt` and links the page to HTTPS.
- Limits: a browser warning until the certificate is imported, no
  Windows Schannel clients (no ChaCha20), the native viewer on 5900 still
  unencrypted, no session resumption.
- The new `scripts/tls-test.ps1` checks the handshake and the
  fingerprint with `openssl`, the page with `curl`, a WSS login with
  Python on the server, refused AES-only and TLS 1.2 offers, and the page
  in headless Edge.

Reached: on `tamxos-next` the running kernel built the M17b kernel byte
for byte like the seed; the image grew from 814592 to 863744 bytes. All
18 scripts pass there, on the encrypted disk: `tls-test` saw OpenSSL
negotiate TLS 1.3 with TLS_CHACHA20_POLY1305_SHA256 and an ECDSA
signature, the fingerprint of the boot log, a WSS login with 773 tiles,
the refused AES-only and TLS 1.2 offers, and Edge loading the page over
HTTPS; after a reboot the certificate came from the disk unchanged.
Found on the way: port 8443 is taken on the home server, so HTTPS uses
8444 and 8445; the TCP listen table grew from 4 to 8 entries for port
443; Edge's output reaches a script only through Start-Process; and
`install-test` now reads the log from the last start of the container,
since the boot log outgrew its 60-line window.

## M18 – A modern platform

TamXOs moves to QEMU's q35 machine, still booted by SeaBIOS (ADR 0028):
- `kernel/arch/x86/acpi.tmxl` reads the RSDP, the XSDT or RSDT, the MADT, the
  FADT, the MCFG and the HPET table and checks every checksum; from the
  DSDT only the `_S5_` package is read, without an AML interpreter.
- The local APIC and the I/O APIC take over from the 8259 PIC; ISA lines
  keep their vectors 32 + n through the MADT's overrides (IRQ 0 → GSI 2).
- The APIC timer, calibrated with the HPET, ticks at 100 Hz instead of
  the PIT; `pit_ticks()` and its relatives keep their names.
- PCI configuration goes through ECAM from the MCFG, and the network card
  interrupts through MSI-X on vector 48; `net` counts them as `irq`.
- The frame allocator covers 64 GiB and the identity map grows with the
  RAM above 4 GiB; `tamxos-next` runs with 3G, which puts 1 GiB there.
- The new admin command `poweroff` turns the machine off through ACPI,
  and `reboot` tries the FADT's reset register first.
- Every piece falls back when its table is missing (PIC and PIT, PIT
  calibration, port I/O, polling, the old reset chain), so the same
  kernel still boots on i440fx with `TAMXOS_MACHINE=pc`.
- The new `scripts/platform-test.ps1` checks the boot lines, the MSI-X
  interrupts, the timer rate and a `poweroff` with the container coming
  back.

Reached: on `tamxos-next` the kernel runs on q35 with SeaBIOS. It reads
the ACPI tables, runs the local APIC and the I/O APIC, ticks with the
APIC timer calibrated against the HPET at 100 Hz, reaches PCI
configuration through ECAM and takes the network card's interrupts
through MSI-X on vector 48. It uses the 1 GiB above 4 GiB that 3G of
memory gives it, turns the machine off with `poweroff` and resets it
through ACPI; on i440fx the fallbacks take over.

## M19 – UEFI boot

TamXOs boots through UEFI as well as through the BIOS, from the same GPT
disk (ADR 0029):
- The own loader `boot/uefi.asm`, assembled by the seed and the port and
  wrapped as the PE32+ EFI application `tamxos.efi` with the kernel
  inside it, takes the framebuffer from GOP, the RSDP from the
  configuration table and the memory map from UEFI, exits the boot
  services, copies the kernel to 1 MiB and hands over the same BootInfo
  as stage 2, now with `rsdp` and `firmware`. The assemblers learned
  `[rel label]`; the seed's host tests run the loader's machine code
  against a fake firmware.
- The disk: a protective MBR with stage 1, the GPT, a BIOS boot
  partition with stage 2 and the kernel, the TamFS partition from sector
  8192, and a 36 MiB EFI system partition in FAT32 that holds
  `EFI/BOOT/BOOTX64.EFI`.
- A disk of the old layout is migrated in place: its TamFS or encrypted
  volume stays where it is, the ESP and the backup GPT go behind the old
  end, and the container grows the disk file to fit.
- `kernel/fat.tmxl` and the path layer `kernel/vfs.tmxl` put the ESP at
  `/boot`: `ls`, `cat`, `hexdump`, `write`, `mkdir`, `rmdir` and `rm`
  work there, changes for admins. `install` copies `tamxos.efi` next to
  the image to `/boot/EFI/BOOT/BOOTX64.EFI`, and `disk` lists the
  partitions.
- `build` writes `tamxos.efi` next to `tamxos.img`, byte for byte the
  same on TamXOs as in the seed.
- The container chooses the firmware with `TAMXOS_FIRMWARE` (`bios` or
  `uefi`, OVMF from Debian); under UEFI the bootstrap loader comes from a
  read-only FAT drive until TamXOs installs its own. The new
  `scripts/uefi-test.ps1` checks the boot log, the partitions, the loader
  on the ESP, a file round trip through `/boot` and a restart that boots
  from the disk.

Reached: `tamxos-next` was migrated in place – its 64 MiB disk grew to
204833 sectors, the encrypted TamFS in 8192–131071 stayed untouched and
the ESP in 131072–204799 was formatted. It now boots through OVMF with
its own loader from the ESP at 1280×800, finds an RSDP of revision 2
with an XSDT through UEFI and ECAM at 0xe0000000. `tamxos` keeps
booting through SeaBIOS.

## M20 – Storage

TamXOs drives the disks of a current PC and installs itself onto them
(ADR 0030):
- `kernel/ahci.tmxl` drives SATA disks behind an AHCI controller and
  `kernel/nvme.tmxl` NVMe namespaces, both polled with a 5 s timeout,
  through static bounce buffers and for disks with 512-byte sectors
  only. Their host tests run against a model of the controller in
  memory.
- `kernel/blkdev.tmxl` lists the virtio disk, the NVMe namespaces and
  the SATA disks as `vd0`, `nvme0` and `sd0` and picks the root disk:
  the first one that holds TamXOs, else `vd0`. GPT, the encryption,
  TamFS and the ESP work unchanged on any root. A blank SATA or NVMe
  disk is never set up.
- The new command `disks` lists the devices with their size, model and
  state, and `disk` names the root disk in its first line.
- The new admin command `install-disk <dev> [erase]` (`kernel/setup.tmxl`)
  copies the boot area, the TamFS partition – an encrypted one as
  ciphertext – and the ESP onto a blank disk, or with `erase` onto any
  disk but the root, and gives it a GPT of its own with new GUIDs. It
  runs in steps of 1 MiB, and the root takes no writes while it runs.
- With `TAMXOS_TEST_DISKS=1` the container adds a SATA and an NVMe test
  disk of 256 MiB, and a file `/data/boot-from` makes one start boot
  from one of them alone. The new `scripts/disk-test.ps1` installs onto
  both, boots from each and comes back to the virtio disk.

Reached: on `tamxos-next` `install-disk` put TamXOs onto the SATA and
the NVMe test disk. OVMF booted the loader from each of them alone; the
kernel took `sd0` and `nvme0` as its root disk, unlocked the encrypted
volume, mounted the 201 files and the ESP, and SSH answered with the
marker file written before the copy.

Afterwards the root disk became the boot disk (ADR 0031): stage 2 and
the UEFI loader name the disk they came from by a GPT GUID, and the
kernel takes that TamXOs disk even when another one comes first in its
table.

## M21 – Network cards

TamXOs drives the network chips of current PCs (ADR 0032):
- `kernel/net/e1000.tmxl` drives the Intel 8254x, 82574L/82583V and the
  onboard I217, I218 and I219; `kernel/net/igb.tmxl` the 82575/82576,
  82580, I350, I354, I210/I211 and the 2.5 GbE I225 and I226;
  `kernel/net/rtl8169.tmxl` the Realtek RTL8111/8168 and RTL8125. All
  three are polled and tested against models of their chips.
- `kernel/net/nic.tmxl` takes the first card that comes up after
  virtio-net and logs `net: nic <name> mac <address> msi|polled`. The
  Intel and Realtek cards wake the CPU through MSI, which `pci.tmxl`
  now sets up. `net` names the card and its link.
- `TAMXOS_NIC` chooses the container's card, and a file `/data/nic`
  swaps it for one start. The new `scripts/nic-test.ps1` boots with
  QEMU's `e1000`, `e1000e` and `igb` in turn.

Reached: on `tamxos-next` TamXOs booted with each of the three emulated
Intel cards; SSH, the TCP and UDP echo and an `scp` round trip of 1 MiB
worked over each, and the 82574L and the 82576 interrupted through MSI.
The emulated 82576 showed that the igb family needs an autonegotiation
restart after the reset. The I219, I225/I226 and the Realtek chips meet
real hardware in M23.

## M22 – USB keyboard and mouse

TamXOs takes its local input from USB as well as PS/2 (ADR 0033,
`docs/kernel/m22-design.md`):
- `kernel/usb/xhci.tmxl` drives up to four xHCI controllers: the BIOS
  handoff, reset, command and event rings, slots, control and interrupt
  transfers and the root ports, woken through MSI or MSI-X.
- `kernel/usb/usb.tmxl` enumerates devices behind root ports and USB 2
  and USB 3 hubs, with the transaction translator for slow devices
  behind a high-speed hub, keeps a table of 32 devices and handles hot
  plug; `usb` in the shell lists controllers and devices.
- `kernel/usb/hid.tmxl` turns boot-protocol keyboard reports into scan
  code set 1 with key repeat, so `keymap.tmxl` decodes USB keys as it
  does PS/2 keys, reads boot mouse reports, and parses a tablet's report
  descriptor for its absolute position. `kernel/input.tmxl` merges the
  sources for the console and the disk's unlock prompt.
- `TAMXOS_USB=1` or a file `/data/usb` attaches QEMU's xHCI with a
  keyboard, a tablet and a hub with a mouse behind it and turns the
  PS/2 controller off; the new `scripts/usb-test.ps1` uses that.

Reached: on `tamxos-next`, without a PS/2 controller, a throwaway user
logged in on the local console with the USB keyboard and typed a
command, the tablet and the mouse behind the hub dragged the window,
and a second keyboard was found when it was plugged in at run time and
dropped when it was pulled. QEMU's `qemu-xhci` offers only MSI-X, which
the driver then uses. A low-speed device behind a high-speed hub is
tested on the host only, since QEMU's hub is a full-speed hub.

## M23 – The live stick

TamXOs boots a real PC from a USB stick without touching its disks
(ADR 0034, `docs/kernel/m23-design.md`):
- `kernel/usb/msc.tmxl` drives USB sticks through the Bulk-Only
  Transport and SCSI on bulk endpoints of the xHCI driver; a stick is
  the disk `ub0` and, as the boot disk, the root.
- `kernel/bootlog.tmxl` keeps the log of the boot, mirrors it onto the
  screen until the desktop takes over and writes it to `BOOTLOG.TXT`
  on the stick's ESP.
- A stick without a `.env` lets the local console set tam's password
  before the first login.
- `tamxlc stick` writes `build/tamxos-stick.img`, and
  `scripts/write-stick.ps1` puts it onto a stick from Windows. The PCI
  table grows to 128 functions.

Reached in the container: on `tamxos-next`, with no PS/2 controller,
OVMF booted the image from an emulated USB stick, TamXOs took the stick
as its root, formatted its TamFS, saved `BOOTLOG.TXT` and let the USB
keyboard set tam's password and log in.

Reached on the real PC: a Lenovo ThinkCentre M710t booted the stick
through UEFI and through its legacy BIOS, with Debian on its own disk
left untouched. TamXOs got an address over DHCP from the RTL8168G,
accepted SSH logins from the developer machine and ran the desktop on
the PC's own screen with a USB keyboard and mouse. The fixes it asked
for (receive stalls and ASPM on the Realtek card, report descriptors
for mice, the keyboard layout at the first start, the BIOS mode list
and a boot sector clear of a BPB) are listed in
`docs/kernel/m23-design.md`.

## Planned rounds

Each round ends, as before, with a state that builds on TamXOs byte for
byte, passes the server scripts and carries its documentation in both
languages. Language rounds and system rounds alternate; the research
observation of every language round goes into this file.

### M10 – Language polish from the M9 observations (reached, see above)

Multi-case arms (`case A, B then`), the binding form `if u is Case(x)
then ... end` for straight-line code, and distinct index types (`type
BlobIndex = u64`: nominal integer types that do not mix with `u64` or
each other without `as`) applied to the compiler's blob, procedure,
static, type and node indices. The research question: how many of the
payload mix-ups that M9 could not see does a nominal index type catch
in the compiler's own code? Course lesson 14 covers `secret` and index
types. One round, both compilers.

### M11 – Safe run: the checker as the sandbox (reached, see above)

A program started with `run` must not take the kernel down. Three parts:
a fault inside the program returns to the shell with the exception's
name and address instead of halting (the stub saves a return context
that the exception handler can unwind to), a time limit from the PIT
tick that aborts a runaway program, and a restricted check mode for
`run` programs: no `trust`, no `port@`/`mmio@`/`phys@`, no `asm proc`,
no `handler`, no `secret` declassification. With that mode, a program the
checker accepts cannot reach anything but its own memory, which makes
the type checker the isolation boundary of TamXOs – the only one it
has. The same round gives programs an output channel (a `sys.write`
intrinsic lowered to a call through a slot the stub fills), so course
programs can print over SSH.

### M12 – Storage and transfer (reached, see above)

An SFTP subsystem so that the stock `scp` and `sftp` work without `-O`,
listing by prefix (`ls kernel/net/`), `rm -r` and `mv`, a small block
cache for the compiler's reads, more than one authorized key and a
key-only mode, and an entropy source (`rdrand` when the CPU has it,
timing jitter otherwise) for the SSH random pool.

### M13 – Network robustness (reached, see above)

Congestion control (slow start and additive increase), zero-window
probes and a persist timer, a retransmission timer with a measured
round-trip time, and several desktop viewers at a time. Verified with
the existing scripts under load (a large scp transfer with packet loss
injected inside the kernel, since QEMU's user-mode network terminates
the guest's TCP and offers no drop option).

### M14 – Arenas (reached, see above)

The last label of ADR 0001: named arenas with a lifetime, `arena@A`
pointers that cannot outlive their arena, and the interaction with
handlers and DMA buffers that made Cyclone's regions hard. Design first
(ADR), then the two compilers, then the compiler's own arenas as the
call sites. The research question: does a nominal lifetime label stay
cheap when the checker must refuse a pointer that escapes into a static
or an interrupt handler?

### M15 – The seed as an archive (reached, see above)

The container builds without Rust: the Docker build takes a bootstrap
image published as a release asset, TamXOs builds its own kernel from
the sources on the disk, and the seed stays in the repository as the
reference for the byte comparison and as the record of how the
language was bootstrapped.

The next rounds take TamXOs from QEMU's virtual devices to a current PC
(a desktop with an Intel Core i5 and a SATA SSD is the first target).
Everything except the last round is developed and tested in QEMU, which
can emulate a modern machine; new rounds run first in a second container,
`tamxos-next`, while `tamxos` keeps the released state.

### M16 – Users and login (reached, see above)

A second container `tamxos-next` on the home server (own volume, image
and ports 2223, 8081, 5901 and 7008; `scripts/deploy.ps1 -Instance next`).
Passwords stored as PBKDF2-HMAC-SHA256 with a salt per user and enough
iterations that a login takes about 0.2 s. A user database on the disk
with the roles admin and user, home directories and an
`authorized_keys` per user; the shell commands `whoami`, `users`,
`useradd`, `userdel` and `passwd`. TamFS version 2: real directories, a
growing file table instead of 256 fixed slots, extents for large files,
an owner and permissions per file that the shell, scp, SFTP and `run`
respect, and an automatic upgrade of existing disks. The host key is
generated at the first boot and kept on the disk; fw_cfg stays an option
for the container. The desktop asks for a login without sending the
password in clear.

### M16b – Local screen and input (reached, see above)

Inserted at the user's request: `reboot`, a terminal window that can be
moved and resized, and the PS/2 keyboard and mouse with a local login,
taken from M18 because M17 unlocks the disk from the keyboard.

### M17 – Encryption and a journal (reached, see above)

TamFS encrypted at rest with ChaCha20-Poly1305 per block, the key
derived from a passphrase, unlocked in the container through the secret
and on hardware from the keyboard. A journal makes TamFS survive a power
loss. TLS moved to the next round, unlocking over SSH to the options for
later.

### M17b – TLS for the desktop (reached, see above)

TLS 1.3 for the browser desktop (HTTPS and WSS) with a self-signed
certificate from the existing primitives, so the pictures and the
keystrokes of the desktop no longer cross the network in clear.

### M18 – A modern platform (reached, see above)

QEMU's q35 machine, still booted by SeaBIOS: the ACPI tables (RSDP, XSDT,
MADT, FADT, MCFG, HPET), the local APIC and the I/O APIC instead of the
8259 PIC, the HPET or the APIC timer instead of the PIT, PCIe
configuration through ECAM, MSI-X interrupts, memory above 4 GiB, power
off and reset through ACPI. The PS/2 keyboard and mouse came earlier, in
M16b.

### M19 – UEFI boot (reached, see above)

An own UEFI loader in the PE32+ format, written by the seed and the
port; a GPT disk with a small EFI system partition in FAT32 that holds
only `EFI/BOOT/BOOTX64.EFI`, a BIOS boot partition for stage 2 and the
kernel, and a TamFS partition; the framebuffer from GOP and the UEFI
memory map. QEMU boots it with the OVMF firmware (ADR 0022);
`tamxos-next` switched to OVMF while `tamxos` keeps booting through the
BIOS. A path layer (TamFS at `/`, FAT32 at `/boot`) lets `install`
write the EFI partition.

### M20 – Storage (reached, see above)

Drivers for AHCI (SATA) and NVMe, GPT partitions, and `install` onto a
real disk: loader, kernel and TamFS. virtio-blk stays for the container.

### M21 – Network cards (reached, see above)

Intel e1000, e1000e and igb (emulated by QEMU), Intel I219 (the onboard
chip of many Intel desktops), I225 and I226, and Realtek RTL8111, 8168
and 8125. QEMU cannot emulate the last ones; they are tested on the
target PC.

### M22 – USB keyboard and mouse (reached, see above)

An xHCI host controller driver, hubs, and HID keyboards and mice, so the
desktop runs on the PC's own screen and is used with its own keyboard
and mouse. QEMU emulates all of it (`qemu-xhci`, `usb-kbd`,
`usb-tablet`).

### M23 – The real PC (reached, see above)

An image for a USB stick, booting the target PC with Secure Boot off,
the boot log on the screen and in a file since there is no serial
console, and the fixes real hardware asks for. TamXOs is installed onto
an internal disk only on explicit request, since that replaces the
system on it.

### M24 – Next to Debian (reached, also on the Lenovo)

TamXOs moves from the live stick onto the internal disk of a PC that
runs Debian from an MBR disk through the BIOS, and boots without the
stick from Debian's GRUB menu (ADR 0035, `docs/kernel/m24-design.md`).
Three rounds: M24a lists the disks (`parts`), learns MBR partitions and
creates a TamXOs partition with its own boot area in a free gap, which
GRUB chainloads; M24b makes the gap by shrinking Debian's ext4
partition in TamXOs itself, with a write-ahead undo log on the stick,
tested on real ext4 images with `e2fsck` before the Lenovo; M24c does
the same for UEFI PCs with GPT disks, with the loader on the shared ESP
and a firmware boot entry.

M24a reached in the container: on `tamxos-next`, TamXOs booted from the
stick image installed itself into the gap of a test disk built like the
Lenovo's (MBR, GRUB, ext4 root, swap), then SeaBIOS and GRUB booted it
from that partition and Debian's kernel from the other entry, with
sector 0 outside the new entry, GRUB's sectors, the ext4 root and the
swap unchanged byte for byte and `e2fsck` clean.

M24b reached in the container: on a 4 GiB test disk whose ext4 reaches
up to the swap, with files whose inodes and blocks lie beyond 2 GiB,
`ext4 info` checked every checksum and owner, a shrink stopped after
three batches was named at the next boot and undone by `shrink undo`,
and `shrink sd0p1 2048M` made a 1791 MiB gap; after each, `e2fsck -fn`
was clean and every file matched its checksum. `install-part` filled the
gap, and GRUB, reading the shrunk ext4, booted TamXOs and Debian's
kernel.

M24c reached in the container: under OVMF, on a 4 GiB GPT test disk
with a FAT32 ESP holding GRUB for UEFI, an ext4 root and swap, the stick
shrank the root to 2 GiB with `e2fsck` clean and every file unchanged,
and `install-part` put TamFS into the gap, the loader into
`\EFI\TamXOs` on the ESP and a firmware entry "TamXOs" at the end of
`BootOrder`, with both GPT copies sound and the rest of the ESP, sector 0
and the swap unchanged. `BootNext` then started TamXOs from the shared
ESP without the stick, and GRUB's entries started TamXOs and Debian's
kernel. On the Lenovo, which boots through the BIOS, M24a and M24b are
the path; M24c waits for a UEFI PC with Linux.

M24 reached on the Lenovo: the live stick checked Debian's ext4, shrank
it from 228 to 100 GiB, `install-part` put a 32 GiB TamXOs partition into
the gap, and Debian's GRUB now starts TamXOs from it, with Debian booting
as before. Its RTL8168G then showed why it had lost its first frames and
stopped receiving since M23: set up before its link came up; the driver
now sets it up once more when the link is there, and DHCP, the selftest
and an 8 MiB round trip pass at once.

### M25 – Reading Linux partitions (reached in the container)

`mount <part>` shows an ext2, ext3 or ext4 partition read-only at
`/mnt` for admins, so that `ls`, `cat` and `hexdump` read Debian's files
without starting Debian (ADR 0036, `docs/kernel/m25-design.md`). The
reader in `kernel/mnt.tmxl` follows extent trees and the block maps of
ext2 and ext3, walks directories including indexed ones, checks every
inode's checksum, and writes nothing.

Reached in the container: on `tamxos-next`, the running TamXOs mounted
the ext4 root of the Debian test disk; `cat` showed the same
`/etc/os-release` as `debugfs`, `ls` the 400 entries of an indexed
directory, sizes and a symbolic link, writes were refused, and `e2fsck`
still found the file system clean.

### M25b – Mounts under /mnt and cp (reached in the container)

Up to four partitions appear at `/mnt/<name>`: ext2, ext3 and ext4
read-only, FAT32 read and write (ADR 0037,
`docs/kernel/m25b-design.md`). `mount` lists the partitions and asks
which one to mount, under which name and whether at every boot;
`/etc/mounts` finds kept ones again by UUID or serial, also on a USB
stick plugged in later. `cp` copies files between TamFS, `/boot` and
`/mnt` as a stepped job.

Reached in the container: on `tamxos-next`, the running TamXOs mounted
the Debian test disk's ext4 and a FAT32 stick made by `mkfs.vfat`,
copied Debian's 12 MB kernel copy onto the stick and files back to
TamFS, mounted the stick again after a restart and through the dialog,
and `e2fsck` and `fsck.fat` found both clean, with the copy's checksum
equal to Debian's file.

### M25c – Writing ext4 (reached in the container and on the Lenovo)

`write`, `mkdir`, `rmdir`, `rm` and `cp` work on ext4 mounts (ADR 0038,
`docs/kernel/m25c-design.md`). Every change is one transaction through
the file system's own jbd2 journal with checksums v3, so a power loss
leaves the old or the new state, and Linux, `e2fsck` or TamXOs replays
it. New files take the owner and group of their directory; indexed
directories keep their index and split full leaves. A file system that
Linux has mounted or hibernated, or did not shut down cleanly, stays
read-only, and `mount` says why.

Reached in the container: on `tamxos-next`, the running TamXOs wrote the
Debian test disk – a directory, files, a 12 MB copy, a replaced file,
300 entries in an indexed directory of 400, removals – and stopped one
change after its commit; `e2fsck -E journal_only` replayed it on a copy
as Linux does and found the copy clean, TamXOs replayed it at its next
mount, and `e2fsck -fn` found the disk clean with the new files owned
like `/home/user`. The host test cuts a change off after each of its
writes and checks the whole file system after each replay.

Reached on the Lenovo: TamXOs mounted Debian's root as `/mnt/lnux`
read-write and wrote a test file into the user's home directory.

### M25d – History, completion and cd in the shell (reached in the container)

The arrow keys up and down step through the last 16 command lines of a
session, Tab completes commands and paths on TamFS, under `/boot` and
under `/mnt` and lists the choices at a second press, and `cd` changes
into `/boot` and the mounts, where `ls` lists the working directory
(`docs/guide/shell.md`). The self-hosted compiler got room for twice the
syntax tree nodes.

Reached in the container: on `tamxos-next`, an SSH session brought back
earlier lines with the arrow key, completed `vers` and `/bo`, listed the
commands starting with `u`, and listed `/boot` and `/boot/EFI` after
`cd`.

### M26 – Reading NTFS (reached in the container)

A Windows partition mounts read-only under `/mnt/<name>` (ADR 0039,
`docs/kernel/m26-design.md`): `kernel/ntfs.tmxl` reads the MFT with
its fixups, runs, holes, attribute lists and directory B-trees, shows
names with umlauts and matches them without case, shows symbolic links
and junctions, and refuses compressed, encrypted and CompactOS files.
`mount` warns when Windows is hibernated or stopped with fast startup.

Reached in the container: on `tamxos-next`, the running TamXOs mounted
an NTFS disk made by ntfs-3g with the label from `$Volume`, noticed its
hibernated Windows, listed 500 entries, read a name in other case and
one with umlauts, copied a 12 MB file onto TamFS with the checksum of
`ntfscat`, refused changes, and left the volume unchanged.

### M26b – Editing the line, mv and cp -r (reached in the container)

The arrow keys left and right, Home, End, Delete and Ctrl-A, E, K and U
edit the command line at the cursor, for which the desktop terminal
learned to move the cursor and clear a row. `mv` renames and moves under
`/boot` and on FAT32 and ext4 mounts (on ext4 in one transaction, a
directory's `..` and links following), and `cp -r` copies whole
directories between TamFS, `/boot` and `/mnt` as a stepped job
(`docs/guide/shell.md`).

Reached in the container: on `tamxos-next`, `mv` renamed and moved files
and a directory on the Debian test disk, `cp -r` copied its indexed
directory of 699 entries onto TamFS and a tree onto the FAT32 stick and
from there onto ext4, and `e2fsck -fn` found the disk clean.

### M26c – Long FAT names, and version 0.1.0 (reached in the container)

FAT32 under `/boot` and on mounts reads and writes long names as Windows
keeps them: up to 255 characters with umlauts, found by the long name or
the 8.3 alias without case, written with long entries before a unique
alias like `LONGNA~1.TXT`; an 8.3 name in lower case stays one entry
with Windows' case flags. `mv` and `cp -r` keep long names. TamXOs now
reports version 0.1.0; the middle number goes up with new features, the
last with fixes.

Reached in the container: on `tamxos-next`, a file with a long name on
the FAT32 stick, and `fsck.fat` found the stick clean.

### M26d – exFAT, version 0.2.0 (reached in the container)

exFAT partitions, most USB sticks and SD cards, mount under
`/mnt/<name>` to read and write (ADR 0040, `docs/kernel/m26d-design.md`):
the allocation bitmap, runs and chains, entry sets with their checksums
and name hashes over the up-case table, the dirty flag around each
change; `ls`, `cat`, `cp`, `cp -r`, `write`, `mkdir`, `rmdir`, `rm` and
`mv` work there.

Reached in the container: on `tamxos-next`, the running TamXOs mounted a
stick made by Linux, copied a 12 MB file onto TamFS with the checksum
Linux reads, wrote, moved and removed files, copied a tree of 300
pictures both ways, and `fsck.exfat` and Linux found the stick clean
with what TamXOs wrote.

### M26e – Quotes in the shell, version 0.3.0 (reached in the container)

Double quotes keep a path with spaces together, as names on Windows
sticks and partitions need them, and Tab puts such a name into quotes by
itself (`docs/guide/shell.md`).

Reached in the container: on `tamxos-next`, an SSH session made, wrote,
completed, listed and removed `"/boot/Eigene Bilder/Foto vom See.txt"`.

### M26f – Compressed NTFS and CompactOS, version 0.4.0 (reached in the container)

Files that NTFS compresses (LZNT1) and files that CompactOS packed with
XPRESS or LZX read like any other under `/mnt` (ADR 0041,
`docs/kernel/m26f-design.md`); `kernel/ntfs_lz.tmxl` holds the three
decoders.

Reached in the container: on `tamxos-next`, the running TamXOs copied a
compressed file of 6 MB and two CompactOS files in LZX and XPRESS from an
NTFS disk made by ntfs-3g and wimlib onto TamFS, each with the checksum
of its original, and ran all 95 host tests on itself.

### M27 – Writing NTFS, version 0.6.0 (reached in the container)

An NTFS partition that Windows left clean mounts read-write (ADR 0042,
`docs/kernel/m27-design.md`): `kernel/ntfsw.tmxl` makes and removes
directories, writes, replaces, renames and moves files, grows the MFT,
and writes the index of every directory it changes anew. A hibernated
Windows, fast startup or an unclean shutdown keep the partition
read-only.

Reached in the container: on `tamxos-next`, the running TamXOs wrote on
an NTFS disk made by ntfs-3g, copied a 12 MB file and 500 files both
ways, moved, renamed and removed files, and ntfs-3g read every file with
its checksum and `ntfsfix` found the volume clean. Against Windows
itself (`scripts/chkdsk-test.ps1`): on a VHD that Windows formatted and
filled, with a compressed folder, CompactOS files in LZX and XPRESS and
1000 small files, TamXOs read every file with its checksum, then copied,
moved, renamed and removed; `chkdsk` found no problems, and Windows read
everything TamXOs wrote.

### M28 – A host tool for TamFS (reached on the developer machine)

`tools/tamfs`, in Rust with the standard library only, reads a TamXOs
disk on another computer: the TamFS partition of a GPT disk or an image,
the encrypted volume with its passphrase, the newest journal record in
memory, `info`, `ls`, `cat`, `get` and `check` (ADR 0043,
`docs/guide/host-tool.md`).

Reached on the developer machine: the tool read the encrypted disk of
`tamxos-next`, found it clean, and copied out a tree of 104 files that
scp had put there, each with its checksum.

### M29 – Hardening, version 0.5.0 (reached in the container)

Data can no longer run as code and the kernel's code can no longer be
written (NX and `CR0.WP`); a review of every network parser found no
out-of-bounds access and closed the ways to hold a connection slot or
to make the server work for free; fuzz tests mutate the inputs of the
IP stack, the desktop, TLS, SSH, scp and SFTP (ADR 0044,
`docs/kernel/m29-design.md`).

Reached in the container: on `tamxos-next`, the selftest `nx` passed
under UEFI, `run` and `test` still ran in the run area with their fault
recovery, `bootnext` reached the UEFI runtime services, the SSH, SFTP,
scp, desktop, echo and packet-loss tests passed, and all 98 host tests,
the three fuzz tests among them, passed on TamXOs itself.

### M30 – Shrinking NTFS, version 0.7.0 (reached in the container)

`shrink` takes a Windows volume as it takes Debian's ext4 (ADR 0045,
`docs/kernel/m30-design.md`): `kernel/ntfs_shrink.tmxl` checks that
every cluster has one owner and that `$Bitmap` agrees, copies what lies
past the new end into free clusters below it, rewrites the run lists,
`$Bitmap`, `$BadClus` and the boot sectors through the undo log of M24,
checks the result and shortens the partition; `ntfs info` runs the
check alone and tells the smallest size. A hibernated, dirty or
BitLocker volume is refused.

Reached in the container: on `tamxos-next`, the stick shrank an NTFS
disk made by ntfs-3g from 254 to 120 MiB with files past the new end
moved into holes in pieces, undid a shrink stopped after two batches,
and `ntfsfix`, `ntfsresize` and ntfs-3g found the volume sound with
every file intact. Against Windows itself
(`scripts/chkdsk-shrink-test.ps1`): a VHD that Windows formatted and
filled was shrunk from the stick, and Windows saw the smaller
partition, `chkdsk` found no problems and every file read with its
checksum.

### What comes next

[roadmap2.md](roadmap2.md) holds the next milestones: the desktop with
windows, a start screen and a logo, programs as processes, a file
manager, an editor and the other cores. The options of this roadmap –
bounds checks in the language, unlocking the encrypted disk over SSH,
FUSE on the host tool – are listed there under the options after it.
