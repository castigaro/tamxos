# M60a – A PCI bus for the guest

ADR 0086 decides the shape; this page holds the details. Version
0.46.0, the first half of M60 in roadmap 5: the Linux guest of M59b
(`docs/kernel/m59b-design.md`) gets a PCI bus with a host bridge and
two virtio devices, a disk over an image on TamFS and a console beside
the serial port. M60b adds virtio-net.

## The pieces

| File | What |
| --- | --- |
| `kernel/virt/guest.tmxl` | the records `VmVirtq`, `VmPciDev`, `VmPci`, `VmBlk`; `Guest.pci`, `blk`, `uid`, `admin`; the constants `VM_PCI_*`, `VM_VQ_PER_DEV`, `VM_VIRTIO_*` |
| `kernel/virt/ept.tmxl` | `ept_map`: one page outside the guest's RAM onto a frame, the tables on the way counted |
| `kernel/virt/vmpci.tmxl` | the bus: the configuration ports (`vmpci_in`, `vmpci_out`), the headers byte by byte (`vmpci_cfg_byte`, `vmpci_cfg_write`), BAR sizing, MSI-X (`vmpci_msix_fire`, `vmpci_msix_poll`), INTx (`vmpci_intx`, `vmpci_intx_sync`), `vmpci_setup` |
| `kernel/virt/vmvirtq.tmxl` | the legacy split virtqueue in guest memory: the copies by guest physical address (`vmvq_copy_in`, `vmvq_copy_out`, `vmvq_read`, `vmvq_write`, `vmvq_rd16/32/64`, `vmvq_wr16/32`), the layout, `vmvq_next`, `vmvq_desc`, the walk (`VmvqWalk`), `vmvq_push`, `vmvq_no_interrupt` |
| `kernel/virt/vmvirtio.tmxl` | the legacy register file in BAR0 (`vmvirtio_in`, `vmvirtio_out`), the reset, the notify, `vmvirtio_interrupt` |
| `kernel/virt/vmblk.tmxl` | virtio-blk: the configuration, the request chain, read, write, flush, get id, the status byte |
| `kernel/virt/vmvcon.tmxl` | virtio-console: the configuration, the transmit queue into the console ring |
| `kernel/virt/vmdisk.tmxl` | the image behind the disk: `vmdisk_sectors`, `vmdisk_read`, `vmdisk_write`, `vmdisk_flush` inside `fs` |
| `kernel/virt/vmdev.tmxl` | the configuration ports `0xCF8`–`0xCFF` and the BAR0 ports `0xC000`–`0xC0FF` before the byte-wide devices |
| `kernel/virt/vmint.tmxl` | `vmint_poll` also delivers MSI-X entries whose mask cleared and puts every device's INTx level on its line |
| `kernel/virt/vm.tmxl` | `vm_disk_attach`, `g.uid` and `g.admin`, `vmpci_setup` in `vm_start_linux`, `vm_linux_extra` with the MSI-X pages |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl` | `vm disk`, the disk in the listing, the usage and help lines |
| `docker/guest/make-guest.sh` | the disk's modules in the initramfs, `/init` loads them, more applets |
| `kernel/virt/tests/vmpci_test.tmxl`, `vmvirtq_test.tmxl`, `vmvirtio_test.tmxl`, `vmblk_test.tmxl`, `vmvcon_test.tmxl`, `vmdisk_test.tmxl` | host tests of the new modules |
| `kernel/virt/tests/vmdev_test.tmxl`, `vmint_test.tmxl`, `ept_test.tmxl`, `vmexit_test.tmxl`, `proc_test.tmxl`, `shell_test.tmxl` | the additions to the existing tests |
| `scripts/vm-linux-test.ps1` | the disk round trip on `tamxos-next` |

## The records

| Record and field | Meaning |
| --- | --- |
| `VmVirtq.size` | the entries the queue offers, 128, 0 for a queue the device does not have |
| `VmVirtq.pfn` | the guest page frame of the ring, 0 while unset |
| `VmVirtq.vector` | its MSI-X entry, `VM_PCI_NONE` (`0xFFFF`) for none |
| `VmVirtq.last_avail`, `used_idx` | the available entries taken and the used entries published, counters that only grow |
| `VmVirtq.kicks`, `interrupts` | notifications and interrupts, for the tests |
| `VmPciDev.kind` | `VM_VIRTIO_NONE` (the bridge or an empty slot), `VM_VIRTIO_BLK`, `VM_VIRTIO_CONSOLE`, `VM_VIRTIO_NET` (M60b) |
| `VmPciDev.present` | the slot is in use |
| `VmPciDev.command` | the command register, bits 0, 1, 2 and 10 |
| `VmPciDev.msix_ctrl` | the message control's enable (bit 15) and function mask (bit 14) |
| `VmPciDev.msix_frame` | the host frame of BAR1's page, 0 while unmapped |
| `VmPciDev.msix_pending` | the entries waiting for their mask to clear, a copy of the PBA |
| `VmPciDev.line`, `intx` | the INTx line on the 8259s and its level |
| `VmPciDev.features`, `guest_features` | the features offered (0) and taken |
| `VmPciDev.status`, `isr`, `queue_sel`, `config_vector` | the legacy registers |
| `VmPciDev.vq` | three queues, `VM_VQ_PER_DEV` |
| `VmPciDev.bar_written` | BAR0 and BAR1 as the guest last wrote them, byte by byte |
| `VmPciDev.irq_reg` | the interrupt line register, which the guest may overwrite |
| `VmPci.addr` | the address register `0xCF8` |
| `VmPci.devs` | `VM_PCI_DEVS` (4) slots: 0 the host bridge, 1 to 3 virtio devices |
| `VmBlk.sectors` | the image's size in sectors of 512 bytes, 0 without a disk |
| `VmBlk.path`, `path_len` | the image's path on TamFS, `vm/<name>/disk` |
| `VmBlk.reads`, `writes`, `errors` | the read and write requests served and the failed ones |
| `Guest.uid`, `admin` | the user who started the guest, whose rights the devices use |

`vm_reset` zeroes the whole guest record, so a slot used again starts
without a bus and without a disk; `vmpci_setup` zeroes `g.pci` once
more before it builds the bus.

## The bus as Linux sees it

Configuration mechanism 1: a 32-bit write of port `0xCF8` stores the
address register, a 32-bit read returns it (Linux's `pci_check_type1`
writes `0x80000000` and reads it back); any other width there reads all
ones and takes nothing. Ports `0xCFC` to `0xCFF` are the data window:
with bit 31 of the address set, bus 0 (bits 23:16), a present device
below `VM_PCI_DEVS` (bits 15:11) and function 0 (bits 10:8), an access
of 1, 2 or 4 bytes goes to register `(addr & 0xFC) + (port - 0xCFC)`;
everything else reads all ones and takes nothing. A header is answered
one byte at a time (`vmpci_cfg_byte`) and written one byte at a time
(`vmpci_cfg_write`); wider accesses are made of bytes. A guest without
the host bridge – the hello guest, which never runs `vmpci_setup` –
reads all ones at every configuration port.

Device 0 is the host bridge: vendor `0x8086`, device `0x1237` (the
440FX), class `0x060000`, header type 0, status 0 (no capabilities),
every BAR 0; only its command register is writable. Linux's
`pci_sanity_check` needs it.

The header of virtio device n (1 to 3):

| Offset | Value |
| --- | --- |
| `0x00` | vendor `0x1AF4` |
| `0x02` | device id: `0x1001` disk, `0x1003` console, `0x1000` network (the legacy ids) |
| `0x04` | command: bits 0 (I/O), 1 (memory), 2 (bus master) and 10 (INTx disable) writable |
| `0x06` | status `0x0010`: a capabilities list |
| `0x08` | revision 0, the transitional device |
| `0x09` | class: `0x010000` disk, `0x078000` console, `0x020000` network |
| `0x0E` | header type 0 |
| `0x10` | BAR0: I/O at `0xC000 + n × 0x40`, bit 0 set |
| `0x14` | BAR1: 32-bit non-prefetchable memory at `0xFEB00000 + n × 4096` |
| `0x18`–`0x27` | BARs 2 to 5: 0 |
| `0x2C` | subsystem vendor `0x1AF4` |
| `0x2E` | subsystem id, the virtio device type: 1 network, 2 disk, 3 console |
| `0x30` | expansion ROM 0 |
| `0x34` | capabilities pointer `0x40` |
| `0x3C` | interrupt line, writable, `10 + n - 1` at the start |
| `0x3D` | interrupt pin 1 (INTA) |
| `0x40` | MSI-X capability: id `0x11`, next 0 |
| `0x42` | message control: table size − 1 (3, `VM_PCI_MSIX_ENTRIES` 4) in bits 10:0, the guest's bits 14 (function mask) and 15 (enable) |
| `0x44` | table: offset 0 in BAR1 (value 1) |
| `0x48` | PBA: offset `0x800` in BAR1 (value `0x801`) |

BAR sizing: Linux writes all ones to a BAR, reads the size mask back
and writes the old value again. `bar_written` keeps what the guest
last wrote, byte by byte; while it holds all ones, BAR0 reads
`0xFFFFFFC1` (64 ports, I/O) and BAR1 `0xFFFFF000` (one page), and any
other value reads the fixed base. Nothing moves a BAR. Linux reads the
interrupt line register for INTx, since the guest has no routing table.
The places are the constants of `kernel/virt/guest.tmxl`: `VM_PCI_IO_BASE`
`0xC000` and `VM_PCI_IO_STEP` `0x40` for BAR0, `VM_PCI_MEM_BASE`
`0xFEB00000` for BAR1, `VM_PCI_PBA` `0x800` in that page and
`VM_PCI_LINE_FIRST` 10 for the first INTx line.

`vmpci_setup(g)` runs in `vm_start_linux` after the guest's memory,
kernel, initrd and MP table are in place: it zeroes `g.pci`, makes the
host bridge present, puts virtio-blk into slot 1 when `g.blk.sectors`
is not 0 and the console into the next free slot. Each virtio device
(`vmpci_add`) gets its queues (128 entries each: one for the disk,
receive and transmit for the console), every vector `VM_PCI_NONE`, its
line and a frame of the owner `guest` mapped at its BAR1 address with
`ept_map`, every table entry's vector control masked (bit 0). The
frame and the tables `ept_map` added count in `g.frames`; when a frame
runs out, `vmpci_setup` returns false and `vm_start_linux` ends the
start with `VM_START_MEM`.

## The transport

The legacy virtio-pci registers of device n lie in BAR0, offset
`(port - 0xC000) % 0x40`; `vmdev.tmxl` passes ports `0xC000` to
`0xC0FF` with their width to `vmvirtio_in` and `vmvirtio_out` before
it answers the byte-wide devices.

| Offset | Width | Register |
| --- | --- | --- |
| `0x00` | 32 | device features, read only: 0 |
| `0x04` | 32 | guest features, kept masked by the device's |
| `0x08` | 32 | queue address: the selected queue's `pfn`; a write also resets its indexes |
| `0x0C` | 16 | queue size, read only; 0 for a queue the device does not have |
| `0x0E` | 16 | queue select |
| `0x10` | 16 | queue notify: the queue's `kicks` up, the device drains it |
| `0x12` | 8 | device status; a write of 0 resets the device |
| `0x13` | 8 | ISR status: a read returns it, clears it and lowers the INTx line |
| `0x14` | 16 | configuration vector, only while MSI-X is enabled |
| `0x16` | 16 | queue vector, only while MSI-X is enabled |
| `0x18` or `0x14` | | the device configuration, from `0x18` with MSI-X enabled, from `0x14` without |

A vector written that names no entry below `VM_PCI_MSIX_ENTRIES` reads
back as `VM_PCI_NONE`, which is how Linux learns that an assignment
failed. The reset clears every queue's `pfn`, indexes and vector,
`guest_features`, `isr`, `status`, `queue_sel`, `config_vector` and the
INTx level.

### The virtqueue

The legacy layout at `pfn × 4096` in guest memory, for a queue of
`size` entries:

| Part | Where | Contents |
| --- | --- | --- |
| descriptor table | `pfn × 4096` | 16 bytes each: address u64, length u32, flags u16 (`VMVQ_F_NEXT` 1, `VMVQ_F_WRITE` 2), next u16 |
| available ring | right after the descriptors | flags u16 (`VMVQ_AVAIL_NO_INTERRUPT` 1), idx u16, ring of `size` u16, used_event u16 |
| used ring | the next 4096-byte boundary | flags u16, idx u16, ring of `size` elements (id u32, length u32) |

Every access goes through `ept_host_frame` page by page, so a buffer
may cross pages and an unmapped page makes the access fail;
`ept_host_frame` finds only pages of the guest, so a guest address
can never reach the host's memory. `vmvq_next` reads the available
index and, while it differs from `last_avail` modulo 65536, takes the
head at `ring[last_avail % size]` and advances `last_avail`;
`VMVQ_NONE` (`0x10000`) when nothing waits. A chain is walked with a
`VmvqWalk`: `vmvq_walk_next` reads descriptor `next`, follows the next
flag and stops after `size` descriptors, marking the walk `bad` on a
descriptor out of range or unreadable and on a cycle. `vmvq_push`
writes the used element at `used_idx % size` first and then the used
index, as the guest's driver expects. The caller raises the interrupt.
The ring's flags are named `VMVQ_*`, since `VIRTQ_*` belong to the host
driver `kernel/virtio.tmxl`.

### Interrupts

`vmvirtio_interrupt(g, d, q)` is the only path that raises a device's
interrupt. Unless the available ring's flags ask for none, it sets bit
0 of the ISR status, counts the queue's `interrupts` and then:

- with MSI-X enabled, `vmpci_msix_fire` for the queue's vector (none
  when it is `VM_PCI_NONE`): it reads the entry (address low and high,
  data, vector control) from the page at `msix_frame`; while neither
  the function mask nor the entry's mask bit is set it calls
  `vmapic_request(g, data & 0xFF)`, else it sets the entry's bit in
  the PBA at `0x800` of the page and in `msix_pending`. The address is
  not looked at: the guest has one virtual CPU, and an MSI is always a
  fixed interrupt to it. `vmint_poll` calls `vmpci_msix_poll`, which
  delivers a pending entry once the function is open and the entry's
  mask clear, and clears its PBA bit.
- without MSI-X, `intx` goes high and `vmpci_intx_sync` puts the level
  on the device's 8259 line at once (line 10 is the slave's line 2,
  vector `0x3A` with Linux's bases). A read of the ISR status lowers
  it the same way. `vmint_poll` also puts every device's level on its
  line, but the immediate update keeps a fall and a new rise between
  two polls from losing the edge on the edge-triggered 8259 model.
  Bit 10 of the command register holds the line low. Debian's 6.12
  takes MSI-X on `tamxos-next` (`/proc/interrupts` shows
  `PCI-MSIX-0000:00:01.0 … virtio0-req.0` and the console's
  `virtio1-input`/`virtio1-output`); INTx is the fallback the host
  tests cover.

The guest's MSI-X page is the guest's memory: it writes the table and
the masks without an exit, and the hypervisor reads them when it fires
and polls. It writes nothing there but the PBA, and only through
`vmpci_pba`.

## virtio-blk

No features. The configuration is the capacity in sectors, a u64 at
offset 0 (`vmdisk_sectors`), zeros after it. One queue.

A request is a chain of at least two descriptors: a device-readable
header of at least 16 bytes (type u32 at 0, sector u64 at 8), data
descriptors, and a device-writable status byte last.

| Type | Served |
| --- | --- |
| 0 read | every data descriptor device-writable and whole sectors; `vmdisk_read` into the bounce buffer, then into guest memory |
| 1 write | every data descriptor device-readable and whole sectors; from guest memory into the bounce buffer, then `vmdisk_write` |
| 4 flush | `vmdisk_flush` |
| 8 get id | `tamxos`, NUL-padded to 20 bytes, into the first data descriptor (device-writable) |
| other | status 2, not supported |

The chain is checked whole before anything moves (`vmblk_request`,
`vmblk_data_ok`): a broken walk, fewer than two descriptors, a short or
device-writable header, a status descriptor that is device-readable or
empty, a data descriptor in the wrong direction or not whole sectors,
a get id without a data descriptor. Such a chain gets status 1 where
its status byte can be written, counts `errors` and is handed back
with length 0. A transfer that fails (an address outside the guest, a
sector outside the image, a refusal of the file system) ends with
status 1 and counts `errors`. `reads` and `writes` count the
well-formed read and write requests. The used length is the bytes
written into device-writable descriptors: the data read or the id,
plus the status byte. `vmblk_kick` drains the queue, at most `size`
chains per notify, with one interrupt per chain.

The data moves in pieces of 4096 bytes through a bounce buffer on the
stack (the core's stack holds 64 KiB, and two guests may run on two
cores at once, so a static would need one per guest). The chain is
walked again for the transfer; a guest that changes it after the check
only harms its own request, since every copy stays inside its memory
and every sector inside its image.

### The image

`kernel/virt/vmdisk.tmxl` is the image behind the disk: `/vm/<name>/disk` on
TamFS, sectors of 512 bytes. `vmdisk_read(g, sector, dst, n)` and
`vmdisk_write(g, sector, src, n)` move n bytes, a multiple of 512, and
refuse a guest without a disk and anything past the end
(`vmdisk_fits`); both run inside `enter fs do ... end` with
`users_enter(g.uid, g.admin)` and `users_leave()`. A read must return
all n bytes; holes read as zeros. Every write is a TamFS transaction
of its own, so `vmdisk_flush` only says whether a disk is attached.
They are `in any` and run on the core inside the notify exit:
`vmx_slice` → `vmexit_handle` → `vmexit_io` → `vmdev_out` →
`vmvirtio_out` → `vmblk_kick` → `vmdisk_write`, entering `fs` as a
program's file services do on a core.

## virtio-console

No features. The configuration reads 80 columns and 25 rows (u16 at 0
and 2). Queue 0 receives: the guest's buffers wait there, nothing
feeds them in M60a. Queue 1 transmits: `vmvcon_kick` drains every
chain, puts the bytes of its device-readable descriptors (at most
64 KiB each) into the console ring with `vm_con_put`, beside the
16550's bytes, skips device-writable ones and an unmapped buffer,
hands the chain back with length 0 and raises the interrupt. A notify
of queue 0 is only counted.

## The start

`vm_start_linux` sets `g.uid` and `g.admin`; inside the `enter fs` that
loads the kernel, after `vmboot_load` succeeded, `vm_disk_attach(g,
name, n)` (`in fs`) makes `vm/<name>/disk` with `vmboot_path` and
attaches it when `fs_exists` finds it and `fs_size` says at least 512
bytes: `blk.sectors` is the size divided by 512, `blk.path` and
`path_len` the path. Otherwise the guest has no disk. Every guest
started from the same set shares that image. After
`vmboot_mp` it calls `vmpci_setup`, and a false ends the start with
`vm_end` and `VM_START_MEM`. `vm_linux_extra(mib)` counts `2 +
VM_PCI_DEVS` frames more: the MSI-X pages and the page directory and
page table that map them. `vm_start_hello` and `vm_end` are unchanged;
`ept_free` frees the MSI-X pages with every other frame.

## The shell

| Command | Answer |
| --- | --- |
| `vm disk <name> <MiB>` | makes `/vm/<name>/disk` of 1 to 4096 MiB (`SHELL_VM_DISK_MAX`) with the shell user's rights, as a sparse file by one zero byte written at its last position; `disk /vm/<name>/disk: <MiB> MiB` |

Errors: `vm: disk exists` for an image already there, `vm:
/vm/<name>/disk: <reason>` when the file system refuses, the usage line
for a bad name (`vmboot_name_ok`), a size outside 1 to 4096, a missing
argument or an extra word. Any user may make an image in a directory
they may write. The usage line is `usage: vm [hello | start <name>
[<MiB>] | stop <id> | output <id> [<bytes>] | send <id> [<text>] |
console <id> | disk <name> <MiB>]`.

`vm` lists each guest as `guest <slot> pid <pid> <state> <kind> exits
<n> irq <n> [disk <MiB>M blk <reads>/<writes>] <KiB>K con <bytes>`, the
disk part only for a guest with a disk.

## The guest image

`docker/guest/make-guest.sh` unpacks the modules of the disk from the
kernel's `/lib/modules/<version>/kernel/` (`.ko.xz`, `busybox unxz -c`)
into the initramfs's `/lib/modules/`, in the order of `modules.dep`:
`crc32c_generic`, `crc16`, `mbcache`, `jbd2`, `ext4`, `virtio_blk`.
`crc32c_generic` comes first since Debian's `ext4` and `jbd2` declare
`softdep pre: crypto-crc32c`, which `insmod` does not follow, and ext4
needs it at mount time. A missing module stops the helper. `/init`
loads them with `insmod` after mounting `/proc`, `/sys` and `/dev` and
before `TamXOs guest ready`; a module that fails prints `init: insmod
<module> failed` and the boot goes on. The applets gain `insmod`,
`mke2fs`, `sync`, `mkdir`, `head`, `grep`, `cut`, `sed` and `lsmod`;
the initramfs has `/mnt`. `virtio_pci` (with the legacy interface),
`virtio_console` and `PCI_MSI` are built into Debian's kernel. The
initrd is about 1.75 MB; the command line is unchanged.

## Tests

- `kernel/virt/tests/vmpci_test.tmxl`: Linux's type-1 check and the sanity
  check's host bridge; the disk's and the console's headers read as
  bytes, words and dwords; an empty slot, another function, another
  bus and a clear enable bit; BAR sizing and its restore, BAR2 and the
  ROM staying 0; the command and line registers; the MSI-X capability;
  a fire through a table entry written into the mapped page; a masked
  entry waiting in the PBA; the function mask; the INTx level; a guest
  without a disk; `ept_free` giving every counted frame back; a setup
  that runs out of frames.
- `kernel/virt/tests/vmvirtq_test.tmxl`: the layout for 8, 128 and 256
  entries; a value and a 300-byte buffer across a page boundary;
  unmapped memory; chains of one and three descriptors; the used ring;
  indexes wrapping past 65536; a cycle and a descriptor out of range
  stopped.
- `kernel/virt/tests/vmvirtio_test.tmxl`: Linux's legacy probe (status 0,
  ACKNOWLEDGE, DRIVER, features, queue select and size, queue address,
  DRIVER_OK); the configuration with and without MSI-X; a vector read
  back as `VM_PCI_NONE`; a notify reaching the console with the MSI-X
  vector `0x51`; INTx on line 11 lowered by reading the ISR status; the
  no-interrupt flag; the reset; a notify on a queue without a ring.
- `kernel/virt/tests/vmblk_test.tmxl` (with `vmdisk` and no image, so every
  transfer fails and no file system is touched): status bytes, used
  lengths and counts; the id, whole and cut short; an unsupported type;
  four kinds of malformed chain, a chain without a status byte, a chain
  of one descriptor; two chains in one notify.
- `kernel/virt/tests/vmvcon_test.tmxl`: the configuration; chains of one and
  three descriptors (one across a page, one device-writable and
  skipped); two chains in one notify; a buffer in unmapped memory
  skipped; receive buffers left waiting.
- `kernel/virt/tests/vmdisk_test.tmxl` (the RAM file system of
  `kernel/tests/fs_outside.tmxl`): a guest without a disk refused; a
  sparse 1 MiB image at `vm/t/disk` reading zeros at its start and end;
  4096 bytes written at sector 8 and read back with the sectors around
  them still zero; a write at the last sector keeping the size; bounds
  refused; a plain user refused on a file with mode 060 that an admin
  may read; a removed image no longer read.
- `kernel/virt/tests/vmdev_test.tmxl` (21, 22): the PCI ports and the BAR0
  registers in 1, 2 and 4 bytes. `kernel/virt/tests/vmint_test.tmxl` (11 to
  14): an MSI-X fire reaching the IRR; a masked entry delivered after
  its mask cleared; INTx on line 10 taken as `0x3A` and falling when
  the ISR status is read; the command register's INTx disable.
  `kernel/virt/tests/ept_test.tmxl` (15 to 18): a device page at
  `0xFEB00000` beside a guest of four pages with its two tables; a
  second map refused, as are a RAM page, an unaligned page, a page
  beyond the span, a zero frame and a zero root; a second device page
  in the same table; `ept_free` giving back all 12 frames.
  `kernel/virt/tests/vmexit_test.tmxl` (19, 20): 4-byte and 2-byte `in` from
  a port nothing answers, `0xCFC` without a device, the address
  register through a 4-byte `out` and `in`. `kernel/tests/proc_test.tmxl`
  (451): `vm_disk_attach` without an image, with a 64 KiB image and
  with another name; `vm_linux_extra(256)`.
  `kernel/tests/shell_test.tmxl` (240 to 242): the usage for every bad
  form of `vm disk`; `vm disk linux 64` on the RAM file system with its
  size and last byte, a second call refused; the listing `irq 12 disk
  64M blk 3/4`.
- `scripts/vm-linux-test.ps1` (`tamxos-next`, nested): section 1
  removes an old image and checks `vm disk linux 64` and `vm: disk
  exists`; section 5b, after the M59b checks: `mke2fs -q /dev/vda`,
  `mount /dev/vda /mnt` with `tamxos-m60` written into `/mnt/marker`,
  `umount` (`DISK-OK`), `0x1af4` from
  `/sys/bus/pci/devices/0000:00:01.0/vendor`, a count above 0 from
  `grep -c virtio /proc/interrupts`, `hvc-ok` back from `echo hvc-ok >
  /dev/hvc0`, `vm` with `disk 64M blk` and reads and writes above 0;
  section 8b, after the first guest ended: a new `vm start linux`, the
  prompt, `mount /dev/vda /mnt && cat /mnt/marker` shows `tamxos-m60`,
  `umount`, `vm stop`, `no guests` before the memory comparison; the
  end removes `/vm/linux/disk`. `-DiskSeconds` (60) bounds the disk's
  answers.

## Known limits of M60a

The devices offer no features: no read-only flag, no flush feature (so
Linux treats the disk as write-through), no segment or size limits, no
multiport or size for the console. No configuration-change interrupt
is ever raised, and the PCI status register's interrupt bit (bit 3) is
not modelled. One disk per guest, found by the guest's name: two
guests of one name share the image (the second guest of 128 MiB in the
test is one, and never mounts it), nothing keeps TamXOs from writing an
image while its guest runs, and an image removed meanwhile comes back
sparse at the guest's next write, since `fs_write` creates missing
files. Requests run synchronously in the notify exit and hold the core
meanwhile; each 4 KiB piece is one TamFS write and transaction, and the
interrupt comes once per chain, not once per notify. The console's
receive queue is never fed, so the guest's input still comes through
the serial port. The network kind is known to the bus (two queues in
`vmpci_queues`) but never made. The test's check of `0000:00:01.0`
assumes the disk in slot 1. MSI-X addresses are not looked at, which
holds while a guest has one virtual CPU.

## What M60b needs

virtio-net on the same bus and transport: the guest's frames go out
through TamXOs' network card with a MAC address of the guest's own, so
the card runs promiscuous or with a unicast filter that holds the
guest's address; a receive ring per guest inside the `net` domain
takes the frames for that address, and a frame for a halted guest
wakes it through `vmint` like every other interrupt source. The
guest's own DHCP client asks the LAN for its address; TamXOs' stack
stays out of the guest's traffic.
