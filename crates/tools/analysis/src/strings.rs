use hc_args::{Subcommand, ValueEnum};
use hc_error::{Context, Result};
use std::io::Read;
use std::path::{Path, PathBuf};

pub const MAX_STRINGS_BYTES: usize = 16 * 1024 * 1024;

pub const MAX_EXTRACTED_STRINGS: usize = 250_000;

#[derive(Clone, Copy, ValueEnum)]
pub enum StringEncoding {
    Ascii,
    Utf16le,
    Both,
}

#[derive(Subcommand)]
pub enum StringsAction {
    #[command(about = "Extract printable strings from binary data")]
    Extract {
        #[arg(help = "Input as hex string (or use --file)")]
        input: Option<String>,
        #[arg(long, help = "Read input from a file path")]
        file: Option<PathBuf>,
        #[arg(long, default_value = "4", help = "Minimum string length")]
        min_len: usize,
        #[arg(long, default_value = "ascii", help = "Encoding to scan for")]
        encoding: StringEncoding,
    },
}

pub fn run(action: StringsAction) -> Result<()> {
    match action {
        StringsAction::Extract {
            input,
            file,
            min_len,
            encoding,
        } => match (input, file) {
            (Some(_), Some(_)) => {
                hc_error::bail!("Provide exactly one of <input> or --file, not both")
            }
            (None, None) => {
                hc_error::bail!("Provide exactly one of <input> or --file")
            }
            (Some(hex_str), None) => match encoding {
                StringEncoding::Ascii => {
                    for s in extract_ascii_from_hex(&hex_str, min_len)? {
                        println!("{s}");
                    }
                }
                StringEncoding::Utf16le => {
                    for s in extract_utf16le_from_hex(&hex_str, min_len)? {
                        println!("{s}");
                    }
                }
                StringEncoding::Both => {
                    let data = decode_strings_hex_with_limit(&hex_str, MAX_STRINGS_BYTES)?;
                    print_extracted(&data, min_len, encoding)?;
                }
            },
            (None, Some(path)) => {
                let data = read_strings_bytes_with_limit(&path, MAX_STRINGS_BYTES)?;
                print_extracted(&data, min_len, encoding)?;
            }
        },
    }
    Ok(())
}

fn print_extracted(data: &[u8], min_len: usize, encoding: StringEncoding) -> Result<()> {
    match encoding {
        StringEncoding::Ascii => {
            for s in extract_ascii(data, min_len)? {
                println!("{s}");
            }
        }
        StringEncoding::Utf16le => {
            for s in extract_utf16le(data, min_len)? {
                println!("{s}");
            }
        }
        StringEncoding::Both => {
            for s in extract_ascii(data, min_len)? {
                println!("{s}");
            }
            for s in extract_utf16le(data, min_len)? {
                println!("{s}");
            }
        }
    }
    Ok(())
}

pub fn read_strings_bytes_with_limit(path: &Path, max_bytes: usize) -> Result<Vec<u8>> {
    let max_bytes = max_bytes.min(MAX_STRINGS_BYTES);
    let file = std::fs::File::open(path)
        .with_context(|| format!("Failed to open file: {}", path.display()))?;
    let mut buf = Vec::new();
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .with_context(|| format!("Failed to read file: {}", path.display()))?;
    if buf.len() > max_bytes {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    Ok(buf)
}

pub fn check_extracted_count(count: usize, max_count: usize) -> Result<()> {
    let max_count = max_count.min(MAX_EXTRACTED_STRINGS);
    if count > max_count {
        hc_error::bail!(
            "Extracted string count exceeds maximum of {max_count} to prevent Denial of Service"
        );
    }
    Ok(())
}

fn push_extracted(results: &mut Vec<String>, s: String, max_count: usize) -> Result<()> {
    check_extracted_count(results.len().saturating_add(1), max_count)?;
    results.push(s);
    Ok(())
}

fn bounded_strings_hex(hex_str: &str, max_bytes: usize) -> Result<&str> {
    let hex_str = hex_str.trim();
    let max_bytes = max_bytes.min(MAX_STRINGS_BYTES);
    let max_chars = max_bytes.saturating_mul(2);
    if hex_str.len() > max_chars {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    Ok(hex_str)
}

fn invalid_strings_hex<T>(hex_str: &str) -> Result<T> {
    match hc_encoding::hex::decode_hex(hex_str) {
        Err(err) => Err(err.context("Failed to decode input as hex")),
        Ok(_) => Err(hc_error::err!("Failed to decode input as hex")),
    }
}

pub fn decode_strings_hex_with_limit(hex_str: &str, max_bytes: usize) -> Result<Vec<u8>> {
    let hex_str = bounded_strings_hex(hex_str, max_bytes)?;
    hc_encoding::hex::decode_hex_with_limit(hex_str, max_bytes)
        .or_else(|_| invalid_strings_hex(hex_str))
}

pub fn extract_ascii_from_hex(hex_str: &str, min_len: usize) -> Result<Vec<String>> {
    extract_ascii_from_hex_with_limit(hex_str, min_len, MAX_STRINGS_BYTES)
}

pub fn extract_ascii_from_hex_with_limit(
    hex_str: &str,
    min_len: usize,
    max_bytes: usize,
) -> Result<Vec<String>> {
    let data = decode_strings_hex_with_limit(hex_str, max_bytes)?;
    extract_ascii(&data, min_len)
}

pub fn extract_utf16le_from_hex(hex_str: &str, min_len: usize) -> Result<Vec<String>> {
    extract_utf16le_from_hex_with_limit(hex_str, min_len, MAX_STRINGS_BYTES)
}

pub fn extract_utf16le_from_hex_with_limit(
    hex_str: &str,
    min_len: usize,
    max_bytes: usize,
) -> Result<Vec<String>> {
    let data = decode_strings_hex_with_limit(hex_str, max_bytes)?;
    extract_utf16le(&data, min_len)
}

pub fn extract_ascii(data: &[u8], min_len: usize) -> Result<Vec<String>> {
    extract_ascii_with_count_limit(data, min_len, MAX_EXTRACTED_STRINGS)
}

#[inline]
fn is_printable_ascii(b: u8) -> bool {
    (0x20..=0x7E).contains(&b)
}

fn skip_non_printable(data: &[u8], mut i: usize) -> usize {
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("sse2") {
            return unsafe { skip_non_printable_sse2(data, i) };
        }
    }
    while i < data.len() && !is_printable_ascii(data[i]) {
        i += 1;
    }
    i
}

fn skip_printable(data: &[u8], mut i: usize) -> usize {
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("sse2") {
            return unsafe { skip_printable_sse2(data, i) };
        }
    }
    while i < data.len() && is_printable_ascii(data[i]) {
        i += 1;
    }
    i
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
fn printable_mask16(bytes: &[u8; 16]) -> u16 {
    use std::arch::x86_64::{
        _mm_cmpeq_epi8, _mm_min_epu8, _mm_movemask_epi8, _mm_set1_epi8, _mm_sub_epi8,
    };
    let v = load16(bytes);
    let t = _mm_sub_epi8(v, _mm_set1_epi8(0x20));
    let printable = _mm_cmpeq_epi8(_mm_min_epu8(t, _mm_set1_epi8(0x5E)), t);
    _mm_movemask_epi8(printable) as u16
}

// unsafe なポインタ読み出しの代わりに、整数経由で 16 バイトをレジスタへ移す。
// LLVM はこれを movdqu 1 命令にまとめる
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
#[inline]
fn load16(bytes: &[u8; 16]) -> std::arch::x86_64::__m128i {
    let x = u128::from_le_bytes(*bytes);
    std::arch::x86_64::_mm_set_epi64x((x >> 64) as i64, x as i64)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
fn skip_non_printable_sse2(data: &[u8], mut i: usize) -> usize {
    while let Some(chunk) = data[i..].first_chunk() {
        let mask = printable_mask16(chunk);
        if mask != 0 {
            return i + mask.trailing_zeros() as usize;
        }
        i += 16;
    }
    while i < data.len() && !is_printable_ascii(data[i]) {
        i += 1;
    }
    i
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
fn skip_printable_sse2(data: &[u8], mut i: usize) -> usize {
    while let Some(chunk) = data[i..].first_chunk() {
        let mask = printable_mask16(chunk);
        if mask != 0xFFFF {
            return i + mask.trailing_ones() as usize;
        }
        i += 16;
    }
    while i < data.len() && is_printable_ascii(data[i]) {
        i += 1;
    }
    i
}

fn ascii_run_to_string(run: &[u8]) -> String {
    String::from_utf8(run.to_vec()).expect("printable ASCII is valid UTF-8")
}

pub fn extract_ascii_with_count_limit(
    data: &[u8],
    min_len: usize,
    max_count: usize,
) -> Result<Vec<String>> {
    if min_len == 0 {
        hc_error::bail!("min_len must be at least 1");
    }

    let mut results = Vec::new();
    let mut i = 0;
    while i < data.len() {
        i = skip_non_printable(data, i);
        if i >= data.len() {
            break;
        }
        let start = i;
        i = skip_printable(data, i);
        if i - start >= min_len {
            push_extracted(
                &mut results,
                ascii_run_to_string(&data[start..i]),
                max_count,
            )?;
        }
    }

    Ok(results)
}

pub fn extract_utf16le(data: &[u8], min_len: usize) -> Result<Vec<String>> {
    extract_utf16le_with_count_limit(data, min_len, MAX_EXTRACTED_STRINGS)
}

#[inline]
fn is_printable_utf16le_unit(lo: u8, hi: u8) -> bool {
    (0x20..=0x7E).contains(&lo) && hi == 0
}

fn skip_non_utf16le_unit(data: &[u8], mut i: usize) -> usize {
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("sse2") {
            return unsafe { skip_non_utf16le_unit_sse2(data, i) };
        }
    }
    while i + 1 < data.len() && !is_printable_utf16le_unit(data[i], data[i + 1]) {
        i += 1;
    }
    i
}

fn skip_utf16le_units(data: &[u8], mut i: usize) -> usize {
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("sse2") {
            return unsafe { skip_utf16le_units_sse2(data, i) };
        }
    }
    while i + 1 < data.len() && is_printable_utf16le_unit(data[i], data[i + 1]) {
        i += 2;
    }
    i
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
fn zero_mask16(bytes: &[u8; 16]) -> u16 {
    use std::arch::x86_64::{_mm_cmpeq_epi8, _mm_movemask_epi8, _mm_setzero_si128};
    _mm_movemask_epi8(_mm_cmpeq_epi8(load16(bytes), _mm_setzero_si128())) as u16
}

#[cfg(target_arch = "x86_64")]
#[inline]
fn pack_even_bits16(even: u16) -> u8 {
    let mut x = u32::from(even);
    x = (x | (x >> 1)) & 0x3333;
    x = (x | (x >> 2)) & 0x0F0F;
    x = (x | (x >> 4)) & 0x00FF;
    x as u8
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
fn skip_non_utf16le_unit_sse2(data: &[u8], mut i: usize) -> usize {
    while let Some(window) = data[i..].first_chunk::<17>() {
        let (lo_bytes, _) = window.split_first_chunk().expect("17 bytes hold 16");
        let (_, hi_bytes) = window.split_last_chunk().expect("17 bytes hold 16");
        let lo = printable_mask16(lo_bytes);
        let hi = zero_mask16(hi_bytes);
        let valid = lo & hi;
        if valid != 0 {
            return i + valid.trailing_zeros() as usize;
        }
        i += 16;
    }
    while i + 1 < data.len() && !is_printable_utf16le_unit(data[i], data[i + 1]) {
        i += 1;
    }
    i
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
fn skip_utf16le_units_sse2(data: &[u8], mut i: usize) -> usize {
    while let Some(chunk) = data[i..].first_chunk() {
        let printable = printable_mask16(chunk);
        let zeros = zero_mask16(chunk);
        let units = pack_even_bits16((printable & 0x5555) & (zeros >> 1));
        if units == 0 {
            break;
        }
        if units != 0xFF {
            return i + 2 * units.trailing_ones() as usize;
        }
        i += 16;
    }
    while i + 1 < data.len() && is_printable_utf16le_unit(data[i], data[i + 1]) {
        i += 2;
    }
    i
}

fn pack_utf16le_lo(run: &[u8], out: &mut [u8]) {
    debug_assert_eq!(run.len(), out.len() * 2);
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("sse2") {
            unsafe {
                pack_utf16le_lo_sse2(run, out);
            }
            return;
        }
    }
    pack_utf16le_lo_scalar(run, out);
}

fn pack_utf16le_lo_scalar(run: &[u8], out: &mut [u8]) {
    for (j, slot) in out.iter_mut().enumerate() {
        *slot = run[j * 2];
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
fn pack_utf16le_lo_sse2(run: &[u8], out: &mut [u8]) {
    use std::arch::x86_64::{_mm_cvtsi128_si64, _mm_packus_epi16};
    let mut i = 0;
    let mut j = 0;
    while let Some(chunk) = run[i..].first_chunk() {
        let v = load16(chunk);
        out[j..j + 8].copy_from_slice(&_mm_cvtsi128_si64(_mm_packus_epi16(v, v)).to_le_bytes());
        i += 16;
        j += 8;
    }
    pack_utf16le_lo_scalar(&run[i..], &mut out[j..]);
}

fn utf16le_run_to_string(run: &[u8]) -> String {
    let mut out = vec![0u8; run.len() / 2];
    pack_utf16le_lo(run, &mut out);
    String::from_utf8(out).expect("printable ASCII is valid UTF-8")
}

pub fn extract_utf16le_with_count_limit(
    data: &[u8],
    min_len: usize,
    max_count: usize,
) -> Result<Vec<String>> {
    if min_len == 0 {
        hc_error::bail!("min_len must be at least 1");
    }

    let mut results = Vec::new();
    let mut i = 0;
    while i + 1 < data.len() {
        i = skip_non_utf16le_unit(data, i);
        if i + 1 >= data.len() {
            break;
        }
        let start = i;
        i = skip_utf16le_units(data, i);
        if (i - start) / 2 >= min_len {
            push_extracted(
                &mut results,
                utf16le_run_to_string(&data[start..i]),
                max_count,
            )?;
        }
    }

    Ok(results)
}
