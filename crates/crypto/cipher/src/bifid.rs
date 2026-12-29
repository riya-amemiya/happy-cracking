use hc_args::Subcommand;
use hc_error::Result;

use crate::polybius_utils::{build_polybius_square, build_reverse_lookup, find_in_square_fast};

#[derive(Subcommand)]
pub enum BifidAction {
    #[command(about = "Encrypt with Bifid cipher")]
    Encrypt {
        #[arg(help = "Input text")]
        input: String,
        #[arg(short, long, help = "Keyword for Polybius square")]
        key: String,
    },
    #[command(about = "Decrypt Bifid cipher")]
    Decrypt {
        #[arg(help = "Encrypted text")]
        input: String,
        #[arg(short, long, help = "Keyword for Polybius square")]
        key: String,
    },
}

pub fn run(action: BifidAction) -> Result<()> {
    match action {
        BifidAction::Encrypt { input, key } => {
            println!("{}", encrypt(&input, &key)?);
        }
        BifidAction::Decrypt { input, key } => {
            println!("{}", decrypt(&input, &key)?);
        }
    }
    Ok(())
}

fn validate_key(key: &str) -> Result<()> {
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphabetic()) {
        hc_error::bail!("Key must be non-empty and contain only alphabetic characters");
    }
    Ok(())
}

fn normalize_input(input: &str) -> Vec<char> {
    input
        .to_uppercase()
        .chars()
        .filter(char::is_ascii_uppercase)
        .map(|c| if c == 'J' { 'I' } else { c })
        .collect()
}

fn square_bytes(key: &str) -> ([u8; 25], [u8; 256]) {
    let square = build_polybius_square(key);
    let mut cells = [0u8; 25];
    let mut reverse = [0xFFu8; 256];
    for (i, &ch) in square.iter().enumerate() {
        let b = ch as u8;
        cells[i] = b;
        reverse[b as usize] = i as u8;
        reverse[(b + 32) as usize] = i as u8;
    }
    reverse[b'J' as usize] = reverse[b'I' as usize];
    reverse[b'j' as usize] = reverse[b'I' as usize];
    (cells, reverse)
}

fn collect_ascii_letters(input: &[u8], reverse: &[u8; 256]) -> Vec<u8> {
    let mut letters = Vec::with_capacity(input.len());
    for &b in input {
        if reverse[b as usize] != 0xFF {
            letters.push(b);
        }
    }
    letters
}

fn encrypt_chars(input: &str, key: &str) -> Result<String> {
    let letters = normalize_input(input);
    if letters.is_empty() {
        return Ok(String::new());
    }

    let square = build_polybius_square(key);
    let reverse = build_reverse_lookup(&square);

    let mut rows = Vec::with_capacity(letters.len());
    let mut cols = Vec::with_capacity(letters.len());
    for &c in &letters {
        let (r, col) = find_in_square_fast(&reverse, c)
            .ok_or_else(|| hc_error::err!("Character {c} not in square"))?;
        rows.push(r);
        cols.push(col);
    }

    // Step 2: concatenate all rows then all cols
    let mut combined = Vec::with_capacity(letters.len() * 2);
    combined.extend_from_slice(&rows);
    combined.extend_from_slice(&cols);

    let result: String = combined
        .chunks(2)
        .map(|pair| square[pair[0] * 5 + pair[1]])
        .collect();

    Ok(result)
}

fn encrypt_ascii(input: &[u8], key: &str) -> String {
    let (square, reverse) = square_bytes(key);
    let letters = collect_ascii_letters(input, &reverse);
    let n = letters.len();
    if n == 0 {
        return String::new();
    }

    let mut coords = vec![0u8; n * 2];
    for (i, &b) in letters.iter().enumerate() {
        let idx = reverse[b as usize];
        coords[i] = idx / 5;
        coords[n + i] = idx % 5;
    }

    let mut out = vec![0u8; n];
    for (i, slot) in out.iter_mut().enumerate() {
        let r = coords[i * 2] as usize;
        let c = coords[i * 2 + 1] as usize;
        *slot = square[r * 5 + c];
    }
    String::from_utf8(out).expect("bifid encrypt of ASCII letters stays ASCII")
}

fn decrypt_chars(input: &str, key: &str) -> Result<String> {
    let letters = normalize_input(input);
    if letters.is_empty() {
        return Ok(String::new());
    }

    let square = build_polybius_square(key);
    let reverse = build_reverse_lookup(&square);

    let mut coords = Vec::with_capacity(letters.len() * 2);
    for &c in &letters {
        let (r, col) = find_in_square_fast(&reverse, c)
            .ok_or_else(|| hc_error::err!("Character {c} not in square"))?;
        coords.push(r);
        coords.push(col);
    }

    // Step 2: split into rows half and cols half
    let half = letters.len();
    let rows = &coords[..half];
    let cols = &coords[half..];

    let result: String = rows
        .iter()
        .zip(cols.iter())
        .map(|(&r, &c)| square[r * 5 + c])
        .collect();

    Ok(result)
}

fn decrypt_ascii(input: &[u8], key: &str) -> String {
    let (square, reverse) = square_bytes(key);
    let letters = collect_ascii_letters(input, &reverse);
    let n = letters.len();
    if n == 0 {
        return String::new();
    }

    let mut coords = vec![0u8; n * 2];
    for (i, &b) in letters.iter().enumerate() {
        let idx = reverse[b as usize];
        coords[i * 2] = idx / 5;
        coords[i * 2 + 1] = idx % 5;
    }

    let mut out = vec![0u8; n];
    for i in 0..n {
        let r = coords[i] as usize;
        let c = coords[n + i] as usize;
        out[i] = square[r * 5 + c];
    }
    String::from_utf8(out).expect("bifid decrypt of ASCII letters stays ASCII")
}

pub fn encrypt(input: &str, key: &str) -> Result<String> {
    validate_key(key)?;
    if input.is_ascii() {
        Ok(encrypt_ascii(input.as_bytes(), key))
    } else {
        encrypt_chars(input, key)
    }
}

pub fn decrypt(input: &str, key: &str) -> Result<String> {
    validate_key(key)?;
    if input.is_ascii() {
        Ok(decrypt_ascii(input.as_bytes(), key))
    } else {
        decrypt_chars(input, key)
    }
}
