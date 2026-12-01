# ADR 0060 – FUSE in the host tool

Status: accepted (M45)

## Context

`tamfs` (ADR 0043) reads a TamXOs disk on another computer with the
commands `info`, `ls`, `cat`, `get` and `check`. Roadmap 3 asks for a
way to show the disk on Linux as a folder, so that any program can read
it, without giving up the rule of the standard library only. Linux
offers FUSE: the kernel sends the requests of a file system over
`/dev/fuse` to a program and takes its answers from there.

## Decision

- **The protocol is our own code.** `src/fuse.rs` reads the requests of
  FUSE 7 (up to minor 31) and answers those of a read-only file system:
  `INIT`, `LOOKUP`, `GETATTR`, `OPEN`, `OPENDIR`, `READ`, `READDIR`,
  `STATFS`, `ACCESS`, `RELEASE`, `FLUSH` and `DESTROY`. Every request
  that would change something answers `EROFS`, every other one
  `ENOSYS`; `FORGET` and `INTERRUPT` take no answer. Node ids are
  TamFS's inode numbers; the root inode 1 is FUSE's root 1. The part
  without a device is host-tested on any system.
- **The mount uses the system's own ways.** As root, `tamfs` opens
  `/dev/fuse` and calls `mount(2)` with `fd=…,rootmode=40000`; as any
  other user, it starts `fusermount3` (or `fusermount`) with
  `_FUSE_COMMFD` and receives the descriptor with `recvmsg` and
  `SCM_RIGHTS`. These calls go through `extern "C"` declarations into
  the C library that Rust's standard library links on Linux anyway; no
  crate is added. The mount is read-only, `nosuid` and `nodev`, and the
  program stays in the foreground until the folder is unmounted
  (`ENODEV` on `/dev/fuse`).
- **What a file shows**: its size; the user who mounted as owner; TamFS's
  owner bits for that user and its others' bits for group and others,
  without write bits; times of 0, since TamFS's stamp counts timer ticks
  since a boot. Names and attributes may be kept an hour, files are
  opened with `FOPEN_KEEP_CACHE`: the image does not change under the
  mount.
- **The passphrase is asked for.** An encrypted disk without
  `--passphrase-file` or `TAMFS_PASSPHRASE` asks on the terminal with
  the echo off (`tcgetattr`/`tcsetattr` on Linux, `SetConsoleMode` on
  Windows), for every command.
- **The Linux build comes from Windows**: Rust's target
  `x86_64-unknown-linux-musl` (the standard library for Linux, added
  once with `rustup`) and Rust's own linker `rust-lld` give one static
  file. On Linux itself a plain `cargo build` does.

## Consequences

- `tamfs <disk> mount [--allow-other] <dir>` works on Linux; Windows
  says that it has no FUSE and keeps `ls`, `cat` and `get`.
- Building TamXOs needs nothing new; only building the Linux tool on
  Windows needs the target, a build-time part of Rust.
- Writing through the mount, times that mean a date and a daemon mode
  are left out.
