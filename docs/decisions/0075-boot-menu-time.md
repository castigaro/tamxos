# ADR 0075 – The boot menu's time

Status: accepted (0.36.0)

## Context

The boot menu of ADR 0073 counted down a fixed 3 s, built into the
loader. On the mini PC that was too short to reach the keyboard, and
changing it meant a new build and install.

## Decision

- **5 s by default, kept in the loader.** The loader holds the seconds
  in a dword after the tag `TXBM`, like the screen mode after `TXSM`
  (ADR 0054); 0 or more than 60 count as 5.
- **`bootmenu <seconds>` changes it in place.** The command (admins, 1
  to 60) writes `/etc/bootmenu` and patches the field in the loader on
  the ESP, so the next boot counts the new time without an install;
  `install` patches every new loader from `/etc/bootmenu`. `bootmenu`
  alone reads the field back.

## Consequences

- A stick, a fresh install and the container start with 5 s until
  `bootmenu` is run there.
- The kernel looks for the tag letter by letter, so its own bytes never
  hold it and only the loader's field is found.
