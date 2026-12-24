# ADR 0160 – The Bluetooth chip's patch as a foreign piece

Status: accepted (1.30.0)

## Context

The Bluetooth part of the Pi's radio runs from its ROM after power on.
Its maker ships a patch for the RAM, a file of HCI vendor commands
(`.hcd`), which Raspberry Pi's systems load at every start. The patch is
a binary without source, so TamXOs cannot build it; like the Pi's boot
firmware (ADR 0139) it can only be fetched. The user decided to build
the patch's loading in at once, to test without it first and with it
then, and to keep what runs reliably (ADR 0159).

The files come from github.com/RPi-Distro/bluez-firmware, release
`pios/1.2-13+rpt3` (2026-11-23):

| File | Chip | SHA-256 |
| --- | --- | --- |
| `BCM4345C0.hcd` | the CYW43455 of the Pi 4 Model B, LMP subversion 0x6119 | `51c45e77ddad91a19e96dc8fb75295b2087c279940df2634b23baf71b6dea42c` |
| `BCM4345C5.hcd` | the CYW43456 of the Pi 400, LMP subversion 0x6606 | `fb9f4ec2df5301bd35f416384e103c012c5983024c49aa72fbbaf90177512caa` |
| `LICENSE.cypress` | the licence, Cypress' end user licence agreement | `a92f031f19089fa63bd24ac4c5298ca1356670321b39c67024a961ee3285fff7` |

The licence grants "a non-exclusive, non-transferable license under its
copyright rights in the Software to reproduce and distribute the
Software in object code form only, solely for use in connection with
Cypress integrated circuit products". The repository's `debian/copyright`
quotes Raspberry Pi: Cypress released the files to them on the
expectation that they pass them on, directly and through that
repository, under linux-firmware's `LICENCE.cypress`. Modification and
reverse engineering are not allowed.

## Decision

- **A foreign piece like the boot firmware:** `scripts/pi-firmware.ps1`
  fetches both patches and the licence at the pinned release, each by
  its SHA-256, into `build/pi-firmware`, never into the repository.
  `CONTRIBUTING.md` names the patch beside the boot firmware under
  "From scratch".
- **On the card:** the licence allows passing the files on unchanged, as
  object code, for the Cypress chips they belong to. `tamxlc sdcard` and
  `tamxlc netboot` put both patches and `LICENSE.cypress` into the boot
  partition's root, also on the card image of a release, whose
  Bluetooth chip is such a Cypress chip. Nothing in TamXOs changes,
  reads apart or rebuilds them.
- **Chosen by the chip:** the kernel takes the file that the chip's LMP
  subversion names (`kernel/bt/bcm.tmxl`), checks it whole and sends
  its records; a card without the file, or with a damaged one, leaves
  the chip on its ROM. An older card gets the file over SSH: `scp` into
  TamFS, then `cp` to `/boot`.

## Consequences

- A card's Bluetooth runs with the maker's patch, as under Raspberry Pi
  OS; without the file it runs on the ROM.
- A new release of bluez-firmware changes the pinned SHA-256 and the
  card; an old card keeps its files until they are copied over.
- The patch is no part of TamXOs' GPL; the card's boot partition names
  its licence beside it, as `LICENCE.broadcom` names the firmware's.
