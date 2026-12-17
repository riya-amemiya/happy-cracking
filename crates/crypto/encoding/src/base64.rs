use hc_args::Subcommand;
use hc_error::{Context, Result};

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
            hc_error::bail!("Invalid Base64 character: {}", b as char);
        }
        value = (value << 6) | u32::from(sextet);
    }
    let [_, first, second, third] = (value << (6 * padding)).to_be_bytes();
    let decoded = [first, second, third];
    if decoded[3 - padding..].iter().any(|&b| b != 0) {
        hc_error::bail!("Invalid Base64 trailing bits");
    }
    out.extend_from_slice(&decoded[..3 - padding]);
    Ok(())
}

#[inline]
fn pack_full(chunk: [u8; 4], table: &[u8; 256]) -> Result<[u8; 3]> {
    let a = table[chunk[0] as usize];
    let b = table[chunk[1] as usize];
    let c = table[chunk[2] as usize];
    let d = table[chunk[3] as usize];
    if (a | b | c | d) == 255 {
        let i = [a, b, c, d].into_iter().position(|s| s == 255).unwrap_or(0);
        hc_error::bail!("Invalid Base64 character: {}", chunk[i] as char);
    }
    let n = (u32::from(a) << 18) | (u32::from(b) << 12) | (u32::from(c) << 6) | u32::from(d);
    Ok([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

fn decode_bytes(input: &str) -> Result<Vec<u8>> {
    let bytes = input.as_bytes();
    let (quads, rest) = bytes.as_chunks::<4>();
    if !rest.is_empty() {
        hc_error::bail!("Invalid Base64 length: {}", bytes.len());
    }
    if quads.is_empty() {
        return Ok(Vec::new());
    }

    let last = quads.len() - 1;
    let last_pad = match quads[last] {
        [.., b'=', b'='] => 2,
        [.., b'='] => 1,
        _ => 0,
    };
    let full = if last_pad > 0 { last } else { quads.len() };
    let mut result = vec![0u8; quads.len() * 3 - last_pad];
    let mut written = 0usize;
    for chunk in &quads[..full] {
        if chunk[3] == b'=' {
            hc_error::bail!("Invalid Base64 padding");
        }
        let trio = pack_full(*chunk, &STANDARD_LUT)?;
        result[written..written + 3].copy_from_slice(&trio);
        written += 3;
    }
    if last_pad > 0 {
        let mut tail = Vec::with_capacity(3);
        push_group(&mut tail, &quads[last][..4 - last_pad], &STANDARD_LUT)?;
        result[written..written + tail.len()].copy_from_slice(&tail);
        written += tail.len();
    }
    result.truncate(written);
    Ok(result)
}

pub fn decode_url_safe(input: &str) -> Result<Vec<u8>> {
    let bytes = input.as_bytes();
    let (quads, rest) = bytes.as_chunks::<4>();
    if rest.len() == 1 {
        hc_error::bail!("Invalid Base64 length: {}", bytes.len());
    }
    let mut result = vec![0u8; quads.len() * 3 + rest.len().saturating_sub(1)];
    let mut written = 0usize;
    for quad in quads {
        let trio = pack_full(*quad, &URL_SAFE_LUT)?;
        result[written..written + 3].copy_from_slice(&trio);
        written += 3;
    }
    if !rest.is_empty() {
        let mut tail = Vec::with_capacity(3);
        push_group(&mut tail, rest, &URL_SAFE_LUT)?;
        result[written..written + tail.len()].copy_from_slice(&tail);
        written += tail.len();
    }
    result.truncate(written);
    Ok(result)
}

pub fn decode(input: &str) -> Result<String> {
    let decoded = decode_bytes(input.trim()).context("Failed to decode Base64")?;
    String::from_utf8(decoded).context("Decoded data is not valid UTF-8")
}
