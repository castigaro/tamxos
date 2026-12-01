# ADR 0022 – OVMF as the UEFI firmware in QEMU

Status: accepted (planning of M16–M23)

## Context

Current PCs boot only through UEFI. To develop the UEFI boot path of M19
without the target PC, QEMU needs UEFI firmware. ADR 0004 allows SeaBIOS
as the only firmware.

## Decision

- OVMF, the UEFI firmware for virtual machines from the TianoCore EDK II
  project, joins the allowed runtime pieces next to Docker, QEMU, SeaBIOS
  and the browser. It comes from the Debian package `ovmf` in the runtime
  container.
- It plays the role that the vendor's firmware plays on a real PC; no
  code of TamXOs depends on OVMF beyond the UEFI interfaces the loader
  calls.

## Consequences

- `tamxos-next` boots through OVMF from M19 on; `tamxos` keeps SeaBIOS
  until the switch.
- Secure Boot stays off, in OVMF as on the target PC, since TamXOs's
  loader is not signed.
