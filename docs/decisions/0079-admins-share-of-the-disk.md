# ADR 0079 – The admins' share of the disk

Status: accepted (0.40.0)

## Context

Any user could fill TamFS to its last block. Then nothing could be written
any more: not the boot log, not `/etc` for a new user or a new password,
not the files an admin needs to clean up. Roadmap 4 asks for "the admin
share of the disk in TamFS and in `tamfs`", as ext4 keeps reserved blocks
for root.

## Decision

- **A rule, not a field.** TamFS keeps 5 % of its data area, at most
  1 GiB, for the system and admins (`fs_admin_share`). The share follows
  from the superblock's block count and data start, so no format changes
  and an old kernel reads the disk as before.
- **The allocator refuses it.** `fs_take` is where every block is
  taken: by `fs_alloc` and by a file whose last extent grows in place.
  For a plain user it fails while the free blocks are at the share, so
  every write path answers `no space left` as on a full disk.
- **The system and admins take it all.** The kernel's own writes run as
  the system, so logs, `/etc`, the journal and swap never meet the share.
- **The share is shown.** `df` and `disk` name it, the service `space`
  answers what the caller may take, and `tamfs` shows the share in
  `info` and leaves it out of FUSE's `bavail`.

## Consequences

- A plain user's room is 5 % smaller; on `tamxos-next` that is 756 of
  15120 blocks, on a disk of 20 GiB and more it is 1 GiB.
- A write refused at the share takes none of its blocks, as on a full
  disk; a write that needs no new block, such as overwriting a file in
  place or removing one, still works.
- A share that the admin can set would need a superblock field, and so a
  format change with a bootstrap release first; it waits until it is
  needed.
