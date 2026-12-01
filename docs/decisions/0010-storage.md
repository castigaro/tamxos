# ADR 0010 – Storage: virtio-blk, TamFS and scp

Status: accepted (M6a)

## Context

Self-hosting needs a place for source files and compiled images that
survives a reboot of the container. The kernel so far has no persistent
state at all; everything it knows is embedded in the image.

## Decision

- The container keeps a raw 64 MiB disk image in the Docker volume
  `tamxos-data` and attaches it as a virtio-blk device next to the IDE boot
  image. `run-qemu.sh` creates the image when the volume is empty.
- The driver uses the legacy virtio PCI interface like virtio-net, with
  one queue, three chained descriptors per request (header, data, status)
  and polling to completion. The available ring carries
  `NO_INTERRUPT`, so the device never raises the IRQ line it shares with
  the network card. The virtqueue code moved to `kernel/virtio.tmxl` and is
  shared by both drivers.
- TamFS is a flat file system of the project's own design: 4 KiB blocks, a
  superblock, a block bitmap, 256 inodes of 128 bytes with twelve direct
  block numbers and one indirect block, names up to 55 bytes, no
  directories. Writes go through to the device before the call returns.
  The file system reaches the device through the hooks in `kernel/blk.tmxl`,
  so the host test runs it against a RAM disk.
- Files move in and out with the stock `scp` client over the legacy scp
  wire protocol (`scp -O`, since OpenSSH 9 defaults to SFTP). The server
  recognizes the exec requests `scp -t name` and `scp -f name` and runs an
  scp sink or source on the session channel instead of the shell.
- The shell gains `ls`, `cat`, `rm`, `write`, `df` and `hexdump`.

## Consequences

- Files written over scp or from the shell survive container restarts and
  rebuilds; `scripts/storage-test.ps1` checks the round trip and the
  restart.
- One file system, one flat namespace, at most 256 files of up to 4 MiB
  and 48 KiB each: enough for the compiler sources and images of M6, not a
  general-purpose file system. Directories, SFTP, a block cache and crash
  consistency beyond write-through are follow-up work.
