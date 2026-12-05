FROM debian:trixie-20261005-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends qemu-system-x86 qemu-system-arm ovmf \
    && rm -rf /var/lib/apt/lists/*
COPY bootstrap/ /bootstrap/
COPY docker/run-qemu.sh /run-qemu.sh
RUN chmod +x /run-qemu.sh
EXPOSE 22 80
HEALTHCHECK --interval=10s --timeout=3s --start-period=30s --retries=3 \
    CMD grep -q "booted" /tmp/serial.log
CMD ["/run-qemu.sh"]
