# ADR 0021 – The seed as an archive: a bootstrap image and keys at run time

Status: accepted (M15)

## Context

The container still builds the kernel with the Rust seed: the Docker
build compiles `tamxlc` and runs it on the sources. TamXOs has built its own
image byte for byte alike since M6b and boots a self-built kernel since
M6c, so the seed is no longer needed to run the system, only to start it
the first time. The image cannot simply be published as the starting
point, because it embeds the SSH host key seed, the authorized keys and
the password hash from the `.env`.

## Decision

- Keys leave the image. QEMU passes the `.env` to the guest as the
  firmware configuration file `opt/tamxos/keys` (`-fw_cfg`, read through
  the I/O ports 0x510 and 0x511); TamXOs reads it at boot and takes the
  host key seed, the authorized keys and the password hash from it.
  Without the file it draws a random host key, accepts only the keys in
  `.ssh/authorized_keys` on its disk and no password. The image contains
  no secret and is the same for every installation.
- The Docker build has no Rust stage. It copies a bootstrap image – an
  image built by the seed from a tagged source tree – into the runtime
  container, which installs it into the boot area of a fresh disk, on
  request, or when the bootstrap changes.
- The deploy script uploads the sources to TamXOs, lets it build its own
  kernel with `build tamxos.toml`, installs the result with `install` and
  restarts the container, so the running kernel is the one TamXOs built.
- The bootstrap image is published as an asset of a GitHub release whose
  tag starts with `bootstrap-`; the deploy script downloads the newest
  one with `gh`, or takes a local file. `scripts/bootstrap.ps1` builds it
  with the seed and, on request, publishes it.
- The seed stays in the repository: as the reference for the byte
  comparison of every self-built image, and as the record of how the
  language was bootstrapped. A new bootstrap is needed only when the
  sources use a language feature that the installed compiler does not
  know yet.

## Consequences

- No secret is baked into an image layer or a build argument any more;
  the keys reach the guest at run time through a Compose secret.
- A deploy takes longer by the build on TamXOs (about two seconds) and a
  restart.
- When the installed compiler cannot build the new sources, the deploy
  stops with that message; a newer bootstrap fixes it.
