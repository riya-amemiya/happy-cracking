use hc_args::Subcommand;
use hc_error::Result;
use std::fmt::Write as _;

#[derive(Subcommand)]
pub enum AffineAction {
    #[command(about = "Encrypt with Affine cipher (ax + b mod 26)")]
    Encrypt {
        #[arg(help = "Input text")]
        input: String,
        #[arg(short, long, help = "Multiplier 'a' (must be coprime with 26)")]
        a: i32,
        #[arg(short, long, help = "Shift 'b'")]
        b: i32,
    },
    #[command(about = "Decrypt Affine cipher")]
    Decrypt {
        #[arg(help = "Encrypted text")]
        input: String,
        #[arg(short, long, help = "Multiplier 'a' (must be coprime with 26)")]
        a: i32,
        #[arg(short, long, help = "Shift 'b'")]
        b: i32,
    },
    #[command(about = "Bruteforce all possible Affine cipher keys")]
    Bruteforce {
        #[arg(help = "Encrypted text")]
        input: String,
    },
}

pub fn run(action: AffineAction) -> Result<()> {
    match action {
        AffineAction::Encrypt { input, a, b } => {
            println!("{}", encrypt(&input, a, b)?);
        }
        AffineAction::Decrypt { input, a, b } => {
            println!("{}", decrypt(&input, a, b)?);
        }
        AffineAction::Bruteforce { input } => {
            check_bruteforce_input_len(&input, MAX_BRUTEFORCE_BYTES)?;
            bruteforce(&input);
        }
    }
    Ok(())
}

pub const MAX_BRUTEFORCE_BYTES: usize = 64 * 1024;

#[must_use]
pub fn display_affine_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => {
                let _ = write!(out, "U+{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

pub fn check_bruteforce_input_len(input: &str, max_bytes: usize) -> Result<()> {
    let max_bytes = max_bytes.min(MAX_BRUTEFORCE_BYTES);
    if input.len() > max_bytes {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    Ok(())
}

// Valid 'a' values (coprime with 26)
const VALID_A: [i32; 12] = [1, 3, 5, 7, 9, 11, 15, 17, 19, 21, 23, 25];

fn mod_inverse(a: i32, m: i32) -> Option<i32> {
    let a = a.rem_euclid(m);
    (1..m).find(|&x| (a * x) % m == 1)
}

fn reduce_key(a: i32, b: i32) -> Result<(i32, i32)> {
    let a = a.rem_euclid(26);
    let b = b.rem_euclid(26);
    if hc_math::mathtools::gcd(a as u128, 26) != 1 {
        hc_error::bail!("'a' must be coprime with 26. Valid values: {VALID_A:?}");
    }
    Ok((a, b))
}

pub fn encrypt(input: &str, a: i32, b: i32) -> Result<String> {
    let (a, b) = reduce_key(a, b)?;

    let mut bytes = input.as_bytes().to_vec();
    for byte in &mut bytes {
        if byte.is_ascii_alphabetic() {
            let base = if byte.is_ascii_uppercase() {
                b'A'
            } else {
                b'a'
            };
            let x = i32::from(*byte - base);
            let encrypted = (a * x + b) % 26;
            *byte = encrypted as u8 + base;
        }
    }
    String::from_utf8(bytes)
        .map_err(|_| hc_error::err!("Internal error: produced invalid UTF-8 during encryption"))
}

fn decrypt_from(src: &[u8], dst: &mut [u8], a_inv: i32, b: i32) {
    for (slot, &byte) in dst.iter_mut().zip(src) {
        if byte.is_ascii_alphabetic() {
            let base = if byte.is_ascii_uppercase() {
                b'A'
            } else {
                b'a'
            };
            let y = i32::from(byte - base);
            let decrypted = (a_inv * (y - b + 26)) % 26;
            *slot = decrypted as u8 + base;
        } else {
            *slot = byte;
        }
    }
}

pub fn decrypt(input: &str, a: i32, b: i32) -> Result<String> {
    let (a, b) = reduce_key(a, b)?;
    let a_inv = mod_inverse(a, 26)
        .ok_or_else(|| hc_error::err!("'a' must be coprime with 26. Valid values: {VALID_A:?}"))?;

    let src = input.as_bytes();
    let mut bytes = vec![0u8; src.len()];
    decrypt_from(src, &mut bytes, a_inv, b);
    String::from_utf8(bytes)
        .map_err(|_| hc_error::err!("Internal error: produced invalid UTF-8 during decryption"))
}

pub fn bruteforce(input: &str) {
    let src = input.as_bytes();
    let mut buf = vec![0u8; src.len()];
    for &a in &VALID_A {
        let Some(a_inv) = mod_inverse(a, 26) else {
            continue;
        };
        for b in 0..26 {
            decrypt_from(src, &mut buf, a_inv, b);
            if let Ok(result) = std::str::from_utf8(&buf) {
                println!("a={a:2}, b={b:2}: {}", display_affine_text(result));
            }
        }
    }
}
