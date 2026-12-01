# ADR 0091 – Language models in the guest

Status: accepted (0.51.0)

## Context

M63 (ADR 0090) put the Lenovo's GTX 1650 into a Linux guest, where
NVIDIA's driver with its GSP firmware runs it. M64 of roadmap 5 asks
for first uses: a TamXOs program sends a prompt through the connector
to a model server in the guest and shows the answer as it comes, and
video decoded by the card reaches a TamXOs window. This round is the
first half, the language models; video is M64b. The connector of M61
answers one framed request with one framed answer within two seconds,
which fits `uname` and `date` but not a model that loads for twenty
seconds and then answers token by token for a minute.

## Decision

- **Ollama is the model server in the guest.** It runs on the home
  network already, the Lenovo served it under Debian with the same
  card, and its HTTP API streams answers as NDJSON lines. The first
  model is `qwen2.5:0.5b`, small enough for the card's 4 GiB and for a
  processor without a card.
- **Ollama and the model live on a disk image that the home server
  builds**, not in the guest's initramfs and not fetched by the guest:
  `make-guest.sh gpu` makes an ext4 image with the current Ollama
  release, the model pulled during the build and the libraries Ollama
  needs, and the session puts it at `/vm/gpu/disk`, where the guest
  finds it as `/dev/vda` and starts `ollama serve` from it. The driver
  libraries `libcuda` and the PTX compiler go into the initramfs, since
  they must match the kernel module's version. The guest needs no
  network for this.
- **The connector learns streams.** A stream is one vsock connection to
  the guest's daemon that stays open: one framed request, then frames
  as the daemon has them, a frame of length 0 as the end. The services
  54 to 57 (`guest_open`, `guest_read`, `guest_close`, `guest_find`)
  and `lib/guest.tmxl` give programs the stream and the guest by name;
  `vm stream <id> <request>` prints one in the shell. The daemon's
  `http` command relays a request to a port of the guest and sends the
  response's lines as frames, so the kernel knows nothing of HTTP or
  JSON, and `stream <n> <ms>` is the test without a model.
- **Guests grow to 16 GiB.** Guest RAM beyond 3 GiB continues at 4 GiB,
  leaving the window of handed-over devices, the shared memory and the
  virtio pages where they are; disks grow to 64 GiB, the size of a
  TamFS file.
- **Two programs**: `llm.tmxl` prints a streamed answer to its log and
  is the test, `chat/` shows a prompt field and the answer as it
  arrives in a window.

## Consequences

- On the Lenovo `llm.tmxl` logs the model's answer from the card
  through the connector, six frames in nine seconds with the model's
  load and 66 frames in 440 ms with the model warm; `vm stream` shows
  the same from the shell.
- A shell line carries no newline and loses its double quotes, so
  `vm stream` gives its request the quotes back and the daemon takes a
  body after the path as well; programs build their requests themselves
  and are not affected.
- A TamXOs program talks to a model on the Lenovo's card without
  TamXOs knowing CUDA, HTTP or JSON: the kernel moves frames, the
  daemon relays, the program parses.
- The development machine `tamxos-next` runs only the stream path with
  the daemon's test command, since its disk holds no model image; the
  model itself runs on the Lenovo.
- Limits of M64a: one model server port, the request up to 4092 bytes
  (a prompt fits, a long conversation history may not), frames up to
  64 KiB, eight streams at a time, no authentication beyond the guest's
  owner, the guest's console on the monitor still open (ACPI).
