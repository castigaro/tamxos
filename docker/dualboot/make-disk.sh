#!/bin/sh
# Builds or changes /data/sata.img, a 4 GiB disk laid out like Debian's on a PC.
#   mbr: MBR with GRUB for the BIOS, p1 ext4 root up to p2, the extended partition with the swap p5.
#   gpt: GPT with p1 a FAT32 ESP holding GRUB for UEFI, p2 ext4 root, p3 swap.
# Files added after the tree have inodes and blocks beyond the first 2 GiB of the root, so a shrink to 2 GiB must move them.
#   make-disk.sh build <default entry>       writes a new MBR disk whose GRUB starts the named entry
#   make-disk.sh build-gpt <default entry>   writes a new GPT disk whose UEFI GRUB starts the named entry
#   make-disk.sh default <entry>             rewrites grub.cfg in the root with another default entry
#   make-disk.sh sums                        prints checksums of what TamXOs must never change
#   make-disk.sh fsck                        runs e2fsck -fn on the root at the size its table entry gives
#   make-disk.sh files save|check            keeps the checksum of every file in the root in /data/files.sha, or compares with it
#   make-disk.sh gpt                         checks both GPT copies and lists the table
#   make-disk.sh esp                         checks the ESP and lists EFI/TamXOs with the loader's checksum
#   make-disk.sh vars                        prints the firmware's boot variables from /data/ovmf-vars.fd
#   make-disk.sh stick-loader                prints the checksum of the loader on the ESP of /data/stick.img
#   make-disk.sh cat <path>                  prints a file of the root through debugfs
#   make-disk.sh size <path>                 prints the size of a file of the root
#   make-disk.sh stat <path>                 prints the inode, type, mode, owner, group and size of a path of the root
#   make-disk.sh replay <path>               replays the root's journal on a copy as Linux would, checks the copy and prints a file's checksum
#   make-disk.sh fat-build                   writes /data/nvme.img as a 256 MiB disk with one FAT32 partition holding HELLO.TXT
#   make-disk.sh fat-sum <name>              prints the checksum of a file on that FAT32 partition
#   make-disk.sh fat-fsck                    checks that FAT32 partition and lists its root
#   make-disk.sh ntfs-build [hibr]           writes /data/nvme.img as a 256 MiB disk with one NTFS partition made by ntfs-3g (needs FUSE)
#   make-disk.sh ntfs-sum <path>             prints the checksum of a file on that NTFS partition
#   make-disk.sh ntfs-tree <dir>             prints the checksum and path of every file below a directory of that NTFS partition
#   make-disk.sh ntfs-check                  checks that NTFS partition with ntfsfix -n
#   make-disk.sh ntfs-shrink-build           writes /data/nvme.img as a 256 MiB disk with one NTFS partition filled so that files lie past 120 MiB, for the shrink (needs FUSE)
#   make-disk.sh ntfs-shrunk-check           checks that NTFS partition at the size its MBR entry gives with ntfsfix -n and ntfsresize --info
#   make-disk.sh stick-guests <img> <dir>    adds the exFAT partition TAMXGUEST with <dir>'s guest set as vm/linux to a stick image (needs --privileged)
#   make-disk.sh exfat-build                 writes /data/nvme.img as a 256 MiB disk with one exFAT partition made by Linux (needs --privileged)
#   make-disk.sh exfat-check [<path>...]     checks that exFAT partition with fsck.exfat -n and prints the checksums of the paths through Linux
set -eu
OUT=/data/sata.img
FAT_OUT=/data/nvme.img
FAT_SECTORS=522240
WORK=/tmp/disk
LAYOUT_FILE=/data/disk-layout
SECTORS=8388608
# The inodes and blocks of the 16 groups a shrink to 2 GiB keeps.
KEEP_INODES=131072
KEEP_GROUPS=16
ESP_SERIAL=1A2B3C4D
ROOT_UUID=0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0

LAYOUT=mbr
[ -f "$LAYOUT_FILE" ] && LAYOUT=$(cat "$LAYOUT_FILE")
case "${1:-}" in build) LAYOUT=mbr ;; build-gpt) LAYOUT=gpt ;; esac
if [ "$LAYOUT" = gpt ]; then
    ESP_FIRST=2048
    ESP_SECTORS=524288
    ROOT_N=2
    ROOT_FIRST=526336
    ROOT_SECTORS=7337984
    SWAP_FIRST=7864320
    SWAP_SECTORS=522240
else
    ROOT_N=1
    ROOT_FIRST=2048
    ROOT_SECTORS=7862272
    EXT_FIRST=7864320
    EXT_SECTORS=524288
    SWAP_FIRST=7866368
    SWAP_SECTORS=522240
fi

grub_cfg() {
    cat <<EOF
serial --unit=0 --speed=115200
terminal_input serial console
terminal_output serial console
set timeout=2
set default="$1"
menuentry "Debian" {
    echo "grub: starting Debian"
    linux /boot/vmlinuz console=ttyS0
}
EOF
    if [ "$LAYOUT" = gpt ]; then
        cat <<EOF
menuentry "TamXOs" {
    echo "grub: starting TamXOs"
    insmod part_gpt
    insmod fat
    search --no-floppy --fs-uuid --set=root 1A2B-3C4D
    chainloader /EFI/TamXOs/TAMXOS.EFI
}
EOF
    else
        cat <<EOF
menuentry "TamXOs" {
    echo "grub: starting TamXOs"
    insmod part_msdos
    insmod chain
    set root=(hd0,msdos3)
    chainloader +1
}
EOF
    fi
}

# The sector count of the root as its table entry gives it now.
root_size() {
    if [ "$LAYOUT" = gpt ]; then
        sfdisk -d "$OUT" 2>/dev/null | sed -n "s|^$OUT$ROOT_N : .*size= *\([0-9]*\),.*|\1|p"
    else
        od -An -tu4 -j458 -N4 "$OUT" | tr -d ' '
    fi
}

root_out() {
    dd if="$OUT" of="$WORK/root.img" bs=512 skip=$ROOT_FIRST count="$(root_size)" status=none
}

root_in() {
    dd if="$WORK/root.img" of="$OUT" bs=512 seek=$ROOT_FIRST conv=notrunc,sparse status=none
}

esp_out() {
    dd if="$OUT" of="$WORK/esp.img" bs=512 skip=$ESP_FIRST count=$ESP_SECTORS status=none
}

# Prints seti or freei lines for the inodes from $2 to the end of the kept groups, one group at a time, since a range stops at its group.
# They must run in the session that adds the files, and the groups lose INODE_UNINIT first: libext2fs clears the bitmap of such a group when it first takes an inode there.
marks() {
    g=0
    while [ $g -lt $KEEP_GROUPS ]; do
        if [ "$1" = seti ] && [ $g -gt 0 ]; then
            echo "set_bg $g flags 4"
            echo "set_bg $g itable_unused 0"
            echo "set_bg $g checksum calc"
        fi
        lo=$((g * 8192 + 1))
        hi=$(((g + 1) * 8192))
        [ "$lo" -lt "$2" ] && lo=$2
        [ "$lo" -le "$hi" ] && echo "$1 <$lo> $((hi - lo + 1))"
        g=$((g + 1))
    done
}

# Adds files whose inodes and blocks lie behind the first 2 GiB: a filler takes the free blocks of the kept groups,
# seti the free inodes of the kept groups, then both are given back.
spread() {
    I=$WORK/root.img
    debugfs -w -R "write /dev/null filler" "$I" >/dev/null 2>&1
    free=$(dumpe2fs "$I" 2>/dev/null | awk -v k=$KEEP_GROUPS '/^Group [0-9]+:/ { g = $2 + 0 } / free blocks, / { if (g < k) s += $1 } END { print s }')
    debugfs -w -R "fallocate filler 0 $((free - 1))" "$I" >/dev/null 2>&1
    first=$(debugfs -R "ffi" "$I" 2>/dev/null | sed -n 's/.*inode found: //p')
    C=$WORK/cmds
    {
        marks "seti" "$first"
        echo "mkdir home/user/data"
        n=0
        for f in /usr/lib/x86_64-linux-gnu/*; do
            [ -f "$f" ] && [ ! -L "$f" ] || continue
            echo "write $f home/user/data/$(basename "$f")"
            n=$((n + 1))
            [ $n -ge 200 ] && break
        done
        echo "write $(ls /boot/vmlinuz-* | head -n 1) home/user/data/kernel-copy"
        echo "symlink home/user/data/link-to-kernel kernel-copy"
        echo "ln home/user/data/kernel-copy home/user/hardlink"
        echo "sif home/user/data/kernel-copy links_count 2"
        head -c 2000 /dev/zero | tr '\0' 'a' > "$WORK/xattr"
        echo "ea_set -f $WORK/xattr home/user/data/kernel-copy user.big"
        echo "mkdir home/user/many"
        n=0
        while [ $n -lt 400 ]; do
            echo "write /etc/hostname home/user/many/a-file-with-a-long-name-$n"
            n=$((n + 1))
        done
        echo "sif home/user uid 1000"
        echo "sif home/user gid 1000"
        echo "rm filler"
        marks "freei" "$first"
    } > "$C"
    debugfs -w -f "$C" "$I" >/dev/null 2>&1
    # The bitmap tricks leave counts behind and the large directory unindexed; e2fsck sets both right.
    e2fsck -fyD "$I" >/dev/null 2>&1 || true
}

# The root file system with this container's tree standing in for the installed system; the kernel modules are left out for their size.
make_root() {
    rm -rf "$WORK/root" "$WORK/root.img"
    mkdir -p "$WORK/root/boot/grub"
    for d in etc usr var; do cp -a "/$d" "$WORK/root/"; done
    for l in bin sbin lib lib64; do [ -L "/$l" ] && cp -a "/$l" "$WORK/root/"; done
    rm -rf "$WORK/root/usr/lib/modules"
    for d in home root tmp proc sys dev mnt; do mkdir -p "$WORK/root/$d"; done
    mkdir -p "$WORK/root/home/user"
    echo "the user's data" > "$WORK/root/home/user/notes.txt"
    cp /boot/vmlinuz-* "$WORK/root/boot/vmlinuz"
    cp -r "/usr/lib/grub/$1" "$WORK/root/boot/grub/"
    grub_cfg "$2" > "$WORK/root/boot/grub/grub.cfg"
    mke2fs -q -F -t ext4 -L debian -U $ROOT_UUID -d "$WORK/root" "$WORK/root.img" $((ROOT_SECTORS / 2))k
    spread
    truncate -s $((SWAP_SECTORS * 512)) "$WORK/swap.img"
    mkswap -q "$WORK/swap.img"
    rm -f "$OUT"
    truncate -s $((SECTORS * 512)) "$OUT"
}

mkdir -p "$WORK"
case "${1:-}" in
build)
    make_root i386-pc "$2"
    sfdisk -q "$OUT" <<EOF
label: dos
label-id: 0x1a2b3c4d
start=$ROOT_FIRST, size=$ROOT_SECTORS, type=83, bootable
start=$EXT_FIRST, size=$EXT_SECTORS, type=5
start=$SWAP_FIRST, size=$SWAP_SECTORS, type=82
EOF
    root_in
    dd if="$WORK/swap.img" of="$OUT" bs=512 seek=$SWAP_FIRST conv=notrunc,sparse status=none
    # GRUB as grub-install puts it: boot.img's code before the table in sector 0, core.img from sector 1.
    grub-mkimage -O i386-pc -o "$WORK/core.img" -p "(hd0,msdos1)/boot/grub" biosdisk part_msdos ext2 normal configfile chain linux serial terminal echo
    dd if=/usr/lib/grub/i386-pc/boot.img of="$OUT" bs=440 count=1 conv=notrunc status=none
    dd if="$WORK/core.img" of="$OUT" bs=512 seek=1 conv=notrunc status=none
    echo mbr > "$LAYOUT_FILE"
    rm -rf "$WORK/root" "$WORK/root.img" "$WORK/swap.img" "$WORK/core.img"
    echo "make-disk: built"
    ;;
build-gpt)
    make_root x86_64-efi "$2"
    sfdisk -q "$OUT" <<EOF
label: gpt
label-id: 5C0A1B2D-3E4F-4A5B-8C6D-7E8F9A0B1C2D
start=$ESP_FIRST, size=$ESP_SECTORS, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, name="EFI System Partition"
start=$ROOT_FIRST, size=$ROOT_SECTORS, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="debian"
start=$SWAP_FIRST, size=$SWAP_SECTORS, type=0657FD6D-A4AB-43C4-84E5-0933C84B4F4F, name="swap"
EOF
    root_in
    dd if="$WORK/swap.img" of="$OUT" bs=512 seek=$SWAP_FIRST conv=notrunc,sparse status=none
    # GRUB for UEFI finds its root by the ext4 UUID, since the order of the disks under OVMF varies; it sits in the fallback path and in Debian's own.
    printf 'search --no-floppy --fs-uuid --set=root %s\nset prefix=($root)/boot/grub\n' $ROOT_UUID > "$WORK/early.cfg"
    grub-mkimage -O x86_64-efi -o "$WORK/grubx64.efi" -c "$WORK/early.cfg" -p /boot/grub part_gpt ext2 fat normal configfile chain linux serial terminal echo search search_fs_uuid efi_gop all_video
    truncate -s $((ESP_SECTORS * 512)) "$WORK/esp.img"
    mkfs.vfat -F 32 -n ESP -i $ESP_SERIAL "$WORK/esp.img" >/dev/null
    mmd -i "$WORK/esp.img" ::/EFI ::/EFI/BOOT ::/EFI/debian
    mcopy -i "$WORK/esp.img" "$WORK/grubx64.efi" ::/EFI/BOOT/BOOTX64.EFI
    mcopy -i "$WORK/esp.img" "$WORK/grubx64.efi" ::/EFI/debian/grubx64.efi
    printf 'configfile (hd0,gpt2)/boot/grub/grub.cfg\n' > "$WORK/debian.cfg"
    mcopy -i "$WORK/esp.img" "$WORK/debian.cfg" ::/EFI/debian/grub.cfg
    head -c 1048576 /dev/urandom > "$WORK/vendor.bin"
    mcopy -i "$WORK/esp.img" "$WORK/vendor.bin" ::/vendor.bin
    dd if="$WORK/esp.img" of="$OUT" bs=512 seek=$ESP_FIRST conv=notrunc,sparse status=none
    echo gpt > "$LAYOUT_FILE"
    rm -rf "$WORK/root" "$WORK/root.img" "$WORK/swap.img" "$WORK/esp.img" "$WORK/grubx64.efi" "$WORK/early.cfg" "$WORK/debian.cfg" "$WORK/vendor.bin"
    echo "make-disk: built gpt"
    ;;
default)
    root_out
    grub_cfg "$2" > "$WORK/grub.cfg"
    debugfs -w -R "rm /boot/grub/grub.cfg" "$WORK/root.img" >/dev/null 2>&1
    debugfs -w -R "write $WORK/grub.cfg /boot/grub/grub.cfg" "$WORK/root.img" >/dev/null 2>&1
    root_in
    rm -f "$WORK/root.img" "$WORK/grub.cfg"
    echo "make-disk: default $2"
    ;;
sums)
    if [ "$LAYOUT" = gpt ]; then
        # Sector 0 with the protective MBR, every file on the ESP but those below EFI/TamXOs, and the swap.
        dd if="$OUT" bs=512 count=1 status=none | sha256sum | sed 's/ .*/ sector0/'
        esp_out
        rm -rf "$WORK/espdir"
        mkdir -p "$WORK/espdir"
        mcopy -s -n -i "$WORK/esp.img" ::/ "$WORK/espdir/"
        (cd "$WORK/espdir" && find . -type f | grep -iv '^\./efi/tamxos/' | LC_ALL=C sort | xargs -d '\n' sha256sum) | sha256sum | sed 's/ .*/ esp-files/'
        dd if="$OUT" bs=512 skip=$SWAP_FIRST count=$SWAP_SECTORS status=none | sha256sum | sed 's/ .*/ swap/'
        rm -rf "$WORK/espdir" "$WORK/esp.img"
    else
        # Sector 0 without the entries 1 and 3, which shrink and install-part change, GRUB's sectors before p1, the extended partition with the swap.
        { dd if="$OUT" bs=1 count=446 status=none; dd if="$OUT" bs=1 skip=462 count=16 status=none; dd if="$OUT" bs=1 skip=494 count=18 status=none; } | sha256sum | sed 's/ .*/ sector0/'
        dd if="$OUT" bs=512 skip=1 count=$((ROOT_FIRST - 1)) status=none | sha256sum | sed 's/ .*/ grub/'
        dd if="$OUT" bs=512 skip=$EXT_FIRST count=$EXT_SECTORS status=none | sha256sum | sed 's/ .*/ extended/'
        od -An -tx1 -j446 -N16 "$OUT" | tr -d ' \n' | sed 's/$/ entry1\n/'
    fi
    ;;
fsck)
    root_out
    e2fsck -fn "$WORK/root.img" && r=0 || r=$?
    echo "make-disk: e2fsck exit $r"
    rm -f "$WORK/root.img"
    ;;
files)
    root_out
    rm -rf "$WORK/tree"
    mkdir -p "$WORK/tree"
    debugfs -R "rdump / $WORK/tree" "$WORK/root.img" >/dev/null 2>&1
    (cd "$WORK/tree" && find . -type f | LC_ALL=C sort | xargs -d '\n' sha256sum; find . -type l | LC_ALL=C sort | while read -r l; do echo "$(readlink "$l") $l"; done) > "$WORK/files.sha"
    if [ "$2" = save ]; then
        cp "$WORK/files.sha" /data/files.sha
        echo "make-disk: $(wc -l < /data/files.sha) files saved"
    elif cmp -s "$WORK/files.sha" /data/files.sha; then
        echo "make-disk: $(wc -l < /data/files.sha) files unchanged"
    else
        diff /data/files.sha "$WORK/files.sha" | head -20
        echo "make-disk: files differ"
    fi
    rm -rf "$WORK/tree" "$WORK/root.img" "$WORK/files.sha"
    ;;
gpt)
    sgdisk -v "$OUT" | grep -E "No problems found|[Pp]roblem|[Ee]rror|[Ww]arning" || true
    sgdisk -p "$OUT" | sed -n '/^Number/,$p'
    ;;
esp)
    esp_out
    fsck.fat -n "$WORK/esp.img" >/dev/null 2>&1 && echo "make-disk: esp clean" || echo "make-disk: esp has errors"
    mdir -i "$WORK/esp.img" -/ -b ::/EFI/TamXOs 2>&1 || true
    mcopy -n -i "$WORK/esp.img" ::/EFI/TamXOs/TAMXOS.EFI "$WORK/loader.efi" 2>/dev/null && sha256sum "$WORK/loader.efi" | sed 's/ .*/ loader/'
    rm -f "$WORK/esp.img" "$WORK/loader.efi"
    ;;
vars)
    virt-fw-vars -i /data/ovmf-vars.fd --print 2>/dev/null | grep "^Boot" || true
    ;;
cat)
    # One file of the root as debugfs reads it, for comparison with what TamXOs shows.
    root_out
    debugfs -R "cat $2" "$WORK/root.img" 2>/dev/null
    rm -f "$WORK/root.img"
    ;;
size)
    # The size of one file of the root.
    root_out
    debugfs -R "stat $2" "$WORK/root.img" 2>/dev/null | sed -n 's/.*Size: *\([0-9]*\).*/\1/p' | head -n 1
    rm -f "$WORK/root.img"
    ;;
stat)
    # The lines of debugfs's stat with the inode, type and mode, and the owner, group and size.
    root_out
    debugfs -R "stat $2" "$WORK/root.img" 2>/dev/null | grep -E '^(Inode|User):' || true
    rm -f "$WORK/root.img"
    ;;
replay)
    # A copy of the root gets its journal replayed by e2fsck alone, as Linux replays it at a mount, and must then be clean.
    root_out
    e2fsck -y -E journal_only "$WORK/root.img" > "$WORK/replay.log" 2>&1 || true
    grep -i -E "recover|journal" "$WORK/replay.log" | head -n 3 || true
    e2fsck -fn "$WORK/root.img" > "$WORK/check.log" 2>&1 && echo "make-disk: replayed clean" || { echo "make-disk: replayed with errors"; head -n 20 "$WORK/check.log"; }
    debugfs -R "cat $2" "$WORK/root.img" 2>/dev/null | sha256sum
    rm -f "$WORK/root.img"
    ;;
stick-loader)
    # The loader on the stick's ESP, which install-part copies.
    line=$(sfdisk -d /data/stick.img 2>/dev/null | grep -i "type=C12A7328")
    first=$(echo "$line" | sed -n 's/.*start= *\([0-9]*\),.*/\1/p')
    size=$(echo "$line" | sed -n 's/.*size= *\([0-9]*\),.*/\1/p')
    dd if=/data/stick.img of="$WORK/stick-esp.img" bs=512 skip="$first" count="$size" status=none
    mcopy -n -i "$WORK/stick-esp.img" ::/EFI/BOOT/BOOTX64.EFI "$WORK/loader.efi" && sha256sum "$WORK/loader.efi" | sed "s/ .*/ loader/"
    rm -f "$WORK/stick-esp.img" "$WORK/loader.efi"
    ;;
fat-build)
    # A FAT32 partition from sector 2048 to the end, as a USB stick from Windows has it, with 512-byte clusters.
    rm -f "$FAT_OUT"
    truncate -s 256M "$FAT_OUT"
    echo "2048,,c" | sfdisk -q "$FAT_OUT"
    mkfs.vfat -F 32 -s 1 -n STICK --offset 2048 "$FAT_OUT" $((FAT_SECTORS / 2)) >/dev/null
    printf 'hello from the stick\n' > "$WORK.hello"
    mcopy -i "$FAT_OUT@@1M" "$WORK.hello" ::/HELLO.TXT
    rm -f "$WORK.hello"
    echo "make-disk: fat built"
    ;;
fat-sum)
    mcopy -n -i "$FAT_OUT@@1M" "::/$2" - 2>/dev/null | sha256sum | sed "s/ .*/ $2/"
    ;;
fat-fsck)
    dd if="$FAT_OUT" of="$WORK.fat" bs=512 skip=2048 count=$FAT_SECTORS status=none
    fsck.fat -n "$WORK.fat" >/dev/null 2>&1 && echo "make-disk: fat clean" || echo "make-disk: fat has errors"
    mdir -i "$WORK.fat" -b ::/ 2>&1 || true
    rm -f "$WORK.fat"
    ;;
ntfs-build)
    # An NTFS partition from sector 2048 to the end, as a Windows disk or stick has it, written through ntfs-3g (needs FUSE); with hibr the hiberfil.sys says Windows hibernated.
    rm -f "$FAT_OUT"
    truncate -s 256M "$FAT_OUT"
    echo "2048,,7" | sfdisk -q "$FAT_OUT"
    truncate -s $((FAT_SECTORS * 512)) "$WORK.ntfs"
    mkntfs -q -F -f -L WINDOWS -c 4096 -s 512 -p 2048 -H 0 -S 0 "$WORK.ntfs" 2>/dev/null
    mkdir -p "$WORK.m"
    ntfs-3g "$WORK.ntfs" "$WORK.m"
    mkdir -p "$WORK.m/Users/testuser/Documents" "$WORK.m/Users/testuser/many"
    printf 'notes from windows\n' > "$WORK.m/Users/testuser/Documents/notes.txt"
    cp "$(ls /boot/vmlinuz-* | head -n 1)" "$WORK.m/Users/testuser/kernel.bin"
    printf 'umlauts\n' > "$WORK.m/Users/testuser/Grüße.txt"
    n=0
    while [ $n -lt 500 ]; do
        printf 'entry %d\n' $n > "$WORK.m/Users/testuser/many/a-file-from-windows-$n.txt"
        n=$((n + 1))
    done
    # A compressed directory, and files that CompactOS packed with LZX and XPRESS; their checksums go to the output.
    mkdir -p "$WORK.m/Users/testuser/packed" "$WORK.m/Users/testuser/compact"
    setfattr -h -v 0x00000800 -n system.ntfs_attrib_be "$WORK.m/Users/testuser/packed"
    cat /usr/bin/* 2>/dev/null | head -c 6000000 > "$WORK.tools"
    cp "$WORK.tools" "$WORK.m/Users/testuser/packed/tools.bin"
    head -c 100000 /usr/bin/ls > "$WORK.ls"
    seq 1 20000 > "$WORK.words"
    /make-ntfs-fixture.sh wof "$WORK.ls" "$WORK.m/Users/testuser/compact/ls.bin" 1 LZX 32768
    /make-ntfs-fixture.sh wof "$WORK.words" "$WORK.m/Users/testuser/compact/words.txt" 0 XPRESS 4096
    for f in tools ls words; do echo "make-disk: sum $f $(sha256sum < "$WORK.$f" | cut -d ' ' -f 1)"; done
    rm -f "$WORK.tools" "$WORK.ls" "$WORK.words"
    if [ "${2:-}" = hibr ]; then { printf 'HIBR'; head -c 4092 /dev/zero; } > "$WORK.m/hiberfil.sys"; fi
    umount "$WORK.m"
    dd if="$WORK.ntfs" of="$FAT_OUT" bs=512 seek=2048 conv=notrunc status=none
    rm -f "$WORK.ntfs"
    echo "make-disk: ntfs built"
    ;;
ntfs-sum)
    # The checksum of one file of that NTFS partition, as ntfscat reads it.
    dd if="$FAT_OUT" of="$WORK.ntfs" bs=512 skip=2048 count=$FAT_SECTORS status=none
    ntfscat "$WORK.ntfs" "$2" 2>/dev/null | sha256sum
    rm -f "$WORK.ntfs"
    ;;
ntfs-tree)
    # The checksum and path of every file below a directory of that NTFS partition, as ntfs-3g reads them, sorted by path.
    dd if="$FAT_OUT" of="$WORK.ntfs" bs=512 skip=2048 count=$FAT_SECTORS status=none
    mkdir -p "$WORK.m"
    ntfs-3g -o ro "$WORK.ntfs" "$WORK.m"
    (cd "$WORK.m$2" && find . -type f | LC_ALL=C sort | while read -r f; do echo "$(sha256sum < "$f" | cut -d ' ' -f 1) $f"; done)
    umount "$WORK.m"
    rm -f "$WORK.ntfs"
    ;;
ntfs-check)
    # ntfsfix without changes: it reports a volume that Windows must check first.
    dd if="$FAT_OUT" of="$WORK.ntfs" bs=512 skip=2048 count=$FAT_SECTORS status=none
    ntfsfix -n "$WORK.ntfs" 2>&1 | tail -n 3
    rm -f "$WORK.ntfs"
    ;;
ntfs-shrink-build)
    # An NTFS partition from sector 2048 to the end, filled like a used Windows disk: 60 files of 3 MiB and 2 MiB by turns, every 2 MiB file removed again, so that files lie past 120 MiB with holes below them; then a compressed folder, a CompactOS file and a sparse file high up.
    rm -f "$FAT_OUT"
    truncate -s 256M "$FAT_OUT"
    echo "2048,,7" | sfdisk -q "$FAT_OUT"
    truncate -s $((FAT_SECTORS * 512)) "$WORK.ntfs"
    mkntfs -q -F -f -L WINDOWS -c 4096 -s 512 -p 2048 -H 0 -S 0 "$WORK.ntfs" 2>/dev/null
    mkdir -p "$WORK.m"
    ntfs-3g "$WORK.ntfs" "$WORK.m"
    mkdir -p "$WORK.m/Users/testuser/Documents" "$WORK.m/Users/testuser/Pictures"
    printf 'notes from windows\n' > "$WORK.m/Users/testuser/Documents/notes.txt"
    n=0
    while [ $n -lt 60 ]; do
        if [ $((n % 2)) -eq 0 ]; then size=3145728; else size=2097152; fi
        head -c $size /dev/urandom > "$WORK.m/Users/testuser/Pictures/img-$n.bin"
        n=$((n + 1))
    done
    n=1
    while [ $n -lt 60 ]; do
        rm "$WORK.m/Users/testuser/Pictures/img-$n.bin"
        n=$((n + 2))
    done
    mkdir -p "$WORK.m/Users/testuser/packed" "$WORK.m/Users/testuser/compact"
    setfattr -h -v 0x00000800 -n system.ntfs_attrib_be "$WORK.m/Users/testuser/packed"
    cat /usr/bin/* 2>/dev/null | head -c 6000000 > "$WORK.tools"
    cp "$WORK.tools" "$WORK.m/Users/testuser/packed/tools.bin"
    head -c 100000 /usr/bin/ls > "$WORK.ls"
    /make-ntfs-fixture.sh wof "$WORK.ls" "$WORK.m/Users/testuser/compact/ls.bin" 1 LZX 32768
    dd if=/dev/zero of="$WORK.m/Users/testuser/sparse.bin" bs=1M count=0 seek=8 status=none
    printf 'sparse end\n' | dd of="$WORK.m/Users/testuser/sparse.bin" bs=1M seek=7 conv=notrunc status=none
    rm -f "$WORK.tools" "$WORK.ls"
    umount "$WORK.m"
    dd if="$WORK.ntfs" of="$FAT_OUT" bs=512 seek=2048 conv=notrunc status=none
    rm -f "$WORK.ntfs"
    echo "make-disk: ntfs shrink disk built"
    ;;
ntfs-shrunk-check)
    # The partition at the size its MBR entry gives now: ntfsfix -n and ntfsresize --info must both take it.
    size=$(sfdisk -d "$FAT_OUT" | sed -n 's/.*nvme\.img1 .*size= *\([0-9]*\),.*/\1/p')
    dd if="$FAT_OUT" of="$WORK.ntfs" bs=512 skip=2048 count="$size" status=none
    if ntfsfix -n "$WORK.ntfs" >/dev/null 2>&1; then echo "make-disk: ntfs shrunk clean, $size sectors"; else echo "make-disk: ntfs shrunk has errors, $size sectors"; ntfsfix -n "$WORK.ntfs" 2>&1 | tail -n 5; fi
    ntfsresize --info --force "$WORK.ntfs" 2>&1 | grep -i -E 'volume size|device size|cluster size|error|corrupt' || true
    rm -f "$WORK.ntfs"
    ;;
stick-guests)
    # The partition TAMXGUEST in a stick image's free room with the guest set of <dir> under vm/linux, as write-stick.ps1 -GuestsFrom makes it on Windows (M76b; needs --privileged for the loop device).
    img="$2"
    set="$3"
    sgdisk -n 4:0:0 -t 4:0700 -c 4:TAMXGUEST "$img" >/dev/null
    first=$(sgdisk -i 4 "$img" | sed -n 's/^First sector: \([0-9]*\).*/\1/p')
    last=$(sgdisk -i 4 "$img" | sed -n 's/^Last sector: \([0-9]*\).*/\1/p')
    rm -f "$WORK.g"
    truncate -s $(( (last - first + 1) * 512 )) "$WORK.g"
    mkfs.exfat -q -L TAMXGUEST "$WORK.g" >/dev/null
    mkdir -p "$WORK.gm"
    mount -o loop -t exfat "$WORK.g" "$WORK.gm"
    mkdir -p "$WORK.gm/vm/linux"
    cp "$set/kernel" "$set/initrd" "$set/cmdline" "$set/about" "$WORK.gm/vm/linux/"
    umount "$WORK.gm"
    dd if="$WORK.g" of="$img" bs=1M oflag=seek_bytes seek=$((first * 512)) conv=notrunc,sparse status=none
    rm -f "$WORK.g"
    echo "make-disk: stick guests in sectors $first-$last"
    ;;
exfat-build)
    # An exFAT partition from sector 2048 to the end, as most USB sticks have it, written by Linux's exfat driver (needs a loop device).
    rm -f "$FAT_OUT"
    truncate -s 256M "$FAT_OUT"
    echo "2048,,7" | sfdisk -q "$FAT_OUT"
    truncate -s $((FAT_SECTORS * 512)) "$WORK.exfat"
    mkfs.exfat -q -L USBSTICK "$WORK.exfat" >/dev/null
    mkdir -p "$WORK.m"
    mount -o loop -t exfat "$WORK.exfat" "$WORK.m"
    mkdir -p "$WORK.m/Fotos/Urlaub-2026"
    printf 'notes on the stick\n' > "$WORK.m/notes.txt"
    cp "$(ls /boot/vmlinuz-* | head -n 1)" "$WORK.m/kernel.bin"
    printf 'umlauts\n' > "$WORK.m/Fotos/Grüße.txt"
    n=0
    while [ $n -lt 300 ]; do
        printf 'picture %d\n' $n > "$WORK.m/Fotos/Urlaub-2026/IMG_$n.jpg"
        n=$((n + 1))
    done
    umount "$WORK.m"
    dd if="$WORK.exfat" of="$FAT_OUT" bs=512 seek=2048 conv=notrunc status=none
    rm -f "$WORK.exfat"
    echo "make-disk: exfat built"
    ;;
exfat-check)
    # fsck.exfat without changes, then Linux mounts the partition and prints the checksum of each path given after the command.
    dd if="$FAT_OUT" of="$WORK.exfat" bs=512 skip=2048 count=$FAT_SECTORS status=none
    fsck.exfat -n "$WORK.exfat" 2>&1 | tail -n 2
    mkdir -p "$WORK.m"
    mount -o loop,ro -t exfat "$WORK.exfat" "$WORK.m"
    shift
    for p in "$@"; do
        if [ -f "$WORK.m/$p" ]; then echo "$(sha256sum < "$WORK.m/$p" | cut -d" " -f1) $p"; else echo "missing $p"; fi
    done
    ls "$WORK.m" | head -n 20
    umount "$WORK.m"
    rm -f "$WORK.exfat"
    ;;
*)
    echo "usage: make-disk.sh build|build-gpt|default <entry> | sums | fsck | files save|check | gpt | esp | vars | stick-loader | cat <path> | size <path> | stat <path> | replay <path> | fat-build | fat-sum <name> | fat-fsck | ntfs-build [hibr] | ntfs-sum <path> | ntfs-check | ntfs-shrink-build | ntfs-shrunk-check | exfat-build | exfat-check [<path>...] | stick-guests <img> <dir>"
    exit 2
    ;;
esac
