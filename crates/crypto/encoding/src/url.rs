use anyhow::Result;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum UrlAction {
    #[command(about = "URL encode")]
    Encode {
        #[arg(help = "Input text")]
        input: String,
    },
    #[command(about = "URL decode")]
    Decode {
        #[arg(help = "URL encoded string")]
        input: String,
    },
}

pub fn run(action: UrlAction) -> Result<()> {
    match action {
        UrlAction::Encode { input } => {
            println!("{}", encode(&input));
        }
        UrlAction::Decode { input } => {
            println!("{}", decode(&input)?);
        }
    }
    Ok(())
}

const HEX_DIGITS: &[u8; 16] = b"0123456789ABCDEF";

#[must_use]
pub fn encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &byte in input.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
            out.push(char::from(HEX_DIGITS[usize::from(byte & 0x0f)]));
        }
    }
    out
}

pub fn decode(input: &str) -> Result<String> {
    let mut out = Vec::with_capacity(input.len());
    let mut rest = input.trim().as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        rest = match escaped(byte, tail) {
            Some(value) => {
                out.push(value);
                &tail[2..]
            }
            None => {
                out.push(byte);
                tail
            }
        };
    }
    String::from_utf8(out).map_err(|e| anyhow::anyhow!("Failed to decode URL: {e}"))
}

fn escaped(byte: u8, tail: &[u8]) -> Option<u8> {
    let (b'%', [high, low, ..]) = (byte, tail) else {
        return None;
    };
    let high = char::from(*high).to_digit(16)?;
    let low = char::from(*low).to_digit(16)?;
    Some(((high << 4) | low) as u8)
}
