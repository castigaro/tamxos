# ADR 0147 – Images for download

Status: accepted (1.19.0)

## Context

Until 1.18.1 a TamXOs card or stick came from the developer machine:
`tamxlc sdcard` or `tamxlc stick` built the image, and
`scripts/write-stick.ps1` wrote it, growing the card's TamFS partition
to the card's end or moving a stick's backup GPT to the stick's end.
The user wants ready images for download: someone writes the image onto
an SD card or a USB stick, puts it into the Pi or the PC, starts it, and
TamXOs runs.

People write such images with Raspberry Pi Imager, balenaEtcher, Rufus
or `dd`. These copy the image as it is: a 1 GiB image on a 32 GB card
leaves an MBR whose TamFS partition ends after 1 GiB, and a stick whose
backup GPT lies at the image's end, not at the stick's.

A downloaded image must hold no keys: no password, no host key. Without
`--keys` the card has no setup block; tam then has no password, the
screen and the serial console open tam's session, `/etc/access` opens no
way in, and the host key is drawn at the first start. On the Pi the
random pool takes only timing jitter, which is weak for a key drawn
seconds after a fresh start.

The Pi 4 Model B has the Pi 400's SoC (BCM2711) without the built-in
keyboard; its firmware picks `bcm2711-rpi-4-b.dtb`, which every card
already holds.

## Decision

- **The card grows itself** (`blkdev_card_grow` in `kernel/blkdev.tmxl`).
  When the root is a marked card, its TamFS partition grows to the
  device's end before TamFS is used, but only when:
  - it is a primary partition and no other partition lies behind it,
    and no extended partition exists;
  - it ends at least 4 KiB before the device's end;
  - its TamFS area is blank in its first 4 KiB and in its last 4 KiB.

  The new last 4 KiB are zeroed first, then the MBR names them, as
  `write-stick.ps1` does. The blank area is then formatted as before.
  A card already grown or written by `write-stick.ps1` is left as it is.
- **The backup GPT moves** (`gpt_move_backup` in `kernel/gpt.tmxl`).
  A TamXOs disk whose valid backup lies before the device's last sector
  gets the backup at the end: first the backup, then the primary that
  names it. The partitions keep their places, so a stick's TamFS stays
  at the image's size of about 1 GiB. Its ESP lies behind it, and moving
  that ESP is not worth the risk for a live stick. `install-disk` lays
  out the target disk at full size anyway.
- **The Pi's random number generator** (`kernel/arch/a64/rng.tmxl`) is
  the RNG200 of the BCM2711, learned from Linux's
  `drivers/char/hw_random/iproc-rng200.c`.
  - The boot finds `brcm,bcm2711-rng200` in the device tree, starts the
    generator and throws its first 64 words away.
  - It then serves `arch_entropy`, so the pool takes 64 values from it.
  - Without it, as in QEMU's `raspi4b`, which disables the node, the
    pool takes timing jitter as before.
- **Images without keys:** `scripts/release-assets.ps1` builds:
  - the Pi's card with `tamxlc sdcard` without `--keys`;
  - the PC's live stick with `tamxlc stick`.

  Each goes into a ZIP made with Windows' `tar`, which Raspberry Pi
  Imager and balenaEtcher read directly, and a `SHA256SUMS` lists every
  image and ZIP. The downloaded stick is live: its session stays in RAM
  until `stick persist` keeps it in its TamFS of about 1 GiB.
- **The tools beside the system** (the user's decision of 2026-12-05):
  - The same release carries the viewer for Windows, `tamfs` and `tamxlc`
    for Windows and Linux, and the VS Code extension as a `.vsix`, built
    from the same tree.
  - The Linux programs are static, built for `x86_64-unknown-linux-musl`
    with `rust-lld`.
  - Games and apps such as TamX Invaders stay out of the images (ADR
    0114) and have their own downloads in `tamxos-apps`.
- **The Broadcom firmware in the download** (the user's decision of
  2026-12-05).
  - The Pi's image holds the boot firmware of the pinned release with
    `LICENCE.broadcom` on its boot partition: `start4.elf`,
    `fixup4.dat`, the device trees and `overlays/disable-bt.dtbo`. The
    licence allows binary redistribution with it.
  - The firmware stays out of the repository (ADR 0139): only the
    release's download carries it.
- **The Pi 4 family:** the Pi 4 Model B and the Pi 400 take the same
  card.
  - On real hardware only the Pi 400 is tested. The guide says so.
  - A Pi 4 Model B uses a USB keyboard on its USB ports.
  - Devices reach only the RAM below the PCIe window, about 3 GiB.
    `pci_dma_prepare` refuses a buffer beyond it, and the DMA buffers
    lie in the kernel's image or in the first free frames. A Pi 4 with
    8 GB maps its RAM above 4 GiB as a PC does.
- **Release assets** go up only with the user's OK. They are the two
  ZIPs and `SHA256SUMS` at the GitHub release of the version.
  - The ZIPs keep their names in every release, `tamxos-pi4-sd.zip` and
    `tamxos-pc-stick.zip`, so `releases/latest/download/<name>` and the
    website's links always reach the newest (the user's decision of
    2026-12-05).
  - The image inside names its version.

## Consequences

- An image written by any tool gives TamFS the whole card. A stick
  keeps a correct GPT for other systems.
- `pi-boot-test` boots a card without keys copied into a file of 2 GiB,
  as `dd` writes it, and checks:
  - the growth;
  - the drawn host key;
  - that every way in is closed;
  - the session without a password.
- `gpt_test` checks the moved backup on a grown disk.
- The firmware's licence travels with every card. A new firmware release
  changes the pinned hashes of `scripts/pi-firmware.ps1` as before.
- The `kernel: random pool seeded from …` line now names the hardware
  source on both machines.
