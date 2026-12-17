use hc_args::Subcommand;
use hc_encoding::hex as hc_hex;
use hc_error::{Context, Result};

#[derive(Subcommand)]
pub enum BitrotAction {
    #[command(about = "Rotate bits left")]
    Rotl {
        #[arg(help = "Input hex string")]
        input: String,
        #[arg(short, long, default_value = "1", help = "Number of bits to rotate")]
        bits: u32,
        #[arg(short, long, default_value = "8", help = "Bit width (8, 16, 32)")]
        width: u32,
    },
    #[command(about = "Rotate bits right")]
    Rotr {
        #[arg(help = "Input hex string")]
        input: String,
        #[arg(short, long, default_value = "1", help = "Number of bits to rotate")]
        bits: u32,
        #[arg(short, long, default_value = "8", help = "Bit width (8, 16, 32)")]
        width: u32,
    },
}

pub const MAX_BITROT_BYTES: usize = 16 * 1024 * 1024;

pub fn decode_bitrot_hex_with_limit(hex_str: &str, max_bytes: usize) -> Result<Vec<u8>> {
    let hex_str = hex_str.trim();
    let max_bytes = max_bytes.min(MAX_BITROT_BYTES);
    let max_chars = max_bytes.saturating_mul(2);
    if hex_str.len() > max_chars {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    hc_hex::decode_hex_with_limit(hex_str, max_bytes).context("Failed to decode hex input")
}

pub fn run(action: BitrotAction) -> Result<()> {
    match action {
        BitrotAction::Rotl { input, bits, width } => {
            println!("{}", rotate_left_hex(&input, bits, width)?);
        }
        BitrotAction::Rotr { input, bits, width } => {
            println!("{}", rotate_right_hex(&input, bits, width)?);
        }
    }
    Ok(())
}

pub fn rotate_left_hex(hex_str: &str, bits: u32, width: u32) -> Result<String> {
    let data = decode_bitrot_hex_with_limit(hex_str, MAX_BITROT_BYTES)?;
    let result = rotate_left(&data, bits, width)?;
    Ok(hc_hex::encode_bytes(&result))
}

pub fn rotate_right_hex(hex_str: &str, bits: u32, width: u32) -> Result<String> {
    let data = decode_bitrot_hex_with_limit(hex_str, MAX_BITROT_BYTES)?;
    let result = rotate_right(&data, bits, width)?;
    Ok(hc_hex::encode_bytes(&result))
}

pub fn rotate_left(data: &[u8], bits: u32, width: u32) -> Result<Vec<u8>> {
    match width {
        8 => Ok(rotate_left_8(data, bits)),
        16 => rotate_left_16(data, bits),
        32 => rotate_left_32(data, bits),
        _ => hc_error::bail!("Unsupported bit width: {width} (must be 8, 16, or 32)"),
    }
}

pub fn rotate_right(data: &[u8], bits: u32, width: u32) -> Result<Vec<u8>> {
    match width {
        8 => Ok(rotate_right_8(data, bits)),
        16 => rotate_right_16(data, bits),
        32 => rotate_right_32(data, bits),
        _ => hc_error::bail!("Unsupported bit width: {width} (must be 8, 16, or 32)"),
    }
}

fn rotate_left_8(data: &[u8], bits: u32) -> Vec<u8> {
    data.iter().map(|&b| b.rotate_left(bits)).collect()
}

fn rotate_right_8(data: &[u8], bits: u32) -> Vec<u8> {
    data.iter().map(|&b| b.rotate_right(bits)).collect()
}

fn rotate_left_16(data: &[u8], bits: u32) -> Result<Vec<u8>> {
    if !data.len().is_multiple_of(2) {
        hc_error::bail!("Data length must be a multiple of 2 for 16-bit rotation");
    }
    let mut result = Vec::with_capacity(data.len());
    for chunk in data.chunks(2) {
        let val = u16::from_be_bytes([chunk[0], chunk[1]]);
        let rotated = val.rotate_left(bits);
        result.extend_from_slice(&rotated.to_be_bytes());
    }
    Ok(result)
}

fn rotate_right_16(data: &[u8], bits: u32) -> Result<Vec<u8>> {
    if !data.len().is_multiple_of(2) {
        hc_error::bail!("Data length must be a multiple of 2 for 16-bit rotation");
    }
    let mut result = Vec::with_capacity(data.len());
    for chunk in data.chunks(2) {
        let val = u16::from_be_bytes([chunk[0], chunk[1]]);
        let rotated = val.rotate_right(bits);
        result.extend_from_slice(&rotated.to_be_bytes());
    }
    Ok(result)
}

fn rotate_left_32(data: &[u8], bits: u32) -> Result<Vec<u8>> {
    if !data.len().is_multiple_of(4) {
        hc_error::bail!("Data length must be a multiple of 4 for 32-bit rotation");
    }
    let shift = bits % 32;
    let mut result = Vec::with_capacity(data.len());
    for chunk in data.chunks(4) {
        let val = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let rotated = val.rotate_left(shift);
        result.extend_from_slice(&rotated.to_be_bytes());
    }
    Ok(result)
}

fn rotate_right_32(data: &[u8], bits: u32) -> Result<Vec<u8>> {
    if !data.len().is_multiple_of(4) {
        hc_error::bail!("Data length must be a multiple of 4 for 32-bit rotation");
    }
    let shift = bits % 32;
    let mut result = Vec::with_capacity(data.len());
    for chunk in data.chunks(4) {
        let val = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let rotated = val.rotate_right(shift);
        result.extend_from_slice(&rotated.to_be_bytes());
    }
    Ok(result)
}
