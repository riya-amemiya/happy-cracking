#[must_use]
pub fn rot13(input: &str) -> String {
    rotate(input, 13)
}

#[must_use]
pub fn rot47(input: &str) -> String {
    let mut bytes = input.as_bytes().to_vec();
    rot47_bytes(&mut bytes);
    String::from_utf8(bytes).expect("rot47: only ASCII bytes were modified")
}

fn rot47_scalar(bytes: &mut [u8]) {
    for b in bytes {
        if (33..=126).contains(b) {
            let x = *b + 47;
            *b = if x > 126 { x - 94 } else { x };
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
fn rot47_sse2(bytes: &mut [u8]) {
    use std::arch::x86_64::{
        __m128i, _mm_add_epi8, _mm_and_si128, _mm_andnot_si128, _mm_cmpgt_epi8, _mm_or_si128,
        _mm_set1_epi8, _mm_sub_epi8,
    };
    unsafe {
        let lo = _mm_set1_epi8(32);
        let hi = _mm_set1_epi8(127);
        let add = _mm_set1_epi8(47);
        let sub94 = _mm_set1_epi8(94);
        let wrap_cap = _mm_set1_epi8(79);
        let mut i = 0;
        while i + 16 <= bytes.len() {
            let mut chunk = [0u8; 16];
            chunk.copy_from_slice(&bytes[i..i + 16]);
            let v = std::mem::transmute::<[u8; 16], __m128i>(chunk);
            let in_range = _mm_and_si128(_mm_cmpgt_epi8(v, lo), _mm_cmpgt_epi8(hi, v));
            let rotated = _mm_add_epi8(v, add);
            let wrap = _mm_and_si128(in_range, _mm_cmpgt_epi8(v, wrap_cap));
            let adjusted = _mm_sub_epi8(rotated, _mm_and_si128(wrap, sub94));
            let out = _mm_or_si128(
                _mm_and_si128(in_range, adjusted),
                _mm_andnot_si128(in_range, v),
            );
            bytes[i..i + 16].copy_from_slice(&std::mem::transmute::<__m128i, [u8; 16]>(out));
            i += 16;
        }
        rot47_scalar(&mut bytes[i..]);
    }
}

fn rot47_bytes(bytes: &mut [u8]) {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        rot47_sse2(bytes);
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        rot47_scalar(bytes);
    }
}

const fn rot_luts() -> [[u8; 256]; 26] {
    let mut tables = [[0u8; 256]; 26];
    let mut shift = 0u8;
    while shift < 26 {
        let mut i = 0;
        while i < 256 {
            tables[shift as usize][i] = i as u8;
            i += 1;
        }
        let mut j = 0u8;
        while j < 26 {
            tables[shift as usize][(b'A' + j) as usize] = b'A' + (j + shift) % 26;
            tables[shift as usize][(b'a' + j) as usize] = b'a' + (j + shift) % 26;
            j += 1;
        }
        shift += 1;
    }
    tables
}

const ROT_LUTS: [[u8; 256]; 26] = rot_luts();

fn rotate_lut(bytes: &mut [u8], shift: u8) {
    let lut = &ROT_LUTS[shift as usize];
    for b in bytes {
        *b = lut[*b as usize];
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
fn rotate_sse2(bytes: &mut [u8], shift: u8) {
    use std::arch::x86_64::{
        __m128i, _mm_add_epi8, _mm_and_si128, _mm_andnot_si128, _mm_cmpgt_epi8, _mm_or_si128,
        _mm_set1_epi8, _mm_sub_epi8,
    };
    if shift == 0 {
        return;
    }
    unsafe {
        let add = _mm_set1_epi8(shift as i8);
        let sub26 = _mm_set1_epi8(26);
        let cap_lo = _mm_set1_epi8(b'A' as i8 - 1);
        let cap_hi = _mm_set1_epi8(b'Z' as i8 + 1);
        let small_lo = _mm_set1_epi8(b'a' as i8 - 1);
        let small_hi = _mm_set1_epi8(b'z' as i8 + 1);
        let wrap_cap = _mm_set1_epi8((b'Z' - shift) as i8);
        let wrap_small = _mm_set1_epi8((b'z' - shift) as i8);
        let mut i = 0;
        while i + 16 <= bytes.len() {
            let mut chunk = [0u8; 16];
            chunk.copy_from_slice(&bytes[i..i + 16]);
            let v = std::mem::transmute::<[u8; 16], __m128i>(chunk);
            let is_upper = _mm_and_si128(_mm_cmpgt_epi8(v, cap_lo), _mm_cmpgt_epi8(cap_hi, v));
            let is_lower = _mm_and_si128(_mm_cmpgt_epi8(v, small_lo), _mm_cmpgt_epi8(small_hi, v));
            let is_letter = _mm_or_si128(is_upper, is_lower);
            let rotated = _mm_add_epi8(v, add);
            let wrap_u = _mm_and_si128(is_upper, _mm_cmpgt_epi8(v, wrap_cap));
            let wrap_l = _mm_and_si128(is_lower, _mm_cmpgt_epi8(v, wrap_small));
            let wrap = _mm_or_si128(wrap_u, wrap_l);
            let adjusted = _mm_sub_epi8(rotated, _mm_and_si128(wrap, sub26));
            let out = _mm_or_si128(
                _mm_and_si128(is_letter, adjusted),
                _mm_andnot_si128(is_letter, v),
            );
            bytes[i..i + 16].copy_from_slice(&std::mem::transmute::<__m128i, [u8; 16]>(out));
            i += 16;
        }
        rotate_lut(&mut bytes[i..], shift);
    }
}

fn rotate_bytes(bytes: &mut [u8], shift: u8) {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        rotate_sse2(bytes, shift);
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        rotate_lut(bytes, shift);
    }
}

#[must_use]
pub fn rotate(input: &str, shift: u8) -> String {
    let mut bytes = input.as_bytes().to_vec();
    rotate_bytes(&mut bytes, shift % 26);
    String::from_utf8(bytes).expect("rotate: only ASCII bytes were modified")
}
