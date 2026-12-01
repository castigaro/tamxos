# ADR 0115 – The system under the GPL, what programs build on under MIT

Status: accepted (1.2.1)

## Context

TamXOs was MIT throughout: anyone could copy it and sell a changed
version with closed source. Before the first public release the user
decided that TamXOs follows Linux: anyone may use, change and sell it,
but whoever passes on a changed version passes on its source under the
same license. Linux lets programs have any license, since they only
call the kernel. On TamXOs, `lib/` is compiled into every program that
`use`s it, and the course's examples are meant to be copied into
programs; under the GPL they would make every program GPL as well.

## Decision

- **The system is GPL-3.0-or-later** (`LICENSE`, the text of the Free
  Software Foundation): kernel, boot code, both compilers, programs,
  tools, clients, scripts, docker files, docs and the course's text.
  Version 3 rather than Linux's version 2, for its clauses on patents
  and on devices that refuse changed versions.
- **What programs build on is MIT** (`LICENSE-MIT`): `lib/` and the
  examples and solutions of the course and of the series for the
  advanced. Programs under any license can use them, as programs on
  Linux use the C library.
- **No headers per file:** the two license files and the README say
  which part is which.
- **Copyright stays with "The TamXOs Authors"**, with no personal name
  (as decided for 1.0.0).
- **`tamxos-apps`** decides its own license separately.

## Consequences

- Code moving from an MIT part into the system becomes GPL; code of the
  system enters an MIT part only by the user's decision.
- The copies kept in step across the border (`kernel/tamxl/lexer.tmxl`
  and `lib/tamxl/lexer.tmxl`, `kernel/utf8.tmxl` and `lib/ui/utf8.tmxl`)
  carry both licenses; the authors may license their own code twice.
- Changing the license later needs the consent of every author; until
  there are other authors, that is the user alone.
