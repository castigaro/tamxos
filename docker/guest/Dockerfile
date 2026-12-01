# Builds the Linux guest of M59: Debian's kernel and a busybox initramfs with a shell on the serial console, and the daemon tamxd of M61.
FROM debian:trixie-20261005-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends linux-image-amd64 busybox-static cpio gzip gcc libc6-dev \
    && rm -rf /var/lib/apt/lists/*
COPY tamxd.c /tamxd.c
RUN gcc -static -Os -s -Wall -o /tamxd /tamxd.c
COPY make-guest.sh /make-guest.sh
RUN chmod +x /make-guest.sh
