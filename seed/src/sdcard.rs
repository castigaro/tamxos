//! The `sdcard` command: writes the SD card of the Raspberry Pi 4 family (Pi 4 Model B, Pi 400), an MBR with a FAT32 boot partition holding the Pi's firmware, `config.txt` and the kernel image, and a blank TamFS partition of type 0x7F after it (M91a, ADR 0139), marked as the card's in its first sector and, with `--keys`, with a setup block for the first boot (M92, ADR 0140).

use std::path::{Path, PathBuf};

use crate::build;
use crate::image::SECTOR;
use crate::manifest::Manifest;
use crate::stick::random_bytes;

type R<T> = Result<T, String>;

pub const SD_NAME: &str = "tamxos-sd.img";
pub const DEFAULT_MIB: u64 = 1024;
const SECTORS_PER_MIB: u64 = 2048;
/// The boot partition starts at 4 MiB and holds 512 MiB, as on Raspberry Pi OS, enough for FAT32 with 4 KiB clusters.
pub const BOOT_FIRST: u64 = 8192;
pub const BOOT_SECTORS: u64 = 1048576;
pub const CLUSTER_SECTORS: u64 = 8;
/// The smallest TamFS partition behind it, 64 MiB.
pub const MIN_FS: u64 = 131072;
pub const TYPE_FAT32_LBA: u8 = 0x0C;
pub const TYPE_TAMFS: u8 = 0x7F;
const MBR_TABLE: usize = 0x1BE;
/// The mark in the first sector of the TamXOs partition by which the kernel takes the card as its root, with 0x55 0xAA at the sector's end.
pub const CARD_MARK: &[u8] = b"TAMXOS-CARD";
/// TamFS starts 8192 sectors into the TamXOs partition; the setup block lies 8 sectors into TamFS, as kernel/setupblock.tmxl reads it.
pub const FS_OFFSET: u64 = 8192;
pub const SETUP_OFFSET: u64 = 8;
pub const SETUP_BYTES: usize = 4096;
const MBR_SIGNATURE: usize = 0x1B8;

const FAT_RESERVED: u64 = 32;
const FAT_COPIES: u64 = 2;
const FAT_MIN_CLUSTERS: u64 = 65525;
const FAT_EOC: u32 = 0x0FFF_FFFF;
const FAT_MEDIA_ENTRY: u32 = 0x0FFF_FFF8;
const FAT_BACKUP_BOOT: u64 = 6;
const FAT_INFO_SECTOR: u64 = 1;
const FAT_DATE: u16 = 0x5C21;
const ATTR_VOLUME: u8 = 0x08;
const ATTR_DIR: u8 = 0x10;
const ATTR_ARCHIVE: u8 = 0x20;
const ATTR_LFN: u8 = 0x0F;
const LABEL: &[u8; 11] = b"TAMXOS BOOT";

/// The firmware files the card needs from the folder of `scripts/pi-firmware.ps1`, by their names on the card: the boot firmware with its licence, and the Bluetooth chips' patches with theirs (M125, ADR 0160).
pub const FIRMWARE: [&str; 8] = ["start4.elf", "fixup4.dat", "bcm2711-rpi-400.dtb", "bcm2711-rpi-4-b.dtb", "LICENCE.broadcom", "BCM4345C0.hcd", "BCM4345C5.hcd", "LICENSE.cypress"];

/// The firmware's configuration: the kernel in 64-bit mode at RAM + 2 MiB, the device tree at 1 MiB below it, out of the way of the kernel's bss, the mini UART on the header's pins 8 and 10 at 115200 baud while the PL011 goes to the radio's Bluetooth (M125, ADR 0159), no overscan, and HDMI even when the display was off at power on.
pub fn config_txt(kernel: &str) -> String {
    format!(
        "# TamXOs on the Raspberry Pi 4 family (Pi 4 Model B, Pi 400), written by tamxlc sdcard.\n\
         arm_64bit=1\n\
         kernel={}\n\
         kernel_address=0x200000\n\
         device_tree_address=0x100000\n\
         enable_uart=1\n\
         disable_overscan=1\n\
         hdmi_force_hotplug=1\n",
        kernel
    )
}

fn put16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// The 8.3 name of `name` when it is one already (upper case kept as written), else `None`.
fn short_name(name: &str) -> Option<[u8; 11]> {
    let (base, ext) = match name.rfind('.') {
        Some(i) => (&name[..i], &name[i + 1..]),
        None => (name, ""),
    };
    let ok = |s: &str| s.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_');
    if base.is_empty() || base.len() > 8 || ext.len() > 3 || !ok(base) || !ok(ext) {
        return None;
    }
    let mut n = [b' '; 11];
    n[..base.len()].copy_from_slice(base.as_bytes());
    n[8..8 + ext.len()].copy_from_slice(ext.as_bytes());
    Some(n)
}

/// The alias of a long name: its first six letters or digits in upper case, `~` and the number, and the first three of its extension.
fn alias(name: &str, number: usize) -> [u8; 11] {
    let (base, ext) = match name.rfind('.') {
        Some(i) => (&name[..i], &name[i + 1..]),
        None => (name, ""),
    };
    let keep = |s: &str, n: usize| s.bytes().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).take(n).collect::<Vec<u8>>();
    let tail = format!("~{}", number);
    let head = keep(base, 8 - tail.len());
    let mut n = [b' '; 11];
    n[..head.len()].copy_from_slice(&head);
    n[head.len()..head.len() + tail.len()].copy_from_slice(tail.as_bytes());
    let e = keep(ext, 3);
    n[8..8 + e.len()].copy_from_slice(&e);
    n
}

fn lfn_checksum(short: &[u8; 11]) -> u8 {
    short.iter().fold(0u8, |sum, &c| sum.rotate_right(1).wrapping_add(c))
}

fn dir_entry(name: &[u8; 11], attr: u8, cluster: u32, size: u32) -> [u8; 32] {
    let mut e = [0u8; 32];
    e[0..11].copy_from_slice(name);
    e[11] = attr;
    put16(&mut e, 16, FAT_DATE);
    put16(&mut e, 18, FAT_DATE);
    put16(&mut e, 20, (cluster >> 16) as u16);
    put16(&mut e, 24, FAT_DATE);
    put16(&mut e, 26, cluster as u16);
    put32(&mut e, 28, size);
    e
}

/// The entries of one file or folder: its long name in entries of 13 UCS-2 characters, last first, when it is no 8.3 name, then its short entry.
fn named_entries(name: &str, number: usize, attr: u8, cluster: u32, size: u32) -> Vec<[u8; 32]> {
    if let Some(s) = short_name(name) {
        return vec![dir_entry(&s, attr, cluster, size)];
    }
    let short = alias(name, number);
    let sum = lfn_checksum(&short);
    let mut chars: Vec<u16> = name.encode_utf16().collect();
    chars.push(0);
    while chars.len() % 13 != 0 {
        chars.push(0xFFFF);
    }
    let parts = chars.len() / 13;
    let mut out = Vec::new();
    for p in (0..parts).rev() {
        let mut e = [0u8; 32];
        e[0] = (p + 1) as u8 | if p + 1 == parts { 0x40 } else { 0 };
        e[11] = ATTR_LFN;
        e[13] = sum;
        let c = &chars[p * 13..p * 13 + 13];
        for (k, &at) in [1usize, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30].iter().enumerate() {
            put16(&mut e, at, c[k]);
        }
        out.push(e);
    }
    out.push(dir_entry(&short, attr, cluster, size));
    out
}

/// Takes the next `n` clusters, at least one, as one chain; the first of them.
fn take(next: &mut u32, clusters: u64, n: usize, fat: &mut [u32]) -> R<u32> {
    let n = n.max(1) as u32;
    if (*next + n) as u64 > clusters + 2 {
        return Err("the boot partition is too small for the files".to_string());
    }
    let first = *next;
    for k in 0..n {
        fat[(first + k) as usize] = if k + 1 < n { first + k + 1 } else { FAT_EOC };
    }
    *next += n;
    Ok(first)
}

/// A FAT32 volume of `sectors` sectors starting at `start` on its disk, with `CLUSTER_SECTORS` per cluster, holding `files` (a path of a name or a folder and a name) in the order given.
pub fn fat32_volume(start: u64, sectors: u64, files: &[(String, Vec<u8>)], serial: [u8; 4]) -> R<Vec<u8>> {
    let spc = CLUSTER_SECTORS;
    let fatsz = {
        let tmp2 = (256 * spc + FAT_COPIES) / 2;
        (sectors - FAT_RESERVED).div_ceil(tmp2)
    };
    let meta = FAT_RESERVED + FAT_COPIES * fatsz;
    let clusters = (sectors - meta) / spc;
    if clusters < FAT_MIN_CLUSTERS || fatsz * 128 < clusters + 2 {
        return Err(format!("a boot partition of {} sectors is no FAT32 volume", sectors));
    }
    let csize = (spc as usize) * SECTOR;
    let mut v = vec![0u8; sectors as usize * SECTOR];
    let mut fat = vec![0u32; (clusters + 2) as usize];
    fat[0] = FAT_MEDIA_ENTRY;
    fat[1] = FAT_EOC;
    let mut next: u32 = 2;
    // The root and each folder take as many clusters as their entries need.
    let mut folders: Vec<(String, Vec<[u8; 32]>)> = vec![(String::new(), vec![dir_entry(LABEL, ATTR_VOLUME, 0, 0)])];
    let mut data: Vec<(u32, &[u8])> = Vec::new();
    let mut aliases = 0usize;
    for (path, bytes) in files {
        let (folder, name) = match path.rfind('/') {
            Some(i) => (path[..i].to_string(), &path[i + 1..]),
            None => (String::new(), path.as_str()),
        };
        if !folders.iter().any(|(f, _)| *f == folder) {
            folders.push((folder.clone(), Vec::new()));
        }
        // An empty file has no cluster.
        let mut first = 0;
        if !bytes.is_empty() {
            first = take(&mut next, clusters, bytes.len().div_ceil(csize), &mut fat)?;
            data.push((first, bytes));
        }
        aliases += 1;
        let entries = named_entries(name, aliases, ATTR_ARCHIVE, first, bytes.len() as u32);
        folders.iter_mut().find(|(f, _)| *f == folder).unwrap().1.extend(entries);
    }
    let mut placed: Vec<(String, u32)> = Vec::new();
    let mut root_cluster = 0;
    let order: Vec<String> = folders.iter().map(|(f, _)| f.clone()).collect();
    for f in &order {
        let extra = if f.is_empty() { 1 + order.len() * 2 } else { 2 };
        let count = folders.iter().find(|(g, _)| g == f).unwrap().1.len() + extra;
        let first = take(&mut next, clusters, (count * 32).div_ceil(csize), &mut fat)?;
        if f.is_empty() {
            root_cluster = first;
        }
        placed.push((f.clone(), first));
    }
    let cluster_at = |c: u32| ((meta + (c as u64 - 2) * spc) as usize) * SECTOR;
    for (f, first) in &placed {
        let mut entries: Vec<[u8; 32]> = Vec::new();
        if f.is_empty() {
            entries.push(folders[0].1[0]);
            for (g, gc) in placed.iter().filter(|(g, _)| !g.is_empty()) {
                aliases += 1;
                entries.extend(named_entries(g, aliases, ATTR_DIR, *gc, 0));
            }
            entries.extend(folders[0].1[1..].iter().cloned());
        } else {
            entries.push(dir_entry(b".          ", ATTR_DIR, *first, 0));
            entries.push(dir_entry(b"..         ", ATTR_DIR, 0, 0));
            entries.extend(folders.iter().find(|(g, _)| g == f).unwrap().1.iter().cloned());
        }
        let at = cluster_at(*first);
        for (k, e) in entries.iter().enumerate() {
            v[at + k * 32..at + k * 32 + 32].copy_from_slice(e);
        }
    }
    for (first, bytes) in &data {
        let at = cluster_at(*first);
        v[at..at + bytes.len()].copy_from_slice(bytes);
    }

    let mut b = [0u8; SECTOR];
    b[0..3].copy_from_slice(&[0xEB, 0x58, 0x90]);
    b[3..11].copy_from_slice(b"TAMXOS  ");
    put16(&mut b, 11, SECTOR as u16);
    b[13] = spc as u8;
    put16(&mut b, 14, FAT_RESERVED as u16);
    b[16] = FAT_COPIES as u8;
    b[21] = 0xF8;
    put16(&mut b, 24, 63);
    put16(&mut b, 26, 255);
    put32(&mut b, 28, start as u32);
    put32(&mut b, 32, sectors as u32);
    put32(&mut b, 36, fatsz as u32);
    put32(&mut b, 44, root_cluster);
    put16(&mut b, 48, FAT_INFO_SECTOR as u16);
    put16(&mut b, 50, FAT_BACKUP_BOOT as u16);
    b[64] = 0x80;
    b[66] = 0x29;
    b[67..71].copy_from_slice(&serial);
    b[71..82].copy_from_slice(LABEL);
    b[82..90].copy_from_slice(b"FAT32   ");
    b[510] = 0x55;
    b[511] = 0xAA;
    let sec = |n: u64| n as usize * SECTOR;
    v[sec(0)..sec(1)].copy_from_slice(&b);
    v[sec(FAT_BACKUP_BOOT)..sec(FAT_BACKUP_BOOT + 1)].copy_from_slice(&b);
    let free = clusters + 2 - next as u64;
    for s in [FAT_INFO_SECTOR, FAT_BACKUP_BOOT + 1] {
        let at = sec(s);
        put32(&mut v[at..], 0, 0x4161_5252);
        put32(&mut v[at..], 484, 0x6141_7272);
        put32(&mut v[at..], 488, free as u32);
        put32(&mut v[at..], 492, next);
        put32(&mut v[at..], 508, 0xAA55_0000);
    }
    for k in 0..FAT_COPIES {
        let at = sec(FAT_RESERVED + k * fatsz);
        for (c, e) in fat.iter().enumerate() {
            put32(&mut v[at..], c * 4, *e);
        }
    }
    Ok(v)
}

/// The partition entry `i` of the MBR: its type, first sector and length.
fn put_partition(sector0: &mut [u8], i: usize, kind: u8, first: u64, count: u64) {
    let e = MBR_TABLE + i * 16;
    sector0[e..e + 16].fill(0);
    // CHS fields say "beyond the CHS range", as for any partition past 8 GiB's reach.
    sector0[e + 1..e + 4].copy_from_slice(&[0xFE, 0xFF, 0xFF]);
    sector0[e + 4] = kind;
    sector0[e + 5..e + 8].copy_from_slice(&[0xFE, 0xFF, 0xFF]);
    put32(sector0, e + 8, first as u32);
    put32(sector0, e + 12, count as u32);
}

/// Base64 with padding, for the keys of `authorized_keys`.
fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let v = chunk.iter().enumerate().fold(0u32, |a, (i, &b)| a | (b as u32) << (16 - 8 * i));
        for k in 0..4 {
            if k <= chunk.len() {
                out.push(ABC[(v >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The `authorized_keys` line of a raw Ed25519 public key in hex, as `TAMXOS_AUTHORIZED_KEY` holds it: the key in SSH's wire format, base64 (M94).
fn ed25519_line(hex: &str) -> R<String> {
    if hex.len() != 64 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("a key of TAMXOS_AUTHORIZED_KEY is not 64 hex digits".to_string());
    }
    let mut wire = Vec::new();
    wire.extend_from_slice(&11u32.to_be_bytes());
    wire.extend_from_slice(b"ssh-ed25519");
    wire.extend_from_slice(&32u32.to_be_bytes());
    for i in 0..32 {
        wire.push(u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap());
    }
    Ok(format!("ssh-ed25519 {}", base64(&wire)))
}

/// The setup block for the first boot from the values of a `.env`: tam with the password's hash string, no encryption, SSH open, the card's mark, the host key's seed and tam's keys when they are given; `None` without a password.
pub fn setup_block(env: &str) -> R<Option<Vec<u8>>> {
    let value = |key: &str| {
        env.lines()
            .map(str::trim)
            .find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix('=')))
            .map(|v| v.trim().to_string())
    };
    let hash = match value("TAMXOS_PASSWORD") {
        Some(h) if !h.is_empty() && h != "*" => h,
        _ => return Ok(None),
    };
    if !hash.starts_with("pbkdf2-sha256$") || hash.len() > 128 {
        return Err("TAMXOS_PASSWORD is no pbkdf2-sha256 hash string of at most 128 bytes".to_string());
    }
    let mut text = format!("TAMXOS-SETUP 1\nuser tam\nhash {}\nencrypt no\naccess 1\ncard yes\n", hash);
    if let Some(seed) = value("TAMXOS_HOST_SEED") {
        if seed.len() != 64 || !seed.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("TAMXOS_HOST_SEED is not 64 hex digits".to_string());
        }
        text.push_str(&format!("seed {}\n", seed));
    }
    if let Some(keys) = value("TAMXOS_AUTHORIZED_KEY") {
        for hex in keys.split_whitespace().filter(|k| k.bytes().any(|c| c != b'0')) {
            text.push_str(&format!("key {}\n", ed25519_line(hex)?));
        }
    }
    // The time zone, as `timezone` stores it in /etc/timezone, which the setup block's file lines carry (M95).
    if let Some(zone) = value("TAMXOS_TIMEZONE").filter(|z| !z.is_empty()) {
        if zone.len() > 64 || !zone.bytes().all(|c| c.is_ascii_alphanumeric() || b"/_+-:".contains(&c)) {
            return Err(format!("{} is no time zone", zone));
        }
        text.push_str(&format!("file /etc/timezone {}\n{}\n\n", zone.len() + 1, zone));
    }
    let mut block = text.into_bytes();
    block.resize(SETUP_BYTES, 0);
    Ok(Some(block))
}

/// The whole card of `sectors` sectors: the MBR with the boot partition and the TamFS partition, the boot partition's volume, the card's mark in the TamFS partition's first sector and the setup block when one is given; the rest of the TamFS partition stays zero, which the kernel takes as blank.
pub fn build_sd(files: &[(String, Vec<u8>)], sectors: u64, setup: Option<&[u8]>, random: &mut dyn FnMut(&mut [u8])) -> R<Vec<u8>> {
    if sectors < BOOT_FIRST + BOOT_SECTORS + MIN_FS || sectors > u32::MAX as u64 {
        return Err(format!("a card of {} sectors does not fit the boot partition and TamFS", sectors));
    }
    let mut serial = [0u8; 4];
    random(&mut serial);
    let volume = fat32_volume(BOOT_FIRST, BOOT_SECTORS, files, serial)?;
    let fs_part = BOOT_FIRST + BOOT_SECTORS;
    let setup_at = fs_part + FS_OFFSET + SETUP_OFFSET;
    let mut img = vec![0u8; (setup_at as usize) * SECTOR + SETUP_BYTES];
    let mut sig = [0u8; 4];
    random(&mut sig);
    img[MBR_SIGNATURE..MBR_SIGNATURE + 4].copy_from_slice(&sig);
    put_partition(&mut img, 0, TYPE_FAT32_LBA, BOOT_FIRST, BOOT_SECTORS);
    put_partition(&mut img, 1, TYPE_TAMFS, BOOT_FIRST + BOOT_SECTORS, sectors - BOOT_FIRST - BOOT_SECTORS);
    img[510] = 0x55;
    img[511] = 0xAA;
    let at = BOOT_FIRST as usize * SECTOR;
    img[at..at + volume.len()].copy_from_slice(&volume);
    let mark = fs_part as usize * SECTOR;
    img[mark..mark + CARD_MARK.len()].copy_from_slice(CARD_MARK);
    img[mark + 510] = 0x55;
    img[mark + 511] = 0xAA;
    if let Some(block) = setup {
        let s = setup_at as usize * SECTOR;
        img[s..s + block.len().min(SETUP_BYTES)].copy_from_slice(&block[..block.len().min(SETUP_BYTES)]);
    }
    Ok(img)
}

struct SdOptions {
    manifest: PathBuf,
    firmware: PathBuf,
    out_dir: PathBuf,
    mib: u64,
    keys: Option<PathBuf>,
    timezone: Option<String>,
}

fn parse_args(args: &[String]) -> R<SdOptions> {
    let mut manifest = None;
    let mut firmware = PathBuf::from("build/pi-firmware");
    let mut out_dir = PathBuf::from("build");
    let mut mib = DEFAULT_MIB;
    let mut keys = None;
    let mut timezone = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                out_dir = PathBuf::from(args.get(i).ok_or("--out needs a directory")?);
            }
            "--keys" => {
                i += 1;
                keys = Some(PathBuf::from(args.get(i).ok_or("--keys needs a .env file")?));
            }
            "--timezone" => {
                i += 1;
                timezone = Some(args.get(i).ok_or("--timezone needs a zone such as Europe/Berlin")?.clone());
            }
            "--firmware" => {
                i += 1;
                firmware = PathBuf::from(args.get(i).ok_or("--firmware needs a directory")?);
            }
            "--size" => {
                i += 1;
                let v = args.get(i).ok_or("--size needs a size in MiB")?;
                mib = v.parse::<u64>().map_err(|_| format!("--size takes a whole number of MiB, got {}", v))?;
            }
            other if manifest.is_none() => manifest = Some(PathBuf::from(other)),
            other => return Err(format!("unexpected argument {}", other)),
        }
        i += 1;
    }
    Ok(SdOptions { manifest: manifest.ok_or("sdcard needs a manifest path")?, firmware, out_dir, mib, keys, timezone })
}

/// The firmware files read from `dir`, by their names on the card.
pub fn read_firmware(dir: &Path) -> R<Vec<(String, Vec<u8>)>> {
    FIRMWARE
        .iter()
        .map(|name| {
            let path = dir.join(name);
            std::fs::read(&path)
                .map(|b| (name.to_string(), b))
                .map_err(|e| format!("cannot read {}: {} (run scripts/pi-firmware.ps1)", path.display(), e))
        })
        .collect()
}

pub fn run_sdcard(args: &[String]) -> R<()> {
    let opts = parse_args(args)?;
    let sectors = opts.mib.checked_mul(SECTORS_PER_MIB).ok_or_else(|| format!("--size {} MiB is too large", opts.mib))?;
    let m = Manifest::load(&opts.manifest)?;
    let mut files = read_firmware(&opts.firmware)?;
    let out = build::produce(&m, false)?;
    if out.loader_len == 0 {
        return Err("sdcard needs a manifest for aarch64".to_string());
    }
    files.insert(0, ("config.txt".to_string(), config_txt(&out.image_name).into_bytes()));
    files.push((out.image_name.clone(), out.image.clone()));
    let setup = match &opts.keys {
        Some(path) => {
            let mut env = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
            if let Some(zone) = &opts.timezone {
                env.push_str(&format!("\nTAMXOS_TIMEZONE={}\n", zone));
            }
            setup_block(&env)?
        }
        None => None,
    };
    let img = build_sd(&files, sectors, setup.as_deref(), &mut random_bytes)?;
    std::fs::create_dir_all(&opts.out_dir).map_err(|e| format!("cannot create {}: {}", opts.out_dir.display(), e))?;
    let path = opts.out_dir.join(SD_NAME);
    let mut f = std::fs::File::create(&path).map_err(|e| format!("cannot write {}: {}", path.display(), e))?;
    use std::io::Write;
    f.write_all(&img).map_err(|e| format!("cannot write {}: {}", path.display(), e))?;
    f.set_len(sectors * SECTOR as u64).map_err(|e| format!("cannot size {}: {}", path.display(), e))?;
    println!(
        "wrote {} (SD card of {} MiB: boot partition FAT32 {}-{} with config.txt, the firmware and {} of {} bytes, TamFS {}-{}{})",
        path.display(),
        opts.mib,
        BOOT_FIRST,
        BOOT_FIRST + BOOT_SECTORS - 1,
        out.image_name,
        out.image.len(),
        BOOT_FIRST + BOOT_SECTORS,
        sectors - 1,
        if setup.is_some() { ", setup block with tam's password" } else { "" }
    );
    Ok(())
}

/// Writes the files of a card's boot partition into `dir`, each at its path below it, for the Pi's start over the network (M91b, ADR 0141).
pub fn write_tree(dir: &Path, files: &[(String, Vec<u8>)]) -> R<()> {
    for (name, bytes) in files {
        let path = name.split('/').fold(dir.to_path_buf(), |p, part| p.join(part));
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {}", parent.display(), e))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("cannot write {}: {}", path.display(), e))?;
    }
    Ok(())
}

/// `tamxlc netboot <manifest> [--firmware <dir>] [--out <dir>]`: the boot partition's files as a folder, `build/pi-boot` by default, which `scripts/pi-tftp.ps1` serves.
pub fn run_netboot(args: &[String]) -> R<()> {
    let mut manifest = None;
    let mut firmware = PathBuf::from("build/pi-firmware");
    let mut out_dir = PathBuf::from("build/pi-boot");
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                out_dir = PathBuf::from(args.get(i).ok_or("--out needs a directory")?);
            }
            "--firmware" => {
                i += 1;
                firmware = PathBuf::from(args.get(i).ok_or("--firmware needs a directory")?);
            }
            other if manifest.is_none() => manifest = Some(PathBuf::from(other)),
            other => return Err(format!("unexpected argument {}", other)),
        }
        i += 1;
    }
    let m = Manifest::load(&manifest.ok_or("netboot needs a manifest path")?)?;
    let mut files = read_firmware(&firmware)?;
    let out = build::produce(&m, false)?;
    if out.loader_len == 0 {
        return Err("netboot needs a manifest for aarch64".to_string());
    }
    files.insert(0, ("config.txt".to_string(), config_txt(&out.image_name).into_bytes()));
    files.push((out.image_name.clone(), out.image.clone()));
    write_tree(&out_dir, &files)?;
    println!(
        "wrote {} (config.txt, the firmware and {} of {} bytes, for the Pi's start over the network)",
        out_dir.display(),
        out.image_name,
        out.image.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    /// A small FAT32 reader over the volume, as the Pi's firmware reads it: long names first, the files by their cluster chains.
    struct Vol<'a> {
        v: &'a [u8],
        spc: u64,
        meta: u64,
        fat_at: usize,
    }

    impl<'a> Vol<'a> {
        fn new(v: &'a [u8]) -> Vol<'a> {
            let spc = v[13] as u64;
            let reserved = u16_at(v, 14) as u64;
            let fatsz = u32_at(v, 36) as u64;
            Vol { v, spc, meta: reserved + 2 * fatsz, fat_at: reserved as usize * SECTOR }
        }
        fn chain(&self, first: u32) -> Vec<u8> {
            let mut out = Vec::new();
            let mut c = first;
            while c >= 2 && c < 0x0FFF_FFF8 {
                let at = ((self.meta + (c as u64 - 2) * self.spc) as usize) * SECTOR;
                out.extend_from_slice(&self.v[at..at + self.spc as usize * SECTOR]);
                c = u32_at(self.v, self.fat_at + c as usize * 4);
            }
            out
        }
        /// The entries of a folder as (long or short name, attributes, cluster, size).
        fn list(&self, first: u32) -> Vec<(String, u8, u32, u32)> {
            let d = self.chain(first);
            let mut out = Vec::new();
            let mut long: Vec<u16> = Vec::new();
            for e in d.chunks(32) {
                if e[0] == 0 {
                    break;
                }
                if e[11] == ATTR_LFN {
                    let mut part = Vec::new();
                    for at in [1usize, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30] {
                        part.push(u16_at(e, at));
                    }
                    part.extend(long);
                    long = part;
                    continue;
                }
                let name = if e[11] == ATTR_VOLUME {
                    String::from_utf8_lossy(&e[0..11]).trim_end().to_string()
                } else if long.is_empty() {
                    let base = String::from_utf8_lossy(&e[0..8]).trim_end().to_string();
                    let ext = String::from_utf8_lossy(&e[8..11]).trim_end().to_string();
                    if ext.is_empty() { base } else { format!("{}.{}", base, ext) }
                } else {
                    let end = long.iter().position(|&c| c == 0).unwrap_or(long.len());
                    String::from_utf16(&long[..end]).unwrap()
                };
                long.clear();
                let cluster = (u16_at(e, 20) as u32) << 16 | u16_at(e, 26) as u32;
                out.push((name, e[11], cluster, u32_at(e, 28)));
            }
            out
        }
    }

    fn files() -> Vec<(String, Vec<u8>)> {
        vec![
            ("config.txt".to_string(), config_txt("tamxos-pi.img").into_bytes()),
            ("start4.elf".to_string(), (0..10000u32).map(|i| i as u8).collect()),
            ("bcm2711-rpi-400.dtb".to_string(), vec![0xD0, 0x0D, 0xFE, 0xED]),
            ("LICENCE.broadcom".to_string(), b"licence".to_vec()),
            ("overlays/example.dtbo".to_string(), vec![7; 5000]),
            ("tamxos-pi.img".to_string(), vec![0x5A; 8193]),
        ]
    }

    #[test]
    fn the_card_has_the_boot_partition_and_a_blank_tamfs_partition() {
        let sectors = 1024 * 2048;
        let mut n = 0u8;
        let img = build_sd(&files(), sectors, None, &mut |b: &mut [u8]| {
            for x in b.iter_mut() {
                n = n.wrapping_add(1);
                *x = n;
            }
        })
        .unwrap();
        assert_eq!(&img[510..512], &[0x55, 0xAA]);
        assert_eq!(img[MBR_TABLE + 4], TYPE_FAT32_LBA);
        assert_eq!(u32_at(&img, MBR_TABLE + 8), BOOT_FIRST as u32);
        assert_eq!(u32_at(&img, MBR_TABLE + 12), BOOT_SECTORS as u32);
        assert_eq!(img[MBR_TABLE + 16 + 4], TYPE_TAMFS);
        assert_eq!(u32_at(&img, MBR_TABLE + 16 + 8), (BOOT_FIRST + BOOT_SECTORS) as u32);
        assert_eq!(u32_at(&img, MBR_TABLE + 16 + 12), (sectors - BOOT_FIRST - BOOT_SECTORS) as u32);
        assert_eq!(img[MBR_TABLE + 32 + 4], 0);
        let mark = ((BOOT_FIRST + BOOT_SECTORS) as usize) * SECTOR;
        assert_eq!(&img[mark..mark + 11], CARD_MARK);
        assert_eq!(&img[mark + 510..mark + 512], &[0x55, 0xAA]);
        assert!(img[mark + 512..].iter().all(|&b| b == 0));
        assert!(build_sd(&files(), BOOT_FIRST + BOOT_SECTORS + MIN_FS - 1, None, &mut |_: &mut [u8]| {}).is_err());
        let block = setup_block("TAMXOS_HOST_SEED=00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff\nTAMXOS_PASSWORD=pbkdf2-sha256$40000$c2FsdA$aGFzaA\n").unwrap().unwrap();
        let img = build_sd(&files(), sectors, Some(&block), &mut |_: &mut [u8]| {}).unwrap();
        let s = ((BOOT_FIRST + BOOT_SECTORS + FS_OFFSET + SETUP_OFFSET) as usize) * SECTOR;
        assert_eq!(&img[s..s + 4096], &block[..]);
        assert_eq!(img.len(), s + 4096);
    }

    #[test]
    fn the_boot_partition_is_fat32_with_long_names_the_firmware_finds() {
        let v = fat32_volume(BOOT_FIRST, BOOT_SECTORS, &files(), [1, 2, 3, 4]).unwrap();
        assert_eq!(&v[82..90], b"FAT32   ");
        assert_eq!(v[13], CLUSTER_SECTORS as u8);
        assert_eq!(u32_at(&v, 28), BOOT_FIRST as u32);
        assert_eq!(&v[FAT_BACKUP_BOOT as usize * SECTOR..FAT_BACKUP_BOOT as usize * SECTOR + 90], &v[0..90]);
        let vol = Vol::new(&v);
        let root = vol.list(u32_at(&v, 44));
        let names: Vec<&str> = root.iter().map(|(n, _, _, _)| n.as_str()).collect();
        assert_eq!(names, ["TAMXOS BOOT", "overlays", "config.txt", "start4.elf", "bcm2711-rpi-400.dtb", "LICENCE.broadcom", "tamxos-pi.img"]);
        for (name, bytes) in files() {
            let (folder, leaf) = match name.rfind('/') {
                Some(i) => (Some(&name[..i]), &name[i + 1..]),
                None => (None, name.as_str()),
            };
            let entries = match folder {
                Some(f) => {
                    let (_, attr, c, _) = root.iter().find(|(n, _, _, _)| n == f).unwrap();
                    assert_eq!(*attr, ATTR_DIR);
                    vol.list(*c)
                }
                None => root.clone(),
            };
            let (_, attr, c, size) = entries.iter().find(|(n, _, _, _)| n == leaf).unwrap();
            assert_eq!(*attr, ATTR_ARCHIVE);
            assert_eq!(*size as usize, bytes.len());
            assert_eq!(&vol.chain(*c)[..bytes.len()], &bytes[..], "{}", name);
        }
        let sub = vol.list(root[1].2);
        assert_eq!(sub[0].0, ".");
        assert_eq!(sub[1].0, "..");
    }

    #[test]
    fn the_setup_block_names_tam_and_the_seed() {
        let b = setup_block("# keys\nTAMXOS_HOST_SEED=00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff\nTAMXOS_PASSWORD=pbkdf2-sha256$40000$c2FsdA$aGFzaA\n").unwrap().unwrap();
        let text = String::from_utf8_lossy(&b[..b.iter().position(|&c| c == 0).unwrap()]).to_string();
        assert_eq!(text, "TAMXOS-SETUP 1\nuser tam\nhash pbkdf2-sha256$40000$c2FsdA$aGFzaA\nencrypt no\naccess 1\ncard yes\nseed 00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff\n");
        let z = setup_block("TAMXOS_PASSWORD=pbkdf2-sha256$40000$c2FsdA$aGFzaA\nTAMXOS_TIMEZONE=Europe/Berlin\n").unwrap().unwrap();
        let ztext = String::from_utf8_lossy(&z[..z.iter().position(|&c| c == 0).unwrap()]).to_string();
        assert!(ztext.ends_with("card yes\nfile /etc/timezone 14\nEurope/Berlin\n\n"), "{}", ztext);
        assert!(setup_block("TAMXOS_PASSWORD=pbkdf2-sha256$1$a$b\nTAMXOS_TIMEZONE=Europe/Ber lin\n").is_err());
        let k = setup_block("TAMXOS_PASSWORD=pbkdf2-sha256$40000$c2FsdA$aGFzaA\nTAMXOS_AUTHORIZED_KEY=0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20 0000000000000000000000000000000000000000000000000000000000000000\n").unwrap().unwrap();
        let ktext = String::from_utf8_lossy(&k[..k.iter().position(|&c| c == 0).unwrap()]).to_string();
        assert!(ktext.ends_with("card yes\nkey ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8g\n"), "{}", ktext);
        assert!(setup_block("TAMXOS_PASSWORD=pbkdf2-sha256$1$a$b\nTAMXOS_AUTHORIZED_KEY=12\n").is_err());
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(b.len(), SETUP_BYTES);
        assert!(setup_block("TAMXOS_PASSWORD=*\n").unwrap().is_none());
        assert!(setup_block("TAMXOS_HOST_SEED=00\n").unwrap().is_none());
        assert!(setup_block("TAMXOS_PASSWORD=plain\n").is_err());
        assert!(setup_block("TAMXOS_PASSWORD=pbkdf2-sha256$1$a$b\nTAMXOS_HOST_SEED=xyz\n").is_err());
    }

    #[test]
    fn the_tree_holds_every_file_at_its_path() {
        let dir = std::env::temp_dir().join(format!("tamxlc-netboot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_tree(&dir, &files()).unwrap();
        for (name, bytes) in files() {
            assert_eq!(std::fs::read(dir.join(name.replace('/', std::path::MAIN_SEPARATOR_STR))).unwrap(), bytes, "{}", name);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn short_names_and_aliases() {
        assert_eq!(short_name("CONFIG.TXT"), Some(*b"CONFIG  TXT"));
        assert_eq!(short_name("config.txt"), None);
        assert_eq!(&alias("bcm2711-rpi-400.dtb", 3), b"BCM271~3DTB");
        assert_eq!(&alias("LICENCE.broadcom", 12), b"LICEN~12BRO");
        assert_eq!(named_entries("start4.elf", 1, ATTR_ARCHIVE, 5, 9).len(), 2);
        assert_eq!(named_entries("bcm2711-rpi-400.dtb", 2, ATTR_ARCHIVE, 5, 9).len(), 3);
        assert!(config_txt("tamxos-pi.img").contains("\nkernel=tamxos-pi.img\nkernel_address=0x200000\ndevice_tree_address=0x100000\n"));
        assert!(config_txt("tamxos-pi.img").ends_with("\nhdmi_force_hotplug=1\n"));
        // The same text as variant 0 of kernel/bt/piconf.tmxl, which kernel/bt/tests/piconf_test.tmxl checks, so the kernel knows its card's file.
        assert_eq!(config_txt("tamxos-pi.img"), "# TamXOs on the Raspberry Pi 4 family (Pi 4 Model B, Pi 400), written by tamxlc sdcard.\narm_64bit=1\nkernel=tamxos-pi.img\nkernel_address=0x200000\ndevice_tree_address=0x100000\nenable_uart=1\ndisable_overscan=1\nhdmi_force_hotplug=1\n");
        assert!(!config_txt("tamxos-pi.img").contains("disable-bt"));
    }
}
