//! SHA-256 (FIPS 180-4), HMAC-SHA256 (RFC 2104) and PBKDF2-HMAC-SHA256 (RFC 8018) for the desktop login.

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// Runs the compression function over one block of sixteen big-endian words.
fn compress(state: &mut [u32; 8], block: &[u32; 16]) {
    let mut w = [0u32; 64];
    w[..16].copy_from_slice(block);
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..64 {
        let big1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = h
            .wrapping_add(big1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let big0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = big0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *s = s.wrapping_add(v);
    }
}

fn load_block(bytes: &[u8]) -> [u32; 16] {
    let mut block = [0u32; 16];
    for (word, chunk) in block.iter_mut().zip(bytes.chunks_exact(4)) {
        *word = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    block
}

fn store(words: &[u32; 8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (chunk, word) in out.chunks_exact_mut(4).zip(words) {
        chunk.copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Hashes `data` on top of a state that has already absorbed `done` bytes in whole blocks, and pads.
fn finish(state: &[u32; 8], done: u64, data: &[u8]) -> [u32; 8] {
    let mut h = *state;
    let mut blocks = data.chunks_exact(64);
    for chunk in &mut blocks {
        compress(&mut h, &load_block(chunk));
    }
    let rest = blocks.remainder();
    let mut tail = [0u8; 128];
    tail[..rest.len()].copy_from_slice(rest);
    tail[rest.len()] = 0x80;
    let len = if rest.len() + 9 > 64 { 128 } else { 64 };
    let bits = (done + data.len() as u64) * 8;
    tail[len - 8..len].copy_from_slice(&bits.to_be_bytes());
    for chunk in tail[..len].chunks_exact(64) {
        compress(&mut h, &load_block(chunk));
    }
    h
}

/// SHA-256 of `data`.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    store(&finish(&H0, 0, data))
}

/// The chaining states after the inner and the outer pad block of an HMAC key.
struct HmacKey {
    inner: [u32; 8],
    outer: [u32; 8],
}

impl HmacKey {
    fn new(key: &[u8]) -> HmacKey {
        let mut k0 = [0u8; 64];
        if key.len() > 64 {
            k0[..32].copy_from_slice(&sha256(key));
        } else {
            k0[..key.len()].copy_from_slice(key);
        }
        let mut inner = H0;
        let mut outer = H0;
        let words = load_block(&k0);
        compress(&mut inner, &words.map(|w| w ^ 0x3636_3636));
        compress(&mut outer, &words.map(|w| w ^ 0x5c5c_5c5c));
        HmacKey { inner, outer }
    }

    fn mac(&self, data: &[u8]) -> [u32; 8] {
        let inner = finish(&self.inner, 64, data);
        finish(&self.outer, 64, &store(&inner))
    }
}

/// HMAC-SHA256 of `data` under `key`.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    store(&HmacKey::new(key).mac(data))
}

/// Fills `out` with PBKDF2-HMAC-SHA256 of the password and salt; an iteration count of 0 counts as 1.
pub fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32, out: &mut [u8]) {
    let key = HmacKey::new(password);
    let mut first = salt.to_vec();
    first.extend_from_slice(&[0; 4]);
    let mut block = [0u32; 16];
    block[8] = 0x8000_0000;
    block[15] = (64 + 32) * 8;
    for (index, chunk) in out.chunks_mut(32).enumerate() {
        let at = first.len() - 4;
        first[at..].copy_from_slice(&(index as u32 + 1).to_be_bytes());
        let mut u = key.mac(&first);
        let mut t = u;
        for _ in 1..iterations {
            block[..8].copy_from_slice(&u);
            let mut inner = key.inner;
            compress(&mut inner, &block);
            block[..8].copy_from_slice(&inner);
            u = key.outer;
            compress(&mut u, &block);
            for (x, y) in t.iter_mut().zip(u) {
                *x ^= y;
            }
        }
        chunk.copy_from_slice(&store(&t)[..chunk.len()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn sha256_vectors() {
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(&[b'a'; 1000])),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
        let padding = [
            (
                55,
                "85528b5baff5639cb8e7daca79d085ac29ac0978e873ed7527158616b2b6c379",
            ),
            (
                56,
                "f8ce2f8d6990c639668fe404262f35ed72d8bb145ad6bae786af7284447386df",
            ),
            (
                64,
                "ee8e658590c9a5e119400a774415a01db104de1ee6e2c29ec69aa73ef46544d2",
            ),
            (
                119,
                "c8bc8a6e9626586bb888ad131d44ed2bd37fc608e902904ade3c566c4208e6ca",
            ),
        ];
        for (len, digest) in padding {
            assert_eq!(hex(&sha256(&vec![b'q'; len])), digest, "{len} bytes");
        }
    }

    #[test]
    fn hmac_vectors_of_rfc_4231() {
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            hex(&hmac_sha256(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn pbkdf2_vectors_of_rfc_7914() {
        let mut out = [0u8; 64];
        pbkdf2_sha256(b"passwd", b"salt", 1, &mut out);
        assert_eq!(
            hex(&out),
            "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc\
             49ca9cccf179b645991664b39d77ef317c71b845b1e30bd509112041d3a19783"
        );
        pbkdf2_sha256(b"Password", b"NaCl", 80000, &mut out);
        assert_eq!(
            hex(&out),
            "4ddcd8f60b98be21830cee5ef22701f9641a4418d04c0414aeff08876b34ab56\
             a1d425a1225833549adb841b51c9b3176a272bdebba1d078478f62b397f33c8d"
        );
    }

    #[test]
    fn desktop_login_vector() {
        let salt: Vec<u8> = (0..16).collect();
        let mut key = [0u8; 32];
        pbkdf2_sha256(b"secret password", &salt, 1000, &mut key);
        assert_eq!(
            hex(&key),
            "587837037e36bd2b4e01fd8f484e286f2a34bee6eae96cd2e6446a990cfc1841"
        );
        let mut data: Vec<u8> = (16..32).collect();
        data.extend_from_slice(b"tamxos-desktop-login");
        assert_eq!(
            hex(&hmac_sha256(&key, &data)),
            "fde45ac18331510feeabed5770475241135e9e0b2aada4926d9c0c0cad6ea4e1"
        );
    }
}
