# ADR 0088 – The space `guest@T` and the connector

Status: accepted (0.48.0)

## Context

M60 gave the Linux guest a PCI bus, a disk, a console and a network
card; its device models read the guest's memory through `trust`ed
`@u8` pointers after a page walk (`vmvq_copy_in`, `vmvq_rd64`), and the
block device read a request's chain twice, once to check it and once to
transfer it (ADR 0086 named the limit). Between the two reads the guest
may change the descriptor: the classic double fetch of every hypervisor
and every kernel that reads user memory. M61 of roadmap 5 asks for the
guest's memory as a space of its own in TamXL whose rules make the
double fetch a compile error, and for a way to talk to the guest:
messages over `virtio-vsock`, bulk data through shared memory, a
library procedure that asks a daemon in the guest and gets an answer or
a precise refusal. The language question was the round's first, and the
user decided it before any device was built: an affine binding, a `for`
counter that may index a guest table, and vsock tried first.

## Decision

- **A space, not an intrinsic and not a convention.** `guest@T` joins
  `mem`, `port`, `mmio`, `phys` and `frame` as the sixth built-in space
  (`Space::Guest` in the seed, `SP_GUEST` 6 in the self-hosted compiler).
  Like `phys@` it is never dereferenced, indexed or used for a field as
  a value; unlike `phys@` the address of a field or an element, `&d.addr`,
  `&t[i]`, is allowed and has the type `guest@F`. Reading happens only in
  a procedure that takes a `guest@T`, converts it with `trust` and walks
  the guest's page tables (`kernel/guestmem.tmxl`): no intrinsic, so the
  code generator is unchanged, and a `guest@` pointer compiles to the
  address it is. Intrinsics `guest.read`/`guest.copy` were rejected
  because the novelty would have moved into the code generator; a
  library with `trust` alone was rejected because it answers the
  research question with a count, not a rule.
- **A binding is affine.** Every occurrence of a `guest@` local or
  parameter uses it whole; `&p.f` uses the field, `&p[2]` the element 2,
  `&p[k]` every element; a second use of the same place, or of a place
  inside a used one, is refused ("guest@ pointer 'd' was already used; a
  place in the guest is read once"). Distinct fields and distinct
  constant indexes are distinct places; the operands of `==` and `!=`
  use nothing; a `var` assigned anew starts fresh. A value is read from
  the guest once and used as a copy afterwards; what the code needs
  twice it keeps in a copy. The rule is intraprocedural and
  flow-insensitive like the rules of `frame@` and `secret`: both
  branches of an `if` count as one path.
- **Loops are covered by their counters.** A use inside a loop entered
  after the binding is refused, unless a `for` counter of every such
  loop indexes the path: `&t[i]` inside `for i in 0 .. n do` reads every
  element once, since the counter takes each value once; a `while` loop
  or an index computed from the counter does not count. This is the
  indexing the user chose over a `trust` per round, which would have
  hidden the reads in the trust count.
- **Only locals and parameters hold one.** No static, record field,
  union payload, constant, array or pointer target has the type; nothing
  returns one; a store goes only into a `var` local; `&p` of one is
  refused; `mem.copy` and `sys.call` take none; a run program may not
  name the space. A `guest@` pointer is made only by `trust guest@T`
  from a `u64`, counted like every `trust`: the build's trust count is
  the measure of how many guest pointers the kernel makes, and the
  convention of the hypervisor's code is one `trust` per guest object
  per handling (a descriptor, a request header, a buffer), with every
  field read once through the binding.
- **Both compilers, the same answers.** The seed and the self-hosted
  checker implement the rule with the same messages; the seed's
  `guest_tests.rs` and the self-hosted `check_test.tmxl` hold the
  accepted and refused programs, and `selfhost-test` keeps the bytes of
  the kernel equal, since the code generator did not change. A
  bootstrap from before M61 does not know the space.
- **vsock as a transitional device.** The guest gets a virtio-pci
  device with the ids 0x1012 and subsystem 19 on the legacy transport of
  M60a, since Linux's legacy probe takes any id of 0x1000 to 0x103F and
  reads the device type from the subsystem; QEMU never built such a
  device, so the live check comes first, with virtio-console's
  multiport as the fallback if the driver refuses it. TamXOs is CID 2,
  a guest 3 plus its slot; the host side keeps a few connections per
  guest with the protocol's credit, and a daemon in the guest image
  answers on port 5000 with framed messages.
- **Shared memory as a device over a share.** A plain PCI device with
  the ids of ivshmem has a BAR2 backed by the frames of a share of M56b
  made for the guest's user at its start; a program maps the same frames
  with `sys_share_map` by the id `guest_shm` returns, the daemon maps
  the device's resource through sysfs, and messages over vsock name
  offsets in it. No new memory service was needed.

## Consequences

- The hypervisor's reads of guest memory are visible as types: a device
  model reads a descriptor once into a copy, and a second read of the
  same field or a read inside a loop is a compile error, not a review
  finding. `vmblk` walks a chain once and checks the copy.
- The rule refuses some correct programs: two reads of one field in two
  branches, a dynamic index outside a `for`, a helper that takes the
  same pointer twice. The fixes are a copy, a counter or a fresh `trust`,
  all visible in the source and the last in the count.
- `lib/guest.tmxl` gives programs `guest_ask` and `guest_shm`; `vm ask`
  gives the shell the same; `vm` lists the connections and the share.
- Limits of M61: one connection per request, four per guest, messages
  up to 4 KiB and answers up to the caller's buffer, a 2 s wait, no
  connection from the guest to TamXOs, the share's size fixed at the
  guest's start, the event queue unused.
