use hc_args::Subcommand;
use hc_error::Result;
use std::fmt::Write as _;

#[derive(Subcommand)]
pub enum RailFenceAction {
    #[command(about = "Encrypt with Rail Fence cipher")]
    Encrypt {
        #[arg(help = "Input text")]
        input: String,
        #[arg(short, long, help = "Number of rails", default_value = "3")]
        rails: usize,
    },
    #[command(about = "Decrypt Rail Fence cipher")]
    Decrypt {
        #[arg(help = "Encrypted text")]
        input: String,
        #[arg(short, long, help = "Number of rails", default_value = "3")]
        rails: usize,
    },
    #[command(about = "Bruteforce all possible rail counts")]
    Bruteforce {
        #[arg(help = "Encrypted text")]
        input: String,
        #[arg(short, long, help = "Maximum rails to try", default_value = "10")]
        max_rails: usize,
    },
}

pub fn run(action: RailFenceAction) -> Result<()> {
    match action {
        RailFenceAction::Encrypt { input, rails } => {
            println!("{}", encrypt(&input, rails)?);
        }
        RailFenceAction::Decrypt { input, rails } => {
            println!("{}", decrypt(&input, rails)?);
        }
        RailFenceAction::Bruteforce { input, max_rails } => {
            check_max_rails(max_rails)?;
            check_bruteforce_input_len(&input, MAX_BRUTEFORCE_BYTES)?;
            for r in 2..=max_rails {
                if let Ok(result) = decrypt(&input, r) {
                    println!("Rails {r}: {}", display_railfence_text(&result));
                }
            }
        }
    }
    Ok(())
}

pub const MAX_RAILS: usize = 10_000;

pub const MAX_BRUTEFORCE_BYTES: usize = 64 * 1024;

#[must_use]
pub fn display_railfence_text(text: &str) -> String {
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

pub fn check_max_rails(max_rails: usize) -> Result<()> {
    if max_rails > MAX_RAILS {
        hc_error::bail!(
            "Maximum rails {max_rails} exceeds the maximum allowed of {MAX_RAILS} to prevent Denial of Service"
        );
    }
    Ok(())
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

fn visit_zigzag_indices(len: usize, rails: usize, mut visit: impl FnMut(usize)) {
    let cycle = 2 * (rails - 1);
    for rail in 0..rails {
        let mut i = rail;
        if rail == 0 || rail == rails - 1 {
            while i < len {
                visit(i);
                i += cycle;
            }
        } else {
            let mut down = true;
            while i < len {
                visit(i);
                i += if down { cycle - 2 * rail } else { 2 * rail };
                down = !down;
            }
        }
    }
}

fn encrypt_ascii(input: &str, rails: usize) -> String {
    let bytes = input.as_bytes();
    if bytes.is_empty() {
        return String::new();
    }
    if rails >= bytes.len() {
        return input.to_string();
    }

    let mut out = vec![0u8; bytes.len()];
    let mut pos = 0usize;
    visit_zigzag_indices(bytes.len(), rails, |i| {
        out[pos] = bytes[i];
        pos += 1;
    });
    String::from_utf8(out).expect("railfence encrypt of ASCII input stays ASCII")
}

fn encrypt_chars(input: &str, rails: usize) -> String {
    let chars: Vec<char> = input.chars().collect();
    if chars.is_empty() {
        return String::new();
    }

    // If rails >= length, it's just the identity transformation
    // This prevents DoS via massive allocation (e.g. 100M rails for 10 chars)
    if rails >= chars.len() {
        return input.to_string();
    }

    let mut out = String::with_capacity(chars.len());
    visit_zigzag_indices(chars.len(), rails, |i| out.push(chars[i]));
    out
}

pub fn encrypt(input: &str, rails: usize) -> Result<String> {
    if rails < 2 {
        hc_error::bail!("Number of rails must be at least 2");
    }
    if input.is_ascii() {
        Ok(encrypt_ascii(input, rails))
    } else {
        Ok(encrypt_chars(input, rails))
    }
}

fn decrypt_ascii(input: &str, rails: usize) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    if len == 0 {
        return String::new();
    }
    if rails >= len {
        return input.to_string();
    }

    let mut out = vec![0u8; len];
    let mut src = 0usize;
    visit_zigzag_indices(len, rails, |i| {
        out[i] = bytes[src];
        src += 1;
    });
    String::from_utf8(out).expect("railfence decrypt of ASCII input stays ASCII")
}

fn decrypt_chars(input: &str, rails: usize) -> String {
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    if len == 0 {
        return String::new();
    }

    // If rails >= length, it's just the identity transformation
    // This prevents DoS via massive allocation (e.g. 100M rails for 10 chars)
    if rails >= len {
        return input.to_string();
    }

    let mut out = vec!['\0'; len];
    let mut src = 0usize;
    visit_zigzag_indices(len, rails, |i| {
        out[i] = chars[src];
        src += 1;
    });
    out.into_iter().collect()
}

pub fn decrypt(input: &str, rails: usize) -> Result<String> {
    if rails < 2 {
        hc_error::bail!("Number of rails must be at least 2");
    }
    if input.is_ascii() {
        Ok(decrypt_ascii(input, rails))
    } else {
        Ok(decrypt_chars(input, rails))
    }
}
