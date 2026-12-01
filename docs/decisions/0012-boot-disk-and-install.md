# ADR 0012 – Booting from the data disk and installing self-built images

Status: accepted (M6c)

## Context

M6b showed that TamXOs builds its own image byte for byte. To close the
loop the kernel must be able to boot the image it built, without the
Docker build in between, and the container must still recover when a
self-built kernel is broken.

## Decision

- The container boots from the virtio disk in the volume `tamxos-data`;
  the IDE image is gone. The first 4 MiB of that disk (8192 sectors) are
  the boot area: stage 1 at sector 0, stage 2, the kernel. TamFS starts at
  sector 8192; `fs_set_base` moves every block access behind the boot
  area. Sector 8191, the last reserved one, carries the marker
  `TAMXOS-SELF` when TamXOs wrote the boot area itself.
- `run-qemu.sh` decides at every start what goes into the boot area: the
  seed image from the container (`/tamxos.img`) after a new deploy (its
  SHA-256 differs from the one stamped in the volume), when
  `TAMXOS_REINSTALL=1` is set, or when the marker is absent; otherwise the
  boot area is kept as TamXOs installed it. A deploy therefore always boots
  the seed's build, a restart keeps a self-installed build, and the
  environment switch recovers from a broken one.
- The shell command `install <image>` reads an image from TamFS, checks
  the boot signature and the size (512 bytes to 4 MiB), writes it to the
  boot sectors and sets the marker. The kernel logs at boot whether the
  marker is present.
- `scripts/install-test.ps1` proves the path: it uploads the sources with
  the version changed to `0.0.4-self`, builds and installs on TamXOs,
  restarts the container, expects the new banner and the marker lines in
  the log, and then restores the original version the same way.

## Consequences

- TamXOs can rebuild and replace itself; the Rust seed is needed only to
  produce the first image of a container and as the reference the port is
  compared against.
- The boot area limits images to 4 MiB; the kernel image is about 460 KiB.
- Existing volumes keep their bytes but their old file system at sector 0
  is overwritten by the seed image and a fresh file system is formatted
  behind the boot area; sources are uploaded again by the test scripts.
- SeaBIOS boots the virtio disk through its own virtio-blk driver, so
  stage 1 and stage 2 keep using INT 13h as before.
