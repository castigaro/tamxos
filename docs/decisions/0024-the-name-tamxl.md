# ADR 0024 – The language is named TamXL

Status: accepted (after M16); ADR 0112 gave the names their present form

## Context

The language started as "mylang", a placeholder, with the file extension
`.ml`, which editors and GitHub take for OCaml, and a compiler called
`myc`. The user chose a name.

## Decision

- The language is TamXL, spoken "TamX Language", next to the system
  TamXOs.
- Source files end in `.tmxl`; `.jxl` was not taken because it belongs to
  JPEG XL, and `.jmx` belongs to Apache JMeter.
- The seed compiler and its binary are `tamxlc`; the compiler written in
  the language lives in `kernel/tamxl/`.
- Earlier ADRs, the roadmap and the documentation use the new names
  throughout; this record keeps the old ones.

## Consequences

- One rename commit moved every file with `git mv`, so the history of
  each file stays reachable.
- Disks that held uploaded sources still carry the old `.ml` files until
  someone removes them; builds read only the files the manifest names.
