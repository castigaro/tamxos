//! The `stick` command: writes a whole TamXOs disk (protective MBR, GPT, boot area, blank TamFS, FAT32 ESP with the loader) as the kernel's `gpt_setup`, `fat_format` and `install` would leave it.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::build;
use crate::image::SECTOR;
use crate::manifest::Manifest;

type R<T> = Result<T, String>;

pub const STICK_NAME: &str = "tamxos-stick.img";
pub const DEFAULT_MIB: u64 = 1024;
const SECTORS_PER_MIB: u64 = 2048;

// GPT geometry of kernel/gpt.tmxl.
pub const FS_FIRST: u64 = 8192;
pub const BIOS_FIRST: u64 = 34;
pub const ESP_SECTORS: u64 = 73728;
pub const ALIGN: u64 = 2048;
pub const MIN_FS: u64 = 2048;
pub const ENTRIES: usize = 128;
pub const ENTRY_SIZE: usize = 128;
pub const ARRAY_SECTORS: u64 = 32;
pub const ARRAY_BYTES: usize = 16384;
pub const TAIL: u64 = 33;
pub const HEADER_SIZE: usize = 92;
pub const REVISION: u32 = 0x0001_0000;
pub const MBR_SIGNATURE: usize = 0x1B8;
pub const MBR_TABLE: usize = 0x1BE;

// The install marker of kernel/install.tmxl.
pub const MARKER_LBA: u64 = 8191;
pub const MARKER: &[u8] = b"TAMXOS-SELF";
/// The sector before the marker names the stick's mode (M52b): a live stick keeps its session in RAM, a persistent one on its TamFS partition.
pub const MODE_LBA: u64 = 8190;
pub const MODE_LIVE: &[u8] = b"TAMXOS-STICK live";
pub const MODE_PERSISTENT: &[u8] = b"TAMXOS-STICK persistent";

pub const TYPE_BIOS: [u8; 16] = [0x48, 0x61, 0x68, 0x21, 0x49, 0x64, 0x6F, 0x6E, 0x74, 0x4E, 0x65, 0x65, 0x64, 0x45, 0x46, 0x49];
pub const TYPE_TAMFS: [u8; 16] = [0x58, 0x6D, 0x61, 0x54, 0x53, 0x4F, 0x46, 0x54, 0x53, 0x33, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01];
pub const TYPE_ESP: [u8; 16] = [0x28, 0x73, 0x2A, 0xC1, 0x1F, 0xF8, 0xD2, 0x11, 0xBA, 0x4B, 0x00, 0xA0, 0xC9, 0x3E, 0xC9, 0x3B];

// FAT32 of kernel/fat.tmxl.
pub const FAT_RESERVED: u64 = 32;
pub const FAT_COPIES: u64 = 2;
pub const FAT_MIN_CLUSTERS: u64 = 65525;
pub const FAT_EOC: u32 = 0x0FFF_FFFF;
pub const FAT_MEDIA_ENTRY: u32 = 0x0FFF_FFF8;
pub const FAT_BACKUP_BOOT: u64 = 6;
pub const FAT_INFO_SECTOR: u64 = 1;
pub const FAT_DATE: u16 = 0x5C21;
pub const FAT_LEAD_SIG: u32 = 0x4161_5252;
pub const FAT_STRUC_SIG: u32 = 0x6141_7272;
pub const FAT_TRAIL_SIG: u32 = 0xAA55_0000;
pub const FAT_ATTR_VOLUME: u8 = 0x08;
pub const FAT_ATTR_DIR: u8 = 0x10;
pub const FAT_ATTR_ARCHIVE: u8 = 0x20;
pub const FAT_LABEL: &[u8; 11] = b"TAMXOS ESP ";
/// Clusters of the root, `EFI` and `EFI/BOOT`, in the order the kernel's `fat_mkdir` allocates them.
pub const ROOT_CLUSTER: u32 = 2;
pub const EFI_CLUSTER: u32 = 3;
pub const BOOT_CLUSTER: u32 = 4;
pub const FILE_CLUSTER: u32 = 5;

/// Where the partitions of a disk of `sectors` sectors lie, as `gpt_setup` places them on a blank disk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub sectors: u64,
    pub esp_first: u64,
    pub alt: u64,
}

impl Layout {
    pub fn fs_last(&self) -> u64 {
        self.esp_first - 1
    }
    pub fn last_usable(&self) -> u64 {
        self.alt - TAIL
    }
}

/// The smallest disk `gpt_setup` gives an ESP: boot area, TamFS minimum, ESP, alignment slack and the backup GPT.
pub fn min_sectors() -> u64 {
    FS_FIRST + MIN_FS + ESP_SECTORS + ALIGN + TAIL
}

pub fn min_mib() -> u64 {
    min_sectors().div_ceil(SECTORS_PER_MIB)
}

pub fn layout(sectors: u64) -> R<Layout> {
    if sectors < min_sectors() {
        return Err(format!(
            "the stick image needs at least {} MiB (boot area, TamFS, 36 MiB ESP and backup GPT), got {} sectors",
            min_mib(),
            sectors
        ));
    }
    let esp_first = (sectors - TAIL - ESP_SECTORS) / ALIGN * ALIGN;
    Ok(Layout { sectors, esp_first, alt: sectors - 1 })
}

/// The non-zero parts of the disk as (first sector, bytes); everything else is zero.
pub struct Stick {
    pub layout: Layout,
    pub regions: Vec<(u64, Vec<u8>)>,
}

impl Stick {
    /// Marks the protective entry active for BIOSes that boot only such a disk; a strict UEFI firmware then no longer sees the GPT.
    pub fn set_active(&mut self) {
        self.regions[0].1[MBR_TABLE] = 0x80;
    }

    /// Makes the stick persistent: its session lives on its TamFS partition instead of in RAM.
    pub fn set_persistent(&mut self) {
        let md = MODE_LBA as usize * SECTOR;
        let s = &mut self.regions[0].1[md..md + SECTOR];
        s.fill(0);
        s[..MODE_PERSISTENT.len()].copy_from_slice(MODE_PERSISTENT);
    }

    /// The whole disk in memory, for small sizes and tests.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.layout.sectors as usize * SECTOR];
        for (lba, data) in &self.regions {
            let at = *lba as usize * SECTOR;
            out[at..at + data.len()].copy_from_slice(data);
        }
        out
    }

    /// Writes the disk to a fresh file of its full size; the zero areas are left to the file system.
    pub fn write_to(&self, path: &Path) -> R<()> {
        let err = |e: std::io::Error| format!("cannot write {}: {}", path.display(), e);
        let mut f = std::fs::File::create(path).map_err(err)?;
        f.set_len(self.layout.sectors * SECTOR as u64).map_err(err)?;
        for (lba, data) in &self.regions {
            f.seek(SeekFrom::Start(lba * SECTOR as u64)).map_err(err)?;
            f.write_all(data).map_err(err)?;
        }
        f.sync_all().map_err(err)
    }
}

/// CRC-32 of IEEE 802.3, as `kernel/crc32.tmxl` computes it.
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// Bytes that only need to differ between sticks, not stay secret: OS-seeded SipHash keys mixed with the time, the process id and a counter.
pub fn random_bytes(out: &mut [u8]) {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    for chunk in out.chunks_mut(8) {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(nanos);
        h.write_u32(std::process::id());
        h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
        h.write_usize(chunk.as_ptr() as usize);
        let v = h.finish().to_le_bytes();
        chunk.copy_from_slice(&v[..chunk.len()]);
    }
}

fn put16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put64(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

/// A random GUID of version 4, like `gpt_guid`.
fn guid(random: &mut dyn FnMut(&mut [u8])) -> [u8; 16] {
    let mut g = [0u8; 16];
    random(&mut g);
    g[7] = (g[7] & 0x0F) | 0x40;
    g[8] = (g[8] & 0x3F) | 0x80;
    g
}

fn put_entry(entries: &mut [u8], i: usize, kind: &[u8; 16], part: [u8; 16], first: u64, last: u64, name: &str) {
    let e = &mut entries[i * ENTRY_SIZE..(i + 1) * ENTRY_SIZE];
    e[0..16].copy_from_slice(kind);
    e[16..32].copy_from_slice(&part);
    put64(e, 32, first);
    put64(e, 40, last);
    for (k, b) in name.bytes().enumerate() {
        e[56 + k * 2] = b;
    }
}

fn seal(hdr: &mut [u8]) {
    put32(hdr, 16, 0);
    let c = crc32(&hdr[..HEADER_SIZE]);
    put32(hdr, 16, c);
}

/// The sealed header sector for one GPT copy, as `gpt_build_header` and `gpt_write_backup_on` fill it.
fn gpt_header(l: &Layout, disk_guid: &[u8; 16], entries_crc: u32, primary: bool) -> Vec<u8> {
    let mut h = vec![0u8; SECTOR];
    h[0..8].copy_from_slice(b"EFI PART");
    put32(&mut h, 8, REVISION);
    put32(&mut h, 12, HEADER_SIZE as u32);
    let (my, other, entries) = if primary { (1, l.alt, 2) } else { (l.alt, 1, l.alt - ARRAY_SECTORS) };
    put64(&mut h, 24, my);
    put64(&mut h, 32, other);
    put64(&mut h, 40, BIOS_FIRST);
    put64(&mut h, 48, l.last_usable());
    h[56..72].copy_from_slice(disk_guid);
    put64(&mut h, 72, entries);
    put32(&mut h, 80, ENTRIES as u32);
    put32(&mut h, 84, ENTRY_SIZE as u32);
    put32(&mut h, 88, entries_crc);
    seal(&mut h);
    h
}

/// The protective entry, inactive as UEFI requires, and a non-zero disk signature in sector 0.
fn protect(sector0: &mut [u8], sectors: u64, random: &mut dyn FnMut(&mut [u8])) {
    let size = (sectors - 1).min(0xFFFF_FFFF) as u32;
    loop {
        random(&mut sector0[MBR_SIGNATURE..MBR_SIGNATURE + 4]);
        if sector0[MBR_SIGNATURE..MBR_SIGNATURE + 4].iter().any(|&b| b != 0) {
            break;
        }
    }
    sector0[MBR_SIGNATURE + 4] = 0;
    sector0[MBR_SIGNATURE + 5] = 0;
    let e = &mut sector0[MBR_TABLE..MBR_TABLE + 64];
    e.fill(0);
    e[2] = 0x02;
    e[4] = 0xEE;
    e[5] = 0xFF;
    e[6] = 0xFF;
    e[7] = 0xFF;
    e[8] = 1;
    put32(e, 12, size);
}

/// Sectors per FAT for one-sector clusters, by `fat_size_for`.
pub fn fat_size_for(sectors: u64) -> u64 {
    let tmp2 = (256 + FAT_COPIES) / 2;
    (sectors - FAT_RESERVED).div_ceil(tmp2)
}

fn dir_entry(e: &mut [u8], name: &[u8; 11], attr: u8, cluster: u32, size: u32) {
    e[..32].fill(0);
    e[0..11].copy_from_slice(name);
    e[11] = attr;
    put16(e, 16, FAT_DATE);
    put16(e, 18, FAT_DATE);
    put16(e, 20, (cluster >> 16) as u16);
    put16(e, 24, FAT_DATE);
    put16(e, 26, cluster as u16);
    put32(e, 28, size);
}

/// The ESP as `fat_format(start, sectors)` followed by `boot_write_file("/boot/EFI/BOOT/BOOTX64.EFI")` leaves it: one sector per cluster, `EFI` in cluster 3, `BOOT` in 4, the file from 5 on.
pub fn esp_volume(start: u64, sectors: u64, loader: &[u8], serial: [u8; 4]) -> R<Vec<u8>> {
    let fatsz = fat_size_for(sectors);
    let meta = FAT_RESERVED + FAT_COPIES * fatsz;
    let clusters = sectors - meta;
    if clusters < FAT_MIN_CLUSTERS || fatsz * 128 < clusters + 2 {
        return Err(format!("an ESP of {} sectors is no FAT32 volume", sectors));
    }
    let need = loader.len().div_ceil(SECTOR) as u64;
    if need + 3 > clusters {
        return Err(format!("the loader of {} bytes does not fit the ESP", loader.len()));
    }
    let mut v = vec![0u8; sectors as usize * SECTOR];
    let sec = |n: u64| n as usize * SECTOR;

    let mut b = [0u8; SECTOR];
    b[0..3].copy_from_slice(&[0xEB, 0x58, 0x90]);
    b[3..11].copy_from_slice(b"TAMXOS  ");
    put16(&mut b, 11, SECTOR as u16);
    b[13] = 1;
    put16(&mut b, 14, FAT_RESERVED as u16);
    b[16] = FAT_COPIES as u8;
    b[21] = 0xF8;
    put16(&mut b, 24, 63);
    put16(&mut b, 26, 255);
    put32(&mut b, 28, start as u32);
    put32(&mut b, 32, sectors as u32);
    put32(&mut b, 36, fatsz as u32);
    put32(&mut b, 44, ROOT_CLUSTER);
    put16(&mut b, 48, FAT_INFO_SECTOR as u16);
    put16(&mut b, 50, FAT_BACKUP_BOOT as u16);
    b[64] = 0x80;
    b[66] = 0x29;
    b[67..71].copy_from_slice(&serial);
    b[71..82].copy_from_slice(FAT_LABEL);
    b[82..90].copy_from_slice(b"FAT32   ");
    b[90..94].copy_from_slice(&[0xFA, 0xF4, 0xEB, 0xFD]);
    b[510] = 0x55;
    b[511] = 0xAA;
    v[sec(0)..sec(1)].copy_from_slice(&b);
    v[sec(FAT_BACKUP_BOOT)..sec(FAT_BACKUP_BOOT + 1)].copy_from_slice(&b);

    // The primary FSInfo follows every allocation; the backup keeps the values of the format.
    let mut next = FILE_CLUSTER as u64 + need;
    if next >= clusters + 2 {
        next = 2;
    }
    let info = |free: u64, next: u64| {
        let mut i = [0u8; SECTOR];
        put32(&mut i, 0, FAT_LEAD_SIG);
        put32(&mut i, 484, FAT_STRUC_SIG);
        put32(&mut i, 488, free as u32);
        put32(&mut i, 492, next as u32);
        put32(&mut i, 508, FAT_TRAIL_SIG);
        i
    };
    v[sec(FAT_INFO_SECTOR)..sec(FAT_INFO_SECTOR + 1)].copy_from_slice(&info(clusters - 3 - need, next));
    v[sec(FAT_BACKUP_BOOT + 1)..sec(FAT_BACKUP_BOOT + 2)].copy_from_slice(&info(clusters - 1, 3));
    for s in [2, FAT_BACKUP_BOOT + 2] {
        v[sec(s) + 510] = 0x55;
        v[sec(s) + 511] = 0xAA;
    }

    let mut fat = vec![0u8; sec(fatsz)];
    let mut set = |c: u64, val: u32| put32(&mut fat, c as usize * 4, val);
    set(0, FAT_MEDIA_ENTRY);
    set(1, FAT_EOC);
    set(ROOT_CLUSTER as u64, FAT_EOC);
    set(EFI_CLUSTER as u64, FAT_EOC);
    set(BOOT_CLUSTER as u64, FAT_EOC);
    for k in 0..need {
        let c = FILE_CLUSTER as u64 + k;
        set(c, if k + 1 < need { c as u32 + 1 } else { FAT_EOC });
    }
    for k in 0..FAT_COPIES {
        let at = sec(FAT_RESERVED + k * fatsz);
        v[at..at + fat.len()].copy_from_slice(&fat);
    }

    let cluster = |c: u32| sec(meta + c as u64 - 2);
    let first = if need == 0 { 0 } else { FILE_CLUSTER };
    let r = cluster(ROOT_CLUSTER);
    dir_entry(&mut v[r..], FAT_LABEL, FAT_ATTR_VOLUME, 0, 0);
    dir_entry(&mut v[r + 32..], b"EFI        ", FAT_ATTR_DIR, EFI_CLUSTER, 0);
    let e = cluster(EFI_CLUSTER);
    dir_entry(&mut v[e..], b".          ", FAT_ATTR_DIR, EFI_CLUSTER, 0);
    dir_entry(&mut v[e + 32..], b"..         ", FAT_ATTR_DIR, 0, 0);
    dir_entry(&mut v[e + 64..], b"BOOT       ", FAT_ATTR_DIR, BOOT_CLUSTER, 0);
    let d = cluster(BOOT_CLUSTER);
    dir_entry(&mut v[d..], b".          ", FAT_ATTR_DIR, BOOT_CLUSTER, 0);
    dir_entry(&mut v[d + 32..], b"..         ", FAT_ATTR_DIR, EFI_CLUSTER, 0);
    dir_entry(&mut v[d + 64..], b"BOOTX64 EFI", FAT_ATTR_ARCHIVE, first, loader.len() as u32);
    let f = cluster(FILE_CLUSTER);
    v[f..f + loader.len()].copy_from_slice(loader);
    Ok(v)
}

/// Lays out the disk from the boot image of `build` (stage 1, zeros up to sector 34, stage 2, kernel) and the UEFI loader.
pub fn build_stick(boot: &[u8], loader: &[u8], sectors: u64, random: &mut dyn FnMut(&mut [u8])) -> R<Stick> {
    let l = layout(sectors)?;
    if boot.len() < SECTOR || boot[510] != 0x55 || boot[511] != 0xAA {
        return Err("the boot image lacks stage 1".to_string());
    }
    if boot.len() > MODE_LBA as usize * SECTOR {
        return Err("the boot image runs into the stick's mode sector".to_string());
    }
    if boot[SECTOR..(BIOS_FIRST as usize * SECTOR).min(boot.len())].iter().any(|&b| b != 0) {
        return Err("the boot image has the old layout: sectors 1 to 33 are not zero".to_string());
    }
    if boot[MBR_SIGNATURE..0x1FE].iter().any(|&b| b != 0) {
        return Err("stage 1 must leave 0x1B8-0x1FD zero for the partition table".to_string());
    }

    let mut entries = vec![0u8; ARRAY_BYTES];
    put_entry(&mut entries, 0, &TYPE_BIOS, guid(random), BIOS_FIRST, FS_FIRST - 1, "BIOS boot");
    put_entry(&mut entries, 1, &TYPE_TAMFS, guid(random), FS_FIRST, l.fs_last(), "TamFS");
    put_entry(&mut entries, 2, &TYPE_ESP, guid(random), l.esp_first, l.esp_first + ESP_SECTORS - 1, "EFI system");
    let disk_guid = guid(random);
    let entries_crc = crc32(&entries);

    let mut head = vec![0u8; FS_FIRST as usize * SECTOR];
    head[..boot.len()].copy_from_slice(boot);
    protect(&mut head[..SECTOR], sectors, random);
    head[SECTOR..2 * SECTOR].copy_from_slice(&gpt_header(&l, &disk_guid, entries_crc, true));
    head[2 * SECTOR..2 * SECTOR + ARRAY_BYTES].copy_from_slice(&entries);
    let m = MARKER_LBA as usize * SECTOR;
    head[m..m + MARKER.len()].copy_from_slice(MARKER);
    let md = MODE_LBA as usize * SECTOR;
    head[md..md + MODE_LIVE.len()].copy_from_slice(MODE_LIVE);

    let mut serial = [0u8; 4];
    random(&mut serial);
    let esp = esp_volume(l.esp_first, ESP_SECTORS, loader, serial)?;

    let mut tail = entries;
    tail.extend_from_slice(&gpt_header(&l, &disk_guid, entries_crc, false));

    Ok(Stick { layout: l, regions: vec![(0, head), (l.esp_first, esp), (l.alt - ARRAY_SECTORS, tail)] })
}

struct StickOptions {
    manifest: PathBuf,
    out_dir: PathBuf,
    mib: u64,
    no_kernel: bool,
    active: bool,
    persistent: bool,
}

fn parse_stick_args(args: &[String]) -> R<StickOptions> {
    let mut manifest = None;
    let mut out_dir = PathBuf::from("build");
    let mut mib = DEFAULT_MIB;
    let mut no_kernel = false;
    let mut active = false;
    let mut persistent = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                out_dir = PathBuf::from(args.get(i).ok_or("--out needs a directory")?);
            }
            "--size" => {
                i += 1;
                let v = args.get(i).ok_or("--size needs a size in MiB")?;
                mib = v.parse::<u64>().map_err(|_| format!("--size takes a whole number of MiB, got {}", v))?;
            }
            "--no-kernel" => no_kernel = true,
            "--active" => active = true,
            "--persistent" => persistent = true,
            other if manifest.is_none() => manifest = Some(PathBuf::from(other)),
            other => return Err(format!("unexpected argument {}", other)),
        }
        i += 1;
    }
    Ok(StickOptions { manifest: manifest.ok_or("stick needs a manifest path")?, out_dir, mib, no_kernel, active, persistent })
}

/// Sectors of a stick of `mib` MiB; too small or too large sizes are refused before anything is compiled.
pub fn stick_sectors(mib: u64) -> R<u64> {
    if mib < min_mib() {
        return Err(format!(
            "--size {} MiB is too small: the stick image needs at least {} MiB (boot area, TamFS, 36 MiB ESP and backup GPT)",
            mib,
            min_mib()
        ));
    }
    mib.checked_mul(SECTORS_PER_MIB)
        .filter(|s| s.checked_mul(SECTOR as u64).is_some())
        .ok_or_else(|| format!("--size {} MiB is too large", mib))
}

pub fn run_stick(args: &[String]) -> R<()> {
    let opts = parse_stick_args(args)?;
    let sectors = stick_sectors(opts.mib)?;
    let m = Manifest::load(&opts.manifest)?;
    if !m.has_section("efi") {
        return Err("stick needs the manifest's [efi] section for the UEFI loader".to_string());
    }
    let out = build::produce(&m, opts.no_kernel)?;
    let (_, loader) = out.efi.as_ref().ok_or("the build produced no UEFI loader")?;
    let mut stick = build_stick(&out.image, loader, sectors, &mut random_bytes)?;
    if opts.active {
        stick.set_active();
    }
    if opts.persistent {
        stick.set_persistent();
    }
    std::fs::create_dir_all(&opts.out_dir).map_err(|e| format!("cannot create {}: {}", opts.out_dir.display(), e))?;
    let path = opts.out_dir.join(STICK_NAME);
    stick.write_to(&path)?;
    let l = stick.layout;
    println!(
        "wrote {} ({} stick of {} MiB: boot area 0-8191, TamFS {}-{}, ESP {}-{} with EFI/BOOT/BOOTX64.EFI of {} bytes, backup GPT {}-{})",
        path.display(),
        if opts.persistent { "persistent" } else { "live" },
        opts.mib,
        FS_FIRST,
        l.fs_last(),
        l.esp_first,
        l.esp_first + ESP_SECTORS - 1,
        loader.len(),
        l.alt - ARRAY_SECTORS,
        l.alt
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB64: u64 = 64 * 2048;
    const STAGE1_MSG: &[u8] = b"TamXOs: stage 2 read failed";

    fn u16_at(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    fn u64_at(b: &[u8], at: usize) -> u64 {
        u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
    }

    fn sector(img: &[u8], lba: u64) -> &[u8] {
        &img[lba as usize * SECTOR..(lba as usize + 1) * SECTOR]
    }

    fn boot() -> Vec<u8> {
        let mut b = vec![0u8; 42 * SECTOR + 700];
        b[0] = 0xEB;
        b[0x40..0x40 + STAGE1_MSG.len()].copy_from_slice(STAGE1_MSG);
        b[0x1B0] = 3;
        b[0x1B4] = 8;
        b[510] = 0x55;
        b[511] = 0xAA;
        for (i, x) in b[34 * SECTOR..].iter_mut().enumerate() {
            *x = (i % 253) as u8 + 1;
        }
        b
    }

    fn loader() -> Vec<u8> {
        (0..1500u32).map(|i| (i * 7 % 256) as u8).collect()
    }

    fn counting() -> impl FnMut(&mut [u8]) {
        let mut n = 0u8;
        move |out: &mut [u8]| {
            for b in out {
                n = n.wrapping_add(1);
                *b = n;
            }
        }
    }

    fn stick(sectors: u64) -> (Stick, Vec<u8>) {
        let s = build_stick(&boot(), &loader(), sectors, &mut counting()).unwrap();
        let img = s.bytes();
        (s, img)
    }

    fn header_valid(h: &[u8]) -> bool {
        let mut c = h[..HEADER_SIZE].to_vec();
        c[16..20].fill(0);
        crc32(&c) == u32_at(h, 16)
    }

    #[test]
    fn crc32_matches_the_reference() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(&[]), 0);
    }

    #[test]
    fn layout_follows_gpt_setup() {
        let l = layout(MIB64).unwrap();
        assert_eq!(l.esp_first, 55296);
        assert_eq!(l.fs_last(), 55295);
        assert_eq!(l.alt, MIB64 - 1);
        assert_eq!(l.last_usable(), MIB64 - 34);
        let d = layout(DEFAULT_MIB * 2048).unwrap();
        assert_eq!(d.esp_first, 2021376);
        assert_eq!(d.esp_first % ALIGN, 0);
        assert!(d.esp_first + ESP_SECTORS - 1 <= d.last_usable());
        assert!(layout(min_sectors()).is_ok());
        assert!(layout(min_sectors() - 1).is_err());
    }

    #[test]
    fn size_handling() {
        assert_eq!(min_sectors(), 86049);
        assert_eq!(min_mib(), 43);
        assert_eq!(stick_sectors(43).unwrap(), 43 * 2048);
        assert_eq!(stick_sectors(1024).unwrap(), 2097152);
        let err = stick_sectors(42).unwrap_err();
        assert_eq!(
            err,
            "--size 42 MiB is too small: the stick image needs at least 43 MiB (boot area, TamFS, 36 MiB ESP and backup GPT)"
        );
        assert!(stick_sectors(0).is_err());
        assert!(stick_sectors(u64::MAX / 1024).unwrap_err().contains("too large"));
        let opts = parse_stick_args(&["m.toml".to_string()]).unwrap();
        assert_eq!(opts.mib, 1024);
        assert_eq!(opts.out_dir, PathBuf::from("build"));
        let opts = parse_stick_args(&["--size".into(), "64".into(), "m.toml".into(), "--out".into(), "x".into()]).unwrap();
        assert_eq!((opts.mib, opts.out_dir, opts.manifest), (64, PathBuf::from("x"), PathBuf::from("m.toml")));
        assert!(parse_stick_args(&["m.toml".into(), "--size".into(), "1G".into()]).err().unwrap().contains("whole number"));
        assert!(parse_stick_args(&["m.toml".into(), "--size".into()]).is_err());
        assert!(!opts.active);
        assert!(parse_stick_args(&["m.toml".into(), "--active".into()]).unwrap().active);
        assert!(parse_stick_args(&["m.toml".into(), "--persistent".into()]).unwrap().persistent);
        assert!(!parse_stick_args(&["m.toml".into()]).unwrap().persistent);
        assert!(parse_stick_args(&[]).is_err());
    }

    #[test]
    fn gpt_headers_and_crcs() {
        let (_, img) = stick(MIB64);
        let alt = MIB64 - 1;
        let p = sector(&img, 1);
        assert_eq!(&p[0..8], b"EFI PART");
        assert_eq!(u32_at(p, 8), 0x0001_0000);
        assert_eq!(u32_at(p, 12), 92);
        assert!(header_valid(p));
        assert_eq!(u32_at(p, 20), 0);
        assert_eq!(u64_at(p, 24), 1);
        assert_eq!(u64_at(p, 32), alt);
        assert_eq!(u64_at(p, 40), 34);
        assert_eq!(u64_at(p, 48), alt - 33);
        assert_eq!(u64_at(p, 72), 2);
        assert_eq!(u32_at(p, 80), 128);
        assert_eq!(u32_at(p, 84), 128);
        assert!(p[92..].iter().all(|&b| b == 0));
        let entries = &img[2 * SECTOR..34 * SECTOR];
        assert_eq!(u32_at(p, 88), crc32(entries));
        let g = &p[56..72];
        assert_eq!(g[7] & 0xF0, 0x40);
        assert_eq!(g[8] & 0xC0, 0x80);

        let b = sector(&img, alt);
        assert!(header_valid(b));
        assert_eq!(u64_at(b, 24), alt);
        assert_eq!(u64_at(b, 32), 1);
        assert_eq!(u64_at(b, 72), alt - 32);
        assert_eq!(&b[56..72], g);
        assert_eq!(u32_at(b, 88), u32_at(p, 88));
        assert_eq!(&b[0..16], &p[0..16]);
        assert_eq!(&b[40..56], &p[40..56]);
        assert_eq!(&b[80..92], &p[80..92]);
        assert!(b[92..].iter().all(|&x| x == 0));
        let be = (alt - 32) as usize * SECTOR;
        assert_eq!(&img[be..be + ARRAY_BYTES], entries);
    }

    #[test]
    fn partition_entries() {
        let (_, img) = stick(MIB64);
        let e = |i: usize| &img[2 * SECTOR + i * ENTRY_SIZE..2 * SECTOR + (i + 1) * ENTRY_SIZE];
        let name = |s: &str| {
            let mut n = [0u8; 72];
            for (k, b) in s.bytes().enumerate() {
                n[k * 2] = b;
            }
            n
        };
        let want = [
            (TYPE_BIOS, 34, 8191, "BIOS boot"),
            (TYPE_TAMFS, 8192, 55295, "TamFS"),
            (TYPE_ESP, 55296, 55296 + 73728 - 1, "EFI system"),
        ];
        let mut guids = vec![sector(&img, 1)[56..72].to_vec()];
        for (i, (kind, first, last, n)) in want.iter().enumerate() {
            let x = e(i);
            assert_eq!(&x[0..16], kind);
            assert_eq!(u64_at(x, 32), *first);
            assert_eq!(u64_at(x, 40), *last);
            assert_eq!(u64_at(x, 48), 0);
            assert_eq!(&x[56..128], &name(n)[..]);
            assert_eq!(x[23] & 0xF0, 0x40);
            assert_eq!(x[24] & 0xC0, 0x80);
            guids.push(x[16..32].to_vec());
        }
        for i in 0..guids.len() {
            for j in i + 1..guids.len() {
                assert_ne!(guids[i], guids[j]);
            }
        }
        assert!(img[2 * SECTOR + 3 * ENTRY_SIZE..34 * SECTOR].iter().all(|&b| b == 0));
    }

    #[test]
    fn protective_mbr_keeps_stage1() {
        let (_, img) = stick(MIB64);
        let b = boot();
        let s0 = sector(&img, 0);
        assert_eq!(&s0[..0x1B8], &b[..0x1B8]);
        assert_eq!(&s0[0x1FE..], &[0x55, 0xAA]);
        assert!(s0[0x1B8..0x1BC].iter().any(|&x| x != 0));
        assert_eq!(&s0[0x1BC..0x1BE], &[0, 0]);
        let e = &s0[0x1BE..0x1CE];
        assert_eq!(&e[0..12], &[0, 0, 2, 0, 0xEE, 0xFF, 0xFF, 0xFF, 1, 0, 0, 0]);
        assert_eq!(u32_at(e, 12), (MIB64 - 1) as u32);
        assert!(s0[0x1CE..0x1FE].iter().all(|&x| x == 0));
        assert!(s0[..0x1B8].windows(STAGE1_MSG.len()).any(|w| w == STAGE1_MSG));
        let (mut st, _) = stick(MIB64);
        st.set_active();
        assert_eq!(st.bytes()[0x1BE..0x1C3], [0x80, 0, 2, 0, 0xEE]);
    }

    #[test]
    fn protective_entry_size_is_clamped() {
        let mut s0 = vec![0u8; SECTOR];
        protect(&mut s0, 0x1_0000_0000 + 5, &mut counting());
        assert_eq!(u32_at(&s0, 0x1BE + 12), 0xFFFF_FFFF);
        let mut zeros = 0;
        protect(&mut s0, 100, &mut |out: &mut [u8]| {
            let v = if zeros < 2 { 0 } else { 9 };
            zeros += 1;
            out.fill(v);
        });
        assert_eq!(&s0[0x1B8..0x1BC], &[9, 9, 9, 9]);
    }

    #[test]
    fn boot_area_and_marker() {
        let (_, img) = stick(MIB64);
        let b = boot();
        assert_eq!(&img[34 * SECTOR..b.len()], &b[34 * SECTOR..]);
        assert!(img[b.len()..8190 * SECTOR].iter().all(|&x| x == 0));
        let md = sector(&img, 8190);
        assert_eq!(&md[..MODE_LIVE.len()], MODE_LIVE);
        assert!(md[MODE_LIVE.len()..].iter().all(|&x| x == 0));
        let m = sector(&img, 8191);
        assert_eq!(&m[..11], b"TAMXOS-SELF");
        assert!(m[11..].iter().all(|&x| x == 0));
    }

    #[test]
    fn persistent_mode() {
        let (mut s, _) = stick(MIB64);
        s.set_persistent();
        let img = s.bytes();
        let md = sector(&img, MODE_LBA);
        assert_eq!(&md[..MODE_PERSISTENT.len()], MODE_PERSISTENT);
        assert!(md[MODE_PERSISTENT.len()..].iter().all(|&x| x == 0));
        assert_eq!(&sector(&img, MARKER_LBA)[..11], b"TAMXOS-SELF");
    }

    #[test]
    fn tamfs_area_is_zero() {
        let (_, img) = stick(MIB64);
        let fs = &img[8192 * SECTOR..55296 * SECTOR];
        assert!(fs[..4096].iter().all(|&b| b == 0));
        assert!(fs[fs.len() - 4096..].iter().all(|&b| b == 0));
        assert!(fs.iter().all(|&b| b == 0));
    }

    struct Fat<'a> {
        v: &'a [u8],
        fat_lba: usize,
        data_lba: usize,
    }

    impl Fat<'_> {
        fn next(&self, c: u32) -> u32 {
            u32_at(self.v, self.fat_lba * SECTOR + c as usize * 4) & 0x0FFF_FFFF
        }
        fn chain(&self, first: u32) -> Vec<u32> {
            let mut out = vec![first];
            let mut c = first;
            while self.next(c) < 0x0FFF_FFF8 {
                c = self.next(c);
                out.push(c);
            }
            out
        }
        fn cluster(&self, c: u32) -> &[u8] {
            let at = (self.data_lba + c as usize - 2) * SECTOR;
            &self.v[at..at + SECTOR]
        }
        fn find(&self, dir: u32, name: &[u8; 11]) -> (u8, u32, u32) {
            for c in self.chain(dir) {
                for e in self.cluster(c).chunks(32) {
                    if e[0] == 0 {
                        break;
                    }
                    if &e[0..11] == name && e[11] & FAT_ATTR_VOLUME == 0 {
                        let cl = (u16_at(e, 20) as u32) << 16 | u16_at(e, 26) as u32;
                        return (e[11], cl, u32_at(e, 28));
                    }
                }
            }
            panic!("{} not found", String::from_utf8_lossy(name));
        }
    }

    #[test]
    fn esp_boot_sector_fsinfo_and_fats() {
        let (s, img) = stick(MIB64);
        let start = s.layout.esp_first;
        let esp = &img[start as usize * SECTOR..(start + ESP_SECTORS) as usize * SECTOR];
        let b = sector(esp, 0);
        assert_eq!(&b[0..3], &[0xEB, 0x58, 0x90]);
        assert_eq!(&b[3..11], b"TAMXOS  ");
        assert_eq!(u16_at(b, 11), 512);
        assert_eq!(b[13], 1);
        assert_eq!(u16_at(b, 14), 32);
        assert_eq!(b[16], 2);
        assert_eq!(u16_at(b, 17), 0);
        assert_eq!(u16_at(b, 19), 0);
        assert_eq!(b[21], 0xF8);
        assert_eq!(u16_at(b, 22), 0);
        assert_eq!(u16_at(b, 24), 63);
        assert_eq!(u16_at(b, 26), 255);
        assert_eq!(u32_at(b, 28), start as u32);
        assert_eq!(u32_at(b, 32), 73728);
        assert_eq!(u32_at(b, 36), 572);
        assert_eq!(u16_at(b, 40), 0);
        assert_eq!(u16_at(b, 42), 0);
        assert_eq!(u32_at(b, 44), 2);
        assert_eq!(u16_at(b, 48), 1);
        assert_eq!(u16_at(b, 50), 6);
        assert_eq!(b[64], 0x80);
        assert_eq!(b[66], 0x29);
        assert_eq!(&b[71..82], b"TAMXOS ESP ");
        assert_eq!(&b[82..90], b"FAT32   ");
        assert_eq!(&b[90..94], &[0xFA, 0xF4, 0xEB, 0xFD]);
        assert!(b[94..510].iter().all(|&x| x == 0));
        assert_eq!(&b[510..], &[0x55, 0xAA]);
        assert_eq!(sector(esp, 6), b);

        let clusters: u32 = 73728 - 32 - 2 * 572;
        assert_eq!(clusters, 72552);
        let need = 3;
        let info = sector(esp, 1);
        assert_eq!(u32_at(info, 0), 0x4161_5252);
        assert_eq!(u32_at(info, 484), 0x6141_7272);
        assert_eq!(u32_at(info, 488), clusters - 3 - need);
        assert_eq!(u32_at(info, 492), 5 + need);
        assert_eq!(u32_at(info, 508), 0xAA55_0000);
        let backup = sector(esp, 7);
        assert_eq!(u32_at(backup, 488), clusters - 1);
        assert_eq!(u32_at(backup, 492), 3);
        assert_eq!(&backup[..484], &info[..484]);
        for s in [2, 8] {
            let x = sector(esp, s);
            assert!(x[..510].iter().all(|&v| v == 0));
            assert_eq!(&x[510..], &[0x55, 0xAA]);
        }
        for s in [3, 4, 5, 9, 31] {
            assert!(sector(esp, s).iter().all(|&v| v == 0));
        }

        let fat1 = &esp[32 * SECTOR..(32 + 572) * SECTOR];
        let fat2 = &esp[(32 + 572) * SECTOR..(32 + 2 * 572) * SECTOR];
        assert_eq!(fat1, fat2);
        let want = [0x0FFF_FFF8, FAT_EOC, FAT_EOC, FAT_EOC, FAT_EOC, 6, 7, FAT_EOC];
        for (i, w) in want.iter().enumerate() {
            assert_eq!(u32_at(fat1, i * 4), *w, "FAT entry {}", i);
        }
        assert!(fat1[want.len() * 4..].iter().all(|&v| v == 0));
        let free = (2..clusters as usize + 2).filter(|&c| u32_at(fat1, c * 4) == 0).count();
        assert_eq!(free as u32, u32_at(info, 488));
    }

    #[test]
    fn esp_directory_chain_to_the_loader() {
        let (s, img) = stick(MIB64);
        let start = s.layout.esp_first as usize;
        let esp = &img[start * SECTOR..(start + ESP_SECTORS as usize) * SECTOR];
        let fat = Fat { v: esp, fat_lba: 32, data_lba: 32 + 2 * 572 };
        let root = fat.cluster(2);
        assert_eq!(&root[0..11], b"TAMXOS ESP ");
        assert_eq!(root[11], FAT_ATTR_VOLUME);
        assert_eq!(u16_at(root, 24), FAT_DATE);
        let (attr, efi, size) = fat.find(2, b"EFI        ");
        assert_eq!((attr, efi, size), (FAT_ATTR_DIR, 3, 0));
        let ed = fat.cluster(efi);
        assert_eq!(&ed[0..11], b".          ");
        assert_eq!(u16_at(ed, 26), 3);
        assert_eq!(&ed[32..43], b"..         ");
        assert_eq!(u16_at(ed, 32 + 26), 0);
        let (attr, bootdir, _) = fat.find(efi, b"BOOT       ");
        assert_eq!((attr, bootdir), (FAT_ATTR_DIR, 4));
        let bd = fat.cluster(bootdir);
        assert_eq!(u16_at(bd, 26), 4);
        assert_eq!(u16_at(bd, 32 + 26), 3);
        let (attr, first, size) = fat.find(bootdir, b"BOOTX64 EFI");
        assert_eq!((attr, first, size), (FAT_ATTR_ARCHIVE, 5, 1500));
        let e = &bd[64..96];
        assert_eq!((u16_at(e, 16), u16_at(e, 18), u16_at(e, 24)), (FAT_DATE, FAT_DATE, FAT_DATE));
        assert_eq!(e[12], 0);
        assert!(bd[96..].iter().all(|&v| v == 0));
        let mut data = Vec::new();
        for c in fat.chain(first) {
            data.extend_from_slice(fat.cluster(c));
        }
        assert_eq!(data.len(), 3 * SECTOR);
        assert_eq!(&data[..1500], &loader()[..]);
        assert!(data[1500..].iter().all(|&v| v == 0));
    }

    #[test]
    fn esp_with_a_large_loader() {
        let big: Vec<u8> = (0..300_000u32).map(|i| (i % 241) as u8).collect();
        let v = esp_volume(1_000_000, ESP_SECTORS, &big, [1, 2, 3, 4]).unwrap();
        let fat = Fat { v: &v, fat_lba: 32, data_lba: 32 + 2 * 572 };
        let chain = fat.chain(5);
        assert_eq!(chain.len(), 586);
        assert_eq!(*chain.last().unwrap(), 590);
        let mut data = Vec::new();
        for c in chain {
            data.extend_from_slice(fat.cluster(c));
        }
        assert_eq!(&data[..big.len()], &big[..]);
        assert_eq!(u32_at(&v, 28), 1_000_000);
        assert_eq!(&v[67..71], &[1, 2, 3, 4]);
        let huge = vec![0u8; 72550 * SECTOR];
        assert!(esp_volume(0, ESP_SECTORS, &huge, [0; 4]).unwrap_err().contains("does not fit"));
    }

    #[test]
    fn regions_cover_only_written_parts() {
        let (s, img) = stick(MIB64);
        let l = s.layout;
        assert_eq!(img.len(), MIB64 as usize * SECTOR);
        assert_eq!(s.regions.len(), 3);
        assert_eq!((s.regions[0].0, s.regions[0].1.len()), (0, 8192 * SECTOR));
        assert_eq!((s.regions[1].0, s.regions[1].1.len()), (l.esp_first, ESP_SECTORS as usize * SECTOR));
        assert_eq!((s.regions[2].0, s.regions[2].1.len()), (MIB64 - 33, 33 * SECTOR));
        let between = &img[(l.esp_first + ESP_SECTORS) as usize * SECTOR..(MIB64 - 33) as usize * SECTOR];
        assert!(between.iter().all(|&b| b == 0));
    }

    #[test]
    fn bad_boot_images_are_refused() {
        let err = |b: &[u8], sectors: u64| build_stick(b, &loader(), sectors, &mut counting()).err().unwrap();
        let mut old = boot();
        old[SECTOR + 5] = 1;
        assert!(err(&old, MIB64).contains("old layout"));
        let mut table = boot();
        table[0x1BE] = 0x80;
        assert!(err(&table, MIB64).contains("0x1B8-0x1FD"));
        let mut nosig = boot();
        nosig[511] = 0;
        assert!(err(&nosig, MIB64).contains("stage 1"));
        let mut long = boot();
        long.resize(8192 * SECTOR, 0);
        assert!(err(&long, MIB64).contains("mode sector"));
        assert!(err(&boot(), min_sectors() - 1).contains("at least 43 MiB"));
    }

    #[test]
    fn random_bytes_differ() {
        let mut a = [0u8; 16];
        let mut b = [0u8; 16];
        random_bytes(&mut a);
        random_bytes(&mut b);
        assert_ne!(a, b);
        let mut odd = [0u8; 5];
        random_bytes(&mut odd);
    }

    const TEST_LOADER: &str = "bits 64\norg 0x1000\nefi_main:\n    xor eax, eax\n    ret\nalign 8\nkernel_offset: dq 0\nkernel_size: dq 0\nkernel_memory: dq 0\n";

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tamxlc-stick-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn manifest(dir: &Path, efi: bool) -> PathBuf {
        let boot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../boot");
        let slash = |p: PathBuf| p.to_string_lossy().replace('\\', "/");
        std::fs::write(dir.join("loader.asm"), TEST_LOADER).unwrap();
        let text = format!(
            "[image]\nout = \"t.img\"\nstage1 = \"{}\"\nstage2 = \"{}\"\nstage2_sectors = 8\n{}",
            slash(boot.join("stage1.asm")),
            slash(boot.join("stage2.asm")),
            if efi { "[efi]\nout = \"t.efi\"\nloader = \"loader.asm\"\n" } else { "" }
        );
        let path = dir.join("t.toml");
        std::fs::write(&path, text).unwrap();
        path
    }

    fn args(m: &Path, out: &Path, size: &str) -> Vec<String> {
        vec![
            m.to_string_lossy().to_string(),
            "--no-kernel".into(),
            "--size".into(),
            size.into(),
            "--out".into(),
            out.to_string_lossy().to_string(),
        ]
    }

    #[test]
    fn command_writes_the_stick() {
        let dir = scratch("cmd");
        let m = manifest(&dir, true);
        let out = dir.join("out");
        run_stick(&args(&m, &out, "43")).unwrap();
        let img = std::fs::read(out.join(STICK_NAME)).unwrap();
        assert_eq!(img.len(), 43 * 1024 * 1024);
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 1);
        let s0 = sector(&img, 0);
        assert!(s0[..0x1B8].windows(STAGE1_MSG.len()).any(|w| w == STAGE1_MSG));
        assert_eq!(s0[0x1BE + 4], 0xEE);
        assert_eq!(u32_at(s0, 0x1B0), 0);
        assert_eq!(u16_at(s0, 0x1B4), 8);
        assert!(header_valid(sector(&img, 1)));
        assert!(header_valid(sector(&img, 43 * 2048 - 1)));
        let l = layout(43 * 2048).unwrap();
        let esp = &img[l.esp_first as usize * SECTOR..];
        let fat = Fat { v: esp, fat_lba: 32, data_lba: 32 + 2 * 572 };
        let (_, efi, _) = fat.find(2, b"EFI        ");
        let (_, bootdir, _) = fat.find(efi, b"BOOT       ");
        let (_, first, size) = fat.find(bootdir, b"BOOTX64 EFI");
        assert_eq!(size, 0x200 + 0x1000);
        let data: Vec<u8> = fat.chain(first).iter().flat_map(|&c| fat.cluster(c).to_vec()).collect();
        assert_eq!(&data[0..2], b"MZ");
        assert_eq!(&data[0x200..0x203], &[0x31, 0xC0, 0xC3]);
        assert_eq!(&sector(&img, 8191)[..11], b"TAMXOS-SELF");
        run_stick(&args(&m, &out, "44")).unwrap();
        assert_eq!(std::fs::metadata(out.join(STICK_NAME)).unwrap().len(), 44 * 1024 * 1024);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn command_refuses_small_sizes_and_missing_efi() {
        let dir = scratch("refuse");
        let out = dir.join("out");
        let err = run_stick(&args(&manifest(&dir, true), &out, "42")).unwrap_err();
        assert!(err.contains("too small") && err.contains("at least 43 MiB"), "{}", err);
        assert!(!out.exists());
        let err = run_stick(&args(&manifest(&dir, false), &out, "64")).unwrap_err();
        assert!(err.contains("[efi]"), "{}", err);
        assert!(!out.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
