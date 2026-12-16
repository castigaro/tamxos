# M6a design – storage

The first step towards self-hosting: a block device, a file system, a way
to get files in and out, and shell commands. The ground rules of
`docs/kernel/m1-design.md` apply (English, no printing outside `_print`
procedures, host tests, static buffers). Host tests run with
`cargo run --release -- run <test.tmxl>` from `seed/`.

## Environment

The container keeps a raw disk image in the Docker volume `tamxos-data`
(`/data/tamxos-disk.img`, 64 MiB, created by `run-qemu.sh` when missing)
and attaches it as a virtio-blk device (`-drive ...,if=virtio`, PCI
1af4:1001). Files survive container rebuilds. `scp file tam@<host>:name`
and `scp tam@<host>:name file` work with the stock client through the
exec requests `scp -t name` and `scp -f name`.

## Block layer (`kernel/blk.tmxl`, lead)

```
const BLK_SECTOR: u64 = 512
proc virtio_blk_init() -> bool in boot        -- finds the device, sets up queue 0
proc virtio_blk_capacity() -> u64 in any      -- sectors
proc virtio_blk_read(sector: u64, count: u64, buf: @u8) -> bool in any
proc virtio_blk_write(sector: u64, count: u64, buf: @u8) -> bool in any
```

Requests are polled to completion. The file system reaches the device
through hooks so it can run on the host against a RAM disk:

```
static blk_read  : proc(u64, u64, @u8) -> bool = blk_read_unset   -- (sector, count, buf)
static blk_write : proc(u64, u64, @u8) -> bool = blk_write_unset
static blk_sectors : u64
```

`blk.tmxl` holds these hooks and the unset defaults; `virtio_blk_init`
points them at the driver and sets `blk_sectors`. The file system calls
`blk_read_sectors` and `blk_write_sectors` (bounds-checked wrappers with
counters), never the hooks directly. `fs.tmxl` gets its clock through
`static fs_clock : proc() -> u64 = fs_clock_zero` so it has no hardware
dependency; `main.tmxl` points it at `arch_ticks`.

## File system TamFS (`kernel/fs.tmxl`, agent A)

A flat file system of the project's own design, 4 KiB blocks:

- Block 0: superblock `TamSuper` – `magic: [u8; 8]` = `TAMFS001`,
  `block_count: u64`, `inode_count: u64` (256), `bitmap_block: u64` (1),
  `bitmap_blocks: u64`, `inode_block: u64`, `inode_blocks: u64`,
  `data_block: u64`, `generation: u64` (incremented on every mount).
- Block bitmap: one bit per block, bit set = used; blocks before
  `data_block` are always used.
- Inode table: `TamInode` of 128 bytes – `name: [u8; 56]` (zero-terminated,
  empty = free), `size: u64`, `blocks: [u32; 12]` (direct), `indirect: u32`
  (a block holding up to 1024 block numbers), `flags: u32`, `mtime: u64`
  (ticks), padding to 128.
- Maximum file size 12 × 4 KiB + 1024 × 4 KiB = 4 MiB + 48 KiB.

```
proc fs_format(sectors: u64) -> bool in any         -- writes an empty file system onto the device
proc fs_mount() -> bool in any                      -- reads and validates the superblock
proc fs_mounted() -> bool in any
proc fs_count() -> u64 in any                       -- files
proc fs_name(index: u64, out: @u8) -> u64 in any    -- name of the n-th used inode (0 when none), returns the length
proc fs_size(name: @u8, len: u64) -> u64 in any     -- u64 max when absent
proc fs_exists(name: @u8, len: u64) -> bool in any
proc fs_read(name: @u8, len: u64, offset: u64, buf: @u8, max: u64) -> u64 in any  -- bytes read
proc fs_write(name: @u8, len: u64, offset: u64, data: @u8, n: u64) -> bool in any -- creates or grows the file
proc fs_truncate(name: @u8, len: u64, size: u64) -> bool in any
proc fs_delete(name: @u8, len: u64) -> bool in any
proc fs_free_blocks() -> u64 in any, proc fs_total_blocks() -> u64 in any
proc fs_selftest() -> bool in any                   -- creates, writes, reads back, deletes a file
```

Names are 1 to 55 bytes of printable ASCII without `/`. Writes are
write-through: a changed bitmap, inode or data block goes to the device
before the call returns; a small cache of a few blocks is allowed.
`fs_write` beyond the current size zero-fills the gap. Host test with a
RAM disk of 2 MiB behind the hooks: format, mount, remount keeps files,
grow through the indirect block, delete frees blocks, name limits,
offset reads, truncate.

## scp sink and source (`kernel/ssh/scp.tmxl`, agent B)

A state machine for the scp wire protocol driven byte by byte, with an
output hook, independent of the SSH session:

```
record ScpSession ... end
proc scp_begin_sink(s: @ScpSession, name: @u8, len: u64, write: proc(@u8, u64)) in any   -- "scp -t name"
proc scp_begin_source(s: @ScpSession, name: @u8, len: u64, write: proc(@u8, u64)) in any -- "scp -f name"
proc scp_feed(s: @ScpSession, c: u8) in any       -- one byte from the client
proc scp_pump(s: @ScpSession) in any              -- source side: sends the next piece of the file
proc scp_done(s: @ScpSession) -> bool in any
proc scp_failed(s: @ScpSession) -> bool in any
```

Sink: send `\0`, read `C<mode> <size> <name>\n` (also accept `T` time
lines and answer `\0`), send `\0`, store `size` bytes into the file
through `fs_write` in 4 KiB pieces (truncate first), read the trailing
`\0`, send `\0`, done. Errors (`D` directory records, missing size) answer
`\1error\n` and fail. Source: wait for the client's `\0`, send
`C0644 <size> <name>\n`, wait for `\0`, send the file in 4 KiB pieces
through the hook, send `\0`, wait for `\0`, done. The name given on the
command line wins over the name in the `C` line. Host test with a RAM
file system (the fs module's hooks) and a captured output hook.

## Shell commands (agent C, edits `kernel/shell.tmxl` and its test)

`ls` (name and size per line, then `<n> files, <free>/<total> blocks`),
`cat <name>` (prints the file as text, non-printable bytes as `.`, at most
64 KiB), `rm <name>`, `write <name> <text>` (replaces the file's content
with the text), `df` (blocks), `hexdump <name>` (first 256 bytes). All
through the `fs_*` API; `help` lists them.

## Integration (lead)

`main.tmxl`: `virtio_blk_init`, `fs_mount` (format when the superblock is
missing), self-test `fs`. `ssh.tmxl`: exec requests starting with `scp -t `
or `scp -f ` run an `ScpSession` on the channel instead of the shell.
`docker/run-qemu.sh` and `compose.yml`: the data volume and the drive.
`scripts/storage-test.ps1`: `scp` a file up, `ssh ... cat` it, `scp` it
down, compare, `rm`, and check that a file survives a container restart.

## Outcome

Implemented as designed with these refinements: `fs_format` mounts the new
file system, `fs_total_blocks` counts the data area, `fs_truncate` creates
an absent file, gaps are holes that read as zeros, and `fs_write` fails
without side effects when space or an inode is missing. The scp parser
accepts option groups, `--` and quoted paths and takes the last path
component; a failed transfer reports exit status 1. The SSH output buffer
grew to 80 KiB so that `cat` of a 64 KiB file fits in one answer. The scp
client needs `-O`, since OpenSSH 9 and later defaults to SFTP.

File names may contain `/` as a separator (not first, not last, never
doubled), so `kernel/net/tcp.tmxl` is a single flat name. The scp sink takes
several files per session, follows `D`/`E` records with a directory prefix
(eight levels, 55 bytes) and ends when the client closes its input; the
source keeps the full path and announces only its base name.

The sink later took 64 KiB per `fs_write`, as `cp` does: every
`fs_write` is a journal transaction of its own, and pieces of 4 KiB held
an upload at about 0.25 MB/s on the home server and 0.3 MB/s on a
faster PC, where 64 KiB reach about 1.4 MB/s. The source still sends
pieces of 4 KiB, which its reply buffer of 4352 bytes holds.
