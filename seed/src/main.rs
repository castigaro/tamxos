//! Command-line entry point of the seed compiler.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("build") => match tamxlc::build::run_build(&args[1..]) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("error: {}", e);
                1
            }
        },
        Some("stick") => match tamxlc::stick::run_stick(&args[1..]) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("error: {}", e);
                1
            }
        },
        Some("sdcard") => match tamxlc::sdcard::run_sdcard(&args[1..]) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("error: {}", e);
                1
            }
        },
        Some("netboot") => match tamxlc::sdcard::run_netboot(&args[1..]) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("error: {}", e);
                1
            }
        },
        Some(cmd @ ("check" | "run")) => match tamxlc::build::run_host(&args[1..], cmd == "run") {
            Ok(code) => code,
            Err(e) => {
                eprintln!("error: {}", e);
                1
            }
        },
        _ => {
            eprintln!("usage: tamxlc build <manifest.toml> [--out <dir>] [--no-kernel]");
            eprintln!("       tamxlc build --target wasm32 <file.tmxl>... [-o <file.wasm>] [--unrestricted] [--stack <KiB>]   write a WebAssembly module of a program, checked and guarded as start runs it, default build/<file>.wasm with a stack of 1024 KiB");
            eprintln!("       tamxlc stick <manifest.toml> [--size <MiB>] [--out <dir>] [--no-kernel] [--active]   write the USB stick image tamxos-stick.img, default 1024 MiB; --active marks the MBR entry active for picky BIOSes");
            eprintln!("       tamxlc sdcard <manifest.toml> [--firmware <dir>] [--size <MiB>] [--keys <.env>] [--timezone <zone>] [--out <dir>]   write the Raspberry Pi's SD card image tamxos-sd.img, default 1024 MiB, with the firmware of build/pi-firmware");
            eprintln!("       tamxlc netboot <manifest.toml> [--firmware <dir>] [--out <dir>]   write the Pi's boot files into build/pi-boot for its start over the network");
            eprintln!("       tamxlc check [--restricted] [--target <name>] <file.tmxl>...   compile for the host without running; x86_64, aarch64 or wasm32");
            eprintln!("       tamxlc run [--restricted] [--target <name>] <file.tmxl>...     compile for the host, run kmain, print the result; x86_64 or aarch64");
            2
        }
    };
    std::process::exit(code);
}
