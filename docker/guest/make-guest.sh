#!/bin/sh
# Writes the linux guest set into the directory given (default /out): Debian's kernel, a busybox initramfs with the daemon tamxd, the command line and the about file; guest sets beyond it, such as the graphics card's, are built in the tamxos-apps repository.
set -e
out=${1:-/out}
mkdir -p "$out"
kernel=$(ls /boot/vmlinuz-* | head -1)
version=${kernel#/boot/vmlinuz-}
cp "$kernel" "$out/kernel"
work=$(mktemp -d)
mkdir -p "$work/bin" "$work/sbin" "$work/proc" "$work/sys" "$work/dev" "$work/etc" "$work/tmp" "$work/mnt" "$work/lib/modules" "$work/lib64" "$work/lib/x86_64-linux-gnu" "$work/etc/udhcpc"
cp /bin/busybox "$work/bin/busybox"
# The daemon of M61 that answers TamXOs over vsock.
cp /tamxd "$work/sbin/tamxd"
for name in sh mount umount setsid cttyhack echo uname cat ls ps sleep dmesg free date insmod mke2fs sync mkdir head grep cut sed lsmod udhcpc wget ar tar xz unxz ifconfig route ip ping nslookup hostname rm cp mv chmod test [ devmem; do
    ln -s busybox "$work/bin/$name"
done
# Debian's loader and C library, so that programs from Debian's packages run in the guest.
cp -L /lib64/ld-linux-x86-64.so.2 "$work/lib64/"
cp -L /lib/x86_64-linux-gnu/libc.so.6 "$work/lib/x86_64-linux-gnu/"
# The script udhcpc runs on a lease (Debian's busybox looks for it under /etc/udhcpc): the address and netmask, the default route and the name servers.
cat > "$work/etc/udhcpc/default.script" <<'DHCP'
#!/bin/sh
case "$1" in
    deconfig)
        ifconfig "$interface" 0.0.0.0 up
        ;;
    bound|renew)
        ifconfig "$interface" "$ip" netmask "${subnet:-255.255.255.0}" up
        while route del default dev "$interface" 2>/dev/null; do :; done
        for r in $router; do
            route add default gw "$r" dev "$interface"
            break
        done
        : > /etc/resolv.conf
        for d in $dns; do echo "nameserver $d" >> /etc/resolv.conf; done
        ;;
esac
exit 0
DHCP
chmod +x "$work/etc/udhcpc/default.script"
# The modules in the order they are loaded: the guest's disk, network card and vsock first, crc32c_generic ahead for the softdep of ext4 and jbd2, then the cards a guest takes over in M62 (e1000e, nvme, HD audio with the codec drivers that the controller cannot request in the initramfs, so they come before it).
wanted="crc32c_generic crc16 mbcache jbd2 ext4 virtio_blk failover net_failover virtio_net vsock vmw_vsock_virtio_transport_common vmw_vsock_virtio_transport e1000e nvme_core nvme snd_hda_codec_generic snd_hda_codec_realtek snd_hda_codec_hdmi snd_hda_intel bochs"
dep="/lib/modules/$version/modules.dep"
builtin="/lib/modules/$version/modules.builtin"
if [ ! -f "$dep" ]; then
    echo "make-guest: no $dep" >&2
    exit 1
fi
modules=""
# Prints the module name of a path in modules.dep, with underscores for dashes.
modname() {
    b=${1##*/}
    echo "${b%%.ko*}" | tr - _
}
# Prints a pattern that matches a module's file name with dashes or underscores.
modpat() {
    echo "$1" | sed 's/_/[-_]/g'
}
# Unpacks one module file under its name into the initramfs, once.
add_module() {
    case " $modules " in *" $1 "*) return 0 ;; esac
    file="/lib/modules/$version/$2"
    case "$file" in
        *.ko.xz) busybox unxz -c "$file" > "$work/lib/modules/$1.ko" ;;
        *.ko) cp "$file" "$work/lib/modules/$1.ko" ;;
        *) echo "make-guest: module $1 has a compression this script cannot unpack ($2)" >&2; exit 1 ;;
    esac
    modules="$modules $1"
}
# Adds a module after every module modules.dep names for it, in the order modprobe loads them (the list read backwards).
resolve() {
    pat=$(modpat "$1")
    line=$(grep -E "(^|/)$pat\.ko(\.[a-z]+)?:" "$dep" | head -1)
    if [ -z "$line" ]; then
        if [ -f "$builtin" ] && grep -qE "(^|/)$pat\.ko\$" "$builtin"; then
            echo "make-guest: module $1 is built into the kernel"
            return 0
        fi
        echo "make-guest: module $1 missing in Debian's kernel $version" >&2
        exit 1
    fi
    rev=""
    for d in ${line#*:}; do rev="$d $rev"; done
    for d in $rev; do add_module "$(modname "$d")" "$d"; done
    add_module "$1" "${line%%:*}"
}
for m in $wanted; do
    resolve "$m"
done
modules=${modules# }
cat > "$work/init" <<'INIT'
#!/bin/sh
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t devtmpfs devtmpfs /dev
# busybox insmod reads no parameters from the command line, so this hands a module its <name>.<param>=<value> words.
params() {
    n=$1
    for w in $(cat /proc/cmdline); do
        case "$w" in "$n".*) echo "${w#"$n".}" ;; esac
    done
}
for m in MODULES; do
    insmod "/lib/modules/$m.ko" $(params "$m") || echo "init: insmod $m failed"
done
INIT
cat >> "$work/init" <<'INIT'
ifconfig lo 127.0.0.1 up
ifconfig eth0 up 2>/dev/null
/sbin/tamxd &
echo "TamXOs guest ready"
exec setsid cttyhack sh
INIT
sed -i "s/MODULES/$modules/" "$work/init"
chmod +x "$work/init"
mknod -m 600 "$work/dev/console" c 5 1 || true
# The same tree gives the same initrd byte for byte (fixed times, sorted names), so the tests send it to TamXOs only when it changed.
(cd "$work" && find . -exec touch -h -d @0 {} + && find . | LC_ALL=C sort | cpio -o -H newc --quiet --reproducible | gzip -9 -n) > "$out/initrd"
printf 'console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 rdinit=/init nokaslr noapic panic=-1\n' > "$out/cmdline"
# The set's description for the program that takes guest sets over from the stick (M76b): titles, texts, the memory and its start words.
cat > "$out/about" <<'ABOUT'
title de Linux-Gast zum Ausprobieren
title en A Linux guest to try out
text de Debians Kernel mit einer busybox-Shell, Netz und dem Daemon tamxd; läuft ohne Grafikkarte.
text en Debian's kernel with a busybox shell, the network and the daemon tamxd; runs without a graphics card.
ram 512
start 512
ABOUT
rm -rf "$work"
echo "make-guest: $(basename "$kernel") $(stat -c %s "$out/kernel") bytes, initrd $(stat -c %s "$out/initrd") bytes, modules $modules, tamxd $(stat -c %s /tamxd) bytes"
