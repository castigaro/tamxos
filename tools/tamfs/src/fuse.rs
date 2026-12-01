//! The kernel's FUSE protocol (version 7) for `tamfs <disk> mount <dir>`: the requests of a read-only file system answered from `Fs`, and on Linux the mount through /dev/fuse.

use crate::fs::{Fs, Inode, KIND_DIR, KIND_FILE};

const ENOENT: i32 = 2;
const EIO: i32 = 5;
const ENOTDIR: i32 = 20;
const EISDIR: i32 = 21;
const EINVAL: i32 = 22;
const EROFS: i32 = 30;
const ENOSYS: i32 = 38;

const OP_LOOKUP: u32 = 1;
const OP_FORGET: u32 = 2;
const OP_GETATTR: u32 = 3;
const OP_OPEN: u32 = 14;
const OP_READ: u32 = 15;
const OP_STATFS: u32 = 17;
const OP_RELEASE: u32 = 18;
const OP_FLUSH: u32 = 25;
const OP_INIT: u32 = 26;
const OP_OPENDIR: u32 = 27;
const OP_READDIR: u32 = 28;
const OP_RELEASEDIR: u32 = 29;
const OP_ACCESS: u32 = 34;
const OP_INTERRUPT: u32 = 36;
const OP_DESTROY: u32 = 38;
const OP_BATCH_FORGET: u32 = 42;
/// The requests that would change the file system: setattr, symlink, mknod, mkdir, unlink, rmdir, rename, link, write, setxattr, removexattr, create, fallocate, rename2, copy_file_range.
const CHANGES: [u32; 15] = [4, 6, 8, 9, 10, 11, 12, 13, 16, 21, 24, 35, 43, 45, 47];

pub const IN_HEADER: usize = 40;
const OUT_HEADER: usize = 16;
/// The largest piece the kernel asks for in one read, and so the buffer a request needs besides its header.
pub const MAX_IO: u32 = 131072;
const PROTO_MINOR: u32 = 31;
/// How long the kernel may keep names and attributes: the disk does not change under the mount.
const VALID_SECS: u64 = 3600;
const FOPEN_KEEP_CACHE: u32 = 2;
const W_OK: u32 = 2;
const O_ACCMODE: u32 = 3;

fn put32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn put64(v: &mut Vec<u8>, x: u64) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn get32(b: &[u8], at: usize) -> u32 {
    if at + 4 > b.len() {
        return 0;
    }
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn get64(b: &[u8], at: usize) -> u64 {
    if at + 8 > b.len() {
        return 0;
    }
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(a)
}

/// One request: its header and the bytes after it.
pub struct Request<'a> {
    pub opcode: u32,
    pub unique: u64,
    pub nodeid: u64,
    pub body: &'a [u8],
}

impl<'a> Request<'a> {
    pub fn parse(b: &'a [u8]) -> Option<Request<'a>> {
        if b.len() < IN_HEADER {
            return None;
        }
        let len = (get32(b, 0) as usize).min(b.len());
        if len < IN_HEADER {
            return None;
        }
        Some(Request { opcode: get32(b, 4), unique: get64(b, 8), nodeid: get64(b, 16), body: &b[IN_HEADER..len] })
    }
}

/// An answer with its header: error 0 and the payload, or a negative error alone.
fn reply(unique: u64, error: i32, payload: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(OUT_HEADER + payload.len());
    put32(&mut v, (OUT_HEADER + payload.len()) as u32);
    put32(&mut v, (-error) as u32);
    put64(&mut v, unique);
    v.extend_from_slice(payload);
    v
}

/// The answers of a read-only TamFS: inode numbers are the node ids, the root inode 1 is the FUSE root 1, everything belongs to the user who mounted.
pub struct Server {
    pub fs: Fs,
    pub uid: u32,
    pub gid: u32,
    pub minor: u32,
    pub done: bool,
}

impl Server {
    pub fn new(fs: Fs, uid: u32, gid: u32) -> Server {
        Server { fs, uid, gid, minor: PROTO_MINOR, done: false }
    }

    /// The mode of an inode: TamFS's owner bits for the user, its others' bits for group and others, the write bits taken away.
    fn mode_of(ino: &Inode) -> u32 {
        let owner = (ino.mode as u32 >> 3) & 7;
        let others = ino.mode as u32 & 7;
        let bits = (owner << 6 | others << 3 | others) & !0o222;
        let kind = if ino.kind == KIND_DIR { 0o040000 } else { 0o100000 };
        kind | bits
    }

    /// The 88 bytes of fuse_attr.
    fn attr(&self, n: u64, ino: &Inode, v: &mut Vec<u8>) {
        put64(v, n);
        put64(v, ino.size);
        put64(v, ino.size.div_ceil(512));
        for _ in 0..3 {
            put64(v, 0);
        }
        for _ in 0..3 {
            put32(v, 0);
        }
        put32(v, Self::mode_of(ino));
        put32(v, if ino.kind == KIND_DIR { 2 } else { 1 });
        put32(v, self.uid);
        put32(v, self.gid);
        put32(v, 0);
        put32(v, 4096);
        put32(v, 0);
    }

    fn inode(&mut self, n: u64) -> Result<Inode, i32> {
        if n == 0 || n > u32::MAX as u64 {
            return Err(ENOENT);
        }
        let ino = self.fs.inode(n as u32).map_err(|_| ENOENT)?;
        if ino.kind != KIND_FILE && ino.kind != KIND_DIR {
            return Err(ENOENT);
        }
        Ok(ino)
    }

    /// Answers one request; None for the requests that take no answer.
    pub fn handle(&mut self, req: &Request) -> Option<Vec<u8>> {
        let u = req.unique;
        match req.opcode {
            OP_FORGET | OP_BATCH_FORGET | OP_INTERRUPT => None,
            OP_INIT => {
                let major = get32(req.body, 0);
                let minor = get32(req.body, 4);
                let readahead = get32(req.body, 8);
                if major < 7 {
                    return Some(reply(u, EINVAL, &[]));
                }
                let mut v = Vec::new();
                put32(&mut v, 7);
                if major > 7 {
                    // A newer kernel offers its major first and waits for ours.
                    self.minor = PROTO_MINOR;
                    put32(&mut v, PROTO_MINOR);
                    return Some(reply(u, 0, &v));
                }
                self.minor = minor.min(PROTO_MINOR);
                put32(&mut v, self.minor);
                put32(&mut v, readahead);
                put32(&mut v, 0);
                if self.minor < 23 {
                    v.extend_from_slice(&[0, 0, 0, 0]);
                    put32(&mut v, MAX_IO);
                    return Some(reply(u, 0, &v));
                }
                v.extend_from_slice(&16u16.to_le_bytes());
                v.extend_from_slice(&12u16.to_le_bytes());
                put32(&mut v, MAX_IO);
                put32(&mut v, 1);
                v.extend_from_slice(&((MAX_IO / 4096) as u16).to_le_bytes());
                v.extend_from_slice(&0u16.to_le_bytes());
                put32(&mut v, 0);
                for _ in 0..7 {
                    put32(&mut v, 0);
                }
                Some(reply(u, 0, &v))
            }
            OP_DESTROY => {
                self.done = true;
                Some(reply(u, 0, &[]))
            }
            OP_LOOKUP => {
                let name: &[u8] = req.body.split(|&c| c == 0).next().unwrap_or(&[]);
                Some(match self.lookup(req.nodeid, name) {
                    Ok((n, ino)) => {
                        let mut v = Vec::new();
                        put64(&mut v, n);
                        put64(&mut v, 0);
                        put64(&mut v, VALID_SECS);
                        put64(&mut v, VALID_SECS);
                        put32(&mut v, 0);
                        put32(&mut v, 0);
                        self.attr(n, &ino, &mut v);
                        reply(u, 0, &v)
                    }
                    Err(e) => reply(u, e, &[]),
                })
            }
            OP_GETATTR => Some(match self.inode(req.nodeid) {
                Ok(ino) => {
                    let mut v = Vec::new();
                    put64(&mut v, VALID_SECS);
                    put32(&mut v, 0);
                    put32(&mut v, 0);
                    self.attr(req.nodeid, &ino, &mut v);
                    reply(u, 0, &v)
                }
                Err(e) => reply(u, e, &[]),
            }),
            OP_OPEN | OP_OPENDIR => {
                let flags = get32(req.body, 0);
                Some(match self.inode(req.nodeid) {
                    Err(e) => reply(u, e, &[]),
                    Ok(_) if flags & O_ACCMODE != 0 => reply(u, EROFS, &[]),
                    Ok(ino) if req.opcode == OP_OPEN && ino.kind == KIND_DIR => reply(u, EISDIR, &[]),
                    Ok(ino) if req.opcode == OP_OPENDIR && ino.kind != KIND_DIR => reply(u, ENOTDIR, &[]),
                    Ok(_) => {
                        let mut v = Vec::new();
                        put64(&mut v, req.nodeid);
                        put32(&mut v, FOPEN_KEEP_CACHE);
                        put32(&mut v, 0);
                        reply(u, 0, &v)
                    }
                })
            }
            OP_RELEASE | OP_RELEASEDIR | OP_FLUSH => Some(reply(u, 0, &[])),
            OP_READ => {
                let offset = get64(req.body, 8);
                let size = get32(req.body, 16).min(MAX_IO);
                Some(match self.read(req.nodeid, offset, size) {
                    Ok(data) => reply(u, 0, &data),
                    Err(e) => reply(u, e, &[]),
                })
            }
            OP_READDIR => {
                let offset = get64(req.body, 8);
                let size = get32(req.body, 16) as usize;
                Some(match self.readdir(req.nodeid, offset, size) {
                    Ok(data) => reply(u, 0, &data),
                    Err(e) => reply(u, e, &[]),
                })
            }
            OP_STATFS => {
                let free = self.fs.free_blocks().unwrap_or(0);
                let mut v = Vec::new();
                put64(&mut v, self.fs.sb.block_count);
                put64(&mut v, free);
                put64(&mut v, free.saturating_sub(self.fs.admin_share()));
                put64(&mut v, self.fs.inode_count() as u64);
                put64(&mut v, 0);
                put32(&mut v, 4096);
                put32(&mut v, 58);
                put32(&mut v, 4096);
                put32(&mut v, 0);
                for _ in 0..6 {
                    put32(&mut v, 0);
                }
                Some(reply(u, 0, &v))
            }
            OP_ACCESS => {
                let mask = get32(req.body, 0);
                Some(match self.inode(req.nodeid) {
                    Err(e) => reply(u, e, &[]),
                    Ok(_) if mask & W_OK != 0 => reply(u, EROFS, &[]),
                    Ok(_) => reply(u, 0, &[]),
                })
            }
            op if CHANGES.contains(&op) => Some(reply(u, EROFS, &[])),
            _ => Some(reply(u, ENOSYS, &[])),
        }
    }

    fn lookup(&mut self, parent: u64, name: &[u8]) -> Result<(u64, Inode), i32> {
        let dir = self.inode(parent)?;
        if dir.kind != KIND_DIR {
            return Err(ENOTDIR);
        }
        let entries = self.fs.entries(&dir).map_err(|_| EIO)?;
        let hit = entries.iter().find(|e| e.name == name).ok_or(ENOENT)?;
        let n = hit.inode as u64;
        Ok((n, self.inode(n)?))
    }

    fn read(&mut self, n: u64, offset: u64, size: u32) -> Result<Vec<u8>, i32> {
        let ino = self.inode(n)?;
        if ino.kind != KIND_FILE {
            return Err(EISDIR);
        }
        self.fs.read_range(&ino, offset, size as u64).map_err(|_| EIO)
    }

    /// Entries from the index offset on, `.` and `..` first, as many as fit in size bytes; each fuse_dirent's offset is the index of the next.
    fn readdir(&mut self, n: u64, offset: u64, size: usize) -> Result<Vec<u8>, i32> {
        let dir = self.inode(n)?;
        if dir.kind != KIND_DIR {
            return Err(ENOTDIR);
        }
        let mut list: Vec<(u64, u32, Vec<u8>)> = vec![(n, 4, b".".to_vec()), (dir.parent.max(1) as u64, 4, b"..".to_vec())];
        for e in self.fs.entries(&dir).map_err(|_| EIO)? {
            let kind = if e.kind == KIND_DIR { 4 } else { 8 };
            list.push((e.inode as u64, kind, e.name));
        }
        let mut v = Vec::new();
        for (i, (ino, kind, name)) in list.iter().enumerate().skip(offset as usize) {
            let len = 24 + name.len();
            let padded = len.div_ceil(8) * 8;
            if v.len() + padded > size {
                break;
            }
            put64(&mut v, *ino);
            put64(&mut v, i as u64 + 1);
            put32(&mut v, name.len() as u32);
            put32(&mut v, *kind);
            v.extend_from_slice(name);
            v.resize(v.len() + padded - len, 0);
        }
        Ok(v)
    }
}

#[cfg(target_os = "linux")]
pub mod linux {
    //! The mount on Linux: /dev/fuse and mount(2) for root, fusermount3 handing the descriptor over a socket for everybody else.

    use super::{Request, Server, IN_HEADER, MAX_IO};
    use std::ffi::CString;
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write};
    use std::os::fd::{AsRawFd, FromRawFd, RawFd};
    use std::os::raw::{c_char, c_int, c_ulong, c_void};
    use std::os::unix::net::UnixStream;
    use std::process::Command;

    const MS_RDONLY: c_ulong = 1;
    const MS_NOSUID: c_ulong = 2;
    const MS_NODEV: c_ulong = 4;
    const F_SETFD: c_int = 2;
    const SOL_SOCKET: c_int = 1;
    const SCM_RIGHTS: c_int = 1;
    const ENOENT: i32 = 2;
    const EINTR: i32 = 4;
    const EAGAIN: i32 = 11;
    const ENODEV: i32 = 19;

    #[repr(C)]
    struct IoVec {
        base: *mut c_void,
        len: usize,
    }

    #[repr(C)]
    struct MsgHdr {
        name: *mut c_void,
        namelen: u32,
        iov: *mut IoVec,
        iovlen: usize,
        control: *mut c_void,
        controllen: usize,
        flags: c_int,
    }

    unsafe extern "C" {
        fn mount(source: *const c_char, target: *const c_char, fstype: *const c_char, flags: c_ulong, data: *const c_void) -> c_int;
        fn geteuid() -> u32;
        fn getuid() -> u32;
        fn getgid() -> u32;
        fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
        fn recvmsg(fd: c_int, msg: *mut MsgHdr, flags: c_int) -> isize;
    }

    pub fn ids() -> (u32, u32) {
        unsafe { (getuid(), getgid()) }
    }

    /// Mounts as root with mount(2); the descriptor of /dev/fuse.
    fn mount_root(dir: &str, others: bool) -> Result<File, String> {
        let dev = OpenOptions::new().read(true).write(true).open("/dev/fuse").map_err(|e| format!("/dev/fuse: {e}"))?;
        let (uid, gid) = ids();
        let mut opts = format!("fd={},rootmode=40000,user_id={uid},group_id={gid}", dev.as_raw_fd());
        if others {
            opts.push_str(",allow_other");
        }
        let src = CString::new("tamfs").unwrap();
        let target = CString::new(dir).map_err(|_| "bad directory name".to_string())?;
        let fstype = CString::new("fuse.tamfs").unwrap();
        let data = CString::new(opts).unwrap();
        let rc = unsafe { mount(src.as_ptr(), target.as_ptr(), fstype.as_ptr(), MS_RDONLY | MS_NOSUID | MS_NODEV, data.as_ptr() as *const c_void) };
        if rc != 0 {
            return Err(format!("mount {dir}: {}", std::io::Error::last_os_error()));
        }
        Ok(dev)
    }

    /// Mounts through fusermount3 (or fusermount), which sends the descriptor of /dev/fuse back over a socket.
    fn mount_helper(dir: &str, others: bool) -> Result<File, String> {
        let (ours, theirs) = UnixStream::pair().map_err(|e| format!("socketpair: {e}"))?;
        let fd = theirs.as_raw_fd();
        unsafe { fcntl(fd, F_SETFD, 0) };
        let mut opts = String::from("ro,nosuid,nodev,fsname=tamfs,subtype=tamfs");
        if others {
            opts.push_str(",allow_other");
        }
        let mut last = String::new();
        let mut status = None;
        for tool in ["fusermount3", "fusermount"] {
            match Command::new(tool).arg("-o").arg(&opts).arg("--").arg(dir).env("_FUSE_COMMFD", fd.to_string()).status() {
                Ok(s) => {
                    status = Some(s);
                    break;
                }
                Err(e) => last = format!("{tool}: {e}"),
            }
        }
        drop(theirs);
        let status = status.ok_or(format!("no fusermount3 or fusermount ({last}); install fuse3 or run as root"))?;
        if !status.success() {
            return Err(format!("fusermount could not mount {dir}"));
        }
        let mut byte = [0u8; 1];
        let mut iov = IoVec { base: byte.as_mut_ptr() as *mut c_void, len: 1 };
        let mut control = [0u64; 8];
        let mut msg = MsgHdr {
            name: std::ptr::null_mut(),
            namelen: 0,
            iov: &mut iov,
            iovlen: 1,
            control: control.as_mut_ptr() as *mut c_void,
            controllen: std::mem::size_of_val(&control),
            flags: 0,
        };
        let n = unsafe { recvmsg(ours.as_raw_fd(), &mut msg, 0) };
        if n < 0 || msg.controllen < 20 {
            return Err("fusermount sent no descriptor".into());
        }
        // The cmsghdr: its length, level and type, then the descriptor.
        let level = control[1] as u32 as c_int;
        let kind = (control[1] >> 32) as u32 as c_int;
        if level != SOL_SOCKET || kind != SCM_RIGHTS {
            return Err("fusermount sent no descriptor".into());
        }
        let got = control[2] as u32 as RawFd;
        Ok(unsafe { File::from_raw_fd(got) })
    }

    /// Mounts the server's file system at dir and answers its requests until the directory is unmounted.
    pub fn serve(mut server: Server, dir: &str, others: bool) -> Result<(), String> {
        let as_root = unsafe { geteuid() } == 0;
        let mut dev = if as_root { mount_root(dir, others)? } else { mount_helper(dir, others)? };
        eprintln!("tamfs: mounted read-only at {dir}; unmount with fusermount3 -u {dir} or umount {dir}");
        let mut buf = vec![0u8; IN_HEADER + 4096 + MAX_IO as usize];
        loop {
            let n = match dev.read(&mut buf) {
                Ok(n) => n,
                Err(e) => match e.raw_os_error() {
                    Some(ENODEV) => return Ok(()),
                    Some(EINTR) | Some(EAGAIN) | Some(ENOENT) => continue,
                    _ => return Err(format!("/dev/fuse: {e}")),
                },
            };
            let Some(req) = Request::parse(&buf[..n]) else { continue };
            if let Some(answer) = server.handle(&req) {
                // An answer to a request the kernel gave up on is refused with ENOENT; that is no error here.
                if let Err(e) = dev.write_all(&answer) {
                    if e.raw_os_error() == Some(ENODEV) {
                        return Ok(());
                    }
                }
            }
            if server.done {
                return Ok(());
            }
        }
    }
}
