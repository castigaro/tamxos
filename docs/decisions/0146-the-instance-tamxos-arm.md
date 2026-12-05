# ADR 0146 – The instance tamxos-arm

Status: accepted (M96c)

## Context

Roadmap 8 planned a third instance, `tamxos-arm`, in M90: TamXOs' ARM
kernel in QEMU on the home server, where the existing test scripts and
the self-build run as they do on `tamxos-next`. M90a moved it to M96,
since the Pi's first start needed none of it. By M96 the real Pi 400
builds itself and runs `pi-net-test`, and `arm-boot-test` boots the ARM
kernel in QEMU on the developer machine, but no instance ran the
scripts of the home server against the ARM kernel.

The home server is an x86 machine with four cores; QEMU emulates
aarch64 there (TCG, no KVM), and a busy emulated machine takes host
cores away from the server's other services.

## Decision

- **Only for tests** (the user's choice on 2026-12-05):
  `deploy.ps1 -Instance arm` starts the container, the scripts run
  against it, `deploy.ps1 -Instance arm -Down` stops it; Compose does
  not restart it (`TAMXOS_RESTART=no`), and nothing runs between
  rounds. Two emulated cores and 2 GiB keep the load within bounds.
- **The seed's kernel:** deploy builds `tamxos-arm.img` with the seed and
  hands it to the container as `bootstrap/tamxos-arm.img`; QEMU's `virt`
  machine boots it with `-kernel`. The self-build on the instance is a
  test that compares images, as on the Pi; the instance does not boot
  the kernel it built, since QEMU loads the kernel from the container,
  not from TamXOs' disk.
- **One image, one script:** the container image of the other instances
  carries `qemu-system-aarch64` already; `run-qemu.sh` takes the ARM
  branch on `TAMXOS_ARCH=aarch64` before anything of the x86 boot area
  touches a disk: a virtio disk of its own, virtio-net with the same
  forwarded ports, the keys through fw_cfg, the ramfb screen on VNC
  and a USB keyboard and tablet. A reset reboots inside QEMU.
- **Ports:** 2224, 8082, 8446, 5902, 7009 and the screen on 5912.
- The scripts that make sense on ARM take `-Instance arm`: `smoke`,
  `ssh-test`, `sftp-test`, `dev-test`, `selfhost-test` and
  `cross-selfhost-test`. `dev-test` picks the portable host tests as
  `arm-host-test` does, skips a test that reaches x86-only code and
  runs a test that passes the 10 s of `test` under emulation again as a
  process on a core.

## Consequences

- The ARM kernel passes the home server's scripts as the x86 kernel
  does; on the emulated machine TamXOs builds the x86, ARM and Pi images
  byte for byte as the seed, the ARM image in about 14 s.
- The x86 instances' bootstrap files moved to `/bootstrap/` in the
  container image, so one `COPY` serves every instance.
- Scripts that test x86 devices, the hypervisor or the boot area stay on
  `tamxos-next`.
