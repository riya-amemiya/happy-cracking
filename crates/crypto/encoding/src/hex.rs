use hc_args::Subcommand;
use hc_error::{Context, Result};

#[derive(Subcommand)]
pub enum HexAction {
    #[command(about = "Encode to hex")]
    Encode {
        #[arg(help = "Input text")]
        input: String,
    },
    #[command(about = "Decode from hex")]
    Decode {
        #[arg(help = "Hex string")]
        input: String,
    },
}

pub fn run(action: HexAction) -> Result<()> {
    match action {
        HexAction::Encode { input } => {
            println!("{}", encode(&input));
        }
        HexAction::Decode { input } => {
            println!("{}", decode(&input)?);
        }
    }
    Ok(())
}

pub const MAX_HEX_BYTES: usize = 16 * 1024 * 1024;

const DECODE_LUT: [u8; 256] = {
    let mut t = [0xFFu8; 256];
    let mut i = 0;
    while i < 10 {
        t[(b'0' + i) as usize] = i;
        i += 1;
    }
    i = 0;
    while i < 6 {
        t[(b'A' + i) as usize] = 10 + i;
        t[(b'a' + i) as usize] = 10 + i;
        i += 1;
    }
    t
};

pub fn decode_hex_with_limit(hex_str: &str, max_bytes: usize) -> Result<Vec<u8>> {
    let hex_str = hex_str.trim();
    let max_bytes = max_bytes.min(MAX_HEX_BYTES);
    let max_chars = max_bytes.saturating_mul(2);
    if hex_str.len() > max_chars {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    decode_hex(hex_str).context("Failed to decode hex")
}

pub fn decode_hex(hex_str: &str) -> Result<Vec<u8>> {
    let src = hex_str.as_bytes();
    if !src.len().is_multiple_of(2) {
        hc_error::bail!("Odd number of digits");
    }
    decode_bytes(src).ok_or_else(|| invalid_digit(src, 0))
}

#[must_use]
pub fn invalid_digit(src: &[u8], start: usize) -> hc_error::Error {
    let index = src
        .iter()
        .position(|&byte| DECODE_LUT[usize::from(byte)] == 0xFF)
        .unwrap_or_default();
    hc_error::err!(
        "Invalid character {:?} at position {}",
        char::from(src.get(index).copied().unwrap_or_default()),
        start + index
    )
}

#[must_use]
#[inline]
pub fn decode_to_slice(src: &[u8], dst: &mut [u8]) -> bool {
    src.len() == dst.len() * 2 && decode_into(src, dst)
}

fn decode_bytes(src: &[u8]) -> Option<Vec<u8>> {
    if !src.len().is_multiple_of(2) {
        return None;
    }
    let mut out = vec![0u8; src.len() / 2];
    if decode_into(src, &mut out) {
        Some(out)
    } else {
        None
    }
}

#[inline]
fn decode_into(src: &[u8], dst: &mut [u8]) -> bool {
    debug_assert!(src.len().is_multiple_of(2));
    debug_assert!(dst.len() >= src.len() / 2);
    let (wide, rest) = src.as_chunks::<32>();
    let (head, tail) = dst.split_at_mut(wide.len() * 16);
    let mut flags = [0u8; 16];
    for (src, dst) in wide.iter().zip(head.as_chunks_mut::<16>().0) {
        *dst = decode_wide(src, &mut flags);
    }
    flags == [0; 16] && decode_scalar(rest, tail)
}

fn nibble(digit: u8) -> (u8, u8) {
    let number = digit.wrapping_sub(b'0');
    let letter = (digit | 0x20).wrapping_sub(b'a');
    (
        number.min(letter.saturating_add(10)),
        number.saturating_sub(9).min(letter.saturating_sub(5)),
    )
}

fn nibbles(src: &[u8; 16], flags: &mut [u8; 16]) -> [u8; 16] {
    let mut values = [0u8; 16];
    for ((value, flag), &digit) in values.iter_mut().zip(flags.iter_mut()).zip(src) {
        let (nibble, bad) = nibble(digit);
        *value = nibble;
        *flag |= bad;
    }
    values
}

#[inline]
fn decode_wide(src: &[u8; 32], flags: &mut [u8; 16]) -> [u8; 16] {
    let (halves, _) = src.as_chunks::<16>();
    let first = nibbles(&halves[0], flags);
    let second = nibbles(&halves[1], flags);
    let mut words = [0u16; 16];
    for (word, pair) in words.iter_mut().zip(
        first
            .as_chunks::<2>()
            .0
            .iter()
            .chain(second.as_chunks::<2>().0),
    ) {
        *word = u16::from_le_bytes(*pair);
    }
    words.map(|word| (word.wrapping_mul(0x1001) >> 8) as u8)
}

#[inline]
fn decode_scalar(src: &[u8], dst: &mut [u8]) -> bool {
    let mut invalid = 0;
    for (byte, &[high, low]) in dst.iter_mut().zip(src.as_chunks::<2>().0) {
        let (high, high_invalid) = nibble(high);
        let (low, low_invalid) = nibble(low);
        *byte = (high << 4) | low;
        invalid |= high_invalid | low_invalid;
    }
    invalid == 0
}

#[must_use]
pub fn encode(input: &str) -> String {
    encode_bytes(input.as_bytes())
}

#[must_use]
pub fn encode_bytes(src: &[u8]) -> String {
    let mut out = vec![0u8; src.len() * 2];
    encode_into(src, &mut out);
    String::from_utf8(out).expect("hex output is ASCII")
}

#[must_use]
#[inline]
pub fn encode_to_slice(src: &[u8], dst: &mut [u8]) -> bool {
    if dst.len() != src.len() * 2 {
        return false;
    }
    encode_into(src, dst);
    true
}

#[cfg(target_arch = "aarch64")]
#[inline]
fn encode_into(src: &[u8], dst: &mut [u8]) {
    debug_assert!(dst.len() >= src.len() * 2);
    encode_scalar(src, dst);
}

#[cfg(not(target_arch = "aarch64"))]
#[inline]
fn encode_into(src: &[u8], dst: &mut [u8]) {
    debug_assert!(dst.len() >= src.len() * 2);
    let (wide, rest) = src.as_chunks::<32>();
    let (head, tail) = dst.split_at_mut(wide.len() * 64);
    for (src, dst) in wide.iter().zip(head.as_chunks_mut::<64>().0) {
        *dst = encode_wide(src);
    }
    encode_scalar(rest, tail);
}

fn high_digit(byte: u8) -> u8 {
    let nibble = byte >> 4;
    nibble + b'0' + (0u8.wrapping_sub(u8::from(nibble > 9)) & (b'a' - b'0' - 10))
}

fn low_digit(byte: u8) -> u8 {
    let nibble = byte & 0x0f;
    (nibble + b'0' + (0u8.wrapping_sub(u8::from(nibble > 9)) & (b'A' - b'0' - 10))) | 0x20
}

#[cfg(not(target_arch = "aarch64"))]
#[inline]
fn encode_wide(src: &[u8; 32]) -> [u8; 64] {
    let high = src.map(high_digit);
    let low = src.map(low_digit);
    let mut out = [0u8; 64];
    for (pair, (high, low)) in out
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(high.into_iter().zip(low))
    {
        *pair = [high, low];
    }
    out
}

#[inline]
fn encode_scalar(src: &[u8], dst: &mut [u8]) {
    for (pair, &byte) in dst.as_chunks_mut::<2>().0.iter_mut().zip(src) {
        *pair = [high_digit(byte), low_digit(byte)];
    }
}

pub fn decode(input: &str) -> Result<String> {
    let decoded = decode_hex_with_limit(input, MAX_HEX_BYTES)?;
    String::from_utf8(decoded).context("Decoded data is not valid UTF-8")
}
