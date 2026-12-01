# M56c – The admins' share of the disk

ADR 0079 decides the shape; this page holds the details. Version 0.40.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/fs.tmxl` | `FS_ADMIN_SHARE_MAX`, `fs_privileged`, `fs_admin_share`, `fs_free_for_me`; `fs_take` and `fs_alloc` refuse the share to plain users |
| `kernel/proc.tmxl` | the service `space` answers `fs_free_for_me` under the program's user |
| `kernel/shell.tmxl` | `df` and `disk` name the blocks kept for admins |
| `tools/tamfs/src/fs.rs`, `main.rs`, `fuse.rs` | `admin_share`, the `info` line, `bavail` in `STATFS` |
| `scripts/diskshare-test.ps1` | the test on `tamxos-next` |

## The rule

```
share = min((block_count - data_block) / 20, 262144)
```

The data area is what `df` counts as total. A credential is privileged
when it is the system (uid 0) or an admin, as `fs_as` sets it.
`fs_take(b)` fails for anybody else while `fs_free_count <= share`;
since every block of a file, a directory, an extent block and the inode
table goes through it, a plain user's write stops with `FS_E_NO_SPACE`
and its transaction takes nothing. That covers a file's last extent
growing in place too; a new way of taking blocks must go through
`fs_take` as well, or the share leaks.

| Disk | Data area | Kept |
| --- | --- | --- |
| `tamxos-next` | 15120 blocks | 756 blocks, 3 MiB |
| 8 GiB | 2 Mi blocks | 104857 blocks, 409 MiB |
| 20 GiB and more | 5 Mi blocks and more | 262144 blocks, 1 GiB |

## Who sees what

| Where | What |
| --- | --- |
| `df` | `<free> of <total> blocks free, <used> used, <kept> kept for admins` |
| `disk` | `file system: TamFS 3, <free> of <total> blocks free, <kept> kept for admins` |
| `space` (service 26) | `free` is what the caller may take: everything for admins, the free blocks less the share for a plain user |
| `tamfs <disk> info` | `file system: TAMFS003, <n> blocks of 4 KiB, <free> free, <kept> kept for admins, generation <g>` |
| FUSE `statfs` | `bfree` all free blocks, `bavail` without the share |

## Tests

- `kernel/tests/fs_perm_test.tmxl` section 18: a plain user fills a RAM
  disk up to the share, a further block and a one-byte file are
  refused (the refused write leaves its new file empty, as on a full
  disk), an admin and the system still write, the user writes again
  after deleting, and the check of the disk is clean.
- `tools/tamfs` `cargo test`: `bavail` is `bfree` less the share.
- `scripts/diskshare-test.ps1` (`tamxos-next`): a throwaway user's scp
  beyond the free blocks is refused with the share left, a further
  64 KiB are refused, tam still writes into the share, and the blocks
  and the user are gone afterwards. `userdel` keeps the home, so scripts
  that add users remove `/home/<name>` with `rm -r`; recursive uploads
  run `scp` in the staging folder with relative names.
- `scripts/tamfs-test.ps1` checks the `info` line and `bavail` below
  `bfree` on the FUSE mount.
