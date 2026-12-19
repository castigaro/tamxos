#!/bin/sh
# Boots TamXOs from the virtio disk in QEMU with KVM when available, through SeaBIOS or OVMF; serial output goes to stdout and /tmp/serial.log.
set -eu
ACCEL="-accel tcg"
CPU="-cpu qemu64"
if [ -w /dev/kvm ]; then
    ACCEL="-accel kvm"
    CPU="-cpu host"
fi
# tamxos-arm (M96c): the seed's ARM kernel from the image with its own disk, the network, the keys, the ramfb screen and USB input in QEMU's virt machine; a reset reboots inside QEMU.
if [ "${TAMXOS_ARCH:-x86_64}" = "aarch64" ]; then
    DISK="${TAMXOS_DISK:-/data/tamxos-arm-disk.img}"
    if [ ! -f "$DISK" ]; then
        mkdir -p "$(dirname "$DISK")"
        truncate -s "${TAMXOS_DISK_SIZE:-256M}" "$DISK"
    fi
    KERNEL=/bootstrap/tamxos-arm.img
    FWCFG=""
    if [ -r /run/secrets/tamxos_env ]; then
        FWCFG="-fw_cfg name=opt/tamxos/keys,file=/run/secrets/tamxos_env"
        echo "run-qemu: keys passed through fw_cfg"
    fi
    MEM="${TAMXOS_MEM:-2G}"
    SMP="${TAMXOS_SMP:-2}"
    echo "run-qemu: aarch64 virt, memory $MEM, $SMP cpus, kernel $(sha256sum "$KERNEL" | cut -c1-16)"
    : > /tmp/serial.log
    qemu-system-aarch64 -machine virt,virtualization=on -accel tcg -cpu cortex-a72 -m "$MEM" -smp "$SMP" -nodefaults \
        -kernel "$KERNEL" -drive file="$DISK",format=raw,if=none,id=disk0 -device virtio-blk-pci,drive=disk0 \
        -device ramfb -device qemu-xhci,id=xhci -device usb-kbd,bus=xhci.0 -device usb-tablet,bus=xhci.0 \
        -display none -monitor none -vnc :10 -qmp tcp:127.0.0.1:4444,server=on,wait=off \
        -chardev stdio,id=serial0,logfile=/tmp/serial.log -serial chardev:serial0 \
        -netdev user,id=net0,hostfwd=tcp::22-:22,hostfwd=tcp::80-:80,hostfwd=tcp::443-:443,hostfwd=tcp::7-:7,hostfwd=udp::7-:7,hostfwd=tcp::5900-:5900,hostfwd=tcp::7300-:7300 \
        -device virtio-net-pci,netdev=net0 $FWCFG &
    QEMU_PID=$!
    trap 'kill -TERM "$QEMU_PID" 2>/dev/null || true' TERM INT
    set +e
    wait "$QEMU_PID"
    STATUS=$?
    while kill -0 "$QEMU_PID" 2>/dev/null; do
        wait "$QEMU_PID"
        STATUS=$?
    done
    echo "run-qemu: qemu exited with status $STATUS"
    exit "$STATUS"
fi
DISK="${TAMXOS_DISK:-/data/tamxos-disk.img}"
BOOTSTRAP=/bootstrap/tamxos.img
BOOTSTRAP_EFI=/bootstrap/tamxos.efi
STAMP="$(dirname "$DISK")/bootstrap-image.sha256"
KEYS=/run/secrets/tamxos_env
MARKER_SECTOR=8191
FIRMWARE="${TAMXOS_FIRMWARE:-bios}"
# A file firmware next to the disk with bios or uefi picks the firmware for one start; it is removed right away.
FIRMWARE_FILE="$(dirname "$DISK")/firmware"
if [ -f "$FIRMWARE_FILE" ]; then
    ONE_FIRMWARE=$(tr -d "[:space:]" < "$FIRMWARE_FILE")
    rm -f "$FIRMWARE_FILE"
    case "$ONE_FIRMWARE" in
        bios|uefi) FIRMWARE="$ONE_FIRMWARE"; echo "run-qemu: one-shot firmware $ONE_FIRMWARE" ;;
        *) echo "run-qemu: unknown firmware $ONE_FIRMWARE ignored" ;;
    esac
fi
if [ ! -f "$DISK" ]; then
    mkdir -p "$(dirname "$DISK")"
    truncate -s "${TAMXOS_DISK_SIZE:-256M}" "$DISK"
fi
# A primary GPT that TamXOs wrote for a larger disk names its backup header's LBA at offset 32; the file grows to hold it.
if [ "$(dd if="$DISK" bs=1 skip=512 count=8 2>/dev/null)" = "EFI PART" ]; then
    ALTERNATE=$(od -An -t u8 -j 544 -N 8 "$DISK" | tr -d ' ')
    NEED=$(( (ALTERNATE + 1) * 512 ))
    if [ "$(stat -c %s "$DISK")" -lt "$NEED" ]; then
        truncate -s "$NEED" "$DISK"
        echo "run-qemu: disk grown to $NEED bytes for the GPT"
    fi
fi
# An image of the GPT layout has zeros in sectors 1-33; on a GPT disk it must not overwrite the partition table there or in sector 0, on a disk without one it is written whole.
gpt_layout_image() {
    [ "$(dd if="$1" bs=512 skip=1 count=33 2>/dev/null | tr -d '\000' | wc -c)" -eq 0 ]
}
disk_has_gpt() {
    [ "$(dd if="$DISK" bs=1 skip=512 count=8 2>/dev/null)" = "EFI PART" ]
}
write_bootstrap() {
    if disk_has_gpt; then
        if ! gpt_layout_image "$BOOTSTRAP"; then
            echo "run-qemu: the bootstrap image has the old layout and would destroy the GPT; boot area left as it is"
            return 1
        fi
        dd if="$BOOTSTRAP" of="$DISK" bs=1 count=440 conv=notrunc 2>/dev/null
        dd if="$BOOTSTRAP" of="$DISK" bs=1 skip=510 seek=510 count=2 conv=notrunc 2>/dev/null
        dd if="$BOOTSTRAP" of="$DISK" bs=512 skip=34 seek=34 conv=notrunc 2>/dev/null
    else
        dd if="$BOOTSTRAP" of="$DISK" bs=512 conv=notrunc 2>/dev/null
    fi
}
# A file boot-from next to the disk names a test disk (sata or nvme) that the next start boots from, with the other disks still attached; it is removed right away.
BOOT_FROM=""
BOOT_FROM_FILE="$(dirname "$DISK")/boot-from"
if [ -f "$BOOT_FROM_FILE" ]; then
    BOOT_FROM=$(tr -d "[:space:]" < "$BOOT_FROM_FILE")
    rm -f "$BOOT_FROM_FILE"
    case "$BOOT_FROM" in sata|nvme) ;; *) echo "run-qemu: unknown boot-from $BOOT_FROM ignored"; BOOT_FROM="" ;; esac
fi
# TAMXOS_STICK=1 or a file stick next to the disk (removed right away) boots from stick.img on an emulated USB stick, with a USB keyboard, no PS/2 controller and no password in the keys, like a PC booted from the live stick.
STICK="${TAMXOS_STICK:-0}"
STICK_FILE="$(dirname "$DISK")/stick"
STICK_IMG="$(dirname "$DISK")/stick.img"
if [ -f "$STICK_FILE" ]; then
    rm -f "$STICK_FILE"
    STICK=1
fi
if [ "$STICK" = "1" ] && [ ! -s "$STICK_IMG" ]; then
    echo "run-qemu: no stick.img, normal boot"
    STICK=0
fi
# TAMXOS_NIC names the network card model; a file nic next to the disk swaps it for the next start alone and is removed right away.
NIC="${TAMXOS_NIC:-virtio-net-pci}"
NIC_FILE="$(dirname "$DISK")/nic"
if [ -f "$NIC_FILE" ]; then
    NIC=$(tr -d "[:space:]" < "$NIC_FILE")
    rm -f "$NIC_FILE"
    echo "run-qemu: one-shot network card $NIC"
fi
case "$NIC" in virtio-net-pci|e1000|e1000e|igb) ;; *) echo "run-qemu: unknown network card $NIC, virtio-net-pci taken"; NIC=virtio-net-pci ;; esac
# TAMXOS_SCREEN as <W>x<H> gives the VGA card that mode as its preferred one and room for it; a file screen next to the disk does so for the next start alone and is removed right away.
SCREEN="${TAMXOS_SCREEN:-}"
SCREEN_FILE="$(dirname "$DISK")/screen"
if [ -f "$SCREEN_FILE" ]; then
    SCREEN=$(tr -d "[:space:]" < "$SCREEN_FILE")
    rm -f "$SCREEN_FILE"
    echo "run-qemu: one-shot screen $SCREEN"
fi
VGA_ARGS="-vga std"
case "$SCREEN" in
    "") ;;
    [0-9]*x[0-9]*)
        SCREEN_W="${SCREEN%x*}"
        SCREEN_H="${SCREEN#*x}"
        VGA_MB=$(( (SCREEN_W * SCREEN_H * 4 / 1048576 + 16) / 16 * 16 ))
        VGA_ARGS="-vga none -device VGA,xres=$SCREEN_W,yres=$SCREEN_H,vgamem_mb=$VGA_MB"
        ;;
    *) echo "run-qemu: unknown screen $SCREEN, the default taken" ;;
esac
# The bootstrap image goes into the boot area when it changed, on request, or when TamXOs never installed its own build.
NEW_HASH=$(sha256sum "$BOOTSTRAP" | cut -d' ' -f1)
OLD_HASH=$(cat "$STAMP" 2>/dev/null || true)
MARKER=$(dd if="$DISK" bs=512 skip=$MARKER_SECTOR count=1 2>/dev/null | head -c 11 || true)
USE_BOOTSTRAP=0
if [ -n "$BOOT_FROM" ]; then
    echo "run-qemu: one-shot boot from the $BOOT_FROM disk, the other disks stay attached"
elif [ "$STICK" = "1" ]; then
    echo "run-qemu: boot from the usb stick, the other disks stay attached"
elif [ "${TAMXOS_REINSTALL:-0}" = "1" ] || [ "$NEW_HASH" != "$OLD_HASH" ] || [ "$MARKER" != "TAMXOS-SELF" ]; then
    USE_BOOTSTRAP=1
    if write_bootstrap; then
        dd if=/dev/zero of="$DISK" bs=512 seek=$MARKER_SECTOR count=1 conv=notrunc 2>/dev/null
        echo "$NEW_HASH" > "$STAMP"
        echo "run-qemu: bootstrap image installed into the boot area"
    fi
else
    echo "run-qemu: boot area kept, installed by TamXOs"
fi
# Under UEFI the firmware's code is read-only and its variables live next to the disk; the bootstrap loader comes from a FAT drive that QEMU builds from a throwaway directory, until TamXOs installed its own.
FIRMWARE_ARGS=""
DISK_BOOTINDEX=0
if [ "$FIRMWARE" = "uefi" ]; then
    VARS="$(dirname "$DISK")/ovmf-vars.fd"
    [ -f "$VARS" ] || cp /usr/share/OVMF/OVMF_VARS_4M.fd "$VARS"
    FIRMWARE_ARGS="-drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive if=pflash,format=raw,unit=1,file=$VARS"
    if [ "$USE_BOOTSTRAP" = "1" ] && [ -s "$BOOTSTRAP_EFI" ]; then
        rm -rf /tmp/esp
        mkdir -p /tmp/esp/EFI/BOOT
        cp "$BOOTSTRAP_EFI" /tmp/esp/EFI/BOOT/BOOTX64.EFI
        FIRMWARE_ARGS="$FIRMWARE_ARGS -drive file=fat:rw:/tmp/esp,format=raw,if=none,id=boot0 -device ide-hd,drive=boot0,bootindex=0"
        DISK_BOOTINDEX=1
        echo "run-qemu: firmware uefi, bootstrap loader"
    else
        echo "run-qemu: firmware uefi, loader from the disk"
    fi
else
    echo "run-qemu: firmware bios"
fi
# The .env reaches the guest as the firmware configuration file opt/tamxos/keys.
FWCFG=""
if [ -r "$KEYS" ] && [ "$STICK" = "1" ]; then
    grep -E '^(TAMXOS_HOST_SEED|TAMXOS_AUTHORIZED_KEY)=' "$KEYS" > /tmp/stick-keys || true
    FWCFG="-fw_cfg name=opt/tamxos/keys,file=/tmp/stick-keys"
    echo "run-qemu: host seed and authorized key passed through fw_cfg, no password"
elif [ -r "$KEYS" ]; then
    FWCFG="-fw_cfg name=opt/tamxos/keys,file=$KEYS"
    echo "run-qemu: keys passed through fw_cfg"
else
    echo "run-qemu: no keys secret, TamXOs uses the host key on its disk"
fi
: > /tmp/serial.log
MACHINE="${TAMXOS_MACHINE:-q35}"
MEM="${TAMXOS_MEM:-512M}"
# TAMXOS_SMP is the number of cores QEMU gives the machine.
SMP="${TAMXOS_SMP:-1}"
# A file /data/machine with "<memory> <cores> [<cpu flag>]", such as "2G 1" or "4G 16 x2apic=off", sizes the machine for one start, for the tests of M47 and on.
if [ -f /data/machine ]; then
    read -r ONE_MEM ONE_SMP ONE_FLAG < /data/machine || true
    rm -f /data/machine
    case "$ONE_MEM" in [0-9]*[MG]) MEM="$ONE_MEM" ;; *) echo "run-qemu: unknown memory $ONE_MEM ignored" ;; esac
    case "$ONE_SMP" in [0-9]*) SMP="$ONE_SMP" ;; "") ;; *) echo "run-qemu: unknown core count $ONE_SMP ignored" ;; esac
    case "$ONE_FLAG" in "") ;; *[!a-z0-9=_-]*) echo "run-qemu: unknown cpu flag $ONE_FLAG ignored" ;; *) CPU="$CPU,$ONE_FLAG"; echo "run-qemu: one-shot cpu flag $ONE_FLAG" ;; esac
    echo "run-qemu: one-shot machine of $MEM with $SMP cpus"
fi
echo "run-qemu: machine $MACHINE, memory $MEM, $SMP cpus, network card $NIC"
# With TAMXOS_TEST_DISKS=1 a q35 machine also gets a SATA and an NVMe disk of 256M; a one-shot boot moves the virtio disk behind the chosen one in the boot order.
# The test disks always carry a late boot index, since OVMF connects only the disks named in the boot order and a firmware entry on them must resolve.
DISK_ARGS="-drive file=$DISK,format=raw,if=none,id=disk0 -device virtio-blk-pci,drive=disk0,bootindex=$DISK_BOOTINDEX"
[ -n "$BOOT_FROM" ] && DISK_ARGS="-drive file=$DISK,format=raw,if=none,id=disk0 -device virtio-blk-pci,drive=disk0,bootindex=1"
TEST_DISK_ARGS=""
if [ "${TAMXOS_TEST_DISKS:-0}" = "1" ] && [ "$MACHINE" = "q35" ]; then
    DATA="$(dirname "$DISK")"
    for d in sata nvme; do [ -f "$DATA/$d.img" ] || truncate -s 256M "$DATA/$d.img"; done
    SATA_INDEX=",bootindex=5"; NVME_INDEX=",bootindex=6"
    [ "$BOOT_FROM" = "sata" ] && SATA_INDEX=",bootindex=0"
    [ "$BOOT_FROM" = "nvme" ] && NVME_INDEX=",bootindex=0"
    SATA_ARGS="-drive file=$DATA/sata.img,format=raw,if=none,id=sata0 -device ide-hd,drive=sata0,bus=ide.2$SATA_INDEX"
    NVME_ARGS="-drive file=$DATA/nvme.img,format=raw,if=none,id=nvme0 -device nvme,drive=nvme0,serial=tamxos-nvme$NVME_INDEX"
    TEST_DISK_ARGS="$SATA_ARGS $NVME_ARGS"
    echo "run-qemu: test disks sata and nvme attached"
fi
# TAMXOS_USB=1 adds an xHCI controller with a keyboard, a tablet and a hub with a mouse behind it and drops the PS/2 controller, like a PC without PS/2 ports; a file usb next to the disk does so for the next start alone and is removed right away.
USB="${TAMXOS_USB:-0}"
USB_FILE="$(dirname "$DISK")/usb"
if [ -f "$USB_FILE" ]; then
    rm -f "$USB_FILE"
    USB=1
    echo "run-qemu: one-shot usb devices"
fi
USB_ARGS=""
MACHINE_OPTS=""
# A file iommu next to the disk adds QEMU's Intel IOMMU with interrupt remapping, which needs the split interrupt controller, for the next start alone on q35; it is removed right away.
IOMMU_ARGS=""
IOMMU_FILE="$(dirname "$DISK")/iommu"
if [ -f "$IOMMU_FILE" ]; then
    rm -f "$IOMMU_FILE"
    if [ "$MACHINE" = "q35" ]; then
        MACHINE_OPTS=",kernel-irqchip=split"
        IOMMU_ARGS="-device intel-iommu,intremap=on"
        echo "run-qemu: one-shot intel iommu with interrupt remapping"
    fi
fi
# A file passnic next to the disk adds an e1000e on a user network of its own for the next start alone, the card a guest takes over in pass-test; it is removed right away.
PASSNIC_ARGS=""
PASSNIC_FILE="$(dirname "$DISK")/passnic"
if [ -f "$PASSNIC_FILE" ]; then
    rm -f "$PASSNIC_FILE"
    PASSNIC_ARGS="-netdev user,id=net1 -device e1000e,netdev=net1"
    echo "run-qemu: one-shot second network card e1000e"
fi
# A file hda next to the disk adds an HD Audio controller with QEMU's output codec for the next start alone (M70), for snd-test; it is removed right away.
HDA_ARGS=""
HDA_FILE="$(dirname "$DISK")/hda"
if [ -f "$HDA_FILE" ]; then
    rm -f "$HDA_FILE"
    HDA_ARGS="-audiodev none,id=snd0 -device intel-hda,id=hda0 -device hda-output,bus=hda0.0,audiodev=snd0"
    echo "run-qemu: one-shot hd audio controller"
fi
# A file usbaudio next to the disk adds QEMU's USB sound card (the audio class, 48 kHz stereo) on an xHCI controller of its own for the next start alone (M95), for snd-test; it is removed right away.
USBAUDIO_ARGS=""
USBAUDIO_FILE="$(dirname "$DISK")/usbaudio"
if [ -f "$USBAUDIO_FILE" ]; then
    rm -f "$USBAUDIO_FILE"
    USBAUDIO_ARGS="-audiodev none,id=usnd0 -device qemu-xhci,id=xhcia -device usb-audio,bus=xhcia.0,audiodev=usnd0"
    echo "run-qemu: one-shot usb sound card"
fi
if [ "$USB" = "1" ]; then
    MACHINE_OPTS="$MACHINE_OPTS,i8042=off"
    USB_ARGS="-device qemu-xhci,id=xhci -device usb-kbd,id=ukbd,bus=xhci.0,port=1 -device usb-tablet,id=utab,bus=xhci.0,port=2 -device usb-hub,id=uhub,bus=xhci.0,port=3 -device usb-mouse,id=umouse,bus=xhci.0,port=3.1"
    echo "run-qemu: usb keyboard, tablet, and a hub with a mouse attached, no PS/2 controller"
fi
if [ "$STICK" = "1" ]; then
    MACHINE_OPTS="$MACHINE_OPTS,i8042=off"
    USB_ARGS="-device qemu-xhci,id=xhci -drive file=$STICK_IMG,format=raw,if=none,id=stick0 -device usb-storage,drive=stick0,bus=xhci.0,port=1,bootindex=0 -device usb-kbd,id=ukbd,bus=xhci.0,port=2"
    DISK_ARGS="-drive file=$DISK,format=raw,if=none,id=disk0 -device virtio-blk-pci,drive=disk0,bootindex=1"
    echo "run-qemu: usb stick and keyboard attached, no PS/2 controller"
fi
# The machine's own screen is the VNC display :10 (port 5910), and the tests drive its keyboard and mouse through QMP on 4444; a reset or a power off ends QEMU and Docker restarts the container.
# The virtio devices sit on the root bus, where q35 keeps them as integrated endpoints with the legacy interface.
qemu-system-x86_64     -machine "$MACHINE$MACHINE_OPTS" $ACCEL $CPU $IOMMU_ARGS -m "$MEM" -smp "$SMP" $FIRMWARE_ARGS $DISK_ARGS $TEST_DISK_ARGS $USB_ARGS     $VGA_ARGS -display none -monitor none -no-reboot     -vnc :10 -qmp tcp:127.0.0.1:4444,server=on,wait=off     -chardev stdio,id=serial0,logfile=/tmp/serial.log     -serial chardev:serial0     -netdev user,id=net0,hostfwd=tcp::22-:22,hostfwd=tcp::80-:80,hostfwd=tcp::443-:443,hostfwd=tcp::7-:7,hostfwd=udp::7-:7,hostfwd=tcp::5900-:5900,hostfwd=tcp::7300-:7300     -device $NIC,netdev=net0 $PASSNIC_ARGS $HDA_ARGS $USBAUDIO_ARGS     $FWCFG &
QEMU_PID=$!
# The shell stays PID 1 so that it can log how QEMU ended; docker stop reaches QEMU through this trap.
trap 'kill -TERM "$QEMU_PID" 2>/dev/null || true' TERM INT
set +e
wait "$QEMU_PID"
STATUS=$?
while kill -0 "$QEMU_PID" 2>/dev/null; do
    wait "$QEMU_PID"
    STATUS=$?
done
echo "run-qemu: qemu exited with status $STATUS"
exit "$STATUS"
