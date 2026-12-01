# ADR 0114 – TamXOs ships only what an operating system needs

Status: accepted (1.2.0)

## Context

TamXOs carried a guest set for the graphics card with NVIDIA's driver,
the model server Ollama with five models and ffmpeg, built by
`make-guest.sh gpu`, and the programs that use it: the chat, `llm.tmxl`,
the video player and the video list. None of it is what an operating
system needs, and every change to them was a round of the system. The
user decided that TamXOs ships only its base functions; everything else
is installed afterwards, as Docker is on Windows. Games and apps already
live in the repository `tamxos-apps` (its ADR 0001), each with a page
that says what it needs and how to install it.

## Decision

- **TamXOs keeps** the hypervisor with every `vm` command, the vsock and
  the share with `lib/guest.tmxl`, the format of a set and its `about`,
  the importer Guests with the stick's guest partition
  (`write-stick.ps1 -GuestsFrom`), and the small Linux guest `linux` of
  `docker/guest/` with its daemon `tamxd`: it is the other half of the
  connector's protocol and the guest its tests boot.
- **`tamxos-apps` takes** the set GPU (its own `Dockerfile` and
  `make.sh`, with `tamxd.c` from a TamXOs checkout, one model,
  `qwen2.5:0.5b`) and the packages Chat (with `llm.tmxl`), Video and
  Videos; Video's `sound=lenovo` becomes `sound=pc` there.
- **TamXOs tests no app.** `guest-test` keeps the connector's parts
  without the player and `llm.tmxl`; `snd-test` plays `programs/tone.tmxl`
  through the mixer instead of a video.
- **Guests that exist keep running:** the hypervisor stays compatible
  with them; a change that breaks them comes as an issue in
  `tamxos-apps`.
- **TamXOs may know that `tamxos-apps` exists** (the README names it),
  but depends on none of its packages.

## Consequences

- `docker/guest/` builds only `linux`, in seconds and without NVIDIA's
  packages; the graphics card's set is built in `tamxos-apps`.
- A program that used to come with an upload of `programs/` is installed
  by its page now; machines keep the copies they have until replaced.
- The design pages of M63 to M71 keep their history; `docs/kernel/index.md`
  marks the files that moved.
- ADR 0107 stays: the importer and the stick's partition are part of
  the system.
