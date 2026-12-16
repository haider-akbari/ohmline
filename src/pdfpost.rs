//! PDF post-processing for export (G19): Flate compression of streams and the standard
//! security handler (revision 3, RC4 128-bit) for password-protected files.
//!
//! The PDF writer in `render.rs` builds plain objects (`<< dict >>` optionally followed by
//! `stream … endstream`). This module rewrites those objects in place.

/// Deflate every stream that has no filter yet (except XMP metadata, kept readable for PDF/A).
pub fn compress_streams(objs: &mut [Vec<u8>]) {
    for o in objs.iter_mut() {
        let Some((dict, data)) = split_stream(o) else { continue };
        // L12: a dictionary that is no text is left alone (a lossy copy would change it)
        let Ok(d) = std::str::from_utf8(dict).map(|d| d.to_string()) else { continue };
        if d.contains("/Filter") || d.contains("/Type /Metadata") || data.len() < 64 {
            continue;
        }
        let z = miniz_oxide::deflate::compress_to_vec_zlib(data, 6);
        if z.len() >= data.len() {
            continue;
        }
        let d = replace_length(&d, z.len());
        let d = d.replacen("<<", "<< /Filter /FlateDecode", 1);
        let mut n = d.into_bytes();
        n.extend_from_slice(b"\nstream\n");
        n.extend_from_slice(&z);
        n.extend_from_slice(b"\nendstream");
        *o = n;
    }
}

/// Split `<< … >>\nstream\n DATA \nendstream` into (dict, data).
fn split_stream(o: &[u8]) -> Option<(&[u8], &[u8])> {
    let key = b"\nstream\n";
    let at = o.windows(key.len()).position(|w| w == key)?;
    let end = b"\nendstream";
    if !o.ends_with(end) {
        return None;
    }
    let body_start = at + key.len();
    let body_end = o.len() - end.len();
    if body_start > body_end {
        return None;
    }
    Some((&o[..at], &o[body_start..body_end]))
}

/// Replace `/Length n` (not `/Length1`) by the new length.
fn replace_length(d: &str, len: usize) -> String {
    let mut out = String::new();
    let mut rest = d;
    while let Some(i) = rest.find("/Length") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 7..];
        if after.starts_with(' ') {
            let num_end = after[1..].find(|c: char| !c.is_ascii_digit()).map(|k| k + 1).unwrap_or(after.len());
            out.push_str(&format!("/Length {len}"));
            rest = &after[num_end..];
        } else {
            out.push_str("/Length");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

// ───────────────────────────── encryption ─────────────────────────────

const PAD: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08, 0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE,
    0x64, 0x53, 0x69, 0x7A,
];

/// Permissions of a protected file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permissions {
    pub print: bool,
    pub copy: bool,
    pub modify: bool,
}

impl Permissions {
    /// The `/P` value: reserved bits set, bits 3 (print), 4 (modify), 5 (copy), 12 (print HQ).
    pub fn p(self) -> i32 {
        let mut p: u32 = 0xFFFF_F0C0;
        if self.print {
            p |= 1 << 2 | 1 << 11;
        }
        if self.modify {
            p |= 1 << 3 | 1 << 5 | 1 << 8 | 1 << 10;
        }
        if self.copy {
            p |= 1 << 4 | 1 << 9;
        }
        p as i32
    }
}

fn pad(pw: &str) -> [u8; 32] {
    let mut out = PAD;
    let b: Vec<u8> = pw.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect();
    let n = b.len().min(32);
    out[..n].copy_from_slice(&b[..n]);
    out[n..].copy_from_slice(&PAD[..32 - n]);
    out
}

/// Encrypt all objects (strings and streams) with the standard security handler, revision 3,
/// 128-bit RC4. Returns the `/Encrypt` dictionary to add as a new object; `id` is the first
/// element of the trailer `/ID`. Object numbers are `index + 1`, generation 0.
pub fn encrypt(objs: &mut [Vec<u8>], user: &str, owner: &str, perms: Permissions, id: &[u8; 16]) -> String {
    let owner = if owner.is_empty() { user } else { owner };
    let p = perms.p();
    // O entry (algorithm 3)
    let mut h = md5(&pad(owner));
    for _ in 0..50 {
        h = md5(&h);
    }
    let mut o = rc4(&h, &pad(user));
    for i in 1..=19u8 {
        let k: Vec<u8> = h.iter().map(|b| b ^ i).collect();
        o = rc4(&k, &o);
    }
    // file key (algorithm 2)
    let mut buf = pad(user).to_vec();
    buf.extend_from_slice(&o);
    buf.extend_from_slice(&p.to_le_bytes());
    buf.extend_from_slice(id);
    let mut key = md5(&buf);
    for _ in 0..50 {
        key = md5(&key);
    }
    // U entry (algorithm 5)
    let mut b2 = PAD.to_vec();
    b2.extend_from_slice(id);
    let mut u = rc4(&key, &md5(&b2));
    for i in 1..=19u8 {
        let k: Vec<u8> = key.iter().map(|b| b ^ i).collect();
        u = rc4(&k, &u);
    }
    u.extend_from_slice(&[0u8; 16]);

    for (i, obj) in objs.iter_mut().enumerate() {
        let num = (i + 1) as u32;
        let mut k = key.to_vec();
        k.extend_from_slice(&num.to_le_bytes()[..3]);
        k.extend_from_slice(&[0, 0]);
        let ok = md5(&k);
        let (dict, data) = match split_stream(obj) {
            Some((d, s)) => (d.to_vec(), Some(s.to_vec())),
            None => (obj.clone(), None),
        };
        let mut n = encrypt_strings(&dict, &ok);
        if let Some(data) = data {
            n.extend_from_slice(b"\nstream\n");
            n.extend_from_slice(&rc4(&ok, &data));
            n.extend_from_slice(b"\nendstream");
        }
        *obj = n;
    }
    format!("<< /Filter /Standard /V 2 /R 3 /Length 128 /P {p} /O <{}> /U <{}> >>", hex(&o), hex(&u))
}

/// Replace every literal `( … )` and hex `< … >` string in a dictionary by its encrypted hex form.
fn encrypt_strings(d: &[u8], key: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut i = 0;
    while i < d.len() {
        match d[i] {
            b'(' => {
                let mut depth = 1;
                let mut s = vec![];
                i += 1;
                while i < d.len() && depth > 0 {
                    let c = d[i];
                    match c {
                        b'\\' if i + 1 < d.len() => {
                            i += 1;
                            let e = d[i];
                            match e {
                                b'n' => s.push(b'\n'),
                                b'r' => s.push(b'\r'),
                                b't' => s.push(b'\t'),
                                b'b' => s.push(8),
                                b'f' => s.push(12),
                                b'0'..=b'7' => {
                                    let mut v: u32 = (e - b'0') as u32;
                                    for _ in 0..2 {
                                        if i + 1 < d.len() && (b'0'..=b'7').contains(&d[i + 1]) {
                                            i += 1;
                                            v = v * 8 + (d[i] - b'0') as u32;
                                        }
                                    }
                                    s.push(v as u8);
                                }
                                b'\n' => {}
                                _ => s.push(e),
                            }
                        }
                        b'(' => {
                            depth += 1;
                            s.push(c);
                        }
                        b')' => {
                            depth -= 1;
                            if depth > 0 {
                                s.push(c);
                            }
                        }
                        _ => s.push(c),
                    }
                    i += 1;
                }
                out.push(b'<');
                out.extend_from_slice(hex(&rc4(key, &s)).as_bytes());
                out.push(b'>');
            }
            b'<' if i + 1 < d.len() && d[i + 1] != b'<' => {
                let end = d[i..].iter().position(|&c| c == b'>').map(|k| i + k).unwrap_or(d.len() - 1);
                let digits: Vec<u8> = d[i + 1..end].iter().copied().filter(|c| c.is_ascii_hexdigit()).collect();
                let mut bytes = vec![];
                for ch in digits.chunks(2) {
                    let hi = (ch[0] as char).to_digit(16).unwrap_or(0);
                    let lo = ch.get(1).and_then(|c| (*c as char).to_digit(16)).unwrap_or(0);
                    bytes.push((hi * 16 + lo) as u8);
                }
                out.push(b'<');
                out.extend_from_slice(hex(&rc4(key, &bytes)).as_bytes());
                out.push(b'>');
                i = end + 1;
            }
            b'<' if i + 1 < d.len() => {
                out.extend_from_slice(b"<<");
                i += 2;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

pub fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return data.to_vec();
    }
    let mut s: [u8; 256] = core::array::from_fn(|i| i as u8);
    let mut j: u8 = 0;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    data.iter()
        .map(|&b| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(s[i as usize]);
            s.swap(i as usize, j as usize);
            b ^ s[s[i as usize].wrapping_add(s[j as usize]) as usize]
        })
        .collect()
}

pub fn md5(input: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let k: Vec<u32> = (0..64).map(|i| ((i as f64 + 1.0).sin().abs() * 4294967296.0) as u32).collect();
    let (mut a0, mut b0, mut c0, mut d0) = (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let mut msg = input.to_vec();
    let bits = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_le_bytes());
    for chunk in msg.chunks(64) {
        let m: Vec<u32> = chunk.chunks(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]])).collect();
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f2 = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f2.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    for (i, v) in [a0, b0, c0, d0].iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_last_angle_bracket_is_kept_as_it_is() {
        let out = super::encrypt_strings(b"<< /A 1 >> <", &[1, 2, 3, 4, 5]);
        assert_eq!(out, b"<< /A 1 >> <".to_vec());
    }
    #[test]
    fn md5_and_rc4_known_vectors() {
        assert_eq!(hex(&md5(b"")), "D41D8CD98F00B204E9800998ECF8427E");
        assert_eq!(hex(&md5(b"The quick brown fox jumps over the lazy dog")), "9E107D9D372BB6826BD81D3542A419D6");
        assert_eq!(hex(&rc4(b"Key", b"Plaintext")), "BBF316E8D940AF0AD3");
    }
    #[test]
    fn length_is_replaced_but_not_length1() {
        assert_eq!(replace_length("<< /Length 10 /Length1 10 >>", 5), "<< /Length 5 /Length1 10 >>");
    }
    #[test]
    fn overlapping_split_stream_and_empty_rc4_do_not_panic() {
        assert!(split_stream(b"<< >>\nstream\nendstream").is_none());
        assert_eq!(rc4(b"", b"hello"), b"hello");
    }
}
