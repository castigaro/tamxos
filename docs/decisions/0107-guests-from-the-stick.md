# ADR 0107 – Guests from the stick

Status: accepted (0.70.0)

## Context

A guest set is built with Docker on another machine (`make-guest.sh`)
and copied over SSH into `/vm/<name>/` – 13 GB for the gpu set. The
user wants to hand someone a TamXOs stick that carries ready sets, so
that the PC installed from it gets its guests without Docker, SSH or
the guides. TamXOs reads guests only from its TamFS, an install from a
stick writes a blank TamFS that the first start formats, and the
installed system cannot write that TamFS from the stick (one TamFS at a
time). M76a made an install from the stick leave every partition but
TamXOs' own alone.

## Decision

- **An exFAT partition on the stick.** `write-stick.ps1 -GuestsFrom
  <folder>` makes a partition `TAMXGUEST` in the stick's free room
  after the image and copies the folder onto it: `vm\<name>\` with the
  set's files, and whatever else should come along. exFAT, since
  Windows writes it and TamXOs reads and writes it (M26d), and a gpu
  disk is larger than FAT32 allows.
- **Taken over after the first start, by a button.** A system installed
  from a stick keeps `/etc/guests-icon` (written with the setup block's
  files), and its desktop shows the icon Guests in the installer's
  place. `programs/guests/` mounts the stick's exFAT partition with a
  folder `vm` at `/mnt/guests`, lists its sets, copies the chosen ones
  with `cp -r` into `/vm/` and writes their start words with `vm
  default`, all through the shell in a hidden pane as the installer
  does.
- **A description per set.** `vm/<name>/about` holds a title and a text
  in German and English, the memory, whether it needs VT-d, the
  graphics cards it fits as id ranges, and its start words with `@gpu`
  and `@gpu-audio` for this PC's card and its sound function;
  `make-guest.sh` writes it for the `linux` and the `gpu` set.
- **The card is checked, not guessed.** A set whose `gpu` line names
  none of this PC's display controllers cannot be chosen; the program
  points to the guide that tells how to build a set for another card.
  The gpu set names Turing's ids, since it carries Turing's GSP firmware
  only.
- **`parts` names exFAT.** A partition whose boot sector says `EXFAT` is
  listed as `exfat`, so the program finds the candidates.

## Consequences

- The stick becomes a package: image, installer and guest sets; a 128
  GB stick holds the gpu set with room to spare.
- The copy of a 13 GB disk runs through the USB driver of M22/M23 and
  takes its time; the program shows that it moves.
- Left out: copying during the install, guests for AMD and Intel cards,
  and an automatic start of a taken-over guest.
