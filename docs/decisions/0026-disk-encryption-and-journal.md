# ADR 0026 – Disk encryption and a journal

Status: accepted (M17)

## Context

TamFS 2 writes every change through to the disk but has no journal: a
crash between the writes of one call can leave the bitmap, the inodes and
the directories out of step. Its blocks lie on the disk in clear, so a
copy of the disk or of the Docker volume reveals every file, and nothing
notices a block changed behind TamXOs' back. A real PC loses power, and
its disk can be carried away. `kmain` also formatted every disk it could
not mount, so a damaged or unknown disk lost its data at the next boot.

## Decision

- **An optional encrypted volume** lies in the file-system area behind the
  boot area, under the `blk_read` and `blk_write` hooks, so the file system
  does not know it. Every 4 KiB block is sealed with ChaCha20-Poly1305
  (RFC 8439) under one random master key. The nonce is the block number
  and a write counter per block, the associated data the block number.
- **The metadata sits at the end of the area:**
  - The last block holds the header: a PBKDF2-HMAC-SHA256 iteration count
    (160000, about 1 s on the home server), the salt, the master key
    wrapped with the passphrase-derived key, the layout, the conversion
    progress and a MAC under the master key.
  - The tag table lies just before the header. Each block has a 64-byte
    entry with its current and its previous tag and counter, which is
    about 1.6 % of the area.
  - The current tag and counter are written before the block. A read
    falls back to the previous ones, so a crash between the two writes
    reads the old block. A block that fails both is an I/O error, never
    silent garbage.
- **The choice is made when a blank disk is set up.** With
  `TAMXOS_DISK_PASSPHRASE` in the `.env` the volume is created. On a
  machine with a screen and a keyboard but no fw_cfg keys file (a real
  PC), the boot asks `Encrypt the disk? [y/N]`. Otherwise the disk stays
  plain.
- **A plain disk can be encrypted later, in place,** with the admin
  command `encrypt`, when its last blocks are free. The file system gives
  them up for the tag table and the header. The blocks are then sealed in
  order, and the header keeps the progress every 256 blocks, so a crash
  resumes. Converting back is not offered.
- **Unlocking at boot** takes the passphrase from the `.env` through
  fw_cfg, or from a prompt on the local screen typed on the PS/2 keyboard
  (three tries, Esc skips). A locked disk is never mounted. `diskpass`
  rewraps the master key and touches no data.
- **TamFS 3 adds a metadata journal in ordered mode.**
  - Every public procedure that changes the file system is one
    transaction. The superblock, the bitmap, the inode table, indirect
    extent blocks and directory blocks go through the journal: a
    descriptor, the block images and a commit block with a SHA-256.
  - The home blocks are written right after the commit, so at most the
    newest record has to be replayed at mount.
  - File data goes to its home before the commit, so metadata never
    points at blocks that were never written.
  - A change larger than one transaction is committed in steps that each
    leave the file system consistent.
  - A TamFS 2 disk is upgraded in place at mount when a free run for the
    journal exists, and otherwise stays TamFS 2 without a journal.
- **Only blank disks are formatted.** A blank area has its first and its
  last block all zero. A disk with an unknown or a locked header is left
  alone (`kernel: file system unknown`, `kernel: file system locked`), and
  TamXOs boots without a file system.
- TLS for the desktop gets a round of its own. Unlocking over SSH stays an
  option for later.

## Consequences

- A copy of an encrypted disk shows neither files nor names, and a changed
  block is reported as `fs: block N failed authentication`. A power loss
  costs at most the change that was running.
- Limits:
  - There is no rollback detection. Someone with write access to the disk
    can put back an older block together with its old tag entry, or the
    whole old disk; a block written after such a rollback reuses a nonce.
  - In the container the passphrase in the `.env` sits on the same server
    as the disk. It protects a copied volume, not the running server.
  - The boot prompt reads the US layout, since `/etc/keymap` lies on the
    locked disk.
  - The boot area with the kernel stays plain and unauthenticated.
  - File data is overwritten in place, so a crash during an overwrite can
    leave a mix of old and new contents.
  - A write larger than a transaction keeps a prefix after a crash.
  - The plain copy of a converted disk may survive on the medium, for
    example on an SSD or in a backup of the volume.
- A kernel from before M17 does not know `TAMFS003` or the volume, so the
  bootstrap release is renewed before a disk is upgraded.
