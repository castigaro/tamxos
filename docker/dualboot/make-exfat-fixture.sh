#!/bin/sh
# Builds the exFAT fixture of kernel/tests/exfat_test.tmxl: 32 MiB with 4 KiB clusters made by mkfs.exfat and written by Linux's exfat driver,
# with nested directories, a file of 300 clusters, a name with umlauts, an empty file, a directory of 300 long names, and a file in pieces.
# It needs a loop device: run the container with --privileged.
#   make-exfat-fixture.sh <dir>   writes <dir>/exfat.img and its nonzero sectors as <dir>/exfat.idx (start count per line) and <dir>/exfat.dat
set -eu
OUT=$1
W=/tmp/ex
M=$W/m
rm -rf "$W"
mkdir -p "$M" "$OUT"
IMG=$W/exfat.img
truncate -s 32M "$IMG"
mkfs.exfat -q -c 4K -L FIXTURE "$IMG" >/dev/null
mount -o loop -t exfat "$IMG" "$M"

block_file() {
    # A file of $2 clusters whose every cluster starts with a line naming the file and the cluster.
    rm -f "$1"
    i=0
    while [ $i -lt "$2" ]; do
        printf '%s block %d\n' "$(basename "$1")" $i | dd of="$1" bs=4096 seek=$i conv=notrunc status=none
        i=$((i + 1))
    done
}
mkdir -p "$M/Users/testuser/Documents"
printf 'hello exfat\n' > "$M/Users/testuser/Documents/small.txt"
block_file "$M/Users/testuser/big.bin" 300
printf 'umlauts\n' > "$M/Grüße.txt"
: > "$M/empty.txt"
mkdir "$M/many"
i=0
while [ $i -lt 300 ]; do
    printf 'file %d\n' $i > "$M/many/a-rather-long-name-for-the-exfat-directory-$i.txt"
    i=$((i + 1))
done
# Two files that grow by turns lie in pieces; the second goes, the first keeps its chain.
i=0
while [ $i -lt 100 ]; do
    printf 'frag block %d\n' $i | dd of="$M/frag.bin" bs=4096 seek=$i conv=notrunc status=none
    printf 'other %d\n' $i | dd of="$M/other.bin" bs=4096 seek=$i conv=notrunc status=none
    sync
    i=$((i + 1))
done
rm "$M/other.bin"
umount "$M"
fsck.exfat -n "$IMG"
cp "$IMG" "$OUT/exfat.img"
cmp -l "$IMG" /dev/zero 2>/dev/null | awk '
    { s = int(($1 - 1) / 512); if (s != last) { if (n > 0 && s == start + n) n++; else { if (n > 0) print start, n; start = s; n = 1 } last = s } }
    END { if (n > 0) print start, n }' last=-1 > "$OUT/exfat.idx"
: > "$OUT/exfat.dat"
while read -r s n; do
    dd if="$IMG" bs=512 skip="$s" count="$n" status=none >> "$OUT/exfat.dat"
done < "$OUT/exfat.idx"
echo "make-exfat-fixture: $(wc -l < "$OUT/exfat.idx") runs, $(wc -c < "$OUT/exfat.dat") bytes"
