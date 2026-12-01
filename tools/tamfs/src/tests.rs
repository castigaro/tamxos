//! Disks built by the layout of `docs/kernel/tamfs.md`: plain, inside a GPT, with a journal record and in an encrypted volume.

use crate::crypto;
use crate::disk::{self, find_layout, Device, MemDevice, Volume, BLOCK};
use crate::fs::{Fs, KIND_DIR, KIND_FILE};
use std::collections::HashMap;

const TABLE_BLOCKS: u64 = 4;
const JOURNAL: u64 = 32;

/// A TamFS 3 file system of count blocks being built in memory.
struct Img {
    b: Vec<u8>,
    count: u64,
    next: u64,
    table: u64,
    journal: u64,
    inodes: Vec<[u8; 128]>,
    dirs: HashMap<u32, Vec<u8>>,
    used: Vec<bool>,
}

fn put16(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 2].copy_from_slice(&(v as u16).to_le_bytes());
}

fn put32(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
}

fn put64(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

impl Img {
    fn new(count: u64) -> Img {
        let bitmap = count.div_ceil(32768);
        let data = 1 + bitmap;
        let mut img = Img {
            b: vec![0u8; count as usize * BLOCK],
            count,
            next: data + TABLE_BLOCKS + JOURNAL,
            table: data,
            journal: data + TABLE_BLOCKS,
            inodes: vec![[0u8; 128]; (TABLE_BLOCKS * 32) as usize],
            dirs: HashMap::new(),
            used: vec![false; count as usize],
        };
        for i in 0..img.next {
            img.used[i as usize] = true;
        }
        let root = &mut img.inodes[1];
        root[0] = KIND_DIR;
        root[1] = 0o75;
        put32(root, 4, 1);
        put32(root, 24, 1);
        img.dirs.insert(1, Vec::new());
        img
    }

    fn block(&mut self, n: u64) -> &mut [u8] {
        &mut self.b[n as usize * BLOCK..(n as usize + 1) * BLOCK]
    }

    fn alloc(&mut self) -> u64 {
        let n = self.next;
        self.next += 1;
        self.used[n as usize] = true;
        n
    }

    fn new_inode(&mut self, kind: u8, parent: u32) -> u32 {
        let n = (2..self.inodes.len()).find(|&i| self.inodes[i][0] == 0).unwrap() as u32;
        let i = &mut self.inodes[n as usize];
        i[0] = kind;
        i[1] = if kind == KIND_DIR { 0o75 } else { 0o64 };
        put32(i, 4, 1);
        put32(i, 24, parent as u64);
        n
    }

    /// Gives inode n its extents, the ninth and later in an indirect block.
    fn set_extents(&mut self, n: u32, ext: &[(u64, u64, u64)], size: u64) {
        let ind = if ext.len() > 8 { self.alloc() } else { 0 };
        if ind != 0 {
            for (k, e) in ext[8..].iter().enumerate() {
                let b = self.block(ind);
                put32(b, 12 * k, e.0);
                put32(b, 12 * k + 4, e.1);
                put32(b, 12 * k + 8, e.2);
            }
        }
        let i = &mut self.inodes[n as usize];
        put16(i, 2, ext.len() as u64);
        put64(i, 8, size);
        put32(i, 28, ind);
        for (k, e) in ext.iter().take(8).enumerate() {
            put32(i, 32 + 12 * k, e.0);
            put32(i, 32 + 12 * k + 4, e.1);
            put32(i, 32 + 12 * k + 8, e.2);
        }
    }

    /// Writes data as the content of inode n, in one run, or with a free block after each block when apart.
    fn write(&mut self, n: u32, data: &[u8], apart: bool) {
        let mut ext: Vec<(u64, u64, u64)> = Vec::new();
        for (k, chunk) in data.chunks(BLOCK).enumerate() {
            let b = self.alloc();
            if apart {
                self.next += 1;
            }
            self.block(b)[..chunk.len()].copy_from_slice(chunk);
            match ext.last_mut() {
                Some(e) if e.1 + e.2 == b => e.2 += 1,
                _ => ext.push((k as u64, b, 1)),
            }
        }
        self.set_extents(n, &ext, data.len() as u64);
    }

    fn entry(&mut self, dir: u32, child: u32, kind: u8, name: &[u8]) {
        let d = self.dirs.get_mut(&dir).unwrap();
        let mut e = [0u8; 64];
        put32(&mut e, 0, child as u64);
        e[4] = kind;
        e[5] = name.len() as u8;
        e[6..6 + name.len()].copy_from_slice(name);
        d.extend_from_slice(&e);
    }

    fn mkdir(&mut self, dir: u32, name: &str) -> u32 {
        let n = self.new_inode(KIND_DIR, dir);
        self.dirs.insert(n, Vec::new());
        self.entry(dir, n, KIND_DIR, name.as_bytes());
        n
    }

    fn file(&mut self, dir: u32, name: &[u8], data: &[u8], apart: bool) -> u32 {
        let n = self.new_inode(KIND_FILE, dir);
        self.write(n, data, apart);
        self.entry(dir, n, KIND_FILE, name);
        n
    }

    /// Writes the directories, the inode table, the bitmap and the superblock.
    fn finish(mut self) -> Vec<u8> {
        let mut dirs: Vec<(u32, Vec<u8>)> = self.dirs.drain().collect();
        dirs.sort_by_key(|d| d.0);
        for (n, data) in dirs {
            self.write(n, &data, false);
        }
        for (k, i) in self.inodes.clone().iter().enumerate() {
            let at = self.table as usize * BLOCK + k * 128;
            self.b[at..at + 128].copy_from_slice(i);
        }
        let used = self.used.clone();
        for (n, &u) in used.iter().enumerate() {
            if u {
                let at = BLOCK + n / 8;
                self.b[at] |= 1 << (n % 8);
            }
        }
        let count = self.count;
        let (table, journal) = (self.table, self.journal);
        let bitmap = count.div_ceil(32768);
        let s = self.block(0);
        s[0..8].copy_from_slice(b"TAMFS003");
        put64(s, 8, count);
        put64(s, 16, 1);
        put64(s, 24, bitmap);
        put64(s, 32, 1 + bitmap);
        put64(s, 40, 1);
        put64(s, 48, 7);
        put64(s, 56, journal);
        put64(s, 64, JOURNAL);
        put64(s, 72, 0);
        put64(s, 80, 1);
        let t = &mut s[128..256];
        t[0] = KIND_FILE;
        put16(t, 2, 1);
        put64(t, 8, TABLE_BLOCKS * BLOCK as u64);
        put32(t, 32, 0);
        put32(t, 36, table);
        put32(t, 40, TABLE_BLOCKS);
        self.b
    }
}

/// The test tree: a text, a file over many blocks in 20 pieces, a subdirectory with a name in UTF-8, and an empty directory.
fn sample(count: u64) -> (Vec<u8>, Vec<u8>) {
    let mut img = Img::new(count);
    let big: Vec<u8> = (0..20 * BLOCK + 123).map(|i| (i * 7 + i / 4096) as u8).collect();
    img.file(1, b"hello.txt", b"hello tamfs\n", false);
    img.file(1, b"big.bin", &big, true);
    let docs = img.mkdir(1, "Dokumente");
    img.file(docs, "Grüße.txt".as_bytes(), b"umlauts\n", false);
    img.mkdir(docs, "leer");
    (img.finish(), big)
}

fn open(bytes: Vec<u8>, pass: Option<&[u8]>) -> Result<Fs, String> {
    let mut dev = MemDevice { bytes };
    let layout = find_layout(&mut dev)?;
    let vol = Volume::open(Box::new(dev), layout, pass)?;
    Fs::open(vol)
}

fn read(fs: &mut Fs, path: &str) -> Vec<u8> {
    let (_, ino) = fs.lookup(path).unwrap();
    fs.read_all(&ino).unwrap()
}

#[test]
fn reads_a_plain_file_system() {
    let (bytes, big) = sample(256);
    let mut fs = open(bytes, None).unwrap();
    assert_eq!(read(&mut fs, "/hello.txt"), b"hello tamfs\n");
    assert_eq!(read(&mut fs, "big.bin"), big);
    assert_eq!(read(&mut fs, "/Dokumente/../Dokumente/Grüße.txt"), b"umlauts\n");
    let (_, docs) = fs.lookup("/Dokumente").unwrap();
    let names: Vec<String> = fs.entries(&docs).unwrap().iter().map(|e| String::from_utf8_lossy(&e.name).into_owned()).collect();
    assert_eq!(names, ["Grüße.txt", "leer"]);
    assert!(fs.lookup("/nothing").is_err());
    assert!(fs.lookup("/hello.txt/x").is_err());
    assert_eq!(fs.check().unwrap(), Vec::<String>::new());
    assert!(!fs.replayed);
}

#[test]
fn check_finds_a_block_marked_free() {
    let (mut bytes, _) = sample(256);
    let mut fs = open(bytes.clone(), None).unwrap();
    let (_, ino) = fs.lookup("/hello.txt").unwrap();
    let start = fs.extents(&ino).unwrap()[0].1 as usize;
    bytes[BLOCK + start / 8] &= !(1 << (start % 8));
    let mut fs = open(bytes, None).unwrap();
    let faults = fs.check().unwrap();
    assert_eq!(faults, [format!("block {start} is used but free in the bitmap")]);
}

#[test]
fn finds_the_partition_of_a_gpt_disk() {
    let (fsb, _) = sample(256);
    let first = 2048u64;
    let mut disk = vec![0u8; (first as usize + fsb.len() / 512 + 64) * 512];
    disk[first as usize * 512..first as usize * 512 + fsb.len()].copy_from_slice(&fsb);
    let h = &mut disk[512..1024];
    h[0..8].copy_from_slice(b"EFI PART");
    put64(h, 72, 2);
    put32(h, 80, 128);
    put32(h, 84, 128);
    // The second entry is the TamFS partition, after an ESP-like one.
    let e = &mut disk[1024 + 128..1024 + 256];
    e[0..16].copy_from_slice(&[0x58, 0x6D, 0x61, 0x54, 0x53, 0x4F, 0x46, 0x54, 0x53, 0x33, 0, 0, 0, 0, 0, 1]);
    put64(e, 32, first);
    put64(e, 40, first + fsb.len() as u64 / 512 - 1);
    disk[1024] = 0x28;
    let mut dev = MemDevice { bytes: disk.clone() };
    let l = find_layout(&mut dev).unwrap();
    assert_eq!((l.base, l.sectors), (first, fsb.len() as u64 / 512));
    let mut fs = open(disk, None).unwrap();
    assert_eq!(read(&mut fs, "/hello.txt"), b"hello tamfs\n");
}

/// Appends a journal record with seq 1 at the head that gives the home block a new image; with broken, its checksum is wrong.
fn with_record(bytes: &mut [u8], home: u64, image: &[u8], broken: bool) {
    let js = disk::le64(bytes, 56) as usize;
    let mut d = vec![0u8; BLOCK];
    d[0..8].copy_from_slice(b"TAMJDESC");
    put64(&mut d, 8, 1);
    put64(&mut d, 16, 1);
    put64(&mut d, 24, home);
    let mut data = d[..32].to_vec();
    data.extend_from_slice(image);
    let mut c = vec![0u8; BLOCK];
    c[0..8].copy_from_slice(b"TAMJCOMT");
    put64(&mut c, 8, 1);
    put64(&mut c, 16, 1);
    let mut sum = crypto::sha256(&data);
    if broken {
        sum[0] ^= 1;
    }
    c[24..56].copy_from_slice(&sum);
    bytes[js * BLOCK..(js + 1) * BLOCK].copy_from_slice(&d);
    bytes[(js + 1) * BLOCK..(js + 2) * BLOCK].copy_from_slice(image);
    bytes[(js + 2) * BLOCK..(js + 3) * BLOCK].copy_from_slice(&c);
}

#[test]
fn replays_the_newest_journal_record() {
    let (bytes, _) = sample(256);
    let mut fs = open(bytes.clone(), None).unwrap();
    let (_, ino) = fs.lookup("/hello.txt").unwrap();
    let home = fs.extents(&ino).unwrap()[0].1 as u64;
    let mut image = vec![0u8; BLOCK];
    image[..12].copy_from_slice(b"HELLO TAMFS\n");
    let mut good = bytes.clone();
    with_record(&mut good, home, &image, false);
    let mut fs = open(good, None).unwrap();
    assert!(fs.replayed);
    assert_eq!(read(&mut fs, "/hello.txt"), b"HELLO TAMFS\n");
    let mut bad = bytes;
    with_record(&mut bad, home, &image, true);
    let mut fs = open(bad, None).unwrap();
    assert!(!fs.replayed);
    assert_eq!(read(&mut fs, "/hello.txt"), b"hello tamfs\n");
}

/// Puts the file system of v blocks into an encrypted area of a blocks as `crypt_create` lays it out; zero blocks stay never written.
fn encrypt(fsb: &[u8], a: u64, pass: &[u8], sealed_up_to: u64) -> Vec<u8> {
    let t = disk::tags_for(a);
    let v = a - 1 - t;
    assert!(fsb.len() as u64 <= v * BLOCK as u64);
    let key: [u8; 32] = std::array::from_fn(|i| 0x40 + i as u8);
    let mut out = vec![0u8; a as usize * BLOCK];
    for n in 0..v {
        let at = n as usize * BLOCK;
        let mut blk = if at < fsb.len() { fsb[at..at + BLOCK].to_vec() } else { vec![0u8; BLOCK] };
        if blk.iter().all(|&x| x == 0) {
            continue;
        }
        if n < sealed_up_to {
            let tag = disk::seal_block(&key, n, 1, &mut blk);
            let e = (v + n / 64) as usize * BLOCK + (n % 64) as usize * 64;
            out[e..e + 16].copy_from_slice(&tag);
            put64(&mut out, e + 16, 1);
        }
        out[at..at + BLOCK].copy_from_slice(&blk);
    }
    let h = &mut out[(a - 1) as usize * BLOCK..(a - 1) as usize * BLOCK + 512];
    h[0..8].copy_from_slice(b"TAMCRYPT");
    put32(h, 8, 1);
    put32(h, 12, 1);
    put32(h, 16, 1);
    put64(h, 24, 3);
    put64(h, 32, a);
    put64(h, 40, v);
    put64(h, 48, v);
    put64(h, 56, t);
    for i in 0..16 {
        h[64 + i] = i as u8;
    }
    for i in 0..12 {
        h[80 + i] = 0xA0 + i as u8;
    }
    put64(h, 144, sealed_up_to.min(v));
    put64(h, 152, 5);
    let mut kek = [0u8; 32];
    crypto::pbkdf2_sha256(pass, &h[64..80].to_vec(), 3, &mut kek);
    let mut wrapped = key;
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&h[80..92]);
    let tag = crypto::aead_seal(&kek, &nonce, &h[0..80].to_vec(), &mut wrapped);
    h[96..128].copy_from_slice(&wrapped);
    h[128..144].copy_from_slice(&tag);
    let mut mac_nonce = [0xFFu8; 12];
    mac_nonce[4..12].copy_from_slice(&5u64.to_le_bytes());
    let mac = crypto::aead_seal(&key, &mac_nonce, &h[0..160].to_vec(), &mut []);
    h[160..176].copy_from_slice(&mac);
    out
}

#[test]
fn reads_an_encrypted_volume() {
    let a = 300;
    let v = a - 1 - disk::tags_for(a);
    let (fsb, big) = sample(v);
    let disk = encrypt(&fsb, a, b"right horse", v);
    let mut fs = open(disk.clone(), Some(b"right horse")).unwrap();
    assert_eq!(fs.vol.blocks, v);
    assert_eq!(read(&mut fs, "/big.bin"), big);
    assert_eq!(fs.check().unwrap(), Vec::<String>::new());
    assert_eq!(open(disk.clone(), Some(b"wrong horse")).err().unwrap(), "wrong passphrase");
    assert!(open(disk.clone(), None).err().unwrap().contains("encrypted"));
    // A flipped bit in a sealed block fails, and a changed header field too.
    let mut fs = open(disk.clone(), Some(b"right horse")).unwrap();
    let (_, ino) = fs.lookup("/hello.txt").unwrap();
    let home = fs.extents(&ino).unwrap()[0].1 as usize;
    let mut flipped = disk.clone();
    flipped[home * BLOCK + 3] ^= 4;
    let mut fs = open(flipped, Some(b"right horse")).unwrap();
    let (_, ino) = fs.lookup("/hello.txt").unwrap();
    assert!(fs.read_all(&ino).err().unwrap().contains("failed authentication"));
    let mut changed = disk;
    changed[(a as usize - 1) * BLOCK + 152] ^= 1;
    assert_eq!(open(changed, Some(b"right horse")).err().unwrap(), "the volume header was changed");
}

#[test]
fn reads_a_volume_in_the_middle_of_its_conversion() {
    let a = 300;
    let v = a - 1 - disk::tags_for(a);
    let (fsb, big) = sample(v);
    let disk = encrypt(&fsb, a, b"pass", 40);
    let mut fs = open(disk, Some(b"pass")).unwrap();
    assert_eq!(read(&mut fs, "/big.bin"), big);
    assert_eq!(read(&mut fs, "/Dokumente/Grüße.txt"), b"umlauts\n");
}

#[test]
fn names_for_this_system() {
    let (n, changed) = crate::host_name(b"plain.txt");
    assert_eq!((n.as_str(), changed), ("plain.txt", false));
    let (n, changed) = crate::host_name(b"a\xffb");
    assert!(changed && n.contains('_'));
    if cfg!(windows) {
        assert_eq!(crate::host_name(b"a:b?.").0, "a_b__");
    }
}

#[test]
fn a_device_past_its_end_fails() {
    let mut dev = MemDevice { bytes: vec![0u8; 1024] };
    let mut b = [0u8; 512];
    assert!(dev.read(2, &mut b).is_err());
    assert!(find_layout(&mut dev).is_err());
}

/// A FUSE request: the 40-byte header with the opcode, the unique id and the node, then the body.
fn fuse_req(op: u32, unique: u64, node: u64, body: &[u8]) -> Vec<u8> {
    let mut v = vec![0u8; 40];
    put32(&mut v, 0, (40 + body.len()) as u64);
    put32(&mut v, 4, op as u64);
    put64(&mut v, 8, unique);
    put64(&mut v, 16, node);
    v.extend_from_slice(body);
    v
}

/// Sends a request and returns the answer's error and payload, None when no answer came.
fn fuse_ask(srv: &mut crate::fuse::Server, op: u32, node: u64, body: &[u8]) -> Option<(i32, Vec<u8>)> {
    let raw = fuse_req(op, 77, node, body);
    let req = crate::fuse::Request::parse(&raw).unwrap();
    let out = srv.handle(&req)?;
    assert_eq!(disk::le32(&out, 0) as usize, out.len());
    assert_eq!(disk::le64(&out, 8), 77);
    Some((disk::le32(&out, 4) as u32 as i32, out[16..].to_vec()))
}

/// The body of a read or readdir request: handle, offset, size.
fn fuse_read_body(offset: u64, size: u32) -> Vec<u8> {
    let mut v = vec![0u8; 40];
    put64(&mut v, 8, offset);
    put32(&mut v, 16, size as u64);
    v
}

/// The names of a readdir answer with their inode numbers.
fn fuse_names(data: &[u8]) -> Vec<(u64, String)> {
    let mut v = Vec::new();
    let mut at = 0;
    while at + 24 <= data.len() {
        let ino = disk::le64(data, at);
        let len = disk::le32(data, at + 16) as usize;
        v.push((ino, String::from_utf8_lossy(&data[at + 24..at + 24 + len]).into_owned()));
        at += (24 + len).div_ceil(8) * 8;
    }
    v
}

#[test]
fn answers_fuse_requests() {
    let (bytes, big) = sample(256);
    let fs = open(bytes, None).unwrap();
    let mut srv = crate::fuse::Server::new(fs, 1000, 1000);
    // INIT: version 7 with the kernel's minor up to 31 and the full answer of 64 bytes, the old one of 24 below 23.
    let mut init = Vec::new();
    for x in [7u32, 38, 131072, 0] {
        init.extend_from_slice(&x.to_le_bytes());
    }
    let (e, p) = fuse_ask(&mut srv, 26, 0, &init).unwrap();
    assert_eq!((e, p.len(), disk::le32(&p, 0), disk::le32(&p, 4), disk::le32(&p, 20)), (0, 64, 7, 31, 131072));
    init[4..8].copy_from_slice(&19u32.to_le_bytes());
    let (_, p) = fuse_ask(&mut srv, 26, 0, &init).unwrap();
    assert_eq!((p.len(), disk::le32(&p, 4)), (24, 19));
    // LOOKUP and GETATTR: the inode number as node, the size, a read-only mode, the mounting user.
    let (e, p) = fuse_ask(&mut srv, 1, 1, b"big.bin\0").unwrap();
    assert_eq!(e, 0);
    let node = disk::le64(&p, 0);
    let attr = &p[40..];
    assert_eq!((disk::le64(attr, 0), disk::le64(attr, 8)), (node, big.len() as u64));
    let mode = disk::le32(attr, 60);
    assert_eq!((mode & 0o170000, mode & 0o222), (0o100000, 0));
    assert_eq!((disk::le32(attr, 68), disk::le32(attr, 72)), (1000, 1000));
    assert_eq!(fuse_ask(&mut srv, 1, 1, b"nothing\0").unwrap().0, -2);
    let (e, p) = fuse_ask(&mut srv, 3, 1, &[0u8; 16]).unwrap();
    assert_eq!((e, disk::le32(&p[16..], 60) & 0o170000), (0, 0o040000));
    // OPEN for reading, refused for writing; READ across block borders and past the end.
    assert_eq!(fuse_ask(&mut srv, 14, node, &[0u8; 8]).unwrap().0, 0);
    assert_eq!(fuse_ask(&mut srv, 14, node, &[2, 0, 0, 0, 0, 0, 0, 0]).unwrap().0, -30);
    assert_eq!(fuse_ask(&mut srv, 14, 1, &[0u8; 8]).unwrap().0, -21);
    let (e, p) = fuse_ask(&mut srv, 15, node, &fuse_read_body(4000, 9000)).unwrap();
    assert_eq!((e, p.as_slice()), (0, &big[4000..13000]));
    let (_, p) = fuse_ask(&mut srv, 15, node, &fuse_read_body(big.len() as u64 - 10, 4096)).unwrap();
    assert_eq!(p.as_slice(), &big[big.len() - 10..]);
    assert!(fuse_ask(&mut srv, 15, node, &fuse_read_body(big.len() as u64 + 5, 4096)).unwrap().1.is_empty());
    // READDIR: . and .. first, then the entries; an offset goes on after them, a small buffer takes fewer.
    let (e, p) = fuse_ask(&mut srv, 1, 1, "Dokumente\0".as_bytes()).unwrap();
    assert_eq!(e, 0);
    let docs = disk::le64(&p, 0);
    let (_, p) = fuse_ask(&mut srv, 28, docs, &fuse_read_body(0, 4096)).unwrap();
    let names: Vec<String> = fuse_names(&p).into_iter().map(|(_, n)| n).collect();
    assert_eq!(names, [".", "..", "Grüße.txt", "leer"]);
    assert_eq!(fuse_names(&p)[1].0, 1);
    let (_, p) = fuse_ask(&mut srv, 28, docs, &fuse_read_body(3, 4096)).unwrap();
    assert_eq!(fuse_names(&p).into_iter().map(|(_, n)| n).collect::<Vec<_>>(), ["leer"]);
    let (_, p) = fuse_ask(&mut srv, 28, docs, &fuse_read_body(0, 64)).unwrap();
    assert_eq!(fuse_names(&p).len(), 2);
    assert_eq!(fuse_ask(&mut srv, 28, node, &fuse_read_body(0, 4096)).unwrap().0, -20);
    // Changes are refused, unknown requests are not supported, FORGET takes no answer, STATFS gives the blocks.
    assert_eq!(fuse_ask(&mut srv, 9, 1, b"x\0").unwrap().0, -30);
    assert_eq!(fuse_ask(&mut srv, 16, node, &[0u8; 40]).unwrap().0, -30);
    assert_eq!(fuse_ask(&mut srv, 22, node, b"user.x\0").unwrap().0, -38);
    assert!(fuse_ask(&mut srv, 2, node, &[1, 0, 0, 0, 0, 0, 0, 0]).is_none());
    let (e, p) = fuse_ask(&mut srv, 17, 1, &[]).unwrap();
    assert_eq!((e, disk::le64(&p, 0), disk::le32(&p, 40)), (0, 256, 4096));
    // The blocks for plain users leave the admins' share out.
    assert_eq!(disk::le64(&p, 16), disk::le64(&p, 8) - srv.fs.admin_share());
    assert_eq!(srv.fs.admin_share(), (256 - srv.fs.sb.data_block) / 20);
    assert_eq!(fuse_ask(&mut srv, 34, node, &[2, 0, 0, 0, 0, 0, 0, 0]).unwrap().0, -30);
    assert_eq!(fuse_ask(&mut srv, 34, node, &[4, 0, 0, 0, 0, 0, 0, 0]).unwrap().0, 0);
    assert_eq!(fuse_ask(&mut srv, 3, 999, &[0u8; 16]).unwrap().0, -2);
    assert!(!srv.done);
    assert_eq!(fuse_ask(&mut srv, 38, 0, &[]).unwrap().0, 0);
    assert!(srv.done);
}
