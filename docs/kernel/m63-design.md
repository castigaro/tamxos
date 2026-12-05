# M63 – The GTX 1650 in the guest

ADR 0090 decides the shape; this page holds the details. Version
0.50.0, the sixth milestone of roadmap 5: the big Lenovo's GTX 1650
(`01:00.0`, `10de:1f82`, TU117) and its HDMI audio function (`01:00.1`,
`10de:10fa`) go to a Linux guest by the hand-over of M62
(`docs/kernel/m62-design.md`), NVIDIA's open kernel module with the GSP
firmware starts the card there, and `nvidia-smi` answers through the
connector of M61 (`vm ask <id> run nvidia-smi`). The card needs four
things the e1000e and the NVMe did not: a window large enough for its
256 MiB BAR, its video BIOS, an interrupt path of its own beside its
audio function, and an answer to the question what TamXOs shows while
its only display device belongs to a guest.

## The pieces

| File | What |
| --- | --- |
| `kernel/pci.tmxl` | `pci_bar_size`, `pci_claim_framebuffer`, `pci_display_index`; `pci_claim_class` stays for host tests |
| `kernel/main.tmxl` | `pci_claim_framebuffer(info.fb_addr)` instead of `pci_claim_class(3)`, the boot line `kernel: display claimed by its framebuffer` |
| `kernel/virt/guest.tmxl` | `VM_PASS_MMIO_BASE` `0xC0000000`, `VM_PASS_VECTORS` 8, `VM_PASS_ROM_MAX` 0x200000; the `VmPciDev` fields `pass_rom_size`, `pass_rom_host`, `pass_rom_bar`, `pass_rom_written`, `pass_rom_pages`, `pass_vec`, `pass_pending` |
| `kernel/virt/vmpass.tmxl` | `vmpass_place`, the new `vmpass_layout`; `vmpass_rom_probe`, `vmpass_rom_shadow`, `vmpass_rom_drop`, `vmpass_rom_dword`, the hook `vmpass_rom_map` (`vmpass_rom_map_real`); `vmpass_free_vec`, the handlers `vmpass_irq0` to `vmpass_irq7` at 53 to 60; a device without MSI, MSI-X and an interrupt pin goes over without interrupts |
| `kernel/fb.tmxl` | `fb_release`, `fb_released`, `fb_released_frames`, `FbInfo.released` |
| `kernel/virt/vm.tmxl` | the hook `vm_display_release` (`vm_display_release_real`); `vm_pass_give` takes the display function |
| `kernel/virt/shellvm.tmxl`, `kernel/shell.tmxl` | ` rom <KiB>K` in the `vm` listing, `, released to a guest` on the first line of `screen` |
| `docker/guest/Dockerfile`, `docker/guest/make-guest.sh` | the second image set `gpu`: NVIDIA's open modules built by DKMS, the GSP firmware, `nvidia-smi`, `/init`'s GPU branch |
| `kernel/tests/fb_release_test.tmxl` | host test of the screen's release |
| `kernel/virt/tests/vmpass_test.tmxl`, `pci_test.tmxl`, `proc_test.tmxl`, `shell_test.tmxl` | the additions to the existing tests |
| `scripts/pass-test.ps1` | the sections 5a (the ROM under SeaBIOS) and 5b (the display) |

## The display claim

Until 0.49.1 `kmain` claimed every function of class 3 for TamXOs,
since the framebuffer comes from the firmware. Now it claims only the
function that holds the framebuffer: `pci_claim_framebuffer(phys)`
walks the memory BARs of every class-3 function with header type 0,
sizes a BAR only when its base lies at or below `phys`, and claims the
function whose `[base, base + size)` holds `phys`; it notes the
function in `pci_display_index` (its index in `pci_devices` plus one)
and logs `kernel: display claimed by its framebuffer`. `phys` 0 or no
match claims nothing and answers false. Every other GPU stays `free`,
so a machine whose firmware keeps its Intel graphics on would hand the
card over without losing a screen.

`pci_bar_size(d, b)` probes one memory BAR with the function's memory
decoding off: all ones written, the mask read, the value written back,
both halves of a 64-bit BAR, then the command register put back. It is
0 for an I/O or an unimplemented BAR. A walk that uses the next BAR's
base as the end would be wrong in general, so the probe sizes each BAR
itself.

On the Lenovo the framebuffer lies at `0xf1000000`, inside the card's
BAR3 (`0xf0000000`, 32 MiB), so the claim takes `01:00.0`; on
`tamxos-next` it takes QEMU's VGA `00:01.0` (`1234:1111`).

## The window and the BAR placement

The window of handed-over devices moves from `0xE8000000` to
`VM_PASS_MMIO_BASE` `0xC0000000` and ends at `VM_SHM_BASE`
`0xE0000000`: 512 MiB above every guest's RAM, which ends at 1 GiB at
most. The card's BARs are 16 MiB (BAR0, registers), 256 MiB (BAR1, 64
bits, the VRAM aperture) and 32 MiB (BAR3, 64 bits); the 256 MiB BAR
could not be aligned in the old window without reaching the virtio
pages at `0xFEB00000`.

`vmpass_layout` places the I/O BARs as in M62, then the memory BARs
largest first, a 64-bit BAR as one: each is aligned to its span (its
size, at least a page) through `vmpass_place(next, span)`, which
answers 0 when the span would pass `VM_SHM_BASE`; then the expansion
ROM's shadow, aligned to its span. A BAR smaller than a page keeps its
offset inside its page. No BAR goes above 4 GiB. `g.pass_mmio_next`
goes back to 0 in `vmpass_detach` once the guest holds no handed-over
device, so a guest that gives its devices back and takes them again
starts at the window's beginning. For the card the result is BAR1 at
`0xC0000000`, BAR3 at `0xD0000000`, BAR0 at `0xD2000000` and the ROM
behind it.

## The ROM shadow

NVIDIA's driver and the GSP firmware read the card's video BIOS. The
firmware gave the card's expansion ROM an address with its decoding
off; the model copies it once at attach and serves the copy.

- **Probe** (`vmpass_rom_probe`): register 0x30 with decoding off,
  `0xFFFFF800` (`VMPASS_ROM_MASK`) written, the mask read, the old
  value written back. A shadow is made only when the firmware's
  address is not 0, differs from the mask itself, and the size is at
  most `VM_PASS_ROM_MAX` (2 MiB).
- **Copy** (`vmpass_rom_shadow`): memory decoding and the ROM's enable
  bit on, the ROM mapped through the hook `vmpass_rom_map` (default
  `vmpass_rom_map_real`, `pci_map_mmio`), a copy dword by dword into
  frames from `ept_frame()`, each mapped with `ept_map` (an ordinary
  leaf, no `EPT_SHARED`, so `ept_free` frees it) at the shadow's guest
  address and counted in `g.frames`, then the register and the command
  word written back.
- **Signature**: a copy that does not start with `55 AA` is dropped
  (`vmpass_rom_drop`) and the device shows no ROM.
- **Address**: the shadow sits right after the device's memory BARs,
  aligned to its span, and never moves.
- **Register 0x30 for the guest** (`vmpass_rom_dword`): 0 without a
  shadow; the size mask with bit 0 clear when the guest's last write
  (`pass_rom_written`) had bits 31:11 all set; otherwise the fixed
  address with the guest's enable bit. A write stores only that; a
  device without a ROM ignores it.
- **Detach**: `vmpass_rom_drop` unmaps the shadow and frees its frames
  itself, so a detach followed by an attach works; after a
  function-level reset the detach writes register 0x30 back too.
- `vm` shows ` rom <KiB>K` after the `pci` list for each device with a
  shadow.

The firmware decides whether there is a ROM to read. OVMF leaves the
`e1000e`'s register holding its probe value `0xFFFC0000`, which the
probe takes for no address, so under OVMF the guest reads 0 at 0x30;
SeaBIOS assigns `0xFEB40000`, and the guest reads the ROM. The live
check of the shadow therefore runs through SeaBIOS (section 5a of
`pass-test`). On the Lenovo the card's ROM has the address
`0xf7000000`. TamXOs assigns no ROM addresses of its own.

## A vector per device

In M62 two devices of one guest shared the host vector `53 + slot`, so
each driver could see the other's interrupts. Now every handed-over
device has a vector of its own: `VM_PASS_VECTOR_FIRST + slot ×
VM_PASS_MAX + j`, `j` the first index (0 or 1) no handed-over device of
the guest uses (`vmpass_free_vec`, `VM_PASS_VECTORS` 8), kept in
`VmPciDev.pass_vec`; the handlers `vmpass_irq0` to `vmpass_irq7` sit at
53 to 60 (49 is the network, 50 xHCI, 51 and 52 the IPIs). `vmpass_irq`
sets the matching device's `pass_pending` and the guest's summary flag
`Guest.pass_pending`, then wakes the core as before; `vmpass_poll`
swaps each device's flag and injects only that device's
`pass_msi_data` vector, or pulses only its own 8259 line. The counters
`irq <received>/<injected>` of `vm` stay summed per guest. The
configuration proxy and the poll use only `VmPciDev` fields and
atomics, since they run on a core.

A device with neither MSI, MSI-X nor an interrupt pin, such as QEMU's
VGA, is handed over without interrupts: no host MSI is programmed. A
device with an interrupt pin but neither capability is refused as
before (`VM_START_NO_MSI`, `device has no msi`).

## The screen release

### Why

The Lenovo's firmware runs one video device. With "Select Active
Video" set to the Intel graphics it switches the card's slot off, so
the roadmap's first way, TamXOs on the IGD and the card for the guest,
is closed on this firmware; the setting stays on Auto with the card as
the boot display. A guest that takes the card therefore takes TamXOs'
screen.

### The path

`vm_pass_give` accepts the display function (`x + 1 ==
pci_display_index`) while TamXOs owns it. After the checks of M62 (on
the bus, the owner, the IOMMU, MSI or no pin, a free slot) it calls the
hook `vm_display_release` (default `vm_display_release_real`, `in
any`), which does `enter desk do fb_release() end` and logs once
through `klog_line`: `desk: screen released to a guest, the desktop
continues in memory`. Then the owner becomes free and the hand-over
goes on as for any free device. A refused release answers
`VM_START_DEVICE_BUSY`. The display never takes the NVMe's path, gets
no reclaim at `vm_end` and stays free afterwards; a later start that
names it goes the normal way without a second release.

The enter is direct, not a `DeskDo` request: shell commands never run
inside `desk` (a desktop window's keys go through `desk_shell_key`, `in
thread`, which calls `shell_feed` outside the domain, and SSH shells
run in the main loop). The hook is called through a procedure value,
so the checker does not prove that the enter is not nested; that
argument is what guarantees it.

### fb_release

`fb_release()` (`in desk`) takes contiguous frames of `PMM_OWN_KERNEL`
for the mode's pitch times its physical height, copies the device's
picture into them dword by dword and points `fb_base` at them; mode,
pitch, scale and the RAM copy `fb_shadow` stay as they are, and
`fb_released` and `fb_released_frames` record it. A second call
answers true and changes nothing; without a screen or frames it
answers false. Since only `fb_pixel` and `fb_read` touch `fb_base`
(M41), everything the desktop draws lands in the frames from then on,
and the web desktop and the native viewer read from them as before.
`fb_shadow_take`, `fb_shadow_give` and `desk_shadow_poll` never touch
`fb_base` and keep working. `FbInfo.released` is appended, so `screen`
ends its first line with `, released to a guest`; `screen <W>x<H>`
only stores the mode of the next boot and keeps working.

### Limits

- The release reads the device's whole framebuffer once through
  uncached memory (pitch × height, about 8 MiB at 1920×1080), which may
  take a noticeable moment on real hardware.
- It needs a contiguous run of kernel frames; at 4096×2400 (about
  39 MiB) the run may not be found, and the start then answers busy.
- There is no way back before a reboot: TamXOs has no driver to set a
  mode on the card, so after the guest the monitor stays dark and the
  desktop stays in RAM, its frames taken until the next boot.
- The local keyboard and mouse still belong to TamXOs and work the
  desktop that only the viewers show.

## The gpu guest image

`docker/guest/make-guest.sh [linux|gpu] [out]` builds a second image
set beside `linux`: without an argument it writes the `linux` set into
`/out` exactly as before (initramfs and command line unchanged, the
output line too, so `guest-test` and `pass-test` still match it);
`gpu` writes `/out/gpu/` for `/vm/gpu/` on TamXOs.

### The packages

The Dockerfile's second layer (the first stays as it was) adds Debian
trixie's `contrib`, `non-free` and `non-free-firmware` components and
installs `linux-headers-<version>` with the version taken from
`/boot/vmlinuz-*`, so headers and kernel always match
(`6.12.113+deb13-amd64`), `dkms`, `nvidia-open-kernel-dkms`
550.163.01-2, `firmware-nvidia-gsp` 550.163.01, `nvidia-smi`
550.163.01-2, `libnvidia-ml1` 550.163.01 and `xz-utils`.

Debian's 6.12.113 headers carry a backport that gives
`pci_resize_resource` a fourth argument, `exclude_bars`, which 550.163.01
does not pass, so the first DKMS build fails in `nvidia/nv-pci.c`. The
Dockerfile lets that configure fail, passes `0` (exclude no BAR, the
old behaviour) only when the header has `exclude_bars`, runs `dpkg
--configure -a`, requires an empty `dpkg --audit`, runs `depmod` and
checks that `modules.dep` names `updates/dkms/nvidia-current-open.ko`
and `nvidia-current-open-uvm.ko`. The patched call runs only when the
card offers a resizable BAR and `NVreg_EnableResizableBar` is set,
neither of which matters in the guest.

### The modules and files

DKMS names the files `nvidia-current-open*.ko.xz`; their module names
are `nvidia`, `nvidia_uvm`, `nvidia_modeset` and `nvidia_drm`. The
resolver of M62 works the list out from `modules.dep`: `ecdh_generic`
(nvidia's soft dependency), `drm`, `nvidia_current_open`,
`nvidia_current_open_uvm`, `wmi`, `video`,
`nvidia_current_open_modeset`, `drm_kms_helper`, `ttm`,
`drm_ttm_helper`, `nvidia_current_open_drm`. Beside them the image
holds `/lib/firmware/nvidia/550.163.01/gsp_tu10x.bin` (the Turing GSP
firmware), `/bin/nvidia-smi` (from `/usr/lib/nvidia/current/`),
`libnvidia-ml.so.1`, which `nvidia-smi` opens at run time, and the
libraries `ldd` names for both less those the image has
(`libdl.so.2`, `libm.so.6`, `libpthread.so.0`, `librt.so.1`), and
busybox's `mknod`. The output line is `make-guest: gpu vmlinuz-… bytes,
initrd … bytes, modules <the linux list>, gpu modules …, firmware
nvidia/550.163.01/gsp_tu10x.bin, libraries …, tamxd … bytes`.

### /init

After the modules of the `linux` set, the `gpu` `/init` looks for a
`/sys/bus/pci/devices/*/vendor` that reads `0x10de`. With one it loads
the eleven modules in that order (`init: insmod <m> failed` on an
error), makes the device nodes with `mknod -m 666`: `/dev/nvidiactl`
(195:255), `/dev/nvidia0` (195:0), and `/dev/nvidia-uvm` and
`/dev/nvidia-uvm-tools` with the major of `nvidia-uvm` in
`/proc/devices` (minors 0 and 1), and prints `init: nvidia modules
loaded`; without one it prints `init: no NVIDIA GPU, nvidia modules
skipped`. Then `tamxd` and the shell start as in the `linux` set, whose
`/init` is byte for byte unchanged.

### The command line and the console

`cmdline` is the `linux` one plus three parameters:

```
console=tty0 console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 rdinit=/init nokaslr noapic panic=-1 nvidia.NVreg_OpenRmEnableUnsupportedGpus=1 nvidia_drm.modeset=1 nvidia_drm.fbdev=1
```

`nvidia_drm.modeset=1` turns on the driver's kernel mode setting and
`nvidia_drm.fbdev=1` its framebuffer device; Debian's kernel has
`FB`, `FRAMEBUFFER_CONSOLE`, `DRM_FBDEV_EMULATION` and `VT_CONSOLE`
built in, so the framebuffer console would come up on the card;
`console=tty0` ahead of `console=ttyS0` sends the kernel's messages
there too, while `/dev/console`, the shell and `vm output` stay the
serial port, since the last `console=` is the one the shell gets. On
the Lenovo the two modules do not load yet: `nvidia_modeset` needs the
ACPI video module, which needs `wmi`, and both refuse to load in a
guest without ACPI tables (the guest of M59 has none, `noapic`), so
the monitor shows nothing while the guest runs; `/init` reports the
failed `insmod` and goes on. ACPI tables for the guest are the open
item behind the console.
`NVreg_OpenRmEnableUnsupportedGpus=1` lets the open module take a
GPU it does not list as supported and is harmless when the TU117 is
listed.

### Sizes

The kernel is the `linux` set's (12154816 bytes). The initramfs is
packed with xz (CRC32, as the kernel's decompressor wants, and a
16 MiB dictionary): 22881632 bytes, 74 MiB unpacked (`nvidia.ko` about
23.5 MB, the firmware 24.6 MB); gzip would give about 29 MB. A guest
of 1024 MiB holds it easily. The set needs about 35 MB on TamXOs' disk,
more than the 60 MiB TamFS of `tamxos-next` has free beside the
`linux` set; the Lenovo's disk has room.

## Tests

- `kernel/tests/pci_test.tmxl` (25 to 29): the BAR sizes of a model
  card like the Lenovo's (16 MiB, 256 MiB, 32 MiB, none for the I/O
  BAR), no claim for 0 or an address outside every BAR with nothing
  claimed, the claim of the function holding `0xF1000000` and not of
  the other, the registers put back after the probe, a claim at the end
  of the 256 MiB BAR.
- `kernel/virt/tests/vmpass_test.tmxl`: the addresses moved to `0xC0000000`;
  the checks 6, 11, 14 to 17 and 20 changed for the vectors; 22 the
  ROM sized (8 KiB), its register written back, its decoding on during
  the copy, its shadow after the memory BARs aligned to its span in two
  guest frames holding the ROM's bytes; 23 register 0x30 as the guest
  sees it (the size mask after all ones with bit 0 clear, the fixed
  address with the guest's enable bit otherwise); 24 a vector of
  another slot reaches nothing of this guest; 25 a ROM without the
  signature leaves no shadow, 0x30 reads 0 and its frames go back; 26
  a function without MSI, MSI-X and pin goes over without interrupts,
  its page mapped, its command 0x407, nothing of an MSI written. Model
  2 has pin A now, so check 2 still refuses it.
- `kernel/tests/fb_release_test.tmxl` (1 to 4; a pmm on an arena, the
  test inside `enter desk`, a lent RAM copy): the base moves into 63
  fresh frames, mode and pixels are kept and `FbInfo.released` is set,
  `fb_pixel` and `fb_rect` land in the frames and the RAM copy while
  the device's buffer keeps its picture, a second release takes no
  frames.
- `kernel/tests/proc_test.tmxl` (454, `t_display_release`; a fake IOMMU
  unit, a fake configuration space, `vm_display_release` replaced by a
  counter): a refused release leaves the display TamXOs' and busy; an
  accepted one frees it, after which the attach refuses since the test
  guest has no EPT; a second start does not release again; another
  function of TamXOs stays busy.
- `kernel/tests/shell_test.tmxl`: the version strings of 0.50.0.
- `scripts/pass-test.ps1` (`tamxos-next` only) adds to M62's sections:
  - under OVMF `vm` shows no `rom` for the `e1000e` and the guest reads
    0 at 0x30;
  - 5b, the display: `pci` lists QEMU's VGA `1234:1111` as `tamxos`;
    `vm start linux 256 pci <vga>` reaches the prompt; the log names
    the release exactly once, `pci` names the guest, `screen` says
    `released to a guest`, `version` still answers; after `vm stop`
    the VGA is `free`, a second guest takes it without a second
    release line and frees it again; `iommu` shows no fault;
  - 5a, the ROM: an extra start through SeaBIOS (`Restart-Boot` takes
    the firmware) with the IOMMU and the second card; `vm` shows `rom
    <N>K` for the `e1000e`, and in the guest `echo 1 > $P/rom; busybox
    hexdump -C -n 4 $P/rom` shows `55 aa`; after `vm stop` the card is
    free and `iommu` shows no fault;
  - the plain restart at the end logs `kernel: display claimed by its
    framebuffer` and `kernel: framebuffer …` again.

  `desktop-test` ran once after a release in the same boot, with the
  guest still holding `00:01.0`: the web desktop logged in and sent
  whole pictures and changed tiles from the frames in RAM.

## Known limits of M63

Two devices per guest (the card and its audio function fill them),
guests up to 1024 MiB, the ROM shadow taken once at attach (a ROM the
firmware left without an address is not read, and a guest that moves
the ROM keeps reading the fixed address), no interrupt remapping, no
hot-plug. The guest's view of a handed-over device lacks the PCIe
capability (hidden since M62) and the extended configuration space. A
device handed over without interrupts still shows the guest pin A and
the model's MSI capability, which never fire. The screen, once
released, stays in RAM until the next boot, and the release can fail on
very large modes for want of contiguous frames. The card's audio
function offers no function-level reset and is left to its driver, as
the PCH's HD audio was; a secondary bus reset through the root port is
not built.

## What comes next

M64, first uses: a model server in the guest that a TamXOs program
asks through the connector, and video decoded by the card with the
frames shown in a TamXOs window.

## On the Lenovo

2026-11-07, 0.50.0 built on the Lenovo from the branch. `vm start gpu
1024 pci 01:00.0 pci 01:00.1` releases the screen (the log line, the
card `free` and then `guest 0`), hands the card and its audio function
over with unit 1 translating and no fault, shadows a 512 KiB ROM (the
guest reads a 126 KiB image with the `55 aa` signature through sysfs)
and boots to the prompt in 5 seconds; NVIDIA's module loads and names
the GTX 1650 (DMA 47 bits, MSI, bus location `0000:00:05.0`), and
`vm ask <id> run nvidia-smi` answers `NVIDIA GeForce GTX 1650, 4096
MiB, 47 C, 550.163.01`, in two starts in a row; after `vm stop` both
functions are free again. The first run failed in `RmInitAdapter` at
the GSP's DMA self-check (`sysmemData == vidmemData`): every EPT leaf
of guest RAM was write-back with "ignore PAT", so a page the guest
mapped uncached was still cached and the GPU read other data; since
then (f523395) the leaves honor the guest's PAT and the guest's PAT
goes into the VMCS, which the PCH's HD audio never needed because its
DMA snoops. `objClInitPcieChipset: Unable to get PCI port handles`
stays a warning of the driver without a PCIe capability in the guest.
The monitor shows nothing while the guest runs (the DRM console above).

The fix in names: every leaf `ept_build` and `ept_map` write for guest
RAM is `EPT_LEAF` 0x37 (read, write, execute, write-back, without
ignore-PAT; `EPT_IGNORE_PAT` is no longer used). The guest's PAT goes
into the VMCS through `VMX_ENTRY_LOAD_PAT` and `VMCS_GUEST_PAT`, saved
with `VMX_EXIT_SAVE_PAT`; the host's PAT, read once into
`VmxSetup.pat`, comes back through `VMX_EXIT_LOAD_PAT` and
`VMCS_HOST_PAT`. A WRMSR of the PAT sets `Guest.pat_dirty`, which
`vmx_sync` applies before the next entry, and `vmmsr_pat_ok` drops a
value with a reserved memory type, since an entry with it would fail.

## Notes from later rounds

- Since 0.61.0 (ACPI tables for the guest, ADR 0098, and the image's
  `/init` handing module parameters over) the gpu guest's console
  reaches the monitor at the card's HDMI port. The guest reads every
  connector as disconnected, so the gpu set's command line forces the
  port on with `video=HDMI-A-1:1920x1080@60e`; the guest lists only
  `DVI-D-1` and `HDMI-A-1`, so a second monitor on DisplayPort stays
  dark.
