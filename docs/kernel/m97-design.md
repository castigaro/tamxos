# M97 – Images for download (1.19.0)

The fourteenth round of [roadmap 8](../roadmap8.md): ready images of the
Pi's card and the PC's live stick, which any writing tool puts onto a
card or a stick, without keys, for the whole Pi 4 family (ADR 0147).

## Files

| File | Holds |
| --- | --- |
| `kernel/blkdev.tmxl` | `blkdev_zeros`, `blkdev_card_grow`, called by `blkdev_use_card` |
| `kernel/gpt.tmxl` | `gpt_move_backup`, called by `gpt_init` |
| `kernel/arch/a64/rng.tmxl` | the RNG200: `a64_rng_restart`, `a64_rng_word`, `a64_rng_set`, `arch_entropy_has`, `arch_entropy` |
| `kernel/arch/a64/boot.tmxl` | `arch_boot_firmware` starts the RNG200 the device tree names |
| `seed/src/sdcard.rs` | `config.txt` names the Pi 4 family |
| `scripts/release-assets.ps1` | every asset of a release in `build\release`: the two images without keys, the tools for Windows and Linux, the VS Code extension, `SHA256SUMS` |
| `scripts/pi-boot-test.ps1` | the second start: a card without keys copied as it is |
| `kernel/tests/blkdev_test.tmxl`, `kernel/tests/gpt_test.tmxl` | test 23 of the card's growth; tests 11, 26 and 27 of the moved backup |

## The card grows

```
blkdev_use_card(i, k)
  blkdev_card_grow(i, k)
    k primary, nothing behind it, no extended partition?   else keep
    end = (device - first) & ~7, at most 0xFFFFFFF8 sectors
    end beyond the partition's end?                         else keep
    first 4 KiB of TamFS (first + 8192) and last 4 KiB zero? else keep
    zero the new last 4 KiB, write the MBR entry's size, flush
    log "kernel: card's TamFS partition grown from A to B sectors, the card's end"
  TamFS from first + 8192 to the (new) end
```

The setup block of `--keys` lies in TamFS's second 4 KiB block, so a
keyed card grows too. A formatted TamFS has its header in the first
block and never grows again. Power lost between the two writes leaves
the old MBR, and the next start grows again.

## The backup moves

`gpt_init` reads a valid primary of a TamXOs disk whose `alternate`
lies before the device's last sector and whose backup there is valid.
Then `gpt_move_backup` does the following:

1. It sets `alternate` to the last sector and `last_usable` 34 sectors
   before the end.
2. It seals the primary and writes the backup: the entries, then the
   header.
3. It writes the primary.

A disk shared with another system is not TamXOs's and keeps its
GPT. The migration of M19, whose backup was missing, writes it as
before.

## The RNG200

| Word | Register | Use |
| --- | --- | --- |
| 0 | `RNG_CTRL` | bits 0–12 run the generator; 1 is on |
| 1 | `RNG_SOFT_RESET` | 1 then 0 resets the generator |
| 2 | `RBG_SOFT_RESET` | 1 then 0 resets the bit generator |
| 6 | `RNG_INT_STATUS` | bit 31 a locked-up generator, bit 5 a failed NIST test; writing ones clears them |
| 8 | `RNG_FIFO_DATA` | the next 32-bit word |
| 9 | `RNG_FIFO_COUNT` | bits 0–7 the words waiting |

`a64_rng_set` restarts the generator and throws away its first 64 words.
It waits up to a second for each, and only then sets `rng_base`.
`arch_entropy` takes two words of up to 10 ms each. A failure restarts
the generator and answers false, so the pool mixes in jitter for that
value.

The domain `rand` calls `arch_entropy`, so the waits read the counter
through `a64_cntvct` and `a64_cntfrq` directly, not through `arch_us`,
whose frequency is a plain static.

## The assets

`release-assets.ps1` builds every asset of a release into
`build\release`; the names stay from release to release, so
`releases/latest/download/<name>` always finds the newest:

| Asset | Holds | Size in 1.19.0 |
| --- | --- | --- |
| `tamxos-pi4-sd.zip` | `tamxos-<version>-pi4-sd.img`, the Pi's card of 1 GiB without keys, with the firmware and `LICENCE.broadcom` | 3.1 MiB |
| `tamxos-pc-stick.zip` | `tamxos-<version>-pc-stick.img`, the PC's live stick of 1 GiB | 2.8 MiB |
| `tamxos-view-windows.zip` | `tamxos-view.exe`, the native viewer | 141 KiB |
| `tamfs-windows.zip`, `tamfs-linux.zip` | the host tool `tamfs` | 146 and 327 KiB |
| `tamxlc-windows.zip`, `tamxlc-linux.zip` | the compiler `tamxlc` with `lib/` and the course's examples, both MIT, and a `README.txt` | 698 and 817 KiB |
| `tamxl-vscode.vsix` | the VS Code extension | 55 KiB |
| `SHA256SUMS` | the SHA-256 of every asset and of both images | |

- **The images:**
  - `tamxlc sdcard tamxos-pi.toml` without `--keys`; the script refuses
    a card with a setup block.
  - `tamxlc stick tamxos.toml`, a live stick whose session stays in RAM
    until `stick persist`.
  - Both are zipped with `C:\Windows\System32\tar.exe`, deflate, run
    inside the work folder, since that `tar` takes a drive letter for a
    remote host.
- **The tools:**
  - built with `cargo build --release`, for Linux with the target
    `x86_64-unknown-linux-musl`, the linker `rust-lld` and stripped
    symbols: static programs without a libc of the system;
  - the ZIPs come from .NET's `ZipArchive`, which keeps the Linux
    programs' execute bits;
  - each ZIP carries `LICENSE`, `tamxlc`'s also `LICENSE-MIT`.
- **The extension:** a `.vsix` as `vsce` writes it, without npm:
  - `extension.vsixmanifest` from `package.json`;
  - `[Content_Types].xml` with the files' extensions;
  - the package below `extension/` without `test/` and `install.ps1`.

  `code --install-extension tamxl-vscode.vsix` installs it.

## Tests

- `blkdev_test` 23 covers four cases:
  - a used TamFS stays;
  - a partition with another one behind it stays;
  - a blank one grows with nine writes;
  - a second choice of the root writes nothing.
- `gpt_test`:
  - 26 and 27: a disk grown by 8192 sectors gets its backup moved,
    and the next start writes nothing;
  - 11: a migrated disk grown further moves its backup too.
- `pi-boot-test` covers two starts:
  - the keyed card that `write-stick.ps1` grew;
  - then a card without keys, copied into a file of 2 GiB. That start
    checks the growth, the formatting, the drawn host key in
    `/etc/ssh/host_key`, `access: none`, the session without a password
    and `df` over the whole card.
- The RNG200 runs only on the real Pi. QEMU's `raspi4b` disables its
  node.
