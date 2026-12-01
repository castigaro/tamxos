# ADR 0112 – The names TamXOs, TamXL and TamFS

Status: accepted (1.0.0)

## Context

Before its first public release the system takes the names it keeps:
TamXOs for the operating system, TamXL (spoken "TamX Language") for the
language with its compiler `tamxlc` and `.tmxl` sources, TamFS for the
file system with the host tool `tamfs`. The X stands for cross, as in
cross-platform and cross compiler: a cross operating system and its
language. A search of the web, of GitHub
and of the trademark registers that TMview covers (EUIPO, DPMA and the
other offices) found none of them in use as an operating system, a
language or a mark in the classes for software and IT services.

Nobody but the developer had installed a build of the system, so nothing
on a disk or in a firmware needs to stay readable.

## Decision

- **Every name changes,** in code, identifiers, file and folder names,
  documents, scripts, the container and its volume, the web and native
  viewers, the editor extension, the guest daemon `tamxd`, the default
  administrator `tam`, the host name and prompt `tamxos:` and the logo.
- **Every identifier on disks, in firmware and in memory changes too,**
  with no fallback:
  - the TamFS magics `TAMFS001` to `TAMFS003`, the journal's
    `TAMJDESC`/`TAMJCOMT` and the volume header's `TAMCRYPT`;
  - the boot protocol's magic `0x54616D584F532121` and the partition
    type GUID `54616D58-4F53-5446-5333-000000000001`;
  - the boot tags `TXPB`, `TXSM`, `TXBM` and the shrink log's `TXUR`;
  - the fw_cfg file `opt/tamxos/keys`, the loader's folder
    `\EFI\TamXOs\` and the firmware entry "TamXOs";
  - the rings shared with a guest (`TXVR`, `TXDS`), the CPUID vendor of
    the hypervisor, the guests' MAC prefix `02:54:58` ("TX") and the
    test patterns.
- **A kernel of this version reads no disk of an earlier build** and,
  by the rule of M17, leaves such a disk alone. Machines are set up
  again from a new stick.
- **The version becomes 1.0.0** with this round, the first public one;
  after it the middle and last numbers follow the rule as before.
- **Tests that held data derived from the names** were made again rather
  than patched: the certificate of `x509_test` (signed again with the
  RFC 6979 key in Python), the login vectors of `remote_test`, the
  seed's bytes of the `gen_test` snippets whose index check names the
  file, the stored boot code of `asm_test`, and the NTFS fixtures, whose
  sample of machine code comes from the new `tamxos.efi`.

## Consequences

- One round renames 1046 files and moves 543; every test of the suite
  runs again on a fresh disk of `tamxos-next`.
- The course videos are rendered again with the new names; their
  content stays.
