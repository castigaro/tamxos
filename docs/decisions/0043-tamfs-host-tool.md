# ADR 0043 – A host tool that reads TamFS

Status: accepted (M28)

## Context

The files of a TamXOs machine live in TamFS 3, often in the encrypted
volume. When the machine no longer boots, or its disk sits in another
computer, nothing but TamXOs could read them. A rescue needs a second
way in that does not depend on the kernel that failed.

## Decision

- **A program of its own in Rust with the standard library only**,
  `tools/tamfs`, like the seed compiler and the native viewer: no crate,
  so it builds offline and its code can be read in one sitting.
- **Read only.** It lists, prints and copies out files and checks the
  file system; it never writes to the disk, so it cannot make a damaged
  disk worse. Writing stays with TamXOs.
- **The formats of `docs/kernel/tamfs.md`, written again.** The TamFS
  partition of a GPT disk, the old layout from sector 8192 and a bare
  image; the encrypted volume with PBKDF2-HMAC-SHA256 and
  ChaCha20-Poly1305 (SHA-256, HMAC and PBKDF2 from the native viewer,
  ChaCha20-Poly1305 new, checked against RFC 8439), a conversion still
  in progress included; the newest whole journal record replayed in
  memory, as a mount would; the check of `disk check`.
- **Tested from two sides.** Its tests build disks by the documented
  layout, plain, in a GPT, with a journal record and encrypted;
  `scripts/tamfs-test.ps1` copies the disk of `tamxos-next`, which is
  encrypted, and compares every file with what was put there over scp.

## Consequences

- A disk of TamXOs can be read on Windows and Linux, from an image or
  from the drive itself, with the passphrase in a file or a variable.
- A change of the on-disk format must change the tool too; the page of
  the format names both.
- A FUSE driver or writing are left for later.
