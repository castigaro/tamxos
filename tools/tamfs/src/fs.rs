//! TamFS 2 and 3 as `kernel/fs.tmxl` lays them out (`docs/kernel/tamfs.md`): the superblock, the inode table, extents and directories, read only.

use crate::disk::{le16, le32, le64, Volume, BLOCK};
use std::collections::HashMap;
use std::io::Write;

pub const KIND_FILE: u8 = 1;
pub const KIND_DIR: u8 = 2;
const INODE: usize = 128;
const MAX_EXTENTS: u64 = 349;
const ROOT: u32 = 1;

#[derive(Debug, Clone)]
pub struct Super {
    pub magic: String,
    pub block_count: u64,
    pub bitmap_blocks: u64,
    pub data_block: u64,
    pub generation: u64,
    pub journal_start: u64,
    pub journal_blocks: u64,
    pub journal_head: u64,
    pub journal_seq: u64,
}

#[derive(Debug, Clone)]
pub struct Inode {
    pub kind: u8,
    pub mode: u8,
    pub extents: u16,
    pub owner: u32,
    pub size: u64,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub parent: u32,
    pub indirect: u32,
    ext: [(u32, u32, u32); 8],
}

impl Inode {
    fn parse(b: &[u8]) -> Inode {
        let mut ext = [(0, 0, 0); 8];
        for (i, e) in ext.iter_mut().enumerate() {
            let at = 32 + 12 * i;
            *e = (le32(b, at) as u32, le32(b, at + 4) as u32, le32(b, at + 8) as u32);
        }
        Inode {
            kind: b[0],
            mode: b[1],
            extents: le16(b, 2) as u16,
            owner: le32(b, 4) as u32,
            size: le64(b, 8),
            parent: le32(b, 24) as u32,
            indirect: le32(b, 28) as u32,
            ext,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub inode: u32,
    pub kind: u8,
    pub name: Vec<u8>,
}

pub struct Fs {
    pub vol: Volume,
    pub sb: Super,
    table: Inode,
    table_ext: Vec<(u32, u32, u32)>,
    pub replayed: bool,
    cache: HashMap<u64, Vec<u8>>,
}

impl Fs {
    /// Mounts the file system on the volume as `fs_mount` checks it, with the newest journal record replayed in memory.
    pub fn open(mut vol: Volume) -> Result<Fs, String> {
        let raw = vol.read_block(0)?;
        let magic = &raw[0..8];
        if magic == b"TAMFS001" {
            return Err("TamFS 1: start TamXOs once to upgrade it, then read it".into());
        }
        if magic != b"TAMFS002" && magic != b"TAMFS003" {
            return Err("no TamFS on this disk".into());
        }
        let mut replayed = false;
        if magic == b"TAMFS003" {
            replayed = vol.journal_overlay(&raw)?;
        }
        let b = vol.read_block(0)?;
        let sb = Super {
            magic: String::from_utf8_lossy(&b[0..8]).into_owned(),
            block_count: le64(&b, 8),
            bitmap_blocks: le64(&b, 24),
            data_block: le64(&b, 32),
            generation: le64(&b, 48),
            journal_start: le64(&b, 56),
            journal_blocks: le64(&b, 64),
            journal_head: le64(&b, 72),
            journal_seq: le64(&b, 80),
        };
        let table = Inode::parse(&b[128..256]);
        let ok = sb.block_count <= vol.blocks
            && le64(&b, 16) == 1
            && le64(&b, 40) == ROOT as u64
            && sb.bitmap_blocks * 32768 >= sb.block_count
            && sb.data_block == 1 + sb.bitmap_blocks
            && sb.data_block < sb.block_count
            && table.kind == KIND_FILE
            && table.size > 0
            && table.size % BLOCK as u64 == 0
            && table.extents as u64 <= MAX_EXTENTS
            && (sb.journal_blocks == 0
                || (sb.journal_blocks >= 32
                    && sb.journal_start >= sb.data_block
                    && sb.journal_start + sb.journal_blocks <= sb.block_count
                    && sb.journal_head <= sb.journal_blocks));
        if !ok {
            return Err("the superblock of the file system is damaged".into());
        }
        let mut fs = Fs { vol, sb, table: table.clone(), table_ext: Vec::new(), replayed, cache: HashMap::new() };
        fs.table_ext = fs.extents(&table)?;
        let root = fs.inode(ROOT)?;
        if root.kind != KIND_DIR {
            return Err("the root directory is damaged".into());
        }
        Ok(fs)
    }

    fn block(&mut self, n: u64) -> Result<Vec<u8>, String> {
        if n >= self.sb.block_count {
            return Err(format!("block {n} lies past the file system"));
        }
        if let Some(b) = self.cache.get(&n) {
            return Ok(b.clone());
        }
        let b = self.vol.read_block(n)?;
        if self.cache.len() > 256 {
            self.cache.clear();
        }
        self.cache.insert(n, b.clone());
        Ok(b)
    }

    /// The extents of an inode, those in its indirect block included.
    pub fn extents(&mut self, ino: &Inode) -> Result<Vec<(u32, u32, u32)>, String> {
        let n = ino.extents as usize;
        if n as u64 > MAX_EXTENTS {
            return Err("an inode has too many extents".into());
        }
        let mut v: Vec<(u32, u32, u32)> = ino.ext[..n.min(8)].to_vec();
        if n > 8 {
            if ino.indirect == 0 {
                return Err("an inode lacks its indirect extent block".into());
            }
            let b = self.block(ino.indirect as u64)?;
            for i in 0..n - 8 {
                let at = 12 * i;
                v.push((le32(&b, at) as u32, le32(&b, at + 4) as u32, le32(&b, at + 8) as u32));
            }
        }
        Ok(v)
    }

    /// Reads file block fb through the extents, zeros for a hole.
    fn file_block(&mut self, ext: &[(u32, u32, u32)], fb: u64) -> Result<Vec<u8>, String> {
        for &(logical, start, count) in ext {
            let l = logical as u64;
            if fb >= l && fb < l + count as u64 {
                return self.block(start as u64 + fb - l);
            }
        }
        Ok(vec![0u8; BLOCK])
    }

    /// Inode n of the table.
    pub fn inode(&mut self, n: u32) -> Result<Inode, String> {
        let at = n as u64 * INODE as u64;
        if n == 0 || at + INODE as u64 > self.table.size {
            return Err(format!("inode {n} lies past the inode table"));
        }
        let ext = self.table_ext.clone();
        let b = self.file_block(&ext, at / BLOCK as u64)?;
        let o = (at % BLOCK as u64) as usize;
        Ok(Inode::parse(&b[o..o + INODE]))
    }

    pub fn inode_count(&self) -> u32 {
        (self.table.size / INODE as u64) as u32
    }

    /// Writes the content of a file to out, block by block.
    pub fn copy_to(&mut self, ino: &Inode, out: &mut dyn Write) -> Result<(), String> {
        let ext = self.extents(ino)?;
        let mut left = ino.size;
        let mut fb = 0;
        while left > 0 {
            let b = self.file_block(&ext, fb)?;
            let n = left.min(BLOCK as u64) as usize;
            out.write_all(&b[..n]).map_err(|e| format!("cannot write: {e}"))?;
            left -= n as u64;
            fb += 1;
        }
        Ok(())
    }

    /// Up to len bytes of a file from offset, fewer at its end.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn read_range(&mut self, ino: &Inode, offset: u64, len: u64) -> Result<Vec<u8>, String> {
        if offset >= ino.size {
            return Ok(Vec::new());
        }
        let end = ino.size.min(offset + len);
        let ext = self.extents(ino)?;
        let mut v = Vec::with_capacity((end - offset) as usize);
        let mut at = offset;
        while at < end {
            let fb = at / BLOCK as u64;
            let b = self.file_block(&ext, fb)?;
            let from = (at % BLOCK as u64) as usize;
            let to = (end - fb * BLOCK as u64).min(BLOCK as u64) as usize;
            v.extend_from_slice(&b[from..to]);
            at = fb * BLOCK as u64 + to as u64;
        }
        Ok(v)
    }

    pub fn read_all(&mut self, ino: &Inode) -> Result<Vec<u8>, String> {
        let mut v = Vec::with_capacity(ino.size as usize);
        self.copy_to(ino, &mut v)?;
        Ok(v)
    }

    /// The entries of a directory in slot order, free slots left out.
    pub fn entries(&mut self, dir: &Inode) -> Result<Vec<Entry>, String> {
        if dir.kind != KIND_DIR {
            return Err("not a directory".into());
        }
        let data = self.read_all(dir)?;
        let mut v = Vec::new();
        for e in data.chunks(64) {
            if e.len() < 64 {
                break;
            }
            let ino = le32(e, 0) as u32;
            if ino == 0 {
                continue;
            }
            let len = e[5] as usize;
            if len == 0 || len > 58 {
                return Err("a directory entry is damaged".into());
            }
            v.push(Entry { inode: ino, kind: e[4], name: e[6..6 + len].to_vec() });
        }
        Ok(v)
    }

    /// Looks a path up from the root, `.` and `..` taken as text, as TamXOs normalizes paths.
    pub fn lookup(&mut self, path: &str) -> Result<(u32, Inode), String> {
        let mut parts: Vec<&str> = Vec::new();
        for p in path.split('/') {
            match p {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                _ => parts.push(p),
            }
        }
        let mut no = ROOT;
        let mut ino = self.inode(ROOT)?;
        for p in parts {
            if ino.kind != KIND_DIR {
                return Err(format!("{path}: not a directory"));
            }
            let e = self.entries(&ino)?;
            let Some(hit) = e.iter().find(|e| e.name == p.as_bytes()) else {
                return Err(format!("{path}: no such file or directory"));
            };
            no = hit.inode;
            ino = self.inode(no)?;
        }
        Ok((no, ino))
    }

    /// The free blocks only the system and admins may take, as TamXOs keeps them: 5 % of the data area, at most 1 GiB.
    pub fn admin_share(&self) -> u64 {
        ((self.sb.block_count - self.sb.data_block) / 20).min(262144)
    }

    /// The blocks the bitmap marks free.
    pub fn free_blocks(&mut self) -> Result<u64, String> {
        let mut used = 0u64;
        for i in 0..self.sb.bitmap_blocks {
            let b = self.block(1 + i)?;
            for (k, byte) in b.iter().enumerate() {
                for bit in 0..8 {
                    let n = i * 32768 + k as u64 * 8 + bit;
                    if n < self.sb.block_count && byte >> bit & 1 != 0 {
                        used += 1;
                    }
                }
            }
        }
        Ok(self.sb.block_count - used)
    }

    /// Checks the file system as `disk check` does: every block owned once and marked in the bitmap, every entry pointing at an inode of its kind, every inode reached once.
    pub fn check(&mut self) -> Result<Vec<String>, String> {
        let count = self.sb.block_count;
        let mut owner: Vec<u32> = vec![0; count as usize];
        let mut faults = Vec::new();
        let claim = |owner: &mut Vec<u32>, faults: &mut Vec<String>, b: u64, who: u32| {
            if b >= count {
                faults.push(format!("inode {who} names block {b} past the file system"));
            } else if owner[b as usize] != 0 {
                faults.push(format!("block {b} belongs to inode {} and inode {who}", owner[b as usize]));
            } else {
                owner[b as usize] = who;
            }
        };
        let fixed = u32::MAX;
        for b in 0..self.sb.data_block {
            claim(&mut owner, &mut faults, b, fixed);
        }
        for b in self.sb.journal_start..self.sb.journal_start + self.sb.journal_blocks {
            claim(&mut owner, &mut faults, b, fixed);
        }
        let table = self.table.clone();
        let mut inodes: Vec<(u32, Inode)> = vec![(0, table)];
        for n in 1..self.inode_count() {
            let ino = self.inode(n)?;
            if ino.kind != 0 {
                inodes.push((n, ino));
            }
        }
        let mut kinds: HashMap<u32, u8> = HashMap::new();
        for (n, ino) in &inodes {
            let who = if *n == 0 { fixed - 1 } else { *n };
            if *n != 0 {
                kinds.insert(*n, ino.kind);
            }
            if ino.kind != KIND_FILE && ino.kind != KIND_DIR {
                faults.push(format!("inode {n} has the kind {}", ino.kind));
                continue;
            }
            match self.extents(ino) {
                Ok(ext) => {
                    if ino.extents > 8 {
                        claim(&mut owner, &mut faults, ino.indirect as u64, who);
                    }
                    let mut end = 0u64;
                    for (logical, start, len) in ext {
                        if (logical as u64) < end {
                            faults.push(format!("inode {n} has extents out of order"));
                        }
                        end = logical as u64 + len as u64;
                        for b in start as u64..start as u64 + len as u64 {
                            claim(&mut owner, &mut faults, b, who);
                        }
                    }
                }
                Err(e) => faults.push(format!("inode {n}: {e}")),
            }
        }
        for i in 0..self.sb.bitmap_blocks {
            let b = self.block(1 + i)?;
            for (k, byte) in b.iter().enumerate() {
                for bit in 0..8 {
                    let n = i * 32768 + k as u64 * 8 + bit;
                    if n >= count {
                        continue;
                    }
                    let marked = byte >> bit & 1 != 0;
                    let used = owner[n as usize] != 0;
                    if used && !marked {
                        faults.push(format!("block {n} is used but free in the bitmap"));
                    } else if marked && !used {
                        faults.push(format!("block {n} is marked used but nobody owns it"));
                    }
                }
            }
        }
        // The tree: every entry names a live inode of its kind, every inode is reached once.
        let mut reached: HashMap<u32, u32> = HashMap::new();
        let mut todo = vec![ROOT];
        reached.insert(ROOT, 1);
        while let Some(d) = todo.pop() {
            let dir = self.inode(d)?;
            let entries = match self.entries(&dir) {
                Ok(e) => e,
                Err(e) => {
                    faults.push(format!("directory {d}: {e}"));
                    continue;
                }
            };
            for e in entries {
                let name = String::from_utf8_lossy(&e.name);
                match kinds.get(&e.inode) {
                    None => faults.push(format!("entry {name} of directory {d} names the free inode {}", e.inode)),
                    Some(&k) if k != e.kind => faults.push(format!("entry {name} of directory {d} has the kind {} but its inode {}", e.kind, k)),
                    Some(&k) => {
                        let seen = reached.entry(e.inode).or_insert(0);
                        *seen += 1;
                        if *seen > 1 {
                            faults.push(format!("inode {} is reached twice, as {name} in directory {d}", e.inode));
                        } else if k == KIND_DIR {
                            todo.push(e.inode);
                        }
                    }
                }
            }
        }
        for n in kinds.keys() {
            if !reached.contains_key(n) {
                faults.push(format!("inode {n} is in use but no directory names it"));
            }
        }
        faults.sort();
        Ok(faults)
    }
}
