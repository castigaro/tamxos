# M76a – A guided install from the stick (0.69.0)

The installer of the live stick: the decision is ADR 0106; this page
is how it is built.

## The kernel's part

- **Text from a pane.** `kernel/pterm.tmxl` appends every byte a pane's
  shell prints to `PTerm.text` (`PTERM_TEXT` 16 KiB, byte n at
  `n % PTERM_TEXT`, `t_total`) besides its terminal. `pterm_read`
  copies the bytes since `t_read` (the oldest the ring still holds
  first) and clears `told`, so the next output sends `EV_SHELL` again.
  `proc_sys_shell` answers `PROC_SHELL_READ` (6, `SHELL_OP_READ` in
  `lib/sys.tmxl`) through the hook `proc_pshell_read`, which `kmain`
  points at `pterm_read`; a buffer of at most 64 KiB, checked with
  `proc_range_ok`.
- **`machine`.** `kernel/shellmachine.tmxl` prints `firmware: uefi|bios`
  (`machine_uefi`, set in `kmain` from the BootInfo), `cores: N`
  (`smp_online`), `memory: N MiB` (`pmm_total_frames`), `vmx: ready`,
  `off in the firmware`, `no ept or unrestricted guests` or `no`
  (`virt_cpu`, `vmx_ready`) and `iommu: N units ready` or `none`
  (`iommu_ready_n`).
- **The stick's partitions.** `setup_counts(k)` in `kernel/setup.tmxl`
  is every kind on a running system and only `GPT_KIND_BIOS`, `TAMFS`
  and `ESP` while `live_mode` names a stick; `setup_source_end` (the
  end of the copy and `setup_needed`), `setup_grown_esp` and
  `setup_table` (which zeroes the entries left out) go by it.
- **BitLocker.** `parts_bitlocker(i, first)` reads `-FVE-FS-` at offset
  3 of the partition's first sector; `shell_shrink_allowed` refuses
  with `the partition is encrypted with BitLocker; turn BitLocker off
  in Windows first`.
- **The icon.** `desk_install_icon` (in `desk`) is set by
  `kernel_stick_console` on a stick; `desk_fixed_icons` is then
  `DESK_ICONS + 1`, the icon at index `DESK_ICONS` is drawn by
  `desk_draw_install` and started by `desk_start` as
  `programs/install/main.tmxl` (name `install`), and the shortcuts
  count from `desk_fixed_icons`. The kernel embeds the three files of
  `programs/install/` like the other programs of the desktop.

## The program

`programs/install/main.tmxl` opens a pane of 120 × 40 that it never
draws, waits for the shell's first prompt and asks `machine`, `disks`,
`parts` and `pci` in turn (`ST_*`); `probe.tmxl` reads them into one
`PrInfo` (`pr_machine`, `pr_disks`, `pr_parts`, `pr_pci`) and the lines
of a running install (`pr_smallest`, `pr_percent`, `pr_confirm_word`,
`pr_boot_entry`, `pr_prompt`, `pr_ends`). A command ends at the next
prompt: a last line with a colon that ends in `# ` or `$ `. The kernel
gains no install service: the program lives on the commands' English
answers, and `apps_test` 15 holds samples of them, so a change to the
wording of `machine`, `disks`, `parts`, `pci`, `install-disk`,
`install-part`, the dialog of `install-user`, `ntfs info` or `ext4 info`
changes `probe.tmxl` and that test with it.

The pages (`PG_*`): language and keyboard (`keymap de|us` once the
probe is done), this PC (firmware, cores and memory, VT-x and VT-d with
the BIOS setting to turn on, the display controllers), the disk (every
disk but the stick, with its size, model and what `parts` names on it),
the way (whole disk, or beside when `in_beside_why` finds nothing in
the way: UEFI, GPT with one ESP, no BitLocker, no hibernated swap, a
free gap of 2 GiB or an NTFS or ext partition), the room for TamXOs
(after `ntfs info` or `ext4 info` of the largest such partition: up to
its size less its smallest size less 1 GiB, in steps of 4 GiB), the
owner (name, password twice, encryption, SSH), the summary with its box,
the progress and the end. An install beside a system on a BIOS PC and
a partition picked by hand are not offered; the page points to the guide "Next to
Debian" instead. The font shows Latin-1, so the German and English
texts of `text.tmxl` use plain dashes and quotes.

The install: `install-user <name>`, whose dialog the program answers
(the password twice, `y` or `n`, `s` or `none`); then
`install-disk <disk> erase`, or `shrink <part> <MiB>M <part>` when no
gap was free, `install-part <disk> rest` for the confirming word and
`install-part <disk> rest <word>`, and `bootnext <entry>` with the
firmware entry `install-part` names, so the next start takes TamXOs
once. The end page restarts with `reboot`. Every command and the
outcome go to the program's log (`install: <command>`, `install:
done`, `install: failed: <last lines>`).

The keyboard reaches every page: Enter goes on, Esc back, the arrows
choose a disk, the way and the room, Tab walks the owner page's fields
and boxes, Space ticks a box.

## Tests

- `setup_test` 57 to 59 and 131 to 140: a stick with a basic data
  partition behind its ESP installs onto a large disk without it.
- `parts_test` 520 and 521: `parts_bitlocker`.
- `shell_test` 6 (88 help lines) and 265: `machine`.
- `proc_test` 42b: a program reads its pane's text.
- `desktop_test` 63b: the seventh icon on a stick.
- `apps_test` 15: the installer's reading of every answer.
- `scripts/installer-test.ps1` (`tamxos-next`): the stick boots, QMP
  starts the installer from the seventh icon (eight Tabs past the power
  button and the six icons, then Enter) and walks its pages to `nvme0`,
  which then boots with the owner as admin. The installer sets `keymap
  de`, which swaps y and z, so the test's secrets hold neither.

# M76b – Guests from the stick (0.70.0)

The decision is ADR 0107.

## The stick

`scripts/write-stick.ps1 -GuestsFrom <folder>` checks that the folder
holds `vm` before it writes, then after the image and the moved backup
GPT makes a partition over the rest of the stick (`New-Partition
-UseMaximumSize`, Microsoft's basic data type), formats it exFAT with
the label `TAMXGUEST` and copies the folder onto it with `Copy-Item`
(`vm\<name>\…` and anything beside it).
`setup_counts` (M76a) keeps an install from the stick off it. For the
container's test `docker/dualboot/make-disk.sh stick-guests <img>
<dir>` adds the same partition with `sgdisk` and fills it through
Linux's exFAT driver.

## The kernel's part

- `parts_fs` names a partition whose boot sector holds `EXFAT` at
  offset 3 `exfat`.
- `setupblock_apply` writes `/etc/guests-icon` (`SETUPBLOCK_GUESTS_ICON`)
  as the system's file; `kernel_guests_icon` reads it after the mount,
  also after an unlock over SSH, and sets `desk_guests_icon`, which
  takes the installer's place at index `DESK_ICONS` (`desk_fixed_icons`,
  `desk_draw_guests`); `desk_icon_open` asks `desk_start` for
  `DESK_START_GUESTS` (7), `programs/guests/main.tmxl` with the name
  `guests`. The kernel embeds `programs/guests/main.tmxl` and
  `about.tmxl`.

## The program

`programs/guests/main.tmxl` reuses `programs/install/probe.tmxl` and
asks in turn `keymap` (German when the layout is `de`), `machine`,
`pci`, `disks` and `parts`, then `ls /mnt/guests/vm`; without an answer
with entries it mounts each exFAT partition of a USB disk that is not
the root at `/mnt/guests` and asks again, unmounting a partition
without `vm`. Each directory of the listing is a set; `cat
/mnt/guests/vm/<name>/about` is read by `about.tmxl` (`gs_parse`,
`gs_fits`, `gs_wants_gpu`, `gs_start_words`). A set fits when it names
no card or one of `pci`'s display controllers; the fitting ones start
chosen. Enter copies: `mkdir /vm`, then per set `cp -r
/mnt/guests/vm/<name> /vm/<name>` (done at `copied …`), `vm default
<name> <words>` with `@gpu` as the card's function and `@gpu-audio` as
function 1 of its slot when `pci` lists it (else that `pci` word goes),
and at the end `umount guests`. Its log has `guests: <command>`,
`guests: done` and `guests: failed: …`.

`docker/guest/make-guest.sh` writes the `about` beside each set: lines
`title de|en <text>`, `text de|en <text>`, `ram <MiB>`, `needs vtd`,
`gpu <vvvv:dddd[-dddd]>…` (the vendor and device ids it fits) and
`start <words>`, where `@gpu` and `@gpu-audio` stand for this PC's
card. The gpu set names Turing's ids only, since it carries only
`gsp_tu10x.bin`.

## Tests

- `parts_test` 522: `exfat`.
- `desktop_test` 63c: the icon Guests.
- `apps_test` 16: the about file, the cards, the start words with and
  without the sound function, and an exFAT partition in `parts`.
- `scripts/installer-test.ps1` (`tamxos-next`): the linux set is built
  on the server and the stick image gets a `TAMXGUEST` partition with it
  (`make-disk.sh stick-guests` in the dualboot helper); after the install
  nvme0 boots with QEMU's USB set (`/data/usb`), `/etc/guests-icon` is
  there, QMP plugs a copy of the stick, `/data/guests.img`, in
  (`blockdev-add` and `device_add`), testuser logs in at the console, the seventh icon starts
  Guests, which copies the set and writes `vm default linux 512`, and
  `vm start linux` boots the guest's kernel to its init.
