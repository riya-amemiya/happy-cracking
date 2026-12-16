use anyhow::{Context, Result};
use clap::Subcommand;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

const DECODE_LUT: [u8; 256] = {
    let mut table = [255u8; 256];
    let mut i = 0;
    while i < 64 {
        table[ALPHABET[i] as usize] = i as u8;
        i += 1;
    }
    table
};

#[derive(Subcommand)]
pub enum Base64Action {
    #[command(about = "Encode to Base64")]
    Encode {
        #[arg(help = "Input text")]
        input: String,
    },
    #[command(about = "Decode from Base64")]
    Decode {
        #[arg(help = "Base64 encoded string")]
        input: String,
    },
}

pub fn run(action: Base64Action) -> Result<()> {
    match action {
        Base64Action::Encode { input } => {
            println!("{}", encode(&input));
        }
        Base64Action::Decode { input } => {
            println!("{}", decode(&input)?);
        }
    }
    Ok(())
}

fn letters(value: u32) -> [u8; 4] {
    [18, 12, 6, 0].map(|shift| ALPHABET[((value >> shift) & 0x3f) as usize])
}

#[must_use]
pub fn encode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len().div_ceil(3) * 4);
    let chunks = bytes.chunks_exact(3);
    let rest = chunks.remainder();
    for chunk in chunks {
        out.extend_from_slice(&letters(u32::from_be_bytes([
            0, chunk[0], chunk[1], chunk[2],
        ])));
    }
    match *rest {
        [first] => {
            out.extend_from_slice(&letters(u32::from(first) << 16)[..2]);
            out.extend_from_slice(b"==");
        }
        [first, second] => {
            out.extend_from_slice(&letters(u32::from_be_bytes([0, first, second, 0]))[..3]);
            out.push(b'=');
        }
        _ => {}
    }
    String::from_utf8(out).expect("Base64 alphabet is ASCII")
}

fn decode_bytes(input: &str) -> Result<Vec<u8>> {
    let bytes = input.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        anyhow::bail!("Invalid Base64 length: {}", bytes.len());
    }
    let quads = bytes.len() / 4;
    let mut result = Vec::with_capacity(quads * 3);
    for (index, chunk) in bytes.chunks_exact(4).enumerate() {
        let padding = match chunk {
            [.., b'=', b'='] => 2,
            [.., b'='] => 1,
            _ => 0,
        };
        if padding > 0 && index + 1 < quads {
            anyhow::bail!("Invalid Base64 padding");
        }
        let mut value: u32 = 0;
        for &b in &chunk[..4 - padding] {
            let sextet = DECODE_LUT[b as usize];
            if sextet == 255 {
                anyhow::bail!("Invalid Base64 character: {}", b as char);
            }
            value = (value << 6) | u32::from(sextet);
        }
        let [_, first, second, third] = (value << (6 * padding)).to_be_bytes();
        let decoded = [first, second, third];
        if decoded[3 - padding..].iter().any(|&b| b != 0) {
            anyhow::bail!("Invalid Base64 trailing bits");
        }
        result.extend_from_slice(&decoded[..3 - padding]);
    }
    Ok(result)
}

pub fn decode(input: &str) -> Result<String> {
    let decoded = decode_bytes(input.trim()).context("Failed to decode Base64")?;
    String::from_utf8(decoded).context("Decoded data is not valid UTF-8")
}
