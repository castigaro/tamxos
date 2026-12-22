//! The `build` command: assembles the boot code, compiles the kernel and writes the image.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::lang::ast::Program;
use crate::lang::codegen::{self, EntryKind};
use crate::lang::{parse_source, sema};
use crate::manifest::Manifest;
use crate::target::Target;
use crate::{asm, image, x86};

type R<T> = Result<T, String>;

struct BuildOptions {
    manifest: PathBuf,
    out_dir: PathBuf,
    no_kernel: bool,
}

fn parse_build_args(args: &[String]) -> R<BuildOptions> {
    let mut manifest = None;
    let mut out_dir = PathBuf::from("build");
    let mut no_kernel = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                out_dir = PathBuf::from(args.get(i).ok_or("--out needs a directory")?);
            }
            "--no-kernel" => no_kernel = true,
            other if manifest.is_none() => manifest = Some(PathBuf::from(other)),
            other => return Err(format!("unexpected argument {}", other)),
        }
        i += 1;
    }
    Ok(BuildOptions { manifest: manifest.ok_or("build needs a manifest path")?, out_dir, no_kernel })
}

/// Everything one build produces: the raw image, the optional UEFI loader with its file name, the map and the listing.
pub struct Outputs {
    pub image_name: String,
    pub image: Vec<u8>,
    pub stage2_sectors: usize,
    pub kernel_sectors: usize,
    pub efi: Option<(String, Vec<u8>)>,
    pub map: String,
    pub listing: String,
    /// The loader's bytes before the kernel in an aarch64 image, 0 for x86.
    pub loader_len: usize,
}

pub fn run_build(args: &[String]) -> R<()> {
    if let Some(i) = args.iter().position(|a| a == "--target") {
        let target = Target::parse_cli(args.get(i + 1).ok_or("--target needs x86_64, aarch64 or wasm32")?)?;
        if target == Target::Wasm32 {
            return run_build_wasm(args);
        }
        return Err("build takes --target wasm32 for a program; a manifest names its machine in [kernel] target".to_string());
    }
    let opts = parse_build_args(args)?;
    let m = Manifest::load(&opts.manifest)?;
    let out = produce(&m, opts.no_kernel)?;
    std::fs::create_dir_all(&opts.out_dir).map_err(|e| format!("cannot create {}: {}", opts.out_dir.display(), e))?;
    let stem = Path::new(&out.image_name).file_stem().and_then(|s| s.to_str()).unwrap_or("tamxos").to_string();
    write(&opts.out_dir.join(&out.image_name), &out.image)?;
    write(&opts.out_dir.join(format!("{}.map", stem)), out.map.as_bytes())?;
    write(&opts.out_dir.join(format!("{}.lst", stem)), out.listing.as_bytes())?;
    let mut summary = if out.loader_len > 0 {
        format!(
            "wrote {} ({} bytes: loader {} bytes, kernel {} bytes)",
            opts.out_dir.join(&out.image_name).display(),
            out.image.len(),
            out.loader_len,
            out.image.len() - out.loader_len
        )
    } else {
        format!(
            "wrote {} ({} bytes: stage1 512, stage2 {} sectors, kernel {} sectors)",
            opts.out_dir.join(&out.image_name).display(),
            out.image.len(),
            out.stage2_sectors,
            out.kernel_sectors
        )
    };
    if let Some((name, bytes)) = &out.efi {
        write(&opts.out_dir.join(name), bytes)?;
        summary.push_str(&format!(" and {} ({} bytes)", opts.out_dir.join(name).display(), bytes.len()));
    }
    println!("{}", summary);
    Ok(())
}

/// The stack of a wasm32 module unless `--stack` names another: 1 MiB, as a program started on TamXOs has.
const WASM_STACK_KIB: u64 = 1024;

/// The options of `build --target wasm32`.
struct WasmOptions {
    files: Vec<PathBuf>,
    out: PathBuf,
    restricted: bool,
    stack: u64,
    listing: bool,
}

fn parse_wasm_args(args: &[String]) -> R<WasmOptions> {
    let mut files = Vec::new();
    let mut out = None;
    let mut restricted = true;
    let mut stack = WASM_STACK_KIB;
    let mut listing = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--target" => i += 1,
            "-o" | "--out" => {
                i += 1;
                out = Some(PathBuf::from(args.get(i).ok_or("-o needs a file")?));
            }
            "--stack" => {
                i += 1;
                let v = args.get(i).ok_or("--stack needs a size in KiB")?;
                stack = v.parse::<u64>().ok().filter(|k| (64..=262144).contains(k)).ok_or(format!("--stack takes 64 to 262144 KiB, not {}", v))?;
            }
            "--unrestricted" => restricted = false,
            "--listing" => listing = true,
            other if other.starts_with('-') => return Err(format!("unexpected argument {}", other)),
            other => files.push(PathBuf::from(other)),
        }
        i += 1;
    }
    let first = files.first().ok_or("build --target wasm32 needs a .tmxl file")?;
    let stem = first.file_stem().and_then(|s| s.to_str()).unwrap_or("program").to_string();
    let out = out.unwrap_or_else(|| PathBuf::from("build").join(format!("{}.wasm", stem)));
    Ok(WasmOptions { files, out, restricted, stack: stack * 1024, listing })
}

/// `build --target wasm32 <file.tmxl>... [-o <file.wasm>] [--unrestricted] [--stack <KiB>]`: checks the program for wasm32 in the restricted mode of `start` and writes its WebAssembly module with the sandbox checks, or without both as `test` runs a program (ADR 0158).
fn run_build_wasm(args: &[String]) -> R<()> {
    let opts = parse_wasm_args(args)?;
    let embed_dir = opts.files[0].parent().map(Path::to_path_buf).unwrap_or_default();
    let prog = load_program(&opts.files)?;
    let checked = sema::check_for(&prog, &embed_dir, false, opts.restricted, Target::Wasm32)?;
    let out = codegen::generate_wasm(&checked, opts.stack, opts.restricted)?;
    if opts.listing {
        eprintln!("{}", out.layout.listing);
    }
    if let Some(parent) = opts.out.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {}", parent.display(), e))?;
    }
    write(&opts.out, &out.module)?;
    let memory = out.layout.blob.len() as u64 + out.layout.bss_size;
    println!(
        "wrote {} ({} bytes: {} procedures, {} statics, memory {} bytes with a stack of {} KiB, heap from {:#x})",
        opts.out.display(),
        out.module.len(),
        checked.procs.len(),
        checked.statics.len(),
        memory,
        opts.stack / 1024,
        memory
    );
    Ok(())
}

/// Assembles the boot code and the loader, compiles the kernel unless `no_kernel`, and lays out the image and the loader in memory.
pub fn produce(m: &Manifest, no_kernel: bool) -> R<Outputs> {
    let target = Target::parse(&m.string_or("kernel", "target", "x86_64")?)?;
    if target == Target::Aarch64 {
        return produce_a64(m, no_kernel);
    }
    let image_name = m.string("image", "out")?;
    let stage2_sectors = m.int_or("image", "stage2_sectors", 8)? as usize;

    let stage1_path = m.path(&m.string("image", "stage1")?);
    let stage2_path = m.path(&m.string("image", "stage2")?);
    let stage1 = assemble_file(&stage1_path, 0x7C00, x86::Mode::Real16)?;
    let stage2 = assemble_file(&stage2_path, 0x7E00, x86::Mode::Real16)?;
    let efi = if m.has_section("efi") {
        let out = m.string("efi", "out")?;
        let loader_path = m.path(&m.string("efi", "loader")?);
        if !loader_path.is_file() {
            return Err(format!("[efi] loader {} does not exist", loader_path.display()));
        }
        let loader = assemble_file(&loader_path, image::EFI_ORG, x86::Mode::Long64)?;
        Some((out, loader, loader_path))
    } else {
        None
    };

    let mut listing = String::new();
    listing.push_str(&format!("== {} ==\n{}\n", stage1_path.display(), stage1.listing));
    listing.push_str(&format!("== {} ==\n{}\n", stage2_path.display(), stage2.listing));
    let mut map = String::new();
    for (name, value) in &stage1.symbols {
        map.push_str(&format!("{:016X} stage1.{}\n", value, name));
    }
    for (name, value) in &stage2.symbols {
        map.push_str(&format!("{:016X} stage2.{}\n", value, name));
    }
    if let Some((_, loader, loader_path)) = &efi {
        listing.push_str(&format!("== {} ==\n{}\n", loader_path.display(), loader.listing));
        for (name, value) in &loader.symbols {
            map.push_str(&format!("{:016X} efi.{}\n", value, name));
        }
    }

    let (kernel, kernel_memory) = if no_kernel {
        eprintln!("note: building without a kernel");
        (Vec::new(), 0)
    } else {
        materialize_generated(m)?;
        compile_kernel(m, &mut map, &mut listing)?
    };

    let image = image::build_image(&stage1.bytes, &stage2.bytes, stage2_sectors, &kernel)?;
    let efi = match efi {
        Some((out, loader, _)) => Some((out, image::build_efi(&loader.bytes, &loader.symbols, &kernel, kernel_memory)?)),
        None => None,
    };
    Ok(Outputs { image_name, image, stage2_sectors, kernel_sectors: kernel.len().div_ceil(image::SECTOR), efi, map, listing, loader_len: 0 })
}

/// An aarch64 image (ADR 0132): the loader assembled at `[image] base`, the kernel at its label `kernel`, which is `[kernel] load_address`, and the image's size with the kernel's bss and stack in the loader's `image_size`.
fn produce_a64(m: &Manifest, no_kernel: bool) -> R<Outputs> {
    let image_name = m.string("image", "out")?;
    let base = m.int("image", "base")? as u64;
    let load_address = m.int_or("kernel", "load_address", 0x10_0000)? as u64;
    let loader_path = m.path(&m.string("image", "loader")?);
    let src = std::fs::read_to_string(&loader_path).map_err(|e| format!("cannot read {}: {}", loader_path.display(), e))?;
    let name = loader_path.to_string_lossy().to_string();
    let loader = asm::assemble_a64(&src, &name, base as i64, &|_| false)?;
    if !loader.fixups.is_empty() {
        return Err(format!("{}: boot code cannot reference external symbols", name));
    }
    let label = |l: &str| loader.symbols.iter().find(|(n, _)| n == l).map(|(_, v)| *v as u64).ok_or(format!("{}: the loader needs the label {}", name, l));
    let kernel_at = label("kernel")?;
    if kernel_at != load_address {
        return Err(format!("{}: the label kernel lies at {:#x}, the kernel loads at {:#x}", name, kernel_at, load_address));
    }
    let size_at = (label("image_size")? - base) as usize;
    let loader_len = (kernel_at - base) as usize;
    if loader.bytes.len() > loader_len {
        return Err(format!("{}: the loader runs past its label kernel", name));
    }
    let mut listing = format!("== {} ==\n{}\n", loader_path.display(), loader.listing);
    let mut map = String::new();
    for (n, value) in &loader.symbols {
        map.push_str(&format!("{:016X} loader.{}\n", value, n));
    }
    let (kernel, kernel_memory) = if no_kernel {
        eprintln!("note: building without a kernel");
        (Vec::new(), 0)
    } else {
        materialize_generated(m)?;
        compile_kernel_for(m, Target::Aarch64, &mut map, &mut listing)?
    };
    let mut image = loader.bytes.clone();
    image.resize(loader_len, 0);
    image.extend_from_slice(&kernel);
    let size = loader_len as u64 + kernel_memory;
    image[size_at..size_at + 8].copy_from_slice(&size.to_le_bytes());
    Ok(Outputs { image_name, image, stage2_sectors: 0, kernel_sectors: 0, efi: None, map, listing, loader_len })
}

/// Writes the files of the `[generated]` section from hex values in the environment or the manifest's `.env`.
pub fn materialize_generated(m: &Manifest) -> R<()> {
    for (path, var) in m.section_strings("generated") {
        let hex = lookup_env(&m.dir, &var)?;
        let bytes = decode_hex(&hex).map_err(|e| format!("{}: {}", var, e))?;
        let target = m.path(&path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {}", parent.display(), e))?;
        }
        write(&target, &bytes)?;
        eprintln!("generated {} from {} ({} bytes)", target.display(), var, bytes.len());
    }
    Ok(())
}

/// A variable from the process environment, else from `<dir>/.env`.
fn lookup_env(dir: &Path, var: &str) -> R<String> {
    if let Ok(v) = std::env::var(var) {
        if !v.trim().is_empty() {
            return Ok(v.trim().to_string());
        }
    }
    let env_path = dir.join(".env");
    if let Ok(text) = std::fs::read_to_string(&env_path) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == var {
                    let v = v.trim().trim_matches('"').trim_matches('\'');
                    if !v.is_empty() {
                        return Ok(v.to_string());
                    }
                }
            }
        }
    }
    Err(format!(
        "{} is not set; put it into {} (see .env.example) or run scripts/init-env.ps1",
        var,
        env_path.display()
    ))
}

fn decode_hex(hex: &str) -> R<Vec<u8>> {
    let clean: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.len() % 2 != 0 || clean.is_empty() {
        return Err("expected an even number of hex digits".to_string());
    }
    (0..clean.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&clean[i..i + 2], 16).map_err(|_| "invalid hex digit".to_string()))
        .collect()
}

/// Parses, checks and generates the kernel; appends its symbols and listing, and returns the blob with the bytes up to its end of bss and stack.
pub fn compile_kernel(m: &Manifest, map: &mut String, listing: &mut String) -> R<(Vec<u8>, u64)> {
    compile_kernel_for(m, Target::X86_64, map, listing)
}

/// `compile_kernel` for a target.
pub fn compile_kernel_for(m: &Manifest, target: Target, map: &mut String, listing: &mut String) -> R<(Vec<u8>, u64)> {
    let load_address = m.int_or("kernel", "load_address", 0x10_0000)? as u64;
    let stack_size = m.int_or("kernel", "stack_size", 65536)? as u64;
    let sources: Vec<PathBuf> = m.list("kernel", "sources")?.iter().map(|s| m.path(s)).collect();
    let prog = load_program(&sources)?;
    let checked = sema::check_kernel_for(&prog, &m.dir, target)?;
    let out = codegen::generate_for(&checked, target, load_address, stack_size, EntryKind::Boot, false)?;
    for (name, off) in &out.symbols {
        map.push_str(&format!("{:016X} kernel.{}\n", load_address + off, name));
    }
    listing.push_str(&format!("== kernel ==\n{}\n", out.listing));
    eprintln!(
        "kernel: {} procedures, {} statics, text {} bytes, blob {} bytes, bss {} bytes, {} trust casts",
        checked.procs.len(),
        checked.statics.len(),
        out.text_size,
        out.blob.len(),
        out.bss_size,
        checked.trust_count
    );
    if checked.frame_escapes > 0 {
        eprintln!("checker: {} frame@ pointers handed to mem@ parameters", checked.frame_escapes);
    }
    if checked.arena_escapes > 0 {
        eprintln!("checker: {} arena pointers handed to mem@ parameters", checked.arena_escapes);
    }
    if checked.declassify_count + checked.secret_stores + checked.secret_escapes > 0 {
        eprintln!(
            "checker: {} secret values declassified, {} secret stores, {} secret pointers handed to plain pointers",
            checked.declassify_count, checked.secret_stores, checked.secret_escapes
        );
    }
    eprintln!("checker: {} index checks, {} indexes proven in range", checked.index_checks.len(), checked.index_proven);
    let memory = out.blob.len() as u64 + out.bss_size;
    Ok((out.blob, memory))
}

/// Compiles the given files for in-process execution; with `run`, calls kmain and returns its result as the exit code.
pub fn run_host(args: &[String], run: bool) -> R<i32> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut target = Target::X86_64;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--target" {
            i += 1;
            target = Target::parse_cli(args.get(i).ok_or("--target needs x86_64, aarch64 or wasm32")?)?;
        } else if !args[i].starts_with("--") {
            files.push(PathBuf::from(&args[i]));
        }
        i += 1;
    }
    if files.is_empty() {
        return Err("give at least one .tmxl file".to_string());
    }
    let restricted = args.iter().any(|a| a == "--restricted");
    let embed_dir = files[0].parent().map(Path::to_path_buf).unwrap_or_default();
    let prog = load_program(&files)?;
    let checked = sema::check_for(&prog, &embed_dir, false, restricted, target)?;
    if target == Target::Wasm32 {
        let out = codegen::generate_wasm(&checked, WASM_STACK_KIB * 1024, restricted)?;
        eprintln!(
            "checked for wasm32: {} procedures, {} statics, module {} bytes, {} trust casts",
            checked.procs.len(),
            checked.statics.len(),
            out.module.len(),
            checked.trust_count
        );
        if args.iter().any(|a| a == "--listing") {
            eprintln!("{}", out.layout.listing);
        }
        if run {
            return Err("run takes x86_64 or aarch64; a wasm32 module runs with node scripts/wasm/run.mjs".to_string());
        }
        return Ok(0);
    }
    if target == Target::Aarch64 {
        let out = codegen::generate_for(&checked, target, crate::qemu::PROG, 0, EntryKind::Host, restricted)?;
        eprintln!(
            "checked for aarch64: {} procedures, {} statics, text {} bytes, {} trust casts, image {:016X}",
            checked.procs.len(),
            checked.statics.len(),
            out.text_size,
            checked.trust_count,
            out.image_hash()
        );
        if args.iter().any(|a| a == "--listing") {
            eprintln!("{}", out.listing);
        }
        if !run {
            return Ok(0);
        }
        let result = crate::qemu::run(&out)?;
        println!("result: {}", result);
        return Ok(result.min(100) as i32);
    }
    let out = codegen::generate(&checked, 0, 0, EntryKind::Host, restricted)?;
    eprintln!(
        "checked: {} procedures, {} statics, text {} bytes, {} trust casts",
        checked.procs.len(),
        checked.statics.len(),
        out.text_size,
        checked.trust_count
    );
    if args.iter().any(|a| a == "--listing") {
        eprintln!("{}", out.listing);
    }
    if !run {
        return Ok(0);
    }
    let result = crate::host::run(&out)?;
    println!("result: {}", result);
    Ok(result.min(100) as i32)
}

/// Loads the root files and everything they `use`, once each, into one program.
pub fn load_program(roots: &[PathBuf]) -> R<Program> {
    let mut prog = Program::default();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut queue: Vec<PathBuf> = roots.iter().rev().cloned().collect();
    let mut next_id = 0;
    while let Some(path) = queue.pop() {
        let canon = path.canonicalize().map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        if !seen.insert(canon) {
            continue;
        }
        let src = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        let name = path.to_string_lossy().replace('\\', "/");
        let parsed = parse_source(&src, &name, &mut next_id)?;
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        for (used, _) in parsed.uses.iter().rev() {
            // A path from the root, such as use "/lib/sys.tmxl", starts at the working directory, as it starts at the disk's root on TamXOs.
            match used.strip_prefix('/') {
                Some(rest) => queue.push(PathBuf::from(rest.trim_start_matches('/'))),
                None => queue.push(dir.join(used)),
            }
        }
        prog.merge(parsed);
    }
    Ok(prog)
}

fn assemble_file(path: &Path, org: i64, mode: x86::Mode) -> R<asm::Assembled> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
    let name = path.to_string_lossy().to_string();
    let a = asm::assemble(&src, &name, mode, org, &|_| false)?;
    if !a.fixups.is_empty() {
        return Err(format!("{}: boot code cannot reference external symbols", name));
    }
    Ok(a)
}

pub(crate) fn write(path: &Path, bytes: &[u8]) -> R<()> {
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {}", path.display(), e))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_LOADER: &str = "bits 64\norg 0x1000\nefi_main:\n    xor eax, eax\n    ret\nalign 8\nkernel_offset: dq 0\nkernel_size: dq 0\nkernel_memory: dq 0\n";

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tamxlc-build-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn manifest(dir: &Path, efi: &str) -> PathBuf {
        let boot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../boot");
        let slash = |p: PathBuf| p.to_string_lossy().replace('\\', "/");
        let text = format!(
            "[image]\nout = \"t.img\"\nstage1 = \"{}\"\nstage2 = \"{}\"\nstage2_sectors = 8\n{}",
            slash(boot.join("stage1.asm")),
            slash(boot.join("stage2.asm")),
            efi
        );
        let path = dir.join("t.toml");
        std::fs::write(&path, text).unwrap();
        path
    }

    fn build(path: &Path, out: &Path) -> R<()> {
        let args = [path.to_string_lossy().to_string(), "--no-kernel".to_string(), "--out".to_string(), out.to_string_lossy().to_string()];
        run_build(&args)
    }

    #[test]
    fn efi_section_writes_the_loader() {
        let dir = scratch("efi");
        std::fs::write(dir.join("loader.asm"), TEST_LOADER).unwrap();
        let m = manifest(&dir, "[efi]\nout = \"t.efi\"\nloader = \"loader.asm\"\n");
        build(&m, &dir.join("out")).unwrap();
        let img = std::fs::read(dir.join("out/t.img")).unwrap();
        assert_eq!(img.len(), 42 * 512);
        let efi = std::fs::read(dir.join("out/t.efi")).unwrap();
        assert_eq!(&efi[0..2], b"MZ");
        assert_eq!(efi.len(), 0x200 + 0x1000);
        assert_eq!(u32::from_le_bytes(efi[0x58 + 16..0x58 + 20].try_into().unwrap()), 0x1000);
        assert_eq!(&efi[0x200..0x203], &[0x31, 0xC0, 0xC3]);
        assert_eq!(u64::from_le_bytes(efi[0x208..0x210].try_into().unwrap()), 0x1000);
        let map = std::fs::read_to_string(dir.join("out/t.map")).unwrap();
        assert!(map.contains("0000000000001000 efi.efi_main"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_efi_section_there_is_no_second_output() {
        let dir = scratch("noefi");
        let m = manifest(&dir, "");
        build(&m, &dir.join("out")).unwrap();
        assert!(dir.join("out/t.img").is_file());
        assert_eq!(std::fs::read_dir(dir.join("out")).unwrap().count(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_loader_fails_clearly() {
        let dir = scratch("missing");
        let m = manifest(&dir, "[efi]\nout = \"t.efi\"\nloader = \"nowhere.asm\"\n");
        let err = build(&m, &dir.join("out")).unwrap_err();
        assert!(err.starts_with("[efi] loader ") && err.ends_with("nowhere.asm does not exist"), "{}", err);
        assert!(!dir.join("out").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A manifest whose kernel is one file of `src` for `target`, with the repository's aarch64 loader.
    fn target_manifest(dir: &Path, target: &str, src: &str) -> PathBuf {
        std::fs::write(dir.join("k.tmxl"), src).unwrap();
        let loader = Path::new(env!("CARGO_MANIFEST_DIR")).join("../boot/a64.asm");
        let path = dir.join("t.toml");
        let text = format!(
            "[image]\nout = \"t.img\"\nloader = \"{}\"\nbase = 0x40200000\n\n[kernel]\ntarget = \"{}\"\nload_address = 0x40203000\nstack_size = 65536\nsources = [\"k.tmxl\"]\n",
            loader.to_string_lossy().replace('\\', "/"),
            target
        );
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn a_program_builds_as_a_webassembly_module() {
        let dir = scratch("wasm");
        let src = dir.join("p.tmxl");
        std::fs::write(&src, "static a: [u64; 4]\nproc kmain(u: u64) -> u64 in boot\n    p = &a[0]\n    return p[u] + 1\nend\n").unwrap();
        let file = src.to_string_lossy().to_string();
        let out = dir.join("out").join("p.wasm");
        let args = |more: &[&str]| -> Vec<String> { ["--target", "wasm32", file.as_str()].iter().chain(more).map(|s| s.to_string()).collect() };
        run_build(&args(&["-o", &out.to_string_lossy(), "--stack", "64"])).unwrap();
        let module = std::fs::read(&out).unwrap();
        assert_eq!(&module[..8], b"\0asm\x01\0\0\0");
        run_build(&args(&["-o", &out.to_string_lossy(), "--unrestricted"])).unwrap();
        assert!(std::fs::read(&out).unwrap().len() < module.len(), "without the sandbox checks");
        std::fs::write(&src, "proc kmain(u: u64) -> u64 in boot\n    return trust u64 &u\nend\n").unwrap();
        assert!(run_build(&args(&[])).err().unwrap_or_default().ends_with("p.tmxl:2: trust is not allowed in a run program"), "restricted as start");
        run_build(&args(&["-o", &out.to_string_lossy(), "--unrestricted"])).unwrap();
        assert_eq!(run_build(&args(&["--stack", "8"])).err().as_deref(), Some("--stack takes 64 to 262144 KiB, not 8"));
        assert_eq!(run_build(&args(&["--frob"])).err().as_deref(), Some("unexpected argument --frob"));
        let a64 = vec!["--target".to_string(), "aarch64".to_string(), file.clone()];
        assert_eq!(run_build(&a64).err().as_deref(), Some("build takes --target wasm32 for a program; a manifest names its machine in [kernel] target"));
        assert_eq!(run_host(&args(&[]), false), Ok(0));
        assert_eq!(run_host(&args(&[]), true).err().as_deref(), Some("run takes x86_64 or aarch64; a wasm32 module runs with node scripts/wasm/run.mjs"));
        let risc = vec!["--target".to_string(), "risc".to_string(), file.clone()];
        assert_eq!(run_host(&risc, false).err().as_deref(), Some("unknown target 'risc'; use x86_64, aarch64 or wasm32"));
        let m = Manifest::load(&target_manifest(&dir, "wasm32", "proc kmain(u: u64) in boot\nend\n")).unwrap();
        assert_eq!(produce(&m, false).err().as_deref(), Some("unknown target 'wasm32'; use x86_64 or aarch64"), "a manifest builds no module");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_aarch64_manifest_builds_the_loader_and_the_kernel() {
        let dir = scratch("aarch64");
        let kernel = "static room: [u8; 5000]\nproc kmain(dtb: u64) in boot\n    room[0] <- dtb as u8\n    cpu.hlt()\nend\n";
        let m = Manifest::load(&target_manifest(&dir, "aarch64", kernel)).unwrap();
        let out = produce(&m, false).unwrap();
        assert_eq!(out.loader_len, 0x3000);
        assert_eq!(&out.image[0x38..0x3C], b"ARM\x64");
        assert_eq!(out.image[0..4], 0x1400_0010u32.to_le_bytes(), "b entry, past the 64-byte header");
        let size = u64::from_le_bytes(out.image[16..24].try_into().unwrap());
        assert!(size >= out.image.len() as u64 + 5000 + 65536, "{}", size);
        assert_eq!(out.image[0x3000..0x3004], 0xAA00_03F3u32.to_le_bytes(), "mov x19, x0 opens the kernel");
        assert!(out.map.contains("loader.kernel") && out.map.contains("kernel.kmain"));
        let m = Manifest::load(&target_manifest(&dir, "aarch64", "static com: port@u8 = 0x3F8\nproc kmain(u: u64) -> u64 in boot\n    return u\nend\n")).unwrap();
        let err = produce(&m, false).err().unwrap_or_default();
        assert!(err.ends_with("k.tmxl:1: port@ is x86-64 only; this build targets aarch64"), "{}", err);
        let text = std::fs::read_to_string(dir.join("t.toml")).unwrap().replace("0x40203000", "0x40204000");
        std::fs::write(dir.join("t.toml"), text).unwrap();
        let m = Manifest::load(&dir.join("t.toml")).unwrap();
        let err = produce(&m, false).err().unwrap_or_default();
        assert!(err.ends_with("the label kernel lies at 0x40203000, the kernel loads at 0x40204000"), "{}", err);
        let m = Manifest::load(&target_manifest(&dir, "risc", kernel)).unwrap();
        assert_eq!(produce(&m, false).err().as_deref(), Some("unknown target 'risc'; use x86_64 or aarch64"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
