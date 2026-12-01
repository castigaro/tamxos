//! Minimal PNG writer: 8-bit RGB, filter type 0, zlib stream of stored deflate blocks.

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
const MAX_STORED: usize = 65535;

const CRC_TABLE: [u32; 256] = crc_table();

const fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
}

fn crc_update(mut crc: u32, data: &[u8]) -> u32 {
    for &byte in data {
        crc = CRC_TABLE[((crc ^ byte as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    crc
}

/// CRC-32 as used by PNG chunks (reflected polynomial 0xEDB88320).
pub fn crc32(data: &[u8]) -> u32 {
    crc_update(0xffff_ffff, data) ^ 0xffff_ffff
}

/// Adler-32 checksum that ends a zlib stream.
pub fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for block in data.chunks(5552) {
        for &byte in block {
            a += byte as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Wraps `raw` in a zlib stream made of uncompressed deflate blocks.
pub fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let blocks = raw.len().div_ceil(MAX_STORED).max(1);
    let mut out = Vec::with_capacity(raw.len() + blocks * 5 + 6);
    out.extend_from_slice(&[0x78, 0x01]);
    let mut rest = raw;
    loop {
        let len = rest.len().min(MAX_STORED);
        let last = len == rest.len();
        out.push(last as u8);
        out.extend_from_slice(&(len as u16).to_le_bytes());
        out.extend_from_slice(&(!(len as u16)).to_le_bytes());
        out.extend_from_slice(&rest[..len]);
        rest = &rest[len..];
        if last {
            break;
        }
    }
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

/// Encodes `0x00RRGGBB` pixels, row-major, as a PNG file; width and height must be at least 1.
pub fn encode(width: usize, height: usize, pixels: &[u32]) -> Vec<u8> {
    assert!(width > 0 && height > 0 && pixels.len() >= width * height);
    let mut raw = Vec::with_capacity(height * (1 + width * 3));
    for row in pixels.chunks_exact(width).take(height) {
        raw.push(0);
        for &p in row {
            raw.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    let idat = zlib_stored(&raw);
    let mut out = Vec::with_capacity(SIGNATURE.len() + 3 * 12 + ihdr.len() + idat.len());
    out.extend_from_slice(&SIGNATURE);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &idat);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn be32(bytes: &[u8], at: usize) -> u32 {
        u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
    }

    #[test]
    fn checksums_match_reference_values() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b"IEND"), 0xae42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
        assert_eq!(adler32(&[]), 1);
        let long = vec![0xffu8; 100_000];
        let (mut a, mut b) = (1u64, 0u64);
        for &x in &long {
            a = (a + x as u64) % 65521;
            b = (b + a) % 65521;
        }
        assert_eq!(adler32(&long), (b << 16 | a) as u32);
    }

    #[test]
    fn two_by_two_image_has_the_png_structure() {
        let png = encode(2, 2, &[0xff0000, 0x00ff00, 0x0000ff, 0xffffff]);
        assert_eq!(png.len(), 82);
        assert_eq!(&png[..8], &SIGNATURE);

        assert_eq!(be32(&png, 8), 13);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[16..29], &[0, 0, 0, 2, 0, 0, 0, 2, 8, 2, 0, 0, 0]);
        assert_eq!(be32(&png, 29), crc32(&png[12..29]));
        assert_eq!(be32(&png, 29), 0xfdd4_9a73);

        assert_eq!(be32(&png, 33), 25);
        assert_eq!(&png[37..41], b"IDAT");
        let idat = &png[41..66];
        assert_eq!(&idat[..2], &[0x78, 0x01]);
        assert_eq!((idat[0] as u32 * 256 + idat[1] as u32) % 31, 0);
        assert_eq!(&idat[2..7], &[0x01, 0x0e, 0x00, 0xf1, 0xff]);
        let raw = [0, 0xff, 0, 0, 0, 0xff, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff];
        assert_eq!(&idat[7..21], &raw);
        assert_eq!(be32(idat, 21), adler32(&raw));
        assert_eq!(be32(idat, 21), 0x1fee_05fb);
        assert_eq!(be32(&png, 66), crc32(&png[37..66]));
        assert_eq!(be32(&png, 66), 0xdedd_ec2b);

        assert_eq!(
            &png[70..],
            &[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82]
        );
    }

    #[test]
    fn large_data_splits_into_stored_blocks() {
        let raw: Vec<u8> = (0..150_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let z = zlib_stored(&raw);
        let mut pos = 2;
        let mut out = Vec::new();
        let mut blocks = 0;
        loop {
            let header = z[pos];
            let len = u16::from_le_bytes([z[pos + 1], z[pos + 2]]);
            let nlen = u16::from_le_bytes([z[pos + 3], z[pos + 4]]);
            assert_eq!(header & 0x06, 0);
            assert_eq!(len, !nlen);
            out.extend_from_slice(&z[pos + 5..pos + 5 + len as usize]);
            pos += 5 + len as usize;
            blocks += 1;
            if header & 1 == 1 {
                break;
            }
        }
        assert_eq!(blocks, 3);
        assert_eq!(out, raw);
        assert_eq!(be32(&z, pos), adler32(&raw));
        assert_eq!(pos + 4, z.len());
    }
}
