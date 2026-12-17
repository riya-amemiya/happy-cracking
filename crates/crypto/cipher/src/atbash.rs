use hc_args::Subcommand;
use hc_error::Result;

#[derive(Subcommand)]
pub enum AtbashAction {
    #[command(about = "Apply Atbash cipher (A↔Z, B↔Y, ...)")]
    Transform {
        #[arg(help = "Input text")]
        input: String,
    },
}

pub fn run(action: AtbashAction) -> Result<()> {
    match action {
        AtbashAction::Transform { input } => {
            println!("{}", transform(&input));
        }
    }
    Ok(())
}

const fn atbash_lut() -> [u8; 256] {
    let mut table = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        table[i] = i as u8;
        i += 1;
    }
    let mut j = 0u8;
    while j < 26 {
        table[(b'A' + j) as usize] = b'Z' - j;
        table[(b'a' + j) as usize] = b'z' - j;
        j += 1;
    }
    table
}

const ATBASH_LUT: [u8; 256] = atbash_lut();

fn atbash_lut_apply(bytes: &mut [u8]) {
    for b in bytes {
        *b = ATBASH_LUT[*b as usize];
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
fn atbash_sse2(bytes: &mut [u8]) {
    use std::arch::x86_64::{
        __m128i, _mm_and_si128, _mm_andnot_si128, _mm_cmpgt_epi8, _mm_or_si128, _mm_set1_epi8,
        _mm_sub_epi8,
    };
    unsafe {
        let cap_lo = _mm_set1_epi8(b'A' as i8 - 1);
        let cap_hi = _mm_set1_epi8(b'Z' as i8 + 1);
        let small_lo = _mm_set1_epi8(b'a' as i8 - 1);
        let small_hi = _mm_set1_epi8(b'z' as i8 + 1);
        let sum_upper = _mm_set1_epi8((b'A' + b'Z') as i8);
        let sum_lower = _mm_set1_epi8((b'a' + b'z') as i8);
        let mut i = 0;
        while i + 16 <= bytes.len() {
            let mut chunk = [0u8; 16];
            chunk.copy_from_slice(&bytes[i..i + 16]);
            let v = std::mem::transmute::<[u8; 16], __m128i>(chunk);
            let is_upper = _mm_and_si128(_mm_cmpgt_epi8(v, cap_lo), _mm_cmpgt_epi8(cap_hi, v));
            let is_lower = _mm_and_si128(_mm_cmpgt_epi8(v, small_lo), _mm_cmpgt_epi8(small_hi, v));
            let flipped_u = _mm_sub_epi8(sum_upper, v);
            let flipped_l = _mm_sub_epi8(sum_lower, v);
            let letters = _mm_or_si128(
                _mm_and_si128(is_upper, flipped_u),
                _mm_and_si128(is_lower, flipped_l),
            );
            let is_letter = _mm_or_si128(is_upper, is_lower);
            let out = _mm_or_si128(
                _mm_and_si128(is_letter, letters),
                _mm_andnot_si128(is_letter, v),
            );
            bytes[i..i + 16].copy_from_slice(&std::mem::transmute::<__m128i, [u8; 16]>(out));
            i += 16;
        }
        atbash_lut_apply(&mut bytes[i..]);
    }
}

fn atbash_bytes(bytes: &mut [u8]) {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        atbash_sse2(bytes);
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        atbash_lut_apply(bytes);
    }
}

#[must_use]
pub fn transform(input: &str) -> String {
    let mut bytes = input.as_bytes().to_vec();
    atbash_bytes(&mut bytes);
    String::from_utf8(bytes).expect("atbash transform preserves UTF-8 validity")
}
