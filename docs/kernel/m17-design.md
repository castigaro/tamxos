# M17 design – encryption and a journal

M17 makes the disk safe on a real PC (ADR 0026):
- **Encryption.** An optional encrypted volume protects the files and
  detects changes made behind TamXOs' back. The choice is made when a
  disk is formatted, or later with an admin command.
- **Journal.** It keeps TamFS consistent across a power loss.

TLS for the desktop gets a round of its own. Unlocking over SSH is an
option for later.

Three agents work in parallel:
- A: the encrypted volume, `kernel/crypt.tmxl` and
  `kernel/crypto/aead.tmxl`;
- B: the journal and TamFS 3, `kernel/fs.tmxl` and its tests;
- C: unlocking, setup and shell commands, in `kernel/keys.tmxl`,
  `kernel/shell.tmxl` and the boot prompt.

The lead wires `kernel/main.tmxl` and handles the container, the scripts,
the docs, the bootstrap release and the deploy. This page is the contract.

Common rules: no new language feature, and the seed stays as it is.
Host tests (`proc kmain(u: u64) -> u64 in boot`, 0 means passed) also run
inside the live kernel on TamXOs, so they never touch a port and never
write the real disk: they use the RAM disk through the `blk_read` /
`blk_write` hooks as `kernel/tests/fs_test.tmxl` does. Secrets (keys,
passphrases) use the `secret` space where the existing crypto does, and
are wiped after use.

## Safety rule for every agent

Today `kmain` formats every disk it cannot mount. From M17 on, TamXOs
formats only a **blank** file-system area, one whose first and last block
are all zero. A disk with an unknown or locked header is left alone, and
TamXOs reports `kernel: file system locked` or `kernel: file system
unknown`, then boots without a file system. The lead changes `kmain`;
agents B and A provide `fs_area_blank() -> bool` (B) and
`crypt_detect() -> u64` (A).

## The encrypted volume (agent A: `kernel/crypt.tmxl`, `kernel/crypto/aead.tmxl`, tests)

- **AEAD.** `kernel/crypto/aead.tmxl` implements ChaCha20-Poly1305 as in
  RFC 8439 on top of `chacha20.tmxl` and `poly1305.tmxl`:
  - `aead_seal(key: secret@u8, nonce: @u8, aad: @u8, aad_len: u64, data:
    @u8, len: u64, tag: @u8)` encrypts in place;
  - `aead_open(...) -> bool` checks the tag in constant time and decrypts
    in place only when it matches.
  - Tested with the vectors of RFC 8439 section 2.8.2 and A.5.
- **Layout.** The volume lies in the file-system area after the boot
  area. From its end backwards it holds:
  - **Header** (the last block): magic `TAMCRYPT`, version 1, cipher id 1
    (ChaCha20-Poly1305), KDF id 1 (PBKDF2-HMAC-SHA256), the iteration
    count (about 1 s on the home server, measured and stated), a 16-byte
    salt, the 32-byte master key wrapped with AEAD under the
    passphrase-derived key (nonce and tag stored), the volume size in
    blocks, the start and length of the tag table, and the conversion
    progress.
  - **Tag table**, just before the header: one 64-byte entry per volume
    block, holding the current tag (16 bytes), the current write counter
    (`u64`), the previous tag and the previous counter. That makes 64
    entries per block, so the overhead is about 1.6 %.
  - **Volume blocks** from the start of the area; their count is what is
    left.
  - Putting the metadata at the end lets an existing file system be
    encrypted in place when its tail blocks are free.
- **Blocks.**
  - Block `n` is sealed with the master key, nonce = `n` as a 32-bit
    little-endian number followed by the write counter as a 64-bit one,
    and the AAD = the 8-byte block number.
  - A write increments the counter. It writes the tag entry first (the
    new tag and counter as current, the old ones as previous), then the
    block.
  - A read verifies against the current tag and, if that fails, against
    the previous one. So a crash between the two writes still reads the
    old block.
  - A block that fails both checks is an I/O error (`fs: block N failed
    authentication`), never silent garbage.
  - A block that was never written reads as zeros: counter 0 and an empty
    tag mean "never written".
- **Interposition.** The volume sits behind the `blk_read` / `blk_write`
  hooks of `kernel/blk.tmxl`, so `fs.tmxl` stays unaware of it:
  - `crypt_attach()` saves the device's hooks and installs its own.
  - Requests below the file-system area (the boot area, `install`) pass
    through unchanged.
  - Requests inside it must be whole aligned 4 KiB blocks and are mapped
    to volume blocks.
  - `crypt_volume_sectors()` gives the size the file system sees.
  - A small cache of tag blocks keeps reads fast; tag writes are
    write-through.
- **API.**
  - `crypt_detect() -> u64` returns `CRYPT_NONE` (no header),
    `CRYPT_LOCKED` (header found, not unlocked) or `CRYPT_OPEN`.
  - `crypt_unlock(pass: @u8, len: u64) -> bool` derives the key,
    unwraps the master key and attaches; a wrong passphrase fails without
    attaching.
  - `crypt_create(pass, len) -> bool` sets up a fresh volume on a blank
    area: a random master key and salt from the random pool.
  - `crypt_change_pass(old, old_len, new, new_len) -> bool` rewraps the
    master key; no data is touched.
  - `crypt_info(out: @CryptInfo)` reports the state, the cipher, the
    iterations, the volume blocks and the tag blocks.
- **In-place conversion.**
  - `crypt_convert_begin(pass, len) -> u64` checks that the file system
    does not use the blocks the tag table and the header need. It asks
    `fs_tail_free(blocks) -> bool` (agent B), which also shrinks the file
    system by that many blocks. It refuses with a reason, or writes the
    header with progress 0.
  - `crypt_convert_step(max: u64) -> u64` encrypts up to `max` blocks
    and returns how many remain.
  - Progress is stored in the header every 256 blocks. After a crash,
    `crypt_unlock` resumes from the stored progress: the block at the
    progress point is encrypted if it authenticates, otherwise it is
    still plain.
  - While a conversion is unfinished, reads below the progress point
    decrypt and reads above it pass through.
  - Converting back to plain is not offered.
- **Tests** (`kernel/tests/crypt_test.tmxl`, `aead_test.tmxl`):
  - the RFC vectors;
  - a round trip on a RAM disk;
  - a flipped bit in a block, in a tag and in the header;
  - a crash between tag and block write (a hook fails the second write);
  - a wrong passphrase, and changing the passphrase;
  - a conversion with a simulated crash at several points that resumes
    and ends with the same file contents;
  - the file-system host tests run once over an encrypted RAM volume
    (with agent B).

## The journal and TamFS 3 (agent B: `kernel/fs.tmxl`, possibly `kernel/fsjournal.tmxl`, tests)

- **Format.** TamFS 3, magic `TAMFS003`. It is TamFS 2 plus a journal
  area whose start, length and sequence numbers sit in the superblock's
  reserved bytes. The default length is 1/64 of the blocks, at least 256
  and at most 8192.
- **Upgrade.** A TamFS 2 disk is upgraded in place at mount: the journal
  is allocated from free blocks, and the superblock is written last. The
  console reports `fs: upgraded TamFS 2 to 3 (journal of N blocks)`.
  Without enough free space the disk stays TamFS 2, read and write,
  without a journal, and TamXOs says so.
- **Transactions.**
  - Every public procedure that changes the file system is one
    transaction (`fs_write`, `fs_truncate`, `fs_delete`, `fs_rename`,
    `fs_mkdir`, `fs_rmdir`, `fs_chmod`, `fs_chown`, the upgrade,
    `fs_tail_free`).
  - Metadata blocks go through the journal: the superblock, the bitmap,
    the inode table, indirect extent blocks and directory blocks.
  - File data is written to its home location before the commit (ordered
    mode), so a crash never leaves metadata pointing at blocks that were
    never written.
  - A transaction larger than the journal is split into several. A crash
    then keeps a prefix, and the docs say so.
- **Records.**
  - A descriptor block lists the home block numbers.
  - The block images follow.
  - A commit block carries the sequence number and a SHA-256 over the
    descriptor and the images.
  - After the commit the home blocks are written (the checkpoint), then
    the journal head moves on.
- **Recovery.** At mount, committed transactions after the head are
  replayed in order; a transaction without a valid commit is discarded.
  The console reports `fs: journal replayed N transactions` when N > 0.
- **Also provided:**
  - `fs_area_blank() -> bool`;
  - `fs_tail_free(blocks: u64) -> bool` (for agent A);
  - `fs_check(out: @FsCheck) -> bool`, which compares the bitmap with the
    inodes and walks every directory. It counts blocks marked used but
    unreferenced, blocks referenced but free, blocks referenced twice and
    broken directory entries.
  - The shell prints this as `disk check`.
- **Tests:**
  - All existing file-system tests keep passing.
  - New tests use a crash hook: the RAM disk fails every write after the
    N-th. For every N across a `fs_write`, a `fs_rename` and a `fs_mkdir`
    the disk remounts, `fs_check` finds no fault, and each operation is
    either fully there or fully absent (prefix rule for split writes).
  - Plus the TamFS 2 to 3 upgrade, and a full journal.

## Unlocking, setup and shell (agent C: `kernel/keys.tmxl`, `kernel/shell.tmxl`, `kernel/console.tmxl` or a new `kernel/unlock.tmxl`, tests)

- **`.env`.** `TAMXOS_DISK_PASSPHRASE` reaches the kernel through fw_cfg
  like the other keys, via `keys_disk_passphrase(out, cap) -> u64`. It
  is wiped after use. `.env.example` and `scripts/init-env.ps1` (lead)
  name it as optional.
- **Boot** (`unlock_boot() in boot`, called by the lead's `kmain` before
  the mount):
  - `CRYPT_LOCKED` with a passphrase from the `.env`: unlock. The console
    reports `disk: unlocked from fw_cfg`.
  - `CRYPT_LOCKED` without one, but with a framebuffer and a PS/2
    keyboard:
    - The screen shows a plain prompt, `TamXOs – disk passphrase:`,
      without echo.
    - Three tries; Esc skips.
    - The console reports `disk: unlocked from the keyboard` or `disk:
      left locked`.
  - Otherwise the disk stays locked: `disk: locked, no passphrase`.
  - A blank area (a fresh disk):
    - With a passphrase from the `.env`, create an encrypted volume.
    - Without one, on a machine with a framebuffer and a keyboard but no
      fw_cfg keys file (a real PC), ask `Encrypt the disk? [y/N]` and,
      on yes, the passphrase twice.
    - Otherwise format plain. This is the setup choice on a real PC; the
      installer of M23 will reuse it.
- **Shell (admins):**
  - `disk` shows the state: plain or encrypted, cipher, KDF iterations,
    volume and tag blocks, journal size and replays, file-system blocks
    free.
  - `disk check` runs `fs_check`.
  - `encrypt` asks for a new passphrase twice without echo, as `passwd`
    does, then runs `crypt_convert_begin` and steps with progress lines
    (`encrypt: 40 %`). Over SSH the session stays alive while it runs.
    At the end it says that the next boot needs the passphrase (or the
    `.env`).
  - `diskpass` asks for the old passphrase and the new one twice.
  - Help lines for all of them; non-admins get the usual refusal.
- **Tests:** the passphrase parsing in `keys_test.tmxl`, the prompt's
  input state machine and the shell commands against stubs.

## Lead

- **`kmain` order.** Random pool, keys, `unlock_boot`, mount or format
  under the safety rule, then users. The PS/2 and framebuffer setup move
  before the unlock where the prompt needs them.
- **Container and secrets.** The `.env` handling, a new bootstrap release
  before the deploy (TamFS 3 must not meet an older bootstrap kernel),
  `scripts/crypt-test.ps1` and the suite on `tamxos-next`.
- **`crypt-test.ps1`.** It needs `TAMXOS_DISK_PASSPHRASE` in the local
  `.env`, which the user sets:
  - `disk` shows plain TamFS 3;
  - `encrypt` with that passphrase;
  - `reboot`;
  - the files are intact and `disk` shows encrypted;
  - a large `scp` interrupted by `docker kill` comes back with `disk
    check` clean;
  - a `diskpass` round trip.
- **Docs.** ADR 0026, `docs/kernel/tamfs.md` (TamFS 3 and the volume
  format), the guide (disk encryption, the commands, the boot prompt),
  the roadmap, `CONTRIBUTING.md`, and the German pages.
- `tamxos` gets the round after the merge and stays plain unless the user
  encrypts it.
