//! Tests of the kernel split (M85, ADR 0120, ADR 0124, ADR 0126): a portable kernel file never `use`s a file under kernel/arch/ or kernel/virt/, and the portable files check for aarch64 with the stand-ins of kernel/arch/test/arch.tmxl and boot.tmxl and the absent hypervisor of kernel/virt/none.tmxl, and the AArch64 emitter generates them (ADR 0130).

use std::path::{Path, PathBuf};

use crate::build::load_program;
use crate::lang::{codegen, parse_source, sema};
use crate::target::Target;

const STAND_INS: &str = "kernel/arch/test/arch.tmxl";
const BOOT_STAND_INS: &str = "kernel/arch/test/boot.tmxl";
const NO_HYPERVISOR: &str = "kernel/virt/none.tmxl";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The path a `use` in a file of dir names, relative to the repository; a leading slash starts at the repository.
fn resolve(dir: &str, used: &str) -> String {
    let mut parts: Vec<&str> = if used.starts_with('/') { Vec::new() } else { dir.split('/').filter(|p| !p.is_empty()).collect() };
    for p in used.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(p),
        }
    }
    parts.join("/")
}

/// The files a file uses, relative to the repository.
fn uses_of(file: &str) -> Vec<String> {
    let src = std::fs::read_to_string(repo().join(file)).unwrap_or_else(|e| panic!("cannot read {}: {}", file, e));
    let mut id = 0;
    let parsed = parse_source(&src, file, &mut id).unwrap_or_else(|e| panic!("{}", e));
    let dir = file.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    parsed.uses.iter().map(|(u, _)| resolve(dir, u)).collect()
}

/// Every .tmxl file under kernel/ outside kernel/arch/, kernel/virt/, the host tests and their folders.
fn portable_files() -> Vec<String> {
    fn walk(dir: &Path, rel: &str, out: &mut Vec<String>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap()).collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().to_string();
            let path = format!("{}/{}", rel, name);
            if e.file_type().unwrap().is_dir() {
                if name != "tests" && path != "kernel/arch" && path != "kernel/virt" {
                    walk(&e.path(), &path, out);
                }
            } else if name.ends_with(".tmxl") && !name.ends_with("_test.tmxl") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(&repo().join("kernel"), "kernel", &mut out);
    out
}

#[test]
fn portable_files_never_use_arch_or_virt() {
    let files = portable_files();
    assert!(files.len() > 150, "{} portable files", files.len());
    for f in &files {
        for u in uses_of(f) {
            assert!(
                !u.starts_with("kernel/arch/") && !u.starts_with("kernel/virt/"),
                "{} uses {}; portable files reach the architecture and the hypervisor by name",
                f,
                u
            );
        }
    }
}

#[test]
fn portable_files_check_for_aarch64() {
    let mut roots: Vec<PathBuf> = portable_files().iter().map(|f| repo().join(f)).collect();
    roots.push(repo().join(STAND_INS));
    roots.push(repo().join(BOOT_STAND_INS));
    roots.push(repo().join(NO_HYPERVISOR));
    let prog = load_program(&roots).unwrap();
    let checked = sema::check_for(&prog, &repo(), false, false, Target::Aarch64).unwrap_or_else(|e| panic!("{}", e));
    // The AArch64 emitter takes every portable file too (ADR 0130).
    if let Err(e) = codegen::generate_for(&checked, Target::Aarch64, 0x4020_0000, 0, codegen::EntryKind::Host, false) {
        panic!("{}", e);
    }
}
