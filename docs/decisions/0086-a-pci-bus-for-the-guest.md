# ADR 0086 – A PCI bus for the guest

Status: accepted (0.46.0)

## Context

ADR 0085 brought Debian's kernel 6.12 to its busybox prompt in a guest:
interrupts from a local APIC and a pair of 8259s, a 16550 for the
console, the 8254 and the CMOS clock. The guest had nothing to keep:
no disk, no second console, no network. M60 of roadmap 5 gives it
virtio devices, and M60 is split in two like M59: M60a brings a PCI bus
with a disk (virtio-blk over an image on TamFS) and a console
(virtio-console), M60b the network (virtio-net). The questions of M60a
were how Linux finds the devices without ACPI tables and with `noapic`,
which of virtio's transports the hypervisor can serve without decoding
instructions, how a device's interrupt reaches the guest, where a
request runs and with whose rights, and how the guest's image gets the
drivers that Debian's kernel has as modules.

## Decision

- **Configuration mechanism 1 with a host bridge.** The guest's bus is
  bus 0 behind ports `0xCF8` (the address register) and `0xCFC` to
  `0xCFF` (the data window), which every exit already reaches as port
  I/O. Linux's `pci_direct` probes it without ACPI: `pci_check_type1`
  writes `0x80000000` to the address register and reads it back, and
  `pci_sanity_check` wants a host bridge or a display device among the
  first devices. Device 0 is therefore an Intel 440FX host bridge
  (`8086:1237`, class `0x0600`) without BARs or capabilities; devices 1
  to 3 are virtio devices. ECAM behind an EPT violation was the other
  way and was left out, since an EPT violation gives only the address,
  not the access, and would need an instruction decoder.
- **Legacy virtio-pci over port I/O, not virtio 1.0 over MMIO.** Every
  virtio device is a transitional device (revision 0, the legacy ids
  `0x1001` for the disk and `0x1003` for the console) whose register
  file lies in BAR0, 64 I/O ports from `0xC000 + n × 0x40`. An `in` or
  `out` exits with its port, width and value in the exit
  qualification and the registers, so the hypervisor reads a request
  without decoding the instruction or walking the guest's page tables.
  Virtio 1.0's registers lie in memory BARs: every access would be an
  EPT violation whose instruction the hypervisor would have to fetch
  through the guest's page tables and decode. Linux 6.12 still drives
  the legacy interface (`virtio_pci_legacy`) when the device's revision
  is 0. The queues are the legacy split virtqueues at `pfn × 4096` in
  the guest's memory, which the hypervisor reads and writes by guest
  physical address through the EPT tables, page by page.
- **The MSI-X table is a page of guest memory.** BAR1 of device n is
  one page at `0xFEB00000 + n × 4096`, above the guest's RAM and below
  the local APIC, outside every e820 entry: the MSI-X table at its
  start, the pending bit array (PBA) at `0x800`. `vmpci_setup` maps a
  frame of the owner `guest` there through `ept_map`, so the guest's
  writes into the table cost no exit. The hypervisor reads the entry
  when the device fires – the vector is the low byte of its data, the
  address is not looked at, since the guest has one virtual CPU – and
  requests the vector at the guest's APIC; while the function or the
  entry is masked, it sets the entry's bit in the PBA instead, and
  `vmint_poll` delivers it once the mask clears. The hypervisor never
  writes the page except the PBA. Without MSI-X (the guest's driver
  did not enable it) the device raises its INTx line on the 8259s, line
  10 for device 1, 11 for device 2, 12 for device 3, named in the
  header's interrupt line register, which Linux takes without a routing
  table; reading the ISR status lowers the line. Debian's 6.12 takes
  MSI-X on `tamxos-next`, so INTx is the fallback the host tests cover.
  `vmint.tmxl` stays the only place that decides what the guest takes.
- **Requests run inside the notify exit.** A write to a queue's notify
  register runs the device on the core that runs the guest: the disk
  drains every available chain, reads or writes the image and hands
  each chain back with an interrupt before the guest is entered again.
  The image is reached inside `enter fs` with the rights of the user
  who started the guest (`users_enter(g.uid, g.admin)`), the same way a
  program's file services run on a core; every transfer goes through a
  bounce buffer of 4 KiB on the core's stack. A request is checked
  whole before anything moves: the header readable and at least 16
  bytes, the status byte writable, every data buffer in the right
  direction and whole sectors, the sectors inside the image. Queuing
  the requests for a thread of the first core would have needed a wake
  path into the halted guest and a second copy of the chain's state;
  the synchronous way needs neither and is enough for a disk on TamFS.
- **One image per guest name.** `vm disk <name> <MiB>` makes
  `/vm/<name>/disk` as a sparse file; `vm start <name>` attaches it as
  virtio-blk when it exists, the guest sees `/dev/vda`. Nothing else is
  configured: a guest has a disk when its directory holds one.
- **A virtio-console beside the serial port.** Every Linux guest has
  one; the bytes it transmits land in the guest's console ring next to
  the 16550's, so `vm output` and `vm console` show both. Its receive
  queue's buffers wait; the serial port stays the way in.
- **The guest's image loads its modules itself.** Debian's kernel has
  `virtio_pci` and `virtio_console` built in but `virtio_blk`, `ext4`
  and what ext4 needs as modules. The helper in `docker/guest/` unpacks
  those modules into the initramfs, and `/init` loads them with busybox
  `insmod` in the order of `modules.dep` before the prompt; a module
  that fails is named and the boot goes on. A kernel of our own
  configuration would have spared the modules but made the helper build
  a kernel; Debian's stays the guest, unchanged.

## Consequences

- `vm disk linux 64` and `vm start linux` give the guest `/dev/vda`;
  it formats it, mounts it, writes a file and finds it again after `vm
  stop` and a new `vm start`. `/sys/bus/pci/devices/0000:00:01.0/vendor`
  says `0x1af4`, `/proc/interrupts` names the virtio devices, `echo
  hvc-ok > /dev/hvc0` shows in `vm output`, and `vm` lists the disk
  with its read and write requests. The hello guest has no bus: its
  configuration ports read all ones as before.
  `scripts/vm-linux-test.ps1` checks it.
- A guest takes `2 + VM_PCI_DEVS` frames more for its MSI-X pages and
  the tables that map them; they count in the guest's frames, and
  `ept_free` gives them back with the rest.
- Known limits of M60a: the devices offer no features (no read-only
  flag, no flush feature, no segment or size limits, no multiport
  console); no configuration-change interrupt is ever raised; the PCI
  status register's interrupt bit is not modelled; one disk per guest,
  shared by every guest of that name, so two running guests of one name
  write the same image, and nothing on TamXOs is kept from writing it
  meanwhile; an image removed while its guest runs comes back sparse at
  the guest's next write; the requests run synchronously and hold the
  core, and every 4 KiB piece is one TamFS write; a chain is read once
  to check it and again to move its data, so a guest that changes it
  meanwhile only harms its own request (every access stays inside the
  guest's memory and the image); the console's receive queue is never
  fed; no virtio-net until M60b.
- M60b adds virtio-net on the same bus and transport.
