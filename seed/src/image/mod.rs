//! Image writers: the raw disk image (stage 1, the empty GPT area, stage 2 and the kernel) and the UEFI loader `tamxos.efi`.

pub const SECTOR: usize = 512;
pub const KERNEL_SECTORS_OFFSET: usize = 0x1B0;
pub const STAGE2_SECTORS_OFFSET: usize = 0x1B4;
/// Bytes of sector 0 that the disk owns: the disk signature and the partition table.
pub const MBR_DISK_START: usize = 0x1B8;
pub const MBR_DISK_END: usize = 0x1FE;
/// First sector of stage 2, right after the primary GPT.
pub const STAGE2_LBA: usize = 34;
/// The install marker's sector; stage 2 and the kernel end before it.
pub const MARKER_LBA: usize = 8191;

/// Lays out the image and patches the sector counts into stage 1.
pub fn build_image(stage1: &[u8], stage2: &[u8], stage2_sectors: usize, kernel: &[u8]) -> Result<Vec<u8>, String> {
    if stage1.len() != SECTOR {
        return Err(format!("stage 1 must be exactly {} bytes, got {}", SECTOR, stage1.len()));
    }
    if stage1[510] != 0x55 || stage1[511] != 0xAA {
        return Err("stage 1 lacks the 55 AA boot signature".to_string());
    }
    if stage1[MBR_DISK_START..MBR_DISK_END].iter().any(|&b| b != 0) {
        return Err("stage 1 must leave 0x1B8-0x1FD zero for the partition table".to_string());
    }
    if stage2_sectors > 0xFFFF || stage2.len() > stage2_sectors * SECTOR {
        return Err(format!("stage 2 is {} bytes, limit is {} sectors", stage2.len(), stage2_sectors));
    }
    let kernel_sectors = kernel.len().div_ceil(SECTOR);
    let kernel_lba = STAGE2_LBA + stage2_sectors;
    if kernel_lba + kernel_sectors > MARKER_LBA {
        return Err(format!(
            "kernel is {} sectors, the BIOS boot partition holds {}",
            kernel_sectors,
            MARKER_LBA.saturating_sub(kernel_lba)
        ));
    }
    let mut image = Vec::with_capacity((kernel_lba + kernel_sectors) * SECTOR);
    image.extend_from_slice(stage1);
    image[KERNEL_SECTORS_OFFSET..KERNEL_SECTORS_OFFSET + 4].copy_from_slice(&(kernel_sectors as u32).to_le_bytes());
    image[STAGE2_SECTORS_OFFSET..STAGE2_SECTORS_OFFSET + 2].copy_from_slice(&(stage2_sectors as u16).to_le_bytes());
    image.resize(STAGE2_LBA * SECTOR, 0);
    image.extend_from_slice(stage2);
    image.resize(kernel_lba * SECTOR, 0);
    image.extend_from_slice(kernel);
    image.resize((kernel_lba + kernel_sectors) * SECTOR, 0);
    Ok(image)
}

pub const EFI_ORG: i64 = 0x1000;
pub const EFI_IMAGE_BASE: u64 = 0x1000_0000;
pub const EFI_SECTION_ALIGN: usize = 0x1000;
pub const EFI_FILE_ALIGN: usize = 0x200;
pub const EFI_HEADERS: usize = 0x200;
pub const EFI_PE_OFFSET: usize = 0x40;
pub const EFI_OPT_OFFSET: usize = EFI_PE_OFFSET + 4 + 20;
pub const EFI_OPT_SIZE: usize = 240;
pub const EFI_SECTION_OFFSET: usize = EFI_OPT_OFFSET + EFI_OPT_SIZE;
pub const EFI_TEXT_FLAGS: u32 = 0xE000_0060;

fn put16(out: &mut [u8], at: usize, v: u16) {
    out[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(out: &mut [u8], at: usize, v: u32) {
    out[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put64(out: &mut [u8], at: usize, v: u64) {
    out[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

/// The section offset of a loader symbol that must hold `size` bytes inside the loader.
fn loader_symbol(loader: &[u8], symbols: &[(String, i64)], name: &str, size: usize) -> Result<usize, String> {
    let value = symbols
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| *v)
        .ok_or_else(|| format!("the UEFI loader lacks the symbol {}", name))?;
    let off = value - EFI_ORG;
    if off < 0 || off as usize + size > loader.len() {
        return Err(format!("the UEFI loader's symbol {} lies outside its code", name));
    }
    Ok(off as usize)
}

/// Writes the PE32+ EFI application: the loader assembled at `org 0x1000`, padded to 4 KiB, then the kernel blob, in one section.
pub fn build_efi(loader: &[u8], symbols: &[(String, i64)], kernel: &[u8], kernel_memory: u64) -> Result<Vec<u8>, String> {
    let entry = loader_symbol(loader, symbols, "efi_main", 1)?;
    let at_offset = loader_symbol(loader, symbols, "kernel_offset", 8)?;
    let at_size = loader_symbol(loader, symbols, "kernel_size", 8)?;
    let at_memory = loader_symbol(loader, symbols, "kernel_memory", 8)?;
    let kernel_offset = loader.len().next_multiple_of(EFI_SECTION_ALIGN);
    let virtual_size = kernel_offset + kernel.len();
    let raw_size = virtual_size.next_multiple_of(EFI_FILE_ALIGN);
    let image_size = EFI_ORG as usize + virtual_size.next_multiple_of(EFI_SECTION_ALIGN);
    if image_size > u32::MAX as usize {
        return Err("the UEFI image is too large".to_string());
    }

    let mut out = vec![0u8; EFI_HEADERS + raw_size];
    out[0] = b'M';
    out[1] = b'Z';
    put32(&mut out, 0x3C, EFI_PE_OFFSET as u32);
    out[EFI_PE_OFFSET..EFI_PE_OFFSET + 4].copy_from_slice(b"PE\0\0");
    let coff = EFI_PE_OFFSET + 4;
    put16(&mut out, coff, 0x8664);
    put16(&mut out, coff + 2, 1);
    put16(&mut out, coff + 16, EFI_OPT_SIZE as u16);
    put16(&mut out, coff + 18, 0x0022);

    let opt = EFI_OPT_OFFSET;
    put16(&mut out, opt, 0x20B);
    put32(&mut out, opt + 4, raw_size as u32);
    put32(&mut out, opt + 16, (EFI_ORG as usize + entry) as u32);
    put32(&mut out, opt + 20, EFI_ORG as u32);
    put64(&mut out, opt + 24, EFI_IMAGE_BASE);
    put32(&mut out, opt + 32, EFI_SECTION_ALIGN as u32);
    put32(&mut out, opt + 36, EFI_FILE_ALIGN as u32);
    put32(&mut out, opt + 56, image_size as u32);
    put32(&mut out, opt + 60, EFI_HEADERS as u32);
    put16(&mut out, opt + 68, 10);
    put32(&mut out, opt + 108, 16);

    let sec = EFI_SECTION_OFFSET;
    out[sec..sec + 5].copy_from_slice(b".text");
    put32(&mut out, sec + 8, virtual_size as u32);
    put32(&mut out, sec + 12, EFI_ORG as u32);
    put32(&mut out, sec + 16, raw_size as u32);
    put32(&mut out, sec + 20, EFI_HEADERS as u32);
    put32(&mut out, sec + 36, EFI_TEXT_FLAGS);

    let body = EFI_HEADERS;
    out[body..body + loader.len()].copy_from_slice(loader);
    put64(&mut out, body + at_offset, kernel_offset as u64);
    put64(&mut out, body + at_size, kernel.len() as u64);
    put64(&mut out, body + at_memory, kernel_memory);
    out[body + kernel_offset..body + kernel_offset + kernel.len()].copy_from_slice(kernel);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage1() -> Vec<u8> {
        let mut s1 = vec![0u8; 512];
        s1[510] = 0x55;
        s1[511] = 0xAA;
        s1
    }

    #[test]
    fn layout_and_patching() {
        let s1 = stage1();
        let s2 = vec![0xAAu8; 100];
        let kernel = vec![0x11u8; 1000];
        let img = build_image(&s1, &s2, 8, &kernel).unwrap();
        assert_eq!(img.len(), (34 + 8 + 2) * 512);
        assert_eq!(&img[0x1B0..0x1B4], &[2, 0, 0, 0]);
        assert_eq!(&img[0x1B4..0x1B6], &[8, 0]);
        assert!(img[0x1B6..0x1FE].iter().all(|&b| b == 0));
        assert_eq!(&img[510..512], &[0x55, 0xAA]);
        assert!(img[512..34 * 512].iter().all(|&b| b == 0));
        assert_eq!(img[34 * 512], 0xAA);
        assert_eq!(img[34 * 512 + 100], 0);
        assert_eq!(img[42 * 512], 0x11);
        assert_eq!(img[42 * 512 + 1000], 0);
        assert!(build_image(&vec![0u8; 512], &s2, 8, &kernel).is_err());
        assert!(build_image(&s1, &vec![0u8; 5000], 8, &kernel).is_err());
        let mut dirty = s1.clone();
        dirty[0x1BE] = 0x80;
        assert!(build_image(&dirty, &s2, 8, &kernel).unwrap_err().contains("0x1B8-0x1FD"));
        let mut sig = s1.clone();
        sig[0x1B8] = 1;
        assert!(build_image(&sig, &s2, 8, &kernel).is_err());
        let mut fields = s1.clone();
        fields[0x1B0] = 0x77;
        fields[0x1B7] = 0x77;
        assert!(build_image(&fields, &s2, 8, &kernel).is_ok());
    }

    #[test]
    fn kernel_must_end_before_the_marker() {
        let s1 = stage1();
        let fits = vec![0u8; (8191 - 42) * 512];
        let img = build_image(&s1, &[], 8, &fits).unwrap();
        assert_eq!(img.len(), 8191 * 512);
        let big = vec![0u8; (8191 - 42) * 512 + 1];
        let err = build_image(&s1, &[], 8, &big).unwrap_err();
        assert_eq!(err, "kernel is 8150 sectors, the BIOS boot partition holds 8149");
    }

    fn u16_at(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    fn u64_at(b: &[u8], at: usize) -> u64 {
        u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
    }

    fn loader() -> (Vec<u8>, Vec<(String, i64)>) {
        let mut code = vec![0xCCu8; 0x1234];
        code[0x10] = 0xC3;
        let syms = vec![
            ("efi_main".to_string(), 0x1010),
            ("kernel_offset".to_string(), 0x1200),
            ("kernel_size".to_string(), 0x1208),
            ("kernel_memory".to_string(), 0x1210),
            ("efi_main.next".to_string(), 0x1011),
        ];
        (code, syms)
    }

    #[test]
    fn efi_headers() {
        let (code, syms) = loader();
        let kernel: Vec<u8> = (0..3000u32).map(|i| (i % 251) as u8).collect();
        let efi = build_efi(&code, &syms, &kernel, 0x9000).unwrap();
        let virtual_size = 0x2000 + 3000;
        let raw_size = (virtual_size + 511) / 512 * 512;
        assert_eq!(efi.len(), 0x200 + raw_size);
        assert_eq!(&efi[0..2], b"MZ");
        assert!(efi[2..0x3C].iter().all(|&b| b == 0));
        assert_eq!(u32_at(&efi, 0x3C), 0x40);
        assert_eq!(&efi[0x40..0x44], b"PE\0\0");
        assert_eq!(u16_at(&efi, 0x44), 0x8664);
        assert_eq!(u16_at(&efi, 0x46), 1);
        assert_eq!(u32_at(&efi, 0x48), 0);
        assert_eq!(u32_at(&efi, 0x4C), 0);
        assert_eq!(u32_at(&efi, 0x50), 0);
        assert_eq!(u16_at(&efi, 0x54), 240);
        assert_eq!(u16_at(&efi, 0x56), 0x0022);
        let o = 0x58;
        assert_eq!(u16_at(&efi, o), 0x20B);
        assert_eq!(u32_at(&efi, o + 4), raw_size as u32);
        assert_eq!(u32_at(&efi, o + 8), 0);
        assert_eq!(u32_at(&efi, o + 16), 0x1010);
        assert_eq!(u32_at(&efi, o + 20), 0x1000);
        assert_eq!(u64_at(&efi, o + 24), 0x1000_0000);
        assert_eq!(u32_at(&efi, o + 32), 0x1000);
        assert_eq!(u32_at(&efi, o + 36), 0x200);
        assert_eq!(u32_at(&efi, o + 56), 0x1000 + 0x3000);
        assert_eq!(u32_at(&efi, o + 60), 0x200);
        assert_eq!(u32_at(&efi, o + 64), 0);
        assert_eq!(u16_at(&efi, o + 68), 10);
        assert_eq!(u16_at(&efi, o + 70), 0);
        assert_eq!(u32_at(&efi, o + 108), 16);
        assert!(efi[o + 112..o + 240].iter().all(|&b| b == 0));
        let s = o + 240;
        assert_eq!(s, 0x148);
        assert_eq!(&efi[s..s + 8], b".text\0\0\0");
        assert_eq!(u32_at(&efi, s + 8), virtual_size as u32);
        assert_eq!(u32_at(&efi, s + 12), 0x1000);
        assert_eq!(u32_at(&efi, s + 16), raw_size as u32);
        assert_eq!(u32_at(&efi, s + 20), 0x200);
        assert!(efi[s + 24..s + 36].iter().all(|&b| b == 0));
        assert_eq!(u32_at(&efi, s + 36), 0xE000_0060);
        assert!(efi[s + 40..0x200].iter().all(|&b| b == 0));
    }

    #[test]
    fn efi_patching_and_alignment() {
        let (code, syms) = loader();
        let kernel = vec![0x5Au8; 1000];
        let efi = build_efi(&code, &syms, &kernel, 0x12345).unwrap();
        let body = &efi[0x200..];
        assert_eq!(body[0x10], 0xC3);
        assert_eq!(u64_at(body, 0x200), 0x2000);
        assert_eq!(u64_at(body, 0x208), 1000);
        assert_eq!(u64_at(body, 0x210), 0x12345);
        assert_eq!(body[0x218], 0xCC);
        assert_eq!(body[0x1233], 0xCC);
        assert!(body[0x1234..0x2000].iter().all(|&b| b == 0));
        assert!(body[0x2000..0x2000 + 1000].iter().all(|&b| b == 0x5A));
        assert!(body[0x2000 + 1000..].iter().all(|&b| b == 0));
        assert_eq!(efi.len() % 0x200, 0);
        assert_eq!(efi, build_efi(&code, &syms, &kernel, 0x12345).unwrap());

        let exact = vec![0x90u8; 0x1000];
        let s2 = vec![
            ("efi_main".to_string(), 0x1000),
            ("kernel_offset".to_string(), 0x1FE8),
            ("kernel_size".to_string(), 0x1FF0),
            ("kernel_memory".to_string(), 0x1FF8),
        ];
        let e2 = build_efi(&exact, &s2, &[], 0).unwrap();
        assert_eq!(e2.len(), 0x200 + 0x1000);
        assert_eq!(u64_at(&e2, 0x200 + 0xFE8), 0x1000);
        assert_eq!(u32_at(&e2, 0x58 + 56), 0x2000);
    }

    #[test]
    fn efi_symbol_errors() {
        let (code, syms) = loader();
        for missing in ["efi_main", "kernel_offset", "kernel_size", "kernel_memory"] {
            let fewer: Vec<_> = syms.iter().filter(|(n, _)| n != missing).cloned().collect();
            let err = build_efi(&code, &fewer, &[], 0).unwrap_err();
            assert_eq!(err, format!("the UEFI loader lacks the symbol {}", missing));
        }
        let mut outside = syms.clone();
        outside[3].1 = 0x1000 + 0x1234 - 4;
        let err = build_efi(&code, &outside, &[], 0).unwrap_err();
        assert_eq!(err, "the UEFI loader's symbol kernel_memory lies outside its code");
        let mut below = syms.clone();
        below[0].1 = 0xFFF;
        assert!(build_efi(&code, &below, &[], 0).unwrap_err().contains("efi_main lies outside"));
    }
}
