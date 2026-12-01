# Test tooling for scripts/dualboot-test.ps1, mount-test.ps1, ntfs-test.ps1 and exfat-test.ps1: builds a disk like a Debian PC's that boots through the BIOS or UEFI, NTFS volumes through ntfs-3g, exFAT volumes through Linux's driver, and checks file systems, the GPT and the firmware's boot variables.
FROM debian:trixie-20261005-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends e2fsprogs fdisk gdisk dosfstools mtools grub-pc-bin grub-efi-amd64-bin python3-virt-firmware linux-image-amd64 ntfs-3g attr wimtools exfatprogs mount \
    && rm -rf /var/lib/apt/lists/*
COPY make-disk.sh /make-disk.sh
RUN chmod +x /make-disk.sh
COPY make-fixture.sh /make-fixture.sh
RUN chmod +x /make-fixture.sh
COPY make-ntfs-fixture.sh /make-ntfs-fixture.sh
RUN chmod +x /make-ntfs-fixture.sh
COPY make-exfat-fixture.sh /make-exfat-fixture.sh
RUN chmod +x /make-exfat-fixture.sh
