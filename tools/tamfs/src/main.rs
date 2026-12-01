//! tamfs: reads the TamFS disk of a TamXOs machine on another computer, plain or encrypted, to list, read and copy out its files, to check it, and on Linux to mount it read-only through FUSE.

mod crypto;
mod disk;
mod fs;
// The FUSE server runs only on Linux; the other systems build it for its tests.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod fuse;
#[cfg(test)]
mod tests;

use disk::{FileDevice, Volume};
use fs::{Fs, Inode, KIND_DIR, KIND_FILE};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: tamfs [--passphrase-file <file>] <disk> <command>
  <disk>                a disk image, a file system image, or a drive such as \\\\.\\PhysicalDrive1
  info                  the partition, the volume and the file system
  ls [-l] [<path>]      the entries of a directory, its directories marked with a slash
  cat <path>            a file to the standard output
  get <path> <target>   copies a file or a whole directory out
  check                 checks the bitmap against the inodes and the directories
  mount [--allow-other] <dir>
                        Linux: mounts the file system read-only at dir through FUSE until it is unmounted
An encrypted disk takes its passphrase from the first line of --passphrase-file or from TAMFS_PASSPHRASE,
or asks for it on the terminal.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("tamfs: {e}");
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let mut i = 0;
    let mut pass: Option<Vec<u8>> = std::env::var("TAMFS_PASSPHRASE").ok().map(|s| s.into_bytes());
    while i < args.len() && args[i].starts_with("--") {
        match args[i].as_str() {
            "--passphrase-file" if i + 1 < args.len() => {
                let text = std::fs::read(&args[i + 1]).map_err(|e| format!("{}: {e}", args[i + 1]))?;
                let line: Vec<u8> = text.into_iter().take_while(|&c| c != b'\n' && c != b'\r').collect();
                pass = Some(line);
                i += 2;
            }
            "--help" => {
                println!("{USAGE}");
                return Ok(ExitCode::SUCCESS);
            }
            _ => return Err(format!("unknown option {}\n{USAGE}", args[i])),
        }
    }
    if args.len() < i + 2 {
        return Err(USAGE.into());
    }
    let mut dev = FileDevice::open(&args[i]).map_err(|e| format!("{}: {e}", args[i]))?;
    let layout = disk::find_layout(&mut dev)?;
    let vol = match Volume::open(Box::new(dev), layout.clone(), pass.as_deref()) {
        Err(e) if pass.is_none() && e.contains("encrypted") && term::is_terminal() => {
            let typed = term::ask_passphrase("passphrase of the disk: ")?;
            let dev = FileDevice::open(&args[i]).map_err(|e| format!("{}: {e}", args[i]))?;
            Volume::open(Box::new(dev), layout, Some(&typed))?
        }
        other => other?,
    };
    let mut fs = Fs::open(vol)?;
    let rest = &args[i + 2..];
    let out = &mut std::io::stdout().lock();
    match args[i + 1].as_str() {
        "info" => info(&mut fs, out)?,
        "ls" => {
            let long = rest.first().map(|a| a == "-l").unwrap_or(false);
            let path = rest.get(if long { 1 } else { 0 }).map(String::as_str).unwrap_or("/");
            ls(&mut fs, path, long, out)?;
        }
        "cat" => {
            let path = rest.first().ok_or(USAGE)?;
            let (_, ino) = fs.lookup(path)?;
            if ino.kind != KIND_FILE {
                return Err(format!("{path}: is a directory"));
            }
            fs.copy_to(&ino, out)?;
        }
        "get" => {
            if rest.len() < 2 {
                return Err(USAGE.into());
            }
            let (_, ino) = fs.lookup(&rest[0])?;
            let mut target = PathBuf::from(&rest[1]);
            if target.is_dir() {
                let name = rest[0].trim_end_matches('/').rsplit('/').next().unwrap_or("");
                if !name.is_empty() {
                    target.push(host_name(name.as_bytes()).0);
                }
            }
            let mut stats = Stats::default();
            get(&mut fs, &ino, &target, &mut stats)?;
            writeln!(out, "copied {} files in {} directories, {} bytes, to {}", stats.files, stats.dirs, stats.bytes, target.display()).ok();
            for r in &stats.renamed {
                writeln!(out, "renamed for this system: {r}").ok();
            }
        }
        "check" => {
            let faults = fs.check()?;
            if faults.is_empty() {
                writeln!(out, "check: clean").ok();
            } else {
                for f in &faults {
                    writeln!(out, "check: {f}").ok();
                }
                writeln!(out, "check: {} faults", faults.len()).ok();
                return Ok(ExitCode::from(1));
            }
        }
        "mount" => {
            let others = rest.first().map(|a| a == "--allow-other").unwrap_or(false);
            let dir = rest.get(if others { 1 } else { 0 }).ok_or(USAGE)?;
            mount(fs, dir, others)?;
        }
        c => return Err(format!("unknown command {c}\n{USAGE}")),
    }
    Ok(ExitCode::SUCCESS)
}

fn info(fs: &mut Fs, out: &mut dyn Write) -> Result<(), String> {
    let l = fs.vol.layout.clone();
    let w = |out: &mut dyn Write, s: String| {
        writeln!(out, "{s}").ok();
    };
    w(out, format!("area: {}, sectors {} to {}", l.kind, l.base, l.base + l.sectors - 1));
    match &fs.vol.crypt {
        Some(c) => {
            let state = if c.progress == c.volume { "whole".to_string() } else { format!("converted up to block {}", c.progress) };
            w(out, format!("volume: encrypted, ChaCha20-Poly1305, PBKDF2 with {} iterations, {} blocks, {state}", c.iterations, c.volume));
        }
        None => w(out, format!("volume: plain, {} blocks", fs.vol.blocks)),
    }
    let sb = fs.sb.clone();
    let free = fs.free_blocks()?;
    w(out, format!("file system: {}, {} blocks of 4 KiB, {} free, {} kept for admins, generation {}", sb.magic, sb.block_count, free, fs.admin_share(), sb.generation));
    let mut used = 0;
    for n in 1..fs.inode_count() {
        if fs.inode(n)?.kind != 0 {
            used += 1;
        }
    }
    w(out, format!("inodes: {} in use of {}", used, fs.inode_count() - 1));
    if sb.journal_blocks > 0 {
        let r = if fs.replayed { ", its newest record replayed in memory" } else { "" };
        w(out, format!("journal: {} blocks from block {}, head {}, sequence {}{r}", sb.journal_blocks, sb.journal_start, sb.journal_head, sb.journal_seq));
    } else {
        w(out, "journal: none".into());
    }
    Ok(())
}

fn mode_text(ino: &Inode) -> String {
    let bits = |b: u8| {
        format!("{}{}{}", if b & 4 != 0 { 'r' } else { '-' }, if b & 2 != 0 { 'w' } else { '-' }, if b & 1 != 0 { 'x' } else { '-' })
    };
    let d = if ino.kind == KIND_DIR { 'd' } else { '-' };
    format!("{d}{}{}", bits(ino.mode >> 3), bits(ino.mode))
}

fn ls(fs: &mut Fs, path: &str, long: bool, out: &mut dyn Write) -> Result<(), String> {
    let (_, dir) = fs.lookup(path)?;
    if dir.kind != KIND_DIR {
        return Err(format!("{path}: not a directory"));
    }
    let entries = fs.entries(&dir)?;
    for e in &entries {
        let ino = fs.inode(e.inode)?;
        let name = String::from_utf8_lossy(&e.name);
        let slash = if ino.kind == KIND_DIR { "/" } else { "" };
        if long {
            writeln!(out, "{} {:>5} {:>12} {name}{slash}", mode_text(&ino), ino.owner, ino.size).ok();
        } else if ino.kind == KIND_DIR {
            writeln!(out, "{name}/").ok();
        } else {
            writeln!(out, "{name} {}", ino.size).ok();
        }
    }
    writeln!(out, "{} entries", entries.len()).ok();
    Ok(())
}

#[derive(Default)]
struct Stats {
    files: u64,
    dirs: u64,
    bytes: u64,
    renamed: Vec<String>,
}

/// A name of TamFS as this system can store it: bytes outside UTF-8 and, on Windows, the characters it refuses become `_`; whether it changed.
fn host_name(name: &[u8]) -> (String, bool) {
    let text = String::from_utf8_lossy(name).into_owned();
    let mut out: String = text
        .chars()
        .map(|c| {
            let bad = c == '\u{FFFD}' || (cfg!(windows) && (c < ' ' || "\\:*?\"<>|".contains(c)));
            if bad { '_' } else { c }
        })
        .collect();
    if cfg!(windows) && (out.ends_with('.') || out.ends_with(' ')) {
        out.pop();
        out.push('_');
    }
    let changed = out.as_bytes() != name;
    (out, changed)
}

fn get(fs: &mut Fs, ino: &Inode, target: &Path, stats: &mut Stats) -> Result<(), String> {
    if ino.kind == KIND_FILE {
        let mut f = std::fs::File::create(target).map_err(|e| format!("{}: {e}", target.display()))?;
        fs.copy_to(ino, &mut f)?;
        stats.files += 1;
        stats.bytes += ino.size;
        return Ok(());
    }
    std::fs::create_dir_all(target).map_err(|e| format!("{}: {e}", target.display()))?;
    stats.dirs += 1;
    for e in fs.entries(ino)? {
        let child = fs.inode(e.inode)?;
        let (name, changed) = host_name(&e.name);
        let path = target.join(&name);
        if changed {
            stats.renamed.push(format!("{} -> {}", String::from_utf8_lossy(&e.name), path.display()));
        }
        get(fs, &child, &path, stats)?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn mount(fs: Fs, dir: &str, others: bool) -> Result<(), String> {
    let (uid, gid) = fuse::linux::ids();
    fuse::linux::serve(fuse::Server::new(fs, uid, gid), dir, others)
}

#[cfg(not(target_os = "linux"))]
fn mount(_fs: Fs, _dir: &str, _others: bool) -> Result<(), String> {
    Err("mount needs Linux and FUSE; on this system use ls, cat and get".into())
}

/// Reading a passphrase from the terminal without echo.
mod term {
    use std::io::{BufRead, Write};

    #[cfg(unix)]
    mod sys {
        use std::os::raw::c_int;
        const ECHO: u32 = 0o10;
        unsafe extern "C" {
            fn isatty(fd: c_int) -> c_int;
            fn tcgetattr(fd: c_int, t: *mut u8) -> c_int;
            fn tcsetattr(fd: c_int, when: c_int, t: *const u8) -> c_int;
        }
        pub fn is_terminal() -> bool {
            unsafe { isatty(0) == 1 }
        }
        /// Turns the echo of the standard input off or back on; the termios record is 60 bytes with c_lflag at 12.
        pub fn echo(on: bool) {
            let mut t = [0u8; 64];
            unsafe {
                if tcgetattr(0, t.as_mut_ptr()) != 0 {
                    return;
                }
                let mut l = u32::from_ne_bytes([t[12], t[13], t[14], t[15]]);
                if on { l |= ECHO } else { l &= !ECHO }
                t[12..16].copy_from_slice(&l.to_ne_bytes());
                tcsetattr(0, 0, t.as_ptr());
            }
        }
    }

    #[cfg(windows)]
    mod sys {
        const STD_INPUT_HANDLE: u32 = -10i32 as u32;
        const ENABLE_ECHO_INPUT: u32 = 4;
        unsafe extern "system" {
            fn GetStdHandle(which: u32) -> isize;
            fn GetConsoleMode(h: isize, mode: *mut u32) -> i32;
            fn SetConsoleMode(h: isize, mode: u32) -> i32;
        }
        pub fn is_terminal() -> bool {
            let mut m = 0u32;
            unsafe { GetConsoleMode(GetStdHandle(STD_INPUT_HANDLE), &mut m) != 0 }
        }
        pub fn echo(on: bool) {
            let mut m = 0u32;
            unsafe {
                let h = GetStdHandle(STD_INPUT_HANDLE);
                if GetConsoleMode(h, &mut m) == 0 {
                    return;
                }
                SetConsoleMode(h, if on { m | ENABLE_ECHO_INPUT } else { m & !ENABLE_ECHO_INPUT });
            }
        }
    }

    pub fn is_terminal() -> bool {
        sys::is_terminal()
    }

    pub fn ask_passphrase(prompt: &str) -> Result<Vec<u8>, String> {
        eprint!("{prompt}");
        std::io::stderr().flush().ok();
        sys::echo(false);
        let mut line = String::new();
        let got = std::io::stdin().lock().read_line(&mut line);
        sys::echo(true);
        eprintln!();
        got.map_err(|e| format!("cannot read the passphrase: {e}"))?;
        Ok(line.trim_end_matches(['\r', '\n']).as_bytes().to_vec())
    }
}
