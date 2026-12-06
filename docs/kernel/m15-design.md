# M15 design – the seed as an archive

M15 takes the keys out of the image, builds the container without Rust
from a bootstrap image, and lets TamXOs build the kernel it runs
(ADR 0021).

## Keys at run time (agent E, kernel)

- `kernel/arch/x86/fwcfg.tmxl`: QEMU's firmware configuration through the selector
  port 0x510 (16-bit write) and the data port 0x511 (8-bit reads that
  advance). `fwcfg_present()` checks the signature `QEMU` at selector 0;
  `fwcfg_find(name, size)` walks the file directory at selector 0x19
  (a big-endian `u32` count, then entries of a big-endian `u32` size, a
  big-endian `u16` selector, two reserved bytes and a 56-byte name) and
  returns the selector or 0; `fwcfg_read(selector, buf, cap)` reads the
  file's first `cap` bytes.
- `kernel/keys.tmxl`: `keys_parse(text, len)` reads `.env`-style lines
  `NAME=VALUE` (optional quotes around the value, `#` comments, blank
  lines, CRLF or LF, unknown names ignored) with the three names
  `TAMXOS_HOST_SEED` (32 bytes in hex), `TAMXOS_AUTHORIZED_KEY` (one or
  more 32-byte keys in hex, exactly as `scripts/init-env.ps1` writes
  them and the seed's `decode_hex` accepts them) and
  `TAMXOS_PASSWORD_SHA256` (32 bytes in hex; all zeros means no
  password). A malformed value is ignored with a message and leaves that
  key unset. `keys_load()` (context `boot`) reads `opt/tamxos/keys`
  through `fwcfg.tmxl` (at most 4096 bytes) and parses it; without a host
  seed it takes 32 bytes from the random pool. It prints one line on the
  serial console, for example
  `keys: fw_cfg, host seed, 2 authorized keys, password off` or
  `keys: no fw_cfg file, random host key, 0 authorized keys, password off`.
- `kernel/ssh/kex.tmxl` takes the host seed, the authorized keys and the
  password hash from `keys.tmxl` instead of the three embedded files;
  `.ssh/authorized_keys` on the disk keeps working as before.
- `kernel/main.tmxl`: the random pool is ready before `keys_load()`, and
  `keys_load()` runs before the host key is derived;
  `kernel_embed_fallback` no longer serves key files.
- `tamxos.toml` loses its `[generated]` section; the seed keeps the
  feature for manifests that use it.
- Tests: `kernel/tests/keys_test.tmxl` for the parser (a full `.env`,
  quotes, CRLF, comments, several authorized keys, bad hex, a missing
  value, an all-zero password); the SSH host tests get their keys
  through `keys.tmxl` instead of embedded files.

## Container and scripts (lead)

- `docker/Dockerfile`: only the runtime stage; it copies
  `bootstrap/tamxos.img` from the build context to `/tamxos.img`.
- `docker/compose.yml`: no build arguments; the `.env` becomes the
  Compose secret `tamxos_env`; `TAMXOS_REINSTALL` comes from the
  environment of `docker compose` with 0 as default.
- `docker/run-qemu.sh`: passes `-fw_cfg name=opt/tamxos/keys,file=…` when
  the secret exists; installs the bootstrap image as before (fresh disk,
  `TAMXOS_REINSTALL=1`, a changed bootstrap, or no self-installed kernel).
- `scripts/bootstrap.ps1`: builds the image with the seed into
  `build/bootstrap/`, prints its SHA-256, and with `-Publish` creates the
  release `bootstrap-<date>-<commit>` with the image as its asset.
- `scripts/deploy.ps1`: takes the bootstrap from `-Bootstrap <file>` or
  downloads the newest `bootstrap-` release asset with `gh`, packs it as
  `bootstrap/tamxos.img`, builds and starts the container, then uploads
  the sources, runs `build tamxos.toml` and `install tamxos.img` on
  TamXOs and restarts the container (`-NoSelfBuild` skips that,
  `-Reinstall` forces the bootstrap into the boot area).
- `scripts/selfhost-test.ps1` keeps comparing TamXOs's build with the
  seed's.

## Lead

Deploys from a local bootstrap first, runs the suite, publishes a release
only with the user's approval, writes the roadmap entry, the README and
`CONTRIBUTING.md` changes and the German pages.
