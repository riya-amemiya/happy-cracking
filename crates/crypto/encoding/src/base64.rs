use anyhow::{Context, Result};
use clap::Subcommand;

const STANDARD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

const URL_SAFE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

const STANDARD_LUT: [u8; 256] = decode_table(STANDARD);

const URL_SAFE_LUT: [u8; 256] = decode_table(URL_SAFE);

const fn decode_table(alphabet: &[u8; 64]) -> [u8; 256] {
    let mut table = [255u8; 256];
    let mut i = 0;
    while i < 64 {
        table[alphabet[i] as usize] = i as u8;
        i += 1;
    }
    table
}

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

fn letters(alphabet: &[u8; 64], value: u32) -> [u8; 4] {
    [18, 12, 6, 0].map(|shift| alphabet[((value >> shift) & 0x3f) as usize])
}

fn encode_with(bytes: &[u8], alphabet: &[u8; 64], padded: bool) -> String {
    let quad = |value: u32| letters(alphabet, value);
    let mut out = Vec::with_capacity(bytes.len().div_ceil(3) * 4);
    let (triples, rest) = bytes.as_chunks::<3>();
    for &[first, second, third] in triples {
        out.extend_from_slice(&quad(u32::from_be_bytes([0, first, second, third])));
    }
    match *rest {
        [first] => {
            out.extend_from_slice(&quad(u32::from(first) << 16)[..2]);
            if padded {
                out.extend_from_slice(b"==");
            }
        }
        [first, second] => {
            out.extend_from_slice(&quad(u32::from_be_bytes([0, first, second, 0]))[..3]);
            if padded {
                out.push(b'=');
            }
        }
        _ => {}
    }
    String::from_utf8(out).expect("Base64 alphabet is ASCII")
}

#[must_use]
pub fn encode(input: &str) -> String {
    encode_with(input.as_bytes(), STANDARD, true)
}

#[must_use]
pub fn encode_url_safe(input: &[u8]) -> String {
    encode_with(input, URL_SAFE, false)
}

fn push_group(out: &mut Vec<u8>, group: &[u8], table: &[u8; 256]) -> Result<()> {
    let padding = 4 - group.len();
    let mut value: u32 = 0;
    for &b in group {
        let sextet = table[b as usize];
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
    out.extend_from_slice(&decoded[..3 - padding]);
    Ok(())
}

fn decode_bytes(input: &str) -> Result<Vec<u8>> {
    let bytes = input.as_bytes();
    let (quads, rest) = bytes.as_chunks::<4>();
    if !rest.is_empty() {
        anyhow::bail!("Invalid Base64 length: {}", bytes.len());
    }
    let mut result = Vec::with_capacity(quads.len() * 3);
    for (index, chunk) in quads.iter().enumerate() {
        let padding = match chunk {
            [.., b'=', b'='] => 2,
            [.., b'='] => 1,
            _ => 0,
        };
        if padding > 0 && index + 1 < quads.len() {
            anyhow::bail!("Invalid Base64 padding");
        }
        push_group(&mut result, &chunk[..4 - padding], &STANDARD_LUT)?;
    }
    Ok(result)
}

pub fn decode_url_safe(input: &str) -> Result<Vec<u8>> {
    let bytes = input.as_bytes();
    let (quads, rest) = bytes.as_chunks::<4>();
    if rest.len() == 1 {
        anyhow::bail!("Invalid Base64 length: {}", bytes.len());
    }
    let mut result = Vec::with_capacity(quads.len() * 3 + rest.len());
    for quad in quads {
        push_group(&mut result, quad, &URL_SAFE_LUT)?;
    }
    if !rest.is_empty() {
        push_group(&mut result, rest, &URL_SAFE_LUT)?;
    }
    Ok(result)
}

pub fn decode(input: &str) -> Result<String> {
    let decoded = decode_bytes(input.trim()).context("Failed to decode Base64")?;
    String::from_utf8(decoded).context("Decoded data is not valid UTF-8")
}
