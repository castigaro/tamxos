#!/bin/sh
# Builds the ext4 fixture of kernel/tests/ext4_test.tmxl: 32 MiB in 8 groups of 1024 blocks, flex groups of 2, 64 inodes per group,
# with files, directories, an htree directory, hard and symbolic links, attributes, devices, holes, preallocated and fragmented files,
# inodes and blocks in the groups that a shrink to 16 MiB removes, and the journal in the middle.
#   make-fixture.sh <dir>   writes <dir>/ext4.img and its nonzero sectors as <dir>/ext4.idx (start count per line) and <dir>/ext4.dat
set -eu
OUT=$1
W=/tmp/fx
rm -rf "$W"
mkdir -p "$W" "$OUT"
IMG=$W/ext4.img
truncate -s 32M "$IMG"
mke2fs -q -F -t ext4 -b 4096 -g 1024 -G 2 -N 512 -I 256 -L fixture \
    -U 0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0 -E lazy_itable_init=0,hash_seed=11223344-5566-7788-99aa-bbccddeeff00 "$IMG"

: > "$W/empty"
block_file() {
    # A file of $2 blocks whose every block starts with a line naming the file and the block.
    rm -f "$1"
    i=0
    while [ $i -lt "$2" ]; do
        printf '%s block %d\n' "$(basename "$1")" $i | dd of="$1" bs=4096 seek=$i conv=notrunc status=none
        i=$((i + 1))
    done
}
block_file "$W/one" 1
block_file "$W/large" 300
block_file "$W/frag" 40
dd if=/dev/zero of="$W/sparse" bs=4096 count=0 seek=20 status=none
printf 'sparse start\n' | dd of="$W/sparse" bs=4096 seek=0 conv=notrunc status=none
printf 'sparse middle\n' | dd of="$W/sparse" bs=4096 seek=9 conv=notrunc status=none
printf 'sparse end\n' | dd of="$W/sparse" bs=4096 seek=19 conv=notrunc status=none
head -c 1500 /dev/zero | tr '\0' 'x' > "$W/xbig"

C=$W/cmds
{
    # The filler comes first for a low inode number, whose blocks the allocator takes from group 0 on.
    echo "write $W/empty filler"
    # Dummies take the next inodes, so the tree's inodes reach into the groups a shrink removes.
    echo "mkdir dummies"
    i=0
    while [ $i -lt 230 ]; do
        echo "write $W/empty dummies/d$i"
        i=$((i + 1))
    done
    echo "mkdir t"
    echo "mkdir t/a"
    i=0
    while [ $i -lt 30 ]; do
        echo "write $W/one t/a/f$i"
        i=$((i + 1))
    done
    echo "mkdir t/a/sub"
    echo "mkdir t/a/sub/deep"
    echo "write $W/one t/a/sub/deep/leaf"
    echo "symlink t/a/short f0"
    echo "symlink t/a/long ../../a/sub/deep/leaf/../../deep/leaf/../../../a/sub/deep/leaf/x"
    echo "mknod t/a/null c 1 3"
    echo "mknod t/a/pipe p"
    echo "ea_set -f $W/xbig t/a/f2 user.big"
    echo "ea_set t/a/f3 user.small v"
    # The filler takes every free block of the four groups a shrink to 16 MiB keeps, so what follows gets blocks behind them.
    echo "fallocate filler 0 3799"
    echo "write $W/empty t/a/prealloc"
    echo "fallocate t/a/prealloc 0 49"
    echo "write $W/sparse t/a/sparse"
    echo "write $W/large t/large"
    # Freed dummies give a file and a directory low inode numbers with blocks behind the new end.
    echo "rm dummies/d5"
    echo "write $W/frag keep-high"
    echo "rm dummies/d6"
    echo "mkdir kdir"
    echo "write $W/one kdir/inside"
    echo "ea_set -f $W/xbig kdir/inside user.big"
    echo "mkdir t/big"
    i=0
    while [ $i -lt 120 ]; do
        echo "write $W/one t/big/a-rather-long-file-name-for-the-htree-$i"
        i=$((i + 1))
    done
    echo "mkdir t/frag"
    i=0
    while [ $i -lt 30 ]; do
        echo "write $W/one t/frag/k$i"
        i=$((i + 1))
    done
    i=1
    while [ $i -lt 30 ]; do
        echo "rm t/frag/k$i"
        i=$((i + 2))
    done
    echo "write $W/frag t/frag/fragmented"
    echo "mkdir t/hard"
    echo "ln t/a/f1 t/hard/link"
    echo "sif t/a/f1 links_count 2"
    i=0
    while [ $i -lt 230 ]; do
        echo "rm dummies/d$i"
        i=$((i + 1))
    done
    echo "rmdir dummies"
    echo "rm filler"
} > "$C"
debugfs -w -f "$C" "$IMG" > "$W/debugfs.log" 2>&1
# Indexes the large directory as an htree and leaves the file system clean.
e2fsck -fyD "$IMG" > "$W/e2fsck-d.log" 2>&1 || true
e2fsck -fn "$IMG"
cp "$IMG" "$OUT/ext4.img"
cmp -l "$IMG" /dev/zero 2>/dev/null | awk '
    { s = int(($1 - 1) / 512); if (s != last) { if (n > 0 && s == start + n) n++; else { if (n > 0) print start, n; start = s; n = 1 } last = s } }
    END { if (n > 0) print start, n }' last=-1 > "$OUT/ext4.idx"
: > "$OUT/ext4.dat"
while read -r s n; do
    dd if="$IMG" bs=512 skip="$s" count="$n" status=none >> "$OUT/ext4.dat"
done < "$OUT/ext4.idx"
dumpe2fs -h "$IMG" 2>/dev/null | grep -i -E "features|journal|orphan|reserved gdt|inode count|block count"
echo "make-fixture: $(wc -l < "$OUT/ext4.idx") runs, $(wc -c < "$OUT/ext4.dat") bytes"
