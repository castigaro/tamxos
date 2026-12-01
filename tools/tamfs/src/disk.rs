//! The disk under TamFS: the partition that holds it, the encrypted volume of `kernel/crypt.tmxl` and the newest record of its journal.

use crate::crypto;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

pub const SECTOR: u64 = 512;
pub const BLOCK: usize = 4096;
const BLOCK_SECTORS: u64 = 8;
const OLD_BASE: u64 = 8192;
const MAX_AREA: u64 = 0xFFFF_FFFF;
const HEADER_LEN: usize = 176;
const ENTRIES_PER_BLOCK: u64 = 64;

/// The type GUID of the TamFS partition, 54616D58-4F53-5446-5333-000000000001, as a GPT entry stores it.
const TAMFS_TYPE: [u8; 16] = [
    0x58, 0x6D, 0x61, 0x54, 0x53, 0x4F, 0x46, 0x54, 0x53, 0x33, 0, 0, 0, 0, 0, 1,
];

pub fn le16(b: &[u8], at: usize) -> u64 {
    u16::from_le_bytes([b[at], b[at + 1]]) as u64
}

pub fn le32(b: &[u8], at: usize) -> u64 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as u64
}

pub fn le64(b: &[u8], at: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(a)
}

/// Sectors of a disk image, a drive or a buffer.
pub trait Device {
    fn read(&mut self, sector: u64, buf: &mut [u8]) -> io::Result<()>;
    /// The sectors of the device, when it tells them.
    fn sectors(&mut self) -> Option<u64>;
}

pub struct FileDevice {
    file: File,
}

impl FileDevice {
    pub fn open(path: &str) -> io::Result<FileDevice> {
        Ok(FileDevice { file: File::open(path)? })
    }
}

impl Device for FileDevice {
    fn read(&mut self, sector: u64, buf: &mut [u8]) -> io::Result<()> {
        self.file.seek(SeekFrom::Start(sector * SECTOR))?;
        self.file.read_exact(buf)
    }

    fn sectors(&mut self) -> Option<u64> {
        match self.file.seek(SeekFrom::End(0)) {
            Ok(n) if n > 0 => Some(n / SECTOR),
            _ => None,
        }
    }
}

/// A disk in memory, for the tests.
pub struct MemDevice {
    pub bytes: Vec<u8>,
}

impl Device for MemDevice {
    fn read(&mut self, sector: u64, buf: &mut [u8]) -> io::Result<()> {
        let at = (sector * SECTOR) as usize;
        if at + buf.len() > self.bytes.len() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "past the end of the disk"));
        }
        buf.copy_from_slice(&self.bytes[at..at + buf.len()]);
        Ok(())
    }

    fn sectors(&mut self) -> Option<u64> {
        Some(self.bytes.len() as u64 / SECTOR)
    }
}

/// Where the file system's area lies: its first sector and its length.
#[derive(Debug, Clone)]
pub struct Layout {
    pub base: u64,
    pub sectors: u64,
    pub kind: &'static str,
}

/// Finds the TamFS area: the TamFS partition of a GPT disk, a bare file system or volume, or the old layout from sector 8192.
pub fn find_layout(dev: &mut dyn Device) -> Result<Layout, String> {
    let mut s = [0u8; SECTOR as usize];
    let size = dev.sectors();
    if dev.read(1, &mut s).is_ok() && &s[0..8] == b"EFI PART" {
        let entries = le64(&s, 72);
        let count = le32(&s, 80);
        let len = le32(&s, 84);
        if len < 128 || len > 4096 || count > 1024 {
            return Err("the GPT header is damaged".into());
        }
        let mut table = vec![0u8; (count * len).div_ceil(SECTOR) as usize * SECTOR as usize];
        dev.read(entries, &mut table).map_err(|e| format!("cannot read the GPT entries: {e}"))?;
        for i in 0..count as usize {
            let e = &table[i * len as usize..];
            if e[0..16] == TAMFS_TYPE {
                let first = le64(e, 32);
                let last = le64(e, 40);
                if last < first {
                    return Err("the TamFS partition is damaged".into());
                }
                return Ok(Layout { base: first, sectors: last - first + 1, kind: "TamFS partition of a GPT disk" });
            }
        }
        return Err("the GPT disk has no TamFS partition".into());
    }
    dev.read(0, &mut s).map_err(|e| format!("cannot read the disk: {e}"))?;
    let size = size.ok_or("the size of the disk is unknown and it has no GPT")?;
    if &s[0..7] == b"TAMFS00" || is_crypt_at(dev, 0, size) {
        return Ok(Layout { base: 0, sectors: size, kind: "file system image" });
    }
    if size <= OLD_BASE {
        return Err("the disk is too small for TamFS".into());
    }
    Ok(Layout { base: OLD_BASE, sectors: size - OLD_BASE, kind: "disk without a GPT, TamFS from sector 8192" })
}

fn area_of(sectors: u64) -> u64 {
    (sectors / BLOCK_SECTORS).min(MAX_AREA)
}

fn is_crypt_at(dev: &mut dyn Device, base: u64, sectors: u64) -> bool {
    let a = area_of(sectors);
    let mut s = [0u8; SECTOR as usize];
    a >= 2 && dev.read(base + (a - 1) * BLOCK_SECTORS, &mut s).is_ok() && &s[0..8] == b"TAMCRYPT"
}

/// The tag blocks of an area of a blocks, as `crypt_tags_for` counts them.
pub fn tags_for(a: u64) -> u64 {
    if a < 2 {
        return 0;
    }
    (a - 1 + ENTRIES_PER_BLOCK) / (ENTRIES_PER_BLOCK + 1)
}

pub struct Crypt {
    key: [u8; 32],
    tag_start: u64,
    pub volume: u64,
    pub progress: u64,
    pub iterations: u64,
    tags: HashMap<u64, Vec<u8>>,
}

/// The blocks the file system sees: plain or decrypted, with the newest journal record laid over them.
pub struct Volume {
    dev: Box<dyn Device>,
    pub layout: Layout,
    pub blocks: u64,
    pub crypt: Option<Crypt>,
    overlay: HashMap<u64, Vec<u8>>,
}

impl Volume {
    /// Opens the area; an encrypted one needs its passphrase.
    pub fn open(mut dev: Box<dyn Device>, layout: Layout, pass: Option<&[u8]>) -> Result<Volume, String> {
        let a = area_of(layout.sectors);
        if a < 2 {
            return Err("the TamFS area is too small".into());
        }
        let mut hdr = [0u8; SECTOR as usize];
        dev.read(layout.base + (a - 1) * BLOCK_SECTORS, &mut hdr).map_err(|e| format!("cannot read the disk: {e}"))?;
        let mut vol = Volume { dev, layout, blocks: a, crypt: None, overlay: HashMap::new() };
        if &hdr[0..8] == b"TAMCRYPT" {
            let pass = pass.ok_or("the disk is encrypted; give its passphrase with --passphrase-file or TAMFS_PASSPHRASE")?;
            vol.crypt = Some(unlock(&hdr, a, pass)?);
            vol.blocks = vol.crypt.as_ref().unwrap().volume;
        }
        Ok(vol)
    }

    fn raw_block(&mut self, n: u64) -> Result<Vec<u8>, String> {
        let mut b = vec![0u8; BLOCK];
        self.dev
            .read(self.layout.base + n * BLOCK_SECTORS, &mut b)
            .map_err(|e| format!("cannot read block {n}: {e}"))?;
        Ok(b)
    }

    /// Block n of the volume, decrypted when it is sealed; the journal's image when its newest record holds one.
    pub fn read_block(&mut self, n: u64) -> Result<Vec<u8>, String> {
        if let Some(b) = self.overlay.get(&n) {
            return Ok(b.clone());
        }
        if n >= self.blocks {
            return Err(format!("block {n} lies past the volume"));
        }
        if self.crypt.is_none() {
            return self.raw_block(n);
        }
        let (tag_start, progress) = {
            let c = self.crypt.as_ref().unwrap();
            (c.tag_start, c.progress)
        };
        let t = n / ENTRIES_PER_BLOCK;
        if !self.crypt.as_ref().unwrap().tags.contains_key(&t) {
            let tb = self.raw_block(tag_start + t)?;
            self.crypt.as_mut().unwrap().tags.insert(t, tb);
        }
        let mut raw = self.raw_block(n)?;
        let c = self.crypt.as_ref().unwrap();
        let e = &c.tags[&t][(n % ENTRIES_PER_BLOCK) as usize * 64..][..64];
        let counter = le64(e, 16);
        let prev = le64(e, 40);
        let blank = counter == 0 && e[0..16].iter().all(|&x| x == 0);
        // Blocks above the progress of an unfinished conversion are still plain unless they authenticate.
        if blank {
            if n >= progress {
                return Ok(raw);
            }
            return Ok(vec![0u8; BLOCK]);
        }
        if open_block(&c.key, n, counter, &e[0..16], &mut raw) {
            return Ok(raw);
        }
        if prev != 0 && open_block(&c.key, n, prev, &e[24..40], &mut raw) {
            return Ok(raw);
        }
        if n >= progress {
            return Ok(raw);
        }
        Err(format!("block {n} failed authentication"))
    }

    /// Lays the newest whole record of the journal of the superblock sb over its home blocks; whether one of them differed.
    pub fn journal_overlay(&mut self, sb: &[u8]) -> Result<bool, String> {
        let count = le64(sb, 8);
        let js = le64(sb, 56);
        let jb = le64(sb, 64);
        let mut pos = le64(sb, 72);
        let mut want = le64(sb, 80);
        if jb < 32 {
            return Ok(false);
        }
        let mut last: Option<(u64, u64)> = None;
        while pos + 2 <= jb {
            let d = self.read_block(js + pos)?;
            if &d[0..8] != b"TAMJDESC" || le64(&d, 8) != want {
                break;
            }
            let n = le64(&d, 16);
            if n == 0 || n > 126 || pos + n + 2 > jb {
                break;
            }
            let c = self.read_block(js + pos + n + 1)?;
            if &c[0..8] != b"TAMJCOMT" || le64(&c, 8) != want || le64(&c, 16) != n {
                break;
            }
            last = Some((pos, n));
            pos += n + 2;
            want += 1;
        }
        let Some((pos, n)) = last else { return Ok(false) };
        let d = self.read_block(js + pos)?;
        let c = self.read_block(js + pos + n + 1)?;
        let mut data = d[..24 + 8 * n as usize].to_vec();
        let mut images = Vec::new();
        for i in 0..n {
            let img = self.read_block(js + pos + 1 + i)?;
            data.extend_from_slice(&img);
            images.push(img);
        }
        if crypto::sha256(&data)[..] != c[24..56] {
            return Ok(false);
        }
        let mut homes = Vec::new();
        for i in 0..n as usize {
            let h = le64(&d, 24 + 8 * i);
            if h >= count || (h >= js && h < js + jb) {
                return Ok(false);
            }
            homes.push(h);
        }
        let mut differed = false;
        for (h, img) in homes.into_iter().zip(images) {
            if self.read_block(h)? != img {
                differed = true;
            }
            self.overlay.insert(h, img);
        }
        Ok(differed)
    }
}

fn nonce_of(n: u64, counter: u64) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    nonce[0..4].copy_from_slice(&(n as u32).to_le_bytes());
    nonce[4..12].copy_from_slice(&counter.to_le_bytes());
    nonce
}

fn open_block(key: &[u8; 32], n: u64, counter: u64, tag: &[u8], data: &mut [u8]) -> bool {
    let mut copy = data.to_vec();
    if crypto::aead_open(key, &nonce_of(n, counter), &n.to_le_bytes(), &mut copy, tag) {
        data.copy_from_slice(&copy);
        return true;
    }
    false
}

/// Seals block n with the master key and counter in place and gives its tag, as `crypt_seal_with` does.
pub fn seal_block(key: &[u8; 32], n: u64, counter: u64, data: &mut [u8]) -> [u8; 16] {
    crypto::aead_seal(key, &nonce_of(n, counter), &n.to_le_bytes(), data)
}

/// Checks the header sector of an area of a blocks, unwraps the master key with the passphrase and checks the header's MAC.
fn unlock(hdr: &[u8], a: u64, pass: &[u8]) -> Result<Crypt, String> {
    let volume = le64(hdr, 40);
    let tag_start = le64(hdr, 48);
    let tag_blocks = le64(hdr, 56);
    let iterations = le64(hdr, 24);
    let progress = le64(hdr, 144);
    let fields_ok = le32(hdr, 8) == 1
        && le32(hdr, 12) == 1
        && le32(hdr, 16) == 1
        && le32(hdr, 20) == 0
        && le32(hdr, 92) == 0
        && iterations > 0
        && iterations <= u32::MAX as u64
        && le64(hdr, 32) == a
        && tag_blocks == tags_for(a)
        && volume + tag_blocks + 1 == a
        && tag_start == volume
        && progress <= volume
        && hdr[HEADER_LEN..].iter().all(|&x| x == 0);
    if !fields_ok {
        return Err("the volume header does not fit the disk".into());
    }
    let mut kek = [0u8; 32];
    crypto::pbkdf2_sha256(pass, &hdr[64..80], iterations as u32, &mut kek);
    let mut key = [0u8; 32];
    key.copy_from_slice(&hdr[96..128]);
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&hdr[80..92]);
    if !crypto::aead_open(&kek, &nonce, &hdr[0..80], &mut key, &hdr[128..144]) {
        return Err("wrong passphrase".into());
    }
    let mut mac_nonce = [0xFFu8; 12];
    mac_nonce[4..12].copy_from_slice(&hdr[152..160]);
    if !crypto::aead_open(&key, &mac_nonce, &hdr[0..160], &mut [], &hdr[160..176]) {
        return Err("the volume header was changed".into());
    }
    Ok(Crypt { key, tag_start, volume, progress, iterations, tags: HashMap::new() })
}
