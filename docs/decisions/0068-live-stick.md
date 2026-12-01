# ADR 0068 – The live stick

Status: accepted (M52b)

## Context

Since M23 the stick formats its TamFS partition at its first boot and
keeps everything there. Its first start asked for a password for tam,
and a blank disk without a `.env` offered encryption before the desktop
appeared. So the stick carried a password hash, the SSH host key and the
TLS key from PC to PC, and an install took either nothing of the session
(`install-part`: a blank TamFS, the first-start dialog again) or all of
it (`install-disk`: a raw copy, password included). The user wants the
stick to be a live system that leaves nothing behind, a persistent
stick only on purpose, and the installed system to get its own user and
password when it is written, never tam by default.

## Decision

- **Two kinds of stick.** `tamxlc stick` writes a live stick;
  `--persistent` writes one that keeps its session. The kind is a tag in
  sector 8190 of the boot area (`TAMXOS-STICK live`, `… persistent`,
  `… live wipe`). The kernel reads it only when the root is a USB disk
  with a GPT, so an installed system never has a stick mode, and the
  installs clear the tag on their target. A stick written before M52b
  has no tag and keeps its old behaviour.
- **A live session lives in RAM.** A RAM disk lies over the TamFS
  window of the root: writes into it go to frames taken as they are
  needed, a block never written reads as zeros, and everything outside
  the window – the GPT, the boot area, the ESP – still reaches the
  stick. The file system above it needs no change. A frame is taken
  only while the admins' reserve stays.
- **What still goes onto the stick:** the boot log, as before on the
  ESP, and the undo log of `shrink`, which must survive a crash. On a
  live stick that log is written raw into the stick's TamFS partition,
  which the RAM disk leaves unused: a header sector with the
  partition's name and the length, the bytes behind it. Only one shrink
  can be unfinished at a time there.
- **No password on a stick.** No stick asks for one at its first start
  or offers encryption. While the stick's admin has no password, the
  console starts the session with Enter after the keyboard layout, and
  every way of remote access stays closed. In the container the keys
  of the `.env` still open SSH, so the tests reach the stick.
- **Between the kinds.** `stick persist` asks for a user name and a
  password, gives them to the stick's admin, copies the written blocks
  of the RAM disk onto the stick and takes the RAM disk away, so the
  session goes on on the stick. `stick user` does the same naming on a
  persistent stick. `stick live erase` tags the stick `live wipe`; its
  next start is live and wipes the partition in the background, then
  tags it live.
- **An install from a stick has an owner.** `install-part` and
  `install-disk` from a stick first ask for the user name, the password
  (twice), whether to encrypt and which ways of remote access to open,
  or take them from `install-user <name> <hash>` given before, as
  scripts do. They write a setup block 8 sectors into the new TamFS
  area: the name, the hash string – never the password –, the choices
  and the session's `/etc/keymap`, `/etc/timezone`, `/etc/hostname` and
  `/etc/screen`. The installed system's first start reads and wipes it
  before anything is mounted, formats, creates `/etc/users` with that
  name as the admin (number 1) and writes the files and `/etc/access`.
  It asks nothing, except the new passphrase when encryption was
  chosen. `install-disk` from a stick copies everything but the stick's
  TamFS partition; from an installed system it still clones the root.
- **Encryption at the first start.** Creating the encrypted volume
  writes its whole tag table, gigabytes on a large disk, which would
  hold the stick's shell for minutes. And an encrypted disk asks for
  its passphrase at every start anyway. So the install records the
  choice, and the installed system asks for the new passphrase at its
  first start.

## Consequences

- A live stick can be pulled at any time and leaves no secrets on
  itself; a lost live stick holds the loader, the kernel, the boot log
  and at most an undo log.
- A live session is limited by the PC's RAM; `stick` shows how much it
  holds. A write that would eat into the admins' reserve fails.
- The first admin of an installed system has a name of its own. On the
  container instances it stays tam, since their `.env` and every test
  log in as tam.
- `install-disk` from a stick copies the stick's layout, so the
  installed TamFS is as large as the stick's partition.
