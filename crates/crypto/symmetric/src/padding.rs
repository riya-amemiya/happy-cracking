use hc_args::Subcommand;
use hc_error::Result;

#[derive(Subcommand)]
pub enum PaddingAction {
    #[command(about = "Apply PKCS7 padding")]
    Pkcs7Pad {
        #[arg(help = "Input hex string")]
        input: String,
        #[arg(long, default_value = "16", help = "Block size (1-255)")]
        block_size: usize,
    },
    #[command(about = "Remove PKCS7 padding")]
    Pkcs7Unpad {
        #[arg(help = "Input hex string")]
        input: String,
        #[arg(long, default_value = "16", help = "Block size (1-255)")]
        block_size: usize,
    },
    #[command(about = "Apply zero padding")]
    ZeroPad {
        #[arg(help = "Input hex string")]
        input: String,
        #[arg(long, default_value = "16", help = "Block size")]
        block_size: usize,
    },
    #[command(about = "Remove zero padding")]
    ZeroUnpad {
        #[arg(help = "Input hex string")]
        input: String,
    },
}

pub const MAX_PADDING_BYTES: usize = 16 * 1024 * 1024;

fn bounded_padding_hex(hex_str: &str, max_bytes: usize) -> Result<&str> {
    let hex_str = hex_str.trim();
    let max_bytes = max_bytes.min(MAX_PADDING_BYTES);
    let max_chars = max_bytes.saturating_mul(2);
    if hex_str.len() > max_chars {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    Ok(hex_str)
}

fn invalid_padding_hex<T>(hex_str: &str) -> Result<T> {
    match hc_encoding::hex::decode_hex(hex_str) {
        Err(err) => Err(err.context("Failed to decode input hex")),
        Ok(_) => Err(hc_error::err!("Failed to decode input hex")),
    }
}

pub fn decode_padding_hex_with_limit(hex_str: &str, max_bytes: usize) -> Result<Vec<u8>> {
    let hex_str = bounded_padding_hex(hex_str, max_bytes)?;
    hc_encoding::hex::decode_hex_with_limit(hex_str, max_bytes)
        .or_else(|_| invalid_padding_hex(hex_str))
}

pub fn pkcs7_pad_hex(input: &str, block_size: usize) -> Result<String> {
    let data = decode_padding_hex_with_limit(input, MAX_PADDING_BYTES)?;
    Ok(hc_encoding::hex::encode_bytes(&pkcs7_pad(
        &data, block_size,
    )?))
}

pub fn pkcs7_unpad_hex(input: &str, block_size: usize) -> Result<String> {
    let data = decode_padding_hex_with_limit(input, MAX_PADDING_BYTES)?;
    Ok(hc_encoding::hex::encode_bytes(&pkcs7_unpad(
        &data, block_size,
    )?))
}

pub fn zero_pad_hex(input: &str, block_size: usize) -> Result<String> {
    let data = decode_padding_hex_with_limit(input, MAX_PADDING_BYTES)?;
    Ok(hc_encoding::hex::encode_bytes(&zero_pad(
        &data, block_size,
    )?))
}

pub fn zero_unpad_hex(input: &str) -> Result<String> {
    let data = decode_padding_hex_with_limit(input, MAX_PADDING_BYTES)?;
    Ok(hc_encoding::hex::encode_bytes(&zero_unpad(&data)))
}

pub fn run(action: PaddingAction) -> Result<()> {
    match action {
        PaddingAction::Pkcs7Pad { input, block_size } => {
            println!("{}", pkcs7_pad_hex(&input, block_size)?);
        }
        PaddingAction::Pkcs7Unpad { input, block_size } => {
            println!("{}", pkcs7_unpad_hex(&input, block_size)?);
        }
        PaddingAction::ZeroPad { input, block_size } => {
            println!("{}", zero_pad_hex(&input, block_size)?);
        }
        PaddingAction::ZeroUnpad { input } => {
            println!("{}", zero_unpad_hex(&input)?);
        }
    }
    Ok(())
}

pub fn pkcs7_pad(data: &[u8], block_size: usize) -> Result<Vec<u8>> {
    if block_size == 0 || block_size > 255 {
        hc_error::bail!("Block size must be between 1 and 255");
    }
    let pad_len = block_size - (data.len() % block_size);
    let mut result = data.to_vec();
    result.extend(std::iter::repeat_n(pad_len as u8, pad_len));
    Ok(result)
}

pub fn pkcs7_unpad(data: &[u8], block_size: usize) -> Result<Vec<u8>> {
    if block_size == 0 || block_size > 255 {
        hc_error::bail!("Block size must be between 1 and 255");
    }
    if data.is_empty() {
        hc_error::bail!("Input data is empty");
    }
    if !data.len().is_multiple_of(block_size) {
        hc_error::bail!("Input length is not a multiple of block size");
    }

    let pad_byte = *data
        .last()
        .ok_or_else(|| hc_error::err!("Input data is empty"))?;
    let pad_len = pad_byte as usize;

    if pad_len == 0 || pad_len > block_size {
        hc_error::bail!("Invalid PKCS7 padding value: {pad_byte}");
    }
    if data.len() < pad_len {
        hc_error::bail!("Padding length exceeds data length");
    }
    if !data[data.len() - pad_len..].iter().all(|&b| b == pad_byte) {
        hc_error::bail!("Invalid PKCS7 padding bytes");
    }

    Ok(data[..data.len() - pad_len].to_vec())
}

// Safety limit for zero-pad block size to prevent Denial of Service.
// Without a limit, a user could pass e.g. block_size=4294967295 with a tiny
// input, causing allocation of ~4 GB of zero bytes (OOM / memory exhaustion).
// 16 MB is generous for any realistic block-cipher block size.
const MAX_ZERO_PAD_BLOCK_SIZE: usize = 16 * 1024 * 1024;

pub fn zero_pad(data: &[u8], block_size: usize) -> Result<Vec<u8>> {
    if block_size == 0 || data.is_empty() {
        return Ok(data.to_vec());
    }
    if block_size > MAX_ZERO_PAD_BLOCK_SIZE {
        hc_error::bail!(
            "Block size {block_size} exceeds maximum of {MAX_ZERO_PAD_BLOCK_SIZE} to prevent excessive memory allocation"
        );
    }
    let remainder = data.len() % block_size;
    if remainder == 0 {
        return Ok(data.to_vec());
    }
    let pad_len = block_size - remainder;
    let mut result = data.to_vec();
    result.extend(std::iter::repeat_n(0u8, pad_len));
    Ok(result)
}

#[must_use]
pub fn zero_unpad(data: &[u8]) -> Vec<u8> {
    let end = data.iter().rposition(|&b| b != 0).map_or(0, |pos| pos + 1);
    data[..end].to_vec()
}
