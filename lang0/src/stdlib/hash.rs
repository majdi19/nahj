//! `استخدم تجزئة`: fingerprints and base 64 of a text or of bytes, in pure Rust (no dependency).
//!
//! `شا256 "نص"` and `إم_دي5 "نص"` answer the digest as lowercase hex text; `ترميز64` / `فك_ترميز64` are base 64 (RFC 4648,
//! with `=` padding). The input is a text (its UTF-8 bytes) or a buffer of bytes (`احجز` with the width `ط8`).
//! SHA-256 is for fingerprints and integrity; MD5 is broken as a security hash and is here only to match old checksums.
//! These are not password hashes: they are fast on purpose.
//! Works in the browser too.

use super::{bad_arg, sig};
use crate::interp::{Interp, R};
use crate::span::Span;
use crate::value::*;

pub const MODULE: &str = w!(mod.hash);

pub static HASH_FNS: &[BuiltinFn] = &[
    BuiltinFn { name: w!(lib.hash.sha256), f: f_sha256 },
    BuiltinFn { name: w!(lib.hash.md5), f: f_md5 },
    BuiltinFn { name: w!(lib.hash.b64enc), f: f_encode },
    BuiltinFn { name: w!(lib.hash.b64dec), f: f_decode },
];

/// The bytes of a text or of a buffer of unsigned 8-bit elements.
fn bytes<'a>(fname: &str, v: &'a Value, span: Span) -> R<&'a [u8]> {
    match v {
        Value::Str(s) => Ok(s.as_bytes()),
        Value::Buf(b) if b.w == 0 => Ok(&b.data),
        other => Err(bad_arg(fname, span, other, "نص أو مخزن من نوع \"ط8\"")),
    }
}

fn hex(bytes: &[u8]) -> String {
    const D: &[u8; 16] = b"0123456789abcdef";
    bytes.iter().flat_map(|b| [D[(b >> 4) as usize] as char, D[(b & 15) as usize] as char]).collect()
}

fn f_sha256(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let name = w!(lib.hash.sha256);
    sig(name, &a, (1, 1), &[], span)?;
    Ok(Value::string(hex(&sha256(bytes(name, &a.pos[0], span)?))))
}

fn f_md5(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let name = w!(lib.hash.md5);
    sig(name, &a, (1, 1), &[], span)?;
    Ok(Value::string(hex(&md5(bytes(name, &a.pos[0], span)?))))
}

fn f_encode(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let name = w!(lib.hash.b64enc);
    sig(name, &a, (1, 1), &[], span)?;
    Ok(Value::string(base64_encode(bytes(name, &a.pos[0], span)?)))
}

/// A «نتيجة»: the text the base 64 stands for, or «فشل» (not base 64, or not a UTF-8 text).
fn f_decode(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let name = w!(lib.hash.b64dec);
    sig(name, &a, (1, 1), &[], span)?;
    let Value::Str(s) = &a.pos[0] else { return Err(bad_arg(name, span, &a.pos[0], "نص مرمّز بصيغة صحيحة")) };
    Ok(match base64_decode(s).map(String::from_utf8) {
        Some(Ok(t)) => it.wrap_success(Value::string(t)),
        Some(Err(_)) => it.make_failure("النص بعد فك الترميز ليس بترميز UTF-8 (بيانات ثنائية؟)"),
        None => it.make_failure("هذا النص ليس مكتوبًا بترميز base64 صالح. استخدم نصًا ناتجًا عن ترميز base64 كما هو، دون أن تغيّر فيه أي حرف."),
    })
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `None` for anything that is not canonical base 64 (spaces and line breaks are skipped, padding is optional).
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let t: Vec<u8> = text.bytes().filter(|b| !b" \t\r\n".contains(b)).collect();
    let t = match t.iter().position(|&b| b == b'=') {
        // الحشو يكمّل الطول إلى مضاعف 4 بالضبط
        Some(p) if t[p..].iter().all(|&b| b == b'=') && t.len() - p <= 2 && (t.len() - p) == (4 - p % 4) % 4 => &t[..p],
        Some(_) => return None,
        None => &t[..],
    };
    if t.len() % 4 == 1 {
        return None;
    }
    // البتات الزائدة في المجموعة الأخيرة أصفار (الصيغة القانونية)
    if let Some(&last) = t.last() {
        let spare = match t.len() % 4 {
            2 => 4,
            3 => 2,
            _ => 0,
        };
        let v = B64.iter().position(|&x| x == last)? as u32;
        if v & ((1 << spare) - 1) != 0 {
            return None;
        }
    }
    let mut out = Vec::with_capacity(t.len() / 4 * 3 + 2);
    for c in t.chunks(4) {
        let mut n = 0u32;
        for &b in c {
            n = n << 6 | B64.iter().position(|&x| x == b)? as u32;
        }
        n <<= 6 * (4 - c.len());
        for i in 0..c.len() - 1 {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

/// The padded message of the 64-byte-block hashes: the data, 0x80, zeros, and the bit length (big or little endian).
fn pad(data: &[u8], big: bool) -> Vec<u8> {
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    let bits = (data.len() as u64).wrapping_mul(8);
    m.extend_from_slice(&if big { bits.to_be_bytes() } else { bits.to_le_bytes() });
    m
}

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
    0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
    0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
    0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    for block in pad(data, true).chunks(64) {
        let mut w = [0u32; 64];
        for (i, c) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K256[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut out = [0u8; 32];
    for (i, x) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}

const K5: [u32; 64] = [0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1, 0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391];

const S5: [u32; 16] = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];

fn md5(data: &[u8]) -> [u8; 16] {
    let mut h: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
    for block in pad(data, false).chunks(64) {
        let mut m = [0u32; 16];
        for (i, c) in block.chunks(4).enumerate() {
            m[i] = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        }
        let [mut a, mut b, mut c, mut d] = h;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let t = a.wrapping_add(f).wrapping_add(K5[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(t.rotate_left(S5[(i / 16) * 4 + i % 4]));
        }
        h = [h[0].wrapping_add(a), h[1].wrapping_add(b), h[2].wrapping_add(c), h[3].wrapping_add(d)];
    }
    let mut out = [0u8; 16];
    for (i, x) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&x.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (length of the "a" run, SHA-256, MD5) computed with Python's hashlib: the lengths around the block and padding edges.
    const VECTORS: &[(usize, &str, &str)] = &[
        (0, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855", "d41d8cd98f00b204e9800998ecf8427e"),
        (1, "ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb", "0cc175b9c0f1b6a831c399e269772661"),
        (55, "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318", "ef1772b6dff9a122358552954ad0df65"),
        (56, "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a", "3b0c8ac703f828b04c6c197006d17218"),
        (63, "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34", "b06521f39153d618550606be297466d5"),
        (64, "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb", "014842d480b571495a4a0363793f7367"),
        (65, "635361c48bb9eab14198e76ea8ab7f1a41685d6ad62aa9146d301d4f17eb0ae0", "c743a45e0d2e6a95cb859adae0248435"),
        (119, "31eba51c313a5c08226adf18d4a359cfdfd8d2e816b13f4af952f7ea6584dcfb", "8a7bd0732ed6a28ce75f6dabc90e1613"),
        (120, "2f3d335432c70b580af0e8e1b3674a7c020d683aa5f73aaaedfdc55af904c21c", "5f61c0ccad4cac44c75ff505e1f1e537"),
        (1000, "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3", "cabe45dcc9ae5b66ba86600cca6b8ba8"),
    ];

    #[test]
    fn digests_match_the_reference_at_every_padding_edge() {
        for (n, sha, md) in VECTORS {
            let data = vec![b'a'; *n];
            assert_eq!(hex(&sha256(&data)), *sha, "sha256 of {n} bytes");
            assert_eq!(hex(&md5(&data)), *md, "md5 of {n} bytes");
        }
    }

    #[test]
    fn base64_round_trips_and_refuses_junk() {
        for n in 0..40usize {
            let data: Vec<u8> = (0..n).map(|i| (i * 37 + 11) as u8).collect();
            assert_eq!(base64_decode(&base64_encode(&data)).as_deref(), Some(&data[..]), "{n}");
        }
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
        assert_eq!(base64_encode(b"M"), "TQ==");
        assert_eq!(base64_decode("TQ").as_deref(), Some(&b"M"[..]));
        assert_eq!(base64_decode("TW Fu
").as_deref(), Some(&b"Man"[..]));
        for bad in ["!", "TWFu=x", "T", "TQ===", "TQ=Q"] {
            assert_eq!(base64_decode(bad), None, "{bad}");
        }
    }
}
