use hc_args::Subcommand;
pub use hc_crc32::{checksum as compute_bytes, fold_byte};
use hc_error::Result;

#[derive(Subcommand)]
pub enum Crc32Action {
    #[command(about = "Compute CRC32 checksum")]
    Compute {
        #[arg(help = "Input text")]
        input: String,
    },
    #[command(about = "Verify CRC32 checksum")]
    Verify {
        #[arg(help = "Input text")]
        input: String,
        #[arg(long, help = "Expected CRC32 hex checksum")]
        checksum: String,
    },
}

pub fn run(action: Crc32Action) -> Result<()> {
    let input = match &action {
        Crc32Action::Compute { input } | Crc32Action::Verify { input, .. } => input.as_str(),
    };
    check_crc32_input_len(input, MAX_CRC32_BYTES)?;
    match action {
        Crc32Action::Compute { input } => {
            println!("{}", compute(&input));
        }
        Crc32Action::Verify { input, checksum } => {
            let expected = normalize_crc32_checksum(&checksum)?;
            let computed = compute(&input);
            if computed == expected {
                println!("Match");
            } else {
                println!("Mismatch (expected {checksum}, got {computed})");
            }
        }
    }
    Ok(())
}

pub const MAX_CRC32_BYTES: usize = 16 * 1024 * 1024;

pub fn check_crc32_input_len(input: &str, max_bytes: usize) -> Result<()> {
    let max_bytes = max_bytes.min(MAX_CRC32_BYTES);
    if input.len() > max_bytes {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    Ok(())
}

pub const MAX_CRC32_CHECKSUM_HEX_LEN: usize = 8;

pub fn normalize_crc32_checksum(checksum: &str) -> Result<String> {
    if checksum.len() > MAX_CRC32_CHECKSUM_HEX_LEN {
        hc_error::bail!("Checksum exceeds maximum length of {MAX_CRC32_CHECKSUM_HEX_LEN}");
    }
    Ok(checksum.to_ascii_lowercase())
}

#[must_use]
pub fn compute(input: &str) -> String {
    format!("{:08x}", compute_bytes(input.as_bytes()))
}
