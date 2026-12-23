use hc_args::Subcommand;
use hc_error::Result;
use std::collections::{HashSet, VecDeque};
use std::fmt::Write as _;

use hc_cipher::baconian;
use hc_encoding::{
    a1z26, base32, base45, base58, base62, base64, base85, base91, baudot, binary, braille, hex,
    morse, nato, phone, quotedprintable, semaphore, tapcode, url, uuencode,
};

pub const MAX_TREE_NODES: usize = 256;
const MAX_OUTPUT_CHARS: usize = 1_000_000;

pub const MAX_DECODE_DEPTH: usize = 12;

pub fn check_decode_depth(max_depth: usize) -> Result<()> {
    if max_depth > MAX_DECODE_DEPTH {
        hc_error::bail!(
            "Maximum decode depth {max_depth} exceeds the maximum allowed limit of {MAX_DECODE_DEPTH} to prevent Denial of Service"
        );
    }
    Ok(())
}

#[must_use]
pub fn display_autodecode_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\r' => out.push_str("\\r"),
            c if c.is_control() && c != '\n' && c != '\t' => {
                let _ = write!(out, "U+{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

#[derive(Subcommand)]
pub enum AutoDecodeAction {
    #[command(about = "Automatically detect and decode")]
    Decode {
        #[arg(help = "Input to decode")]
        input: String,
        #[arg(short, long, help = "Recursively decode", default_value = "false")]
        recursive: bool,
        #[arg(short, long, help = "Maximum recursion depth", default_value = "5")]
        max_depth: usize,
        #[arg(
            long,
            help = "Aggressive BFS decode tree with scoring and flag detection"
        )]
        aggressive: bool,
        #[arg(
            long,
            default_value_t = 32,
            help = "Max nodes to expand in aggressive mode"
        )]
        max_nodes: usize,
    },
}

pub fn run(action: AutoDecodeAction) -> Result<()> {
    match action {
        AutoDecodeAction::Decode {
            input,
            recursive,
            max_depth,
            aggressive,
            max_nodes,
        } => {
            if aggressive {
                let results = decode_tree(&input, max_depth, max_nodes);
                if results.is_empty() {
                    println!("No encoding path found");
                } else {
                    for (path, decoded) in results {
                        let flag = if looks_like_flag(&decoded) {
                            " [FLAG?]"
                        } else {
                            ""
                        };
                        println!("[{path}]{flag} {}", display_autodecode_text(&decoded));
                    }
                }
            } else if recursive {
                check_decode_depth(max_depth)?;
                let _ = decode_recursive_with_limit(&input, max_depth, MAX_TREE_NODES);
            } else {
                let results = detect_and_decode(&input);
                if results.is_empty() {
                    println!("No encoding detected");
                } else {
                    for (encoding, decoded) in results {
                        println!("[{encoding}] {}", display_autodecode_text(&decoded));
                    }
                }
            }
        }
    }
    Ok(())
}

#[must_use]
pub fn detect_and_decode(input: &str) -> Vec<(&'static str, String)> {
    let input = input.trim();
    let mut results = Vec::new();
    let ascii = input.is_ascii().then(|| AsciiScan::of(input));
    let ascii = ascii.as_ref();

    if looks_like_base64(input, ascii)
        && let Ok(decoded) = base64::decode(input)
        && is_printable(&decoded)
    {
        results.push(("Base64", decoded));
    }

    if looks_like_base32(input, ascii)
        && let Ok(decoded) = base32::decode(input)
        && is_printable(&decoded)
    {
        results.push(("Base32", decoded));
    }

    if looks_like_base58(input, ascii)
        && let Ok(decoded) = base58::decode(input)
        && is_printable(&decoded)
    {
        results.push(("Base58", decoded));
    }

    if looks_like_base62(input, ascii)
        && let Ok(decoded) = base62::decode(input)
        && is_printable_ascii(&decoded)
    {
        results.push(("Base62", decoded));
    }

    if looks_like_base45(input, ascii)
        && let Ok(bytes) = base45::decode(input)
        && let Ok(decoded) = String::from_utf8(bytes)
        && is_printable_ascii(&decoded)
    {
        results.push(("Base45", decoded));
    }

    if looks_like_base85(input, ascii)
        && let Ok(decoded) = base85::decode(input)
        && is_printable_ascii(&decoded)
    {
        results.push(("Base85", decoded));
    }

    if looks_like_base91(input, ascii)
        && let Ok(decoded) = base91::decode(input)
        && is_printable_ascii(&decoded)
    {
        results.push(("Base91", decoded));
    }

    if looks_like_hex(input, ascii)
        && let Ok(decoded) = hex::decode(input)
        && is_printable(&decoded)
    {
        results.push(("Hex", decoded));
    }

    if input.contains('%')
        && let Ok(decoded) = url::decode(input)
        && decoded != input
    {
        results.push(("URL", decoded));
    }

    if looks_like_binary(input, ascii)
        && let Ok(decoded) = binary::decode(input)
        && is_printable(&decoded)
    {
        results.push(("Binary", decoded));
    }

    if looks_like_morse(input, ascii)
        && let Ok(decoded) = morse::decode(input)
    {
        results.push(("Morse", decoded));
    }

    if looks_like_tapcode(input, ascii)
        && let Ok(decoded) = tapcode::decode(input)
        && is_printable_ascii(&decoded)
    {
        results.push(("Tap code", decoded));
    }

    if looks_like_baudot(input)
        && let Ok(decoded) = baudot::decode(input)
        && is_printable_ascii(&decoded)
    {
        results.push(("Baudot", decoded));
    }

    if looks_like_baconian(input, ascii)
        && let Ok(decoded) = baconian::decode(input)
        && is_printable_ascii(&decoded)
    {
        results.push(("Baconian", decoded));
    }

    if looks_like_a1z26(input, ascii)
        && !looks_like_semaphore(input)
        && let Ok(decoded) = a1z26::decode(input)
        && is_printable_ascii(&decoded)
    {
        results.push(("A1Z26", decoded));
    }

    if looks_like_phone(input, ascii)
        && let Ok(decoded) = phone::decode(input)
        && is_printable_ascii(&decoded)
    {
        results.push(("Phone keypad", decoded));
    }

    if looks_like_semaphore(input)
        && let Ok(decoded) = semaphore::decode(input)
        && is_printable_ascii(&decoded)
    {
        results.push(("Semaphore", decoded));
    }

    if looks_like_nato(input, ascii)
        && let Ok(decoded) = nato::decode(input)
        && is_printable_ascii(&decoded)
    {
        results.push(("NATO", decoded));
    }

    if looks_like_braille(input, ascii)
        && let Ok(decoded) = braille::decode(input)
        && is_printable_ascii(&decoded)
    {
        results.push(("Braille", decoded));
    }

    if input.starts_with("begin ")
        && let Ok(bytes) = uuencode::decode(input)
        && let Ok(decoded) = String::from_utf8(bytes)
        && is_printable(&decoded)
        && !decoded.is_empty()
    {
        results.push(("UUencode", decoded));
    }

    if looks_like_quoted_printable(input)
        && let Ok(bytes) = quotedprintable::decode(input)
        && let Ok(decoded) = String::from_utf8(bytes)
        && is_printable(&decoded)
        && decoded != input
    {
        results.push(("Quoted-Printable", decoded));
    }

    results
}

#[must_use]
pub fn decode_recursive_with_limit(input: &str, max_depth: usize, max_nodes: usize) -> usize {
    let max_depth = max_depth.min(MAX_DECODE_DEPTH);
    let max_nodes = max_nodes.clamp(1, MAX_TREE_NODES);
    let mut expanded = 0usize;
    let mut seen = HashSet::new();
    decode_recursive(input, 0, max_depth, max_nodes, &mut expanded, &mut seen);
    expanded
}

fn decode_recursive(
    input: &str,
    depth: usize,
    max_depth: usize,
    max_nodes: usize,
    expanded: &mut usize,
    seen: &mut HashSet<String>,
) {
    let indent = "  ".repeat(depth);

    if depth >= max_depth {
        println!("{indent}[Max depth reached]");
        return;
    }
    if *expanded >= max_nodes {
        println!("{indent}[Max nodes reached]");
        return;
    }
    if !seen.insert(input.to_string()) {
        return;
    }
    *expanded += 1;

    let results = detect_and_decode(input);

    if results.is_empty() {
        if depth == 0 {
            println!("No encoding detected");
        }
        return;
    }

    for (encoding, decoded) in results {
        println!("{indent}[{encoding}] {}", display_autodecode_text(&decoded));

        if decoded != input && !decoded.is_empty() {
            decode_recursive(&decoded, depth + 1, max_depth, max_nodes, expanded, seen);
        }
    }
}

fn is_printable(s: &str) -> bool {
    s.chars()
        .all(|c| !c.is_control() || c == '\n' || c == '\t' || c == '\r')
}

fn is_printable_ascii(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_graphic() || matches!(c, ' ' | '\n' | '\t' | '\r'))
}

fn looks_like_flag(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("flag{")
        || lower.contains("ctf{")
        || lower.contains("picoctf{")
        || (s.contains('{') && s.contains('}') && s.len() >= 8 && s.len() <= 200)
}

/// Score a candidate decode result. Higher is better.
#[must_use]
pub fn score_decode_candidate(s: &str) -> f64 {
    if s.is_empty() || s.len() > MAX_OUTPUT_CHARS {
        return f64::NEG_INFINITY;
    }
    let mut score = 0.0f64;
    if looks_like_flag(s) {
        score += 500.0;
    }
    let printable = s
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t' || *c == '\r')
        .count();
    score += (printable as f64 / s.len() as f64) * 40.0;
    if s.is_ascii() {
        score += 5.0;
    }
    let spaces = s.chars().filter(|c| *c == ' ').count() as f64;
    score += (spaces / s.len() as f64 * 30.0).min(10.0);
    score
}

/// Breadth-first multi-path decode tree for aggressive mode.
/// Returns (path, decoded) pairs sorted by score descending.
#[must_use]
pub fn decode_tree(input: &str, max_depth: usize, max_nodes: usize) -> Vec<(String, String)> {
    let max_depth = max_depth.min(MAX_DECODE_DEPTH);
    let max_nodes = max_nodes.clamp(1, MAX_TREE_NODES);

    let mut queue: VecDeque<(String, String, usize)> = VecDeque::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut leaves: Vec<(String, String, f64)> = Vec::new();

    let root = input.trim().to_string();
    if root.is_empty() {
        return Vec::new();
    }
    queue.push_back((String::new(), root.clone(), 0));
    seen.insert(root);

    let mut expanded = 0usize;
    while let Some((path, current, depth)) = queue.pop_front() {
        if expanded >= max_nodes {
            break;
        }
        expanded += 1;

        let results = detect_and_decode(&current);
        if results.is_empty() || depth >= max_depth {
            let score = score_decode_candidate(&current);
            if score.is_finite() {
                let label = if path.is_empty() {
                    "identity".to_string()
                } else {
                    path.clone()
                };
                leaves.push((label, current, score));
            }
            continue;
        }

        let mut progressed = false;
        for (encoding, decoded) in results {
            if decoded == current || decoded.is_empty() || decoded.len() > MAX_OUTPUT_CHARS {
                continue;
            }
            if !seen.insert(decoded.clone()) {
                continue;
            }
            progressed = true;
            let next_path = if path.is_empty() {
                encoding.to_string()
            } else {
                format!("{path}->{encoding}")
            };
            let score = score_decode_candidate(&decoded);
            leaves.push((next_path.clone(), decoded.clone(), score));
            if depth + 1 < max_depth {
                queue.push_back((next_path, decoded, depth + 1));
            }
        }

        if !progressed {
            let score = score_decode_candidate(&current);
            let label = if path.is_empty() {
                "identity".to_string()
            } else {
                path
            };
            leaves.push((label, current, score));
        }
    }

    leaves.sort_by(|a, b| {
        b.2.partial_cmp(&a.2)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });

    let mut best: Vec<(String, String)> = Vec::new();
    let mut seen_text: HashSet<String> = HashSet::new();
    for (path, text, _) in leaves {
        if seen_text.insert(text.clone()) {
            best.push((path, text));
        }
    }
    best
}

const B64: u32 = 1 << 0;
const B32: u32 = 1 << 1;
const B58: u32 = 1 << 2;
const B62: u32 = 1 << 3;
const B45: u32 = 1 << 4;
const B85: u32 = 1 << 5;
const B91: u32 = 1 << 6;
const HEX: u32 = 1 << 7;
const BIN: u32 = 1 << 8;
const MORSE: u32 = 1 << 9;
const TAP: u32 = 1 << 10;
const BACON: u32 = 1 << 11;
const A1Z26: u32 = 1 << 12;
const PHONE: u32 = 1 << 13;
const NATO: u32 = 1 << 14;
const SPACE: u32 = 1 << 15;
const BIT: u32 = 1 << 16;
const NON_WS: u32 = 1 << 17;
const DIGIT: u32 = 1 << 18;
const A1_SEP: u32 = 1 << 19;
const PHONE_KEY: u32 = 1 << 20;

const ASCII_FLAGS: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        table[i] = ascii_flag(i as u8);
        i += 1;
    }
    table
};

const fn ascii_flag(b: u8) -> u32 {
    let mut f = 0u32;
    let alnum = b.is_ascii_alphanumeric();
    if alnum || b == b'+' || b == b'/' || b == b'=' {
        f |= B64;
    }
    if b.is_ascii_alphabetic() || matches!(b, b'2'..=b'7' | b'=') {
        f |= B32;
    }
    if alnum && !matches!(b, b'0' | b'O' | b'I' | b'l') {
        f |= B58;
    }
    if alnum {
        f |= B62;
    }
    if b.is_ascii_digit()
        || b.is_ascii_uppercase()
        || matches!(
            b,
            b' ' | b'$' | b'%' | b'*' | b'+' | b'-' | b'.' | b'/' | b':'
        )
    {
        f |= B45;
    }
    if (b >= b'!' && b <= b'u') || b == b'z' {
        f |= B85;
    }
    if b.is_ascii_graphic() && !matches!(b, b'-' | b'\'' | b'\\') {
        f |= B91;
    }
    if b.is_ascii_hexdigit() {
        f |= HEX;
    }
    if b == b'0' || b == b'1' {
        f |= BIN | BIT;
    }
    if b.is_ascii_whitespace() {
        f |= BIN | BACON | NATO;
    } else {
        f |= NON_WS;
    }
    if b == b' ' {
        f |= SPACE;
    }
    if matches!(b, b'.' | b'-' | b' ' | b'/') {
        f |= MORSE;
    }
    if matches!(b, b'.' | b' ' | b'/') {
        f |= TAP;
    }
    if matches!(b, b'A' | b'B' | b'a' | b'b') {
        f |= BACON;
    }
    if b.is_ascii_digit() || matches!(b, b'-' | b' ' | b',') {
        f |= A1Z26;
    }
    if b.is_ascii_digit() {
        f |= DIGIT;
    }
    if matches!(b, b'-' | b' ' | b',') {
        f |= A1_SEP;
    }
    if b.is_ascii_digit() || matches!(b, b'-' | b' ') {
        f |= PHONE;
    }
    if matches!(b, b'2'..=b'9') {
        f |= PHONE_KEY;
    }
    if b.is_ascii_alphabetic() || b == b'-' || b.is_ascii_whitespace() {
        f |= NATO;
    }
    f
}

struct AsciiScan {
    mask: u32,
    seen: u32,
    bits: usize,
    non_ws: usize,
}

impl AsciiScan {
    fn of(s: &str) -> Self {
        let mut mask = u32::MAX;
        let mut seen = 0u32;
        let mut bits = 0usize;
        let mut non_ws = 0usize;
        for &b in s.as_bytes() {
            let f = ASCII_FLAGS[b as usize];
            mask &= f;
            seen |= f;
            bits += usize::from(f & BIT != 0);
            non_ws += usize::from(f & NON_WS != 0);
        }
        Self {
            mask,
            seen,
            bits,
            non_ws,
        }
    }

    fn all(&self, bit: u32) -> bool {
        self.mask & bit != 0
    }

    fn any(&self, bit: u32) -> bool {
        self.seen & bit != 0
    }
}

fn looks_like_base64(s: &str, ascii: Option<&AsciiScan>) -> bool {
    if s.len() < 2 {
        return false;
    }
    let valid_chars = match ascii {
        Some(scan) => scan.all(B64),
        None => s
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '='),
    };
    valid_chars && (s.len().is_multiple_of(4) || s.ends_with('='))
}

fn looks_like_base32(s: &str, ascii: Option<&AsciiScan>) -> bool {
    if s.len() < 2 {
        return false;
    }
    let valid_chars = match ascii {
        Some(scan) => scan.all(B32),
        None => s
            .chars()
            .all(|c| c.is_ascii_alphabetic() || matches!(c, '2'..='7' | '=')),
    };
    valid_chars && s.len().is_multiple_of(8)
}

fn looks_like_base58(s: &str, ascii: Option<&AsciiScan>) -> bool {
    if s.len() < 2 {
        return false;
    }
    match ascii {
        Some(scan) => scan.all(B58),
        None => s
            .chars()
            .all(|c| c.is_ascii_alphanumeric() && !matches!(c, '0' | 'O' | 'I' | 'l')),
    }
}

fn looks_like_base62(s: &str, ascii: Option<&AsciiScan>) -> bool {
    s.len() >= 2
        && match ascii {
            Some(scan) => scan.all(B62),
            None => s.chars().all(|c| c.is_ascii_alphanumeric()),
        }
}

fn looks_like_base45(s: &str, ascii: Option<&AsciiScan>) -> bool {
    s.len() >= 2
        && s.len() % 3 != 1
        && match ascii {
            Some(scan) => scan.all(B45),
            None => s.chars().all(|c| {
                c.is_ascii_digit()
                    || c.is_ascii_uppercase()
                    || matches!(c, ' ' | '$' | '%' | '*' | '+' | '-' | '.' | '/' | ':')
            }),
        }
}

fn looks_like_base85(s: &str, ascii: Option<&AsciiScan>) -> bool {
    s.len() >= 4
        && match ascii {
            Some(scan) => scan.all(B85),
            None => s.bytes().all(|b| (b'!'..=b'u').contains(&b) || b == b'z'),
        }
}

fn looks_like_base91(s: &str, ascii: Option<&AsciiScan>) -> bool {
    s.len() >= 4
        && match ascii {
            Some(scan) => scan.all(B91),
            None => s
                .bytes()
                .all(|b| b.is_ascii_graphic() && !matches!(b, b'-' | b'\'' | b'\\')),
        }
}

fn looks_like_hex(s: &str, ascii: Option<&AsciiScan>) -> bool {
    s.len() >= 2
        && s.len().is_multiple_of(2)
        && match ascii {
            Some(scan) => scan.all(HEX),
            None => s.chars().all(|c| c.is_ascii_hexdigit()),
        }
}

fn looks_like_binary(s: &str, ascii: Option<&AsciiScan>) -> bool {
    if let Some(scan) = ascii {
        scan.bits >= 8 && scan.all(BIN)
    } else {
        let non_ws_count = s.chars().filter(|c| !c.is_whitespace()).count();
        non_ws_count >= 8 && s.chars().all(|c| c == '0' || c == '1' || c.is_whitespace())
    }
}

fn looks_like_tapcode(s: &str, ascii: Option<&AsciiScan>) -> bool {
    match ascii {
        Some(scan) => scan.any(SPACE) && scan.all(TAP),
        None => s.contains(' ') && s.chars().all(|c| matches!(c, '.' | ' ' | '/')),
    }
}

fn looks_like_baudot(s: &str) -> bool {
    let mut tokens = s.split_whitespace().peekable();
    tokens.peek().is_some()
        && tokens.all(|t| t.len() == 5 && t.chars().all(|c| c == '0' || c == '1'))
}

fn looks_like_baconian(s: &str, ascii: Option<&AsciiScan>) -> bool {
    if let Some(scan) = ascii {
        scan.non_ws >= 5 && scan.non_ws.is_multiple_of(5) && scan.all(BACON)
    } else {
        let letters = s.chars().filter(|c| !c.is_whitespace()).count();
        letters >= 5
            && letters.is_multiple_of(5)
            && s.chars()
                .all(|c| matches!(c, 'A' | 'B' | 'a' | 'b') || c.is_whitespace())
    }
}

fn looks_like_a1z26(s: &str, ascii: Option<&AsciiScan>) -> bool {
    match ascii {
        Some(scan) => scan.any(A1_SEP) && scan.any(DIGIT) && scan.all(A1Z26),
        None => {
            s.chars().any(|c| matches!(c, '-' | ' ' | ','))
                && s.chars().any(|c| c.is_ascii_digit())
                && s.chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '-' | ' ' | ','))
        }
    }
}

fn looks_like_phone(s: &str, ascii: Option<&AsciiScan>) -> bool {
    match ascii {
        Some(scan) => scan.any(PHONE_KEY) && scan.all(PHONE),
        None => {
            s.chars().any(|c| matches!(c, '2'..='9'))
                && s.chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '-' | ' '))
        }
    }
}

fn looks_like_semaphore(s: &str) -> bool {
    let mut tokens = s.split_whitespace().peekable();
    tokens.peek().is_some()
        && tokens.all(|t| {
            let b = t.as_bytes();
            b.len() == 3 && b[0].is_ascii_digit() && b[1] == b'-' && b[2].is_ascii_digit()
        })
}

fn looks_like_nato(s: &str, ascii: Option<&AsciiScan>) -> bool {
    s.split_whitespace().count() >= 2
        && match ascii {
            Some(scan) => scan.all(NATO),
            None => s
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c == '-' || c.is_whitespace()),
        }
}

fn looks_like_braille(s: &str, ascii: Option<&AsciiScan>) -> bool {
    ascii.is_none()
        && s.chars().any(|c| ('\u{2801}'..='\u{28FF}').contains(&c))
        && s.chars()
            .all(|c| ('\u{2800}'..='\u{28FF}').contains(&c) || c == ' ')
}

fn looks_like_quoted_printable(s: &str) -> bool {
    s.as_bytes()
        .windows(3)
        .any(|w| w[0] == b'=' && w[1].is_ascii_hexdigit() && w[2].is_ascii_hexdigit())
}

fn looks_like_morse(s: &str, ascii: Option<&AsciiScan>) -> bool {
    s.len() >= 2
        && match ascii {
            Some(scan) => scan.all(MORSE),
            None => s
                .chars()
                .all(|c| c == '.' || c == '-' || c == ' ' || c == '/'),
        }
}
