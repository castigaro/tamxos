//! Floating-point literals (ADR 0111): decimal and hexadecimal text to IEEE 754 bits, correctly rounded for each format.

/// The two formats of `f32` and `f64`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Format {
    /// Bits of the significand without the hidden bit.
    pub frac: u32,
    /// Bits of the exponent field.
    pub exp: u32,
}

pub const F64: Format = Format { frac: 52, exp: 11 };
pub const F32: Format = Format { frac: 23, exp: 8 };

/// A literal's value in both formats; `None` where the value does not fit (it would be infinite).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FloatLit {
    pub b64: Option<u64>,
    pub b32: Option<u32>,
}

/// Converts a lexed literal (decimal with a point or exponent, or `0x` with `p`), without `_`, to both formats.
pub fn literal(text: &str) -> Option<FloatLit> {
    if text.starts_with("0x") || text.starts_with("0X") {
        hex_literal(&text[2..])
    } else {
        decimal_literal(text)
    }
}

/// Rust's own parsers round correctly and directly into each format, so a decimal literal needs no other algorithm.
fn decimal_literal(text: &str) -> Option<FloatLit> {
    if !text.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-')) {
        return None;
    }
    let d: f64 = text.parse().ok()?;
    let s: f32 = text.parse().ok()?;
    Some(FloatLit {
        b64: if d.is_finite() { Some(d.to_bits()) } else { None },
        b32: if s.is_finite() { Some(s.to_bits()) } else { None },
    })
}

/// Parses `digits[.digits]p[+-]digits` in hexadecimal with a decimal power of two.
fn hex_literal(text: &str) -> Option<FloatLit> {
    let p = text.find(['p', 'P'])?;
    let (mant, exp) = (&text[..p], &text[p + 1..]);
    let (int_part, frac_part) = match mant.find('.') {
        Some(dot) => (&mant[..dot], &mant[dot + 1..]),
        None => (mant, ""),
    };
    if int_part.is_empty() || !int_part.bytes().chain(frac_part.bytes()).all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let (neg, digits) = match exp.as_bytes().first() {
        Some(b'-') => (true, &exp[1..]),
        Some(b'+') => (false, &exp[1..]),
        _ => (false, exp),
    };
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut e2: i64 = 0;
    for c in digits.bytes() {
        e2 = (e2 * 10 + (c - b'0') as i64).min(1 << 40);
    }
    if neg {
        e2 = -e2;
    }
    let mut m: u64 = 0;
    let mut sticky = false;
    for c in int_part.bytes().chain(frac_part.bytes()) {
        let v = (c as char).to_digit(16)? as u64;
        if m >> 60 != 0 {
            sticky |= v != 0;
            e2 += 4;
        } else {
            m = (m << 4) | v;
        }
    }
    e2 -= 4 * frac_part.len() as i64;
    Some(FloatLit {
        b64: round_bits(m, sticky, e2, F64),
        b32: round_bits(m, sticky, e2, F32).map(|b| b as u32),
    })
}

/// Rounds `(m + sticky) * 2^e2` to nearest-even in `f`; returns the bits, or `None` when the result is infinite.
pub fn round_bits(m: u64, sticky: bool, e2: i64, f: Format) -> Option<u64> {
    if m == 0 {
        return Some(0);
    }
    let bias = (1i64 << (f.exp - 1)) - 1;
    let lz = m.leading_zeros() as i64;
    // The value is (1.xxx) * 2^top with the leading one of m at bit 63 - lz.
    let top = e2 + 63 - lz;
    let min_exp = 1 - bias;
    // The lowest kept bit has weight 2^lsb: frac bits below the leading one, never below the smallest subnormal.
    let lsb = (top - f.frac as i64).max(min_exp - f.frac as i64);
    let shift = lsb - e2;
    let (mut q, half, rest) = if shift <= 0 {
        let s = (-shift) as u32;
        if s >= 64 || (m << s) >> s != m {
            return None;
        }
        (m << s, false, sticky)
    } else if shift >= 64 {
        (0, shift == 64 && m >> 63 == 1, sticky || if shift == 64 { m << 1 != 0 } else { true })
    } else {
        let s = shift as u32;
        let half_bit = (m >> (s - 1)) & 1 == 1;
        let below = if s >= 2 { m & ((1u64 << (s - 1)) - 1) != 0 } else { false };
        (m >> s, half_bit, below || sticky)
    };
    if half && (rest || q & 1 == 1) {
        q += 1;
    }
    // q now holds the significand with the hidden bit at position frac, or less for a subnormal.
    let mut lsb = lsb;
    if q >> (f.frac + 1) != 0 {
        q >>= 1;
        lsb += 1;
    }
    if q == 0 {
        return Some(0);
    }
    let exp_field = if q >> f.frac == 0 { 0 } else { lsb + f.frac as i64 + bias };
    if exp_field >= (1i64 << f.exp) - 1 {
        return None;
    }
    let frac_mask = (1u64 << f.frac) - 1;
    Some(((exp_field as u64) << f.frac) | (q & frac_mask))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b64(t: &str) -> Option<u64> {
        literal(t).and_then(|l| l.b64)
    }

    fn b32(t: &str) -> Option<u32> {
        literal(t).and_then(|l| l.b32)
    }

    #[test]
    fn decimal_literals_round_into_each_format() {
        assert_eq!(b64("1.5"), Some(1.5f64.to_bits()));
        assert_eq!(b64("0.1"), Some(0.1f64.to_bits()));
        assert_eq!(b32("0.1"), Some(0.1f32.to_bits()));
        assert_eq!(b64("6.022e23"), Some(6.022e23f64.to_bits()));
        assert_eq!(b64("1e-3"), Some(1e-3f64.to_bits()));
        assert_eq!(b64("9007199254740993.0"), Some(9007199254740992f64.to_bits()));
        assert_eq!(b64("1e309"), None);
        assert_eq!(b32("1e39"), None);
        assert_eq!(b64("1e39").is_some(), true);
        assert_eq!(b64("4.9406564584124654e-324"), Some(1));
        assert_eq!(b64("2e-324"), Some(0));
        // A decimal that lies just above the midpoint of two f32 values must not round twice through f64.
        assert_eq!(b32("1.00000005960464477550"), Some(0x3F80_0001));
        assert_eq!(b32("1.00000005960464477539"), Some(0x3F80_0000));
    }

    #[test]
    fn hex_literals_are_exact_and_round_half_even() {
        assert_eq!(b64("0x1p0"), Some(1.0f64.to_bits()));
        assert_eq!(b64("0x1.8p3"), Some(12.0f64.to_bits()));
        assert_eq!(b64("0x1p-1074"), Some(1));
        assert_eq!(b64("0x1p-1075"), Some(0));
        assert_eq!(b64("0x1.8p-1074"), Some(2));
        assert_eq!(b64("0x1.fffffffffffffp1023"), Some(f64::MAX.to_bits()));
        assert_eq!(b64("0x1p1024"), None);
        assert_eq!(b64("0x1.fffffffffffff8p1023"), None);
        assert_eq!(b64("0x1.00000000000008p0"), Some(1.0f64.to_bits()));
        assert_eq!(b64("0x1.000000000000081p0"), Some(1.0f64.to_bits() + 1));
        assert_eq!(b64("0x1.00000000000018p0"), Some(1.0f64.to_bits() + 2));
        assert_eq!(b32("0x1.000001p0"), Some(0x3F80_0000));
        assert_eq!(b32("0x1.000003p0"), Some(0x3F80_0002));
        assert_eq!(b32("0x1p-149"), Some(1));
        assert_eq!(b32("0x1.fffffep127"), Some(f32::MAX.to_bits()));
        assert_eq!(b64("0x10p-4"), Some(1.0f64.to_bits()));
        assert_eq!(b64("0xA.8p0"), Some(10.5f64.to_bits()));
        assert_eq!(b64("0x0.0p0"), Some(0));
        assert_eq!(b64("0x123456789abcdef0123p0"), Some((0x123456789abcdef0123u128 as f64).to_bits()));
        assert_eq!(literal("0x1.8"), None);
    }

    #[test]
    fn rounding_agrees_with_the_hardware_for_integers() {
        for v in [0u64, 1, 2, 3, (1 << 53) - 1, 1 << 53, (1 << 53) + 1, (1 << 53) + 3, u64::MAX, 1 << 63, (1 << 63) + 1025, 0x1234_5678_9ABC_DEF1] {
            assert_eq!(round_bits(v, false, 0, F64), Some((v as f64).to_bits()), "{}", v);
            assert_eq!(round_bits(v, false, 0, F32).map(|b| b as u32), Some((v as f32).to_bits()), "{}", v);
        }
    }
}
