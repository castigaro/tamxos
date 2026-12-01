# M45 – FUSE in the host tool

ADR 0060 decides the shape; this page holds the details. The kernel is
unchanged; version 0.21.0 stays.

## The pieces

| File | What |
| --- | --- |
| `tools/tamfs/src/fuse.rs` | `Request` (the 40-byte header and the body), `Server::handle`, and `fuse::linux` with `serve`, `mount_root` and `mount_helper` |
| `tools/tamfs/src/fs.rs` | `Inode.parent` for `..`, `Fs::read_range` for a piece of a file |
| `tools/tamfs/src/main.rs` | the command `mount`, the module `term` (a passphrase without echo) |
| `tools/tamfs/src/tests.rs` | `answers_fuse_requests` |
| `scripts/tamfs-test.ps1` | step 4: the Linux build mounted in the helper as root and as user 1000 |

## The requests

A request is `fuse_in_header` (length, opcode, unique, node id, uid,
gid, pid, padding: 40 bytes) and its body; an answer is
`fuse_out_header` (length, negative error, unique: 16 bytes) and its
payload, written in one `write`.

| Opcode | Answer |
| --- | --- |
| `INIT` (26) | major 7, the kernel's minor up to 31; from minor 23 on the 64-byte `fuse_init_out` with `max_write` 128 KiB and `max_pages` 32, below it the 24-byte one; a major above 7 gets 7 alone and asks again |
| `LOOKUP` (1) | `fuse_entry_out` with the inode number as node id, valid for an hour, or `ENOENT` |
| `GETATTR` (3) | `fuse_attr_out` |
| `OPEN` (14), `OPENDIR` (27) | the inode number as handle with `FOPEN_KEEP_CACHE`; `EROFS` for an access mode other than reading, `EISDIR`/`ENOTDIR` for the wrong kind |
| `READ` (15) | up to 128 KiB from the offset, fewer at the end |
| `READDIR` (28) | `fuse_dirent`s from the index in the offset on, `.` and `..` first (`..` from `Inode.parent`), each padded to 8 bytes with the index of the next, as many as fit |
| `STATFS` (17) | the blocks, the free ones, the inodes, blocks of 4096, names up to 58 bytes |
| `ACCESS` (34) | 0, `EROFS` with `W_OK` |
| `RELEASE`, `RELEASEDIR`, `FLUSH` | 0 |
| `DESTROY` (38) | 0, and the loop ends |
| `FORGET`, `BATCH_FORGET`, `INTERRUPT` | none |
| setattr, symlink, mknod, mkdir, unlink, rmdir, rename, link, write, setxattr, removexattr, create, fallocate, rename2, copy_file_range | `EROFS` |
| anything else | `ENOSYS` |

`fuse_attr` (88 bytes): inode, size, 512-byte blocks, three times of 0,
the mode (`S_IFDIR` or `S_IFREG` with TamFS's owner bits for the user and
its others' bits for group and others, the write bits cleared), links
(2 for a directory, 1 for a file), the mounting user's uid and gid,
`blksize` 4096.

## The mount

- **Root** (`geteuid() == 0`): `/dev/fuse` opened for reading and
  writing, then `mount("tamfs", dir, "fuse.tamfs", MS_RDONLY | MS_NOSUID
  | MS_NODEV, "fd=N,rootmode=40000,user_id=U,group_id=G[,allow_other]")`.
- **Anybody else**: `UnixStream::pair`, the close-on-exec flag of one end
  cleared with `fcntl`, `fusermount3 -o
  ro,nosuid,nodev,fsname=tamfs,subtype=tamfs[,allow_other] -- dir` with
  `_FUSE_COMMFD` naming that end, then `recvmsg` on the other: one byte
  and a `cmsghdr` with `SOL_SOCKET`/`SCM_RIGHTS` whose data is the
  descriptor. `fusermount` is tried when `fusermount3` is missing.
- `serve` reads one request per `read` into a buffer of 128 KiB plus
  4136 bytes, answers it, and ends on `ENODEV` (unmounted) or after
  `DESTROY`; `EINTR`, `EAGAIN` and `ENOENT` (a request the kernel gave
  up on) are read past.

## The passphrase

When `Volume::open` says the disk is encrypted, no passphrase was given
and the standard input is a terminal (`isatty`, or `GetConsoleMode` on
Windows), `tamfs` writes `passphrase of the disk: ` to the error output,
turns the echo off (`c_lflag` at offset 12 of the 60-byte termios on
Linux, `ENABLE_ECHO_INPUT` on Windows), reads a line and opens the
device again.

## Building for Linux on Windows

```
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl --config 'target.x86_64-unknown-linux-musl.linker="rust-lld"'
```

The target is Rust's standard library for Linux with musl inside, so
the file runs on any x86-64 Linux; `rust-lld` ships with Rust.

## Tests

- `answers_fuse_requests` drives the server on the test tree: `INIT`
  with minors 38 and 19, `LOOKUP` and `GETATTR` with the mode and the
  owner, `OPEN` for reading and refused for writing or on a directory,
  `READ` across blocks and past the end, `READDIR` from 0, from 3 and
  into a buffer for two entries, `EROFS` for `mkdir` and `write`,
  `ENOSYS` for `getxattr`, no answer to `FORGET`, `STATFS`, `ACCESS`,
  `GETATTR` of a free inode, `DESTROY`.
- `scripts/tamfs-test.ps1` step 4: the Linux build and the copy of the
  encrypted disk in a folder on the server; in the helper with
  `/dev/fuse` and `CAP_SYS_ADMIN`, once as root and once as user 1000
  through `fusermount3` (who needs a line in the helper's `/etc/passwd`,
  and the checks run as that user, since only the mounting user may
  look inside): the mount in `/proc/mounts` as `fuse.tamfs ro`, the
  checksum of every file of the tree put there by `scp`, a refused
  write, `stat -f` with blocks of 4096, 100 pictures, and the program's
  end after the unmount. The folder with the copy goes at the end.
