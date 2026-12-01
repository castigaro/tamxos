#!/bin/sh
# Builds the NTFS fixture of kernel/tests/ntfs_test.tmxl: 32 MiB made by mkntfs and written through ntfs-3g, with nested directories,
# a resident file, a file of 300 clusters, a sparse file, a directory of 300 names that needs index blocks, a name with umlauts,
# a hard link, a symbolic link made as Windows makes them, a fragmented file, compressed files, files as CompactOS packs them
# (XPRESS and LZX through wimlib), and a hiberfil.sys that says Windows hibernated; the packed files go to <dir> as ntfs-*.raw too.
# It needs FUSE: run the container with --device /dev/fuse --cap-add SYS_ADMIN.
# <code> is machine code of the project's own, such as the first bytes of build/tamxos.efi, so that no foreign program lands in the fixtures.
#   make-ntfs-fixture.sh <dir> <code>   writes <dir>/ntfs.img and its nonzero sectors as <dir>/ntfs.idx (start count per line) and <dir>/ntfs.dat
#   make-ntfs-fixture.sh wof <file> <target> <algorithm> <XPRESS|LZX> <chunk>   writes <file> packed as CompactOS does to <target> on a mounted NTFS
#   make-ntfs-fixture.sh lzx <code> <dir>   writes 160000 bytes of <code> as <dir>/lzx-code.raw and as the LZX resource of wimlib <dir>/lzx-code.wim
set -eu
# The chunk table and chunks of the WIM resource that wimlib makes of $1 with $2 in chunks of $3 bytes, written to $4.
wim_resource() {
    rm -rf "$W/wim"
    mkdir -p "$W/wim/src"
    cp "$1" "$W/wim/src/f"
    wimcapture "$W/wim/src" "$W/wim/w.wim" --compress="$2" --chunk-size="$3" >/dev/null
    python3 - "$W/wim/w.wim" "$1" "$4" <<'PY'
import hashlib, struct, sys
wim = open(sys.argv[1], "rb").read()
want = hashlib.sha1(open(sys.argv[2], "rb").read()).digest()
size_flags, off, orig = struct.unpack_from("<QQQ", wim, 48)
table = wim[off:off + (size_flags & 0xFFFFFFFFFFFFFF)]
for i in range(0, len(table) - 49, 50):
    sf, o, u = struct.unpack_from("<QQQ", table, i)
    if table[i + 30:i + 50] == want:
        if not (sf >> 56) & 4:
            sys.exit("make-ntfs-fixture: wimlib stored the file unpacked")
        open(sys.argv[3], "wb").write(wim[o:o + (sf & 0xFFFFFFFFFFFFFF)])
        sys.exit(0)
sys.exit("make-ntfs-fixture: no resource for the file")
PY
}
# A file as CompactOS leaves it: the unnamed stream sparse at the size of $1, the WIM resource packed with $4 in chunks of $5 bytes
# in the stream WofCompressedData, then the reparse point of WOF with algorithm $3.
wof_file() {
    wim_resource "$1" "$4" "$5" "$W/res"
    : > "$2"
    truncate -s "$(wc -c < "$1")" "$2"
    attr -q -s WofCompressedData "$2" < "$W/res"
    setfattr -h -n system.ntfs_reparse_data -v "0x17000080140000000100000002000000010000000${3}00000000000000" "$2"
}
# make-disk.sh calls it for the disk of scripts/ntfs-test.ps1.
if [ "${1:-}" = wof ]; then
    shift
    W=$(mktemp -d)
    wof_file "$@"
    rm -rf "$W"
    exit 0
fi
if [ "${1:-}" = lzx ]; then
    W=$(mktemp -d)
    mkdir -p "$3"
    head -c 160000 "$2" > "$3/lzx-code.raw"
    wim_resource "$3/lzx-code.raw" LZX 32768 "$3/lzx-code.wim"
    rm -rf "$W"
    echo "make-ntfs-fixture: lzx-code.raw $(wc -c < "$3/lzx-code.raw") bytes, lzx-code.wim $(wc -c < "$3/lzx-code.wim") bytes"
    exit 0
fi
OUT=$1
CODE=$2
W=/tmp/nx
M=$W/m
rm -rf "$W"
mkdir -p "$M" "$OUT"
IMG=$W/ntfs.img
truncate -s 32M "$IMG"
mkntfs -q -F -f -L FIXTURE -c 4096 -s 512 -p 0 -H 0 -S 0 "$IMG" 2>/dev/null
ntfs-3g "$IMG" "$M"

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
printf 'hello ntfs\n' > "$M/Users/testuser/Documents/small.txt"
block_file "$M/Users/testuser/big.bin" 300
dd if=/dev/zero of="$M/sparse.bin" bs=4096 count=0 seek=40 status=none
printf 'sparse start\n' | dd of="$M/sparse.bin" bs=4096 seek=0 conv=notrunc status=none
printf 'sparse end\n' | dd of="$M/sparse.bin" bs=4096 seek=39 conv=notrunc status=none
mkdir "$M/many"
i=0
while [ $i -lt 300 ]; do
    printf 'file %d\n' $i > "$M/many/a-rather-long-name-for-the-index-$i.txt"
    i=$((i + 1))
done
printf 'umlauts\n' > "$M/Grüße.txt"
ln "$M/Users/testuser/Documents/small.txt" "$M/hardlink.txt"
# A symbolic link as Windows makes it: a directory with a reparse point of the symlink tag, the target relative.
reparse_link() {
    t=$(printf '%s' "$2" | iconv -f UTF-8 -t UTF-16LE | od -An -tx1 | tr -d ' \n')
    n=$((${#t} / 2))
    hex="0x0c0000a0$(le16 $((12 + 2 * n)))0000$(le16 0)$(le16 $n)$(le16 $n)$(le16 $n)01000000$t$t"
    setfattr -h -n system.ntfs_reparse_data -v "$hex" "$1"
}
le16() { printf '%02x%02x' $(($1 & 255)) $(($1 >> 8)); }
mkdir "$M/link-to-testuser"
reparse_link "$M/link-to-testuser" 'Users\testuser'
# Two files that grow by turns lie in pieces; the second goes, the first keeps its pieces.
i=0
while [ $i -lt 320 ]; do
    printf 'frag block %d\n' $i | dd of="$M/frag.bin" bs=4096 seek=$i conv=notrunc status=none
    printf 'other %d\n' $i | dd of="$M/other.bin" bs=4096 seek=$i conv=notrunc status=none
    sync
    i=$((i + 1))
done
rm "$M/other.bin"
mkdir "$M/packed"
setfattr -h -v 0x00000800 -n system.ntfs_attrib_be "$M/packed"
head -c 65536 /dev/zero | tr '\0' 'z' > "$M/packed/zeds.txt"
# Units that compress, units stored whole and a unit of zeros, in a file that ends inside a unit.
{ head -c 70000 "$CODE"; head -c 70000 /dev/urandom; head -c 65536 /dev/zero; seq 1 9000; } > "$W/mixed.bin"
cp "$W/mixed.bin" "$M/packed/mixed.bin"
cp "$W/mixed.bin" "$OUT/ntfs-mixed.raw"
mkdir "$M/compact"
{ seq 1 3000; head -c 6000 /dev/urandom; seq 1 2000; } > "$W/xpress.txt"
head -c 100000 "$CODE" > "$W/lzx.bin"
seq 1 8000 > "$W/xpress16.txt"
wof_file "$W/xpress.txt" "$M/compact/xpress.txt" 0 XPRESS 4096
wof_file "$W/lzx.bin" "$M/compact/lzx.bin" 1 LZX 32768
wof_file "$W/xpress16.txt" "$M/compact/xpress16.txt" 3 XPRESS 16384
cp "$W/xpress.txt" "$OUT/ntfs-xpress.raw"
cp "$W/lzx.bin" "$OUT/ntfs-lzx.raw"
cp "$W/xpress16.txt" "$OUT/ntfs-xpress16.raw"
{ printf 'hibr'; head -c 4092 /dev/zero; } > "$M/hiberfil.sys"
umount "$M"
ntfsinfo -v -F /frag.bin "$IMG" 2>/dev/null | grep -c -E '^[[:space:]]+0x[0-9a-f]+[[:space:]]+0x[0-9a-f]+[[:space:]]+0x[0-9a-f]+' | sed 's/^/make-ntfs-fixture: runs of frag.bin /' || true
cp "$IMG" "$OUT/ntfs.img"
cmp -l "$IMG" /dev/zero 2>/dev/null | awk '
    { s = int(($1 - 1) / 512); if (s != last) { if (n > 0 && s == start + n) n++; else { if (n > 0) print start, n; start = s; n = 1 } last = s } }
    END { if (n > 0) print start, n }' last=-1 > "$OUT/ntfs.idx"
: > "$OUT/ntfs.dat"
while read -r s n; do
    dd if="$IMG" bs=512 skip="$s" count="$n" status=none >> "$OUT/ntfs.dat"
done < "$OUT/ntfs.idx"
echo "make-ntfs-fixture: $(wc -l < "$OUT/ntfs.idx") runs, $(wc -c < "$OUT/ntfs.dat") bytes"
