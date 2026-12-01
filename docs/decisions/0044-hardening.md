# ADR 0044 – Hardening the kernel against hostile network input

Status: accepted (M29)

## Context

TamXOs runs every service in the kernel, in ring 0: SSH, SFTP, scp, the
desktop over HTTP, WebSocket and TLS, DHCP and the TCP/IP stack. TamXL
has no run-time bounds checks outside the sandbox of `run`, so a parser
that trusts a length from the network can write anywhere, and the
identity map let any byte in memory run as code.

## Decision

- **No code from data.** With NX (`EFER.NXE`) every page of usable RAM
  and the kernel's own data and bss are marked not executable; only the
  kernel's code and constants and the run area may run. With `CR0.WP`
  the pages that hold only code and constants are read-only for the
  kernel too. The boundary is the address of a string: the seed and
  the compiler in TamXL lay out code, then every string and embedded
  file, then the initialized statics, then bss, so everything below a
  string is code or constant. Firmware and device memory keep their
  mapping, since the UEFI runtime services run there. The selftest
  `nx` calls a `ret` written into a data page and expects the page
  fault; a probe in the exception handler returns from that call.
- **A review of every parser.** Each length that a packet carries was
  traced to the copy or index it decides, in the IP stack, HTTP,
  WebSocket, TLS, the desktop protocol, SSH, scp and SFTP. No out-of-
  bounds access was found; the review found ways to hold a connection
  slot or to make the server work for free, which are closed (see the
  design page).
- **Fuzz tests in the host harness.** Each parser gets a deterministic
  fuzz test that mutates valid inputs (bit flips, cut and grown inputs,
  length fields at their limits) and checks invariants after each call:
  lengths within their buffers, no byte written behind the input, the
  stack still answering at the end. They run with the other host tests
  on the developer machine and on TamXOs.

## Consequences

- An overflow into a data page can no longer be turned into code, and
  the kernel's code cannot be patched by a stray write. The run area
  stays writable and executable, since programs are compiled into it.
- The fuzz tests catch crashes, hangs and broken invariants, but not a
  read past the input that lands in mapped memory; real bounds checks
  would need the language.
- Services in their own address spaces remain an option for later.
