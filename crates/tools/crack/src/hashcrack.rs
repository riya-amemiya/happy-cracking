use crate::md4::Md4;
use crate::wordgen;
use anyhow::{Context, Result};
use clap::{Subcommand, ValueEnum};
use hc_encoding::hex::encode_bytes;
use md5::Md5;
use rayon::prelude::*;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};

const MAX_BRUTE_SPACE: u128 = 1_000_000_000;

pub const MAX_BRUTE_LEN: usize = 32;

pub const MAX_SALT_LEN: usize = 1024;

pub const MAX_TARGET_HASH_HEX_LEN: usize = 128;

/// Stack buffer for ASCII mask/brute candidates (`?l`/`?u`/`?d`/`?s`/`?a`/`?h`).
/// 32 bytes covers typical CTF masks; longer or non-ASCII inputs fall back to `String`.
const MAX_STACK_MASK: usize = 32;

pub const MAX_RULE_CANDIDATE_LEN: usize = 256;

pub const MAX_WORDLIST_BYTES: usize = 256 * 1024 * 1024;

pub const MAX_RULE_FILE_BYTES: usize = 16 * 1024 * 1024;

pub const MAX_RULES: usize = 250_000;

pub const MAX_RULE_LEN: usize = 1_024;

pub const MAX_WORD_LEN: usize = 64 * 1024;

pub fn check_rules_len(count: usize) -> Result<()> {
    if count > MAX_RULES {
        anyhow::bail!(
            "Rules file exceeds maximum of {MAX_RULES} rules to prevent Denial of Service"
        );
    }
    Ok(())
}

pub fn check_rule_len(rule: &str) -> Result<()> {
    if rule.len() > MAX_RULE_LEN {
        anyhow::bail!(
            "Rule exceeds maximum length of {MAX_RULE_LEN} bytes to prevent Denial of Service"
        );
    }
    Ok(())
}

pub fn check_word_len(word: &str) -> Result<()> {
    if word.len() > MAX_WORD_LEN {
        anyhow::bail!(
            "Wordlist entry exceeds maximum length of {MAX_WORD_LEN} bytes to prevent Denial of Service"
        );
    }
    Ok(())
}

pub fn check_wordlist_entry_lens(buf: &str) -> Result<()> {
    for line in buf.split('\n') {
        let word = line.strip_suffix('\r').unwrap_or(line);
        if word.is_empty() {
            continue;
        }
        check_word_len(word)?;
    }
    Ok(())
}

#[derive(Clone, Copy, ValueEnum)]
pub enum HashAlgo {
    Md5,
    Sha1,
    Sha256,
    Sha512,
    Md4,
    Ntlm,
}

impl HashAlgo {
    fn hex_len(self) -> usize {
        match self {
            HashAlgo::Md5 | HashAlgo::Md4 | HashAlgo::Ntlm => 32,
            HashAlgo::Sha1 => 40,
            HashAlgo::Sha256 => 64,
            HashAlgo::Sha512 => 128,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum SaltPosition {
    Prefix,
    Suffix,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum CharsetPreset {
    Lower,
    Upper,
    Digits,
    Alnum,
    All,
}

#[derive(Subcommand)]
pub enum HashcrackAction {
    #[command(about = "Dictionary attack against a target hash using a wordlist file")]
    Dict {
        #[arg(help = "Target hash (case-insensitive hex)")]
        hash: String,
        #[arg(short, long, help = "Wordlist file, one candidate per line")]
        wordlist: PathBuf,
        #[arg(
            short,
            long,
            value_enum,
            help = "Hash algorithm (auto-detect if omitted)"
        )]
        algo: Option<HashAlgo>,
        #[arg(short, long, help = "Salt to combine with each candidate")]
        salt: Option<String>,
        #[arg(
            long,
            value_enum,
            default_value = "suffix",
            help = "Where to place the salt relative to the candidate"
        )]
        salt_position: SaltPosition,
    },
    #[command(about = "Incremental brute-force attack against a target hash")]
    Brute {
        #[arg(help = "Target hash (case-insensitive hex)")]
        hash: String,
        #[arg(short, long, value_enum, help = "Hash algorithm")]
        algo: HashAlgo,
        #[arg(
            short,
            long,
            default_value = "abcdefghijklmnopqrstuvwxyz0123456789",
            help = "Characters to try (ignored when --preset is given)"
        )]
        charset: String,
        #[arg(
            short,
            long,
            value_enum,
            help = "Predefined charset overriding --charset"
        )]
        preset: Option<CharsetPreset>,
        #[arg(long, default_value = "1", help = "Minimum candidate length")]
        min_len: usize,
        #[arg(long, default_value = "4", help = "Maximum candidate length")]
        max_len: usize,
        #[arg(short, long, help = "Salt to combine with each candidate")]
        salt: Option<String>,
        #[arg(
            long,
            value_enum,
            default_value = "suffix",
            help = "Where to place the salt relative to the candidate"
        )]
        salt_position: SaltPosition,
    },
    #[command(about = "Reverse-lookup a hash in a precomputed table file")]
    Lookup {
        #[arg(help = "Target hash (case-insensitive hex)")]
        hash: String,
        #[arg(short, long, help = "Table file with `hash<sep>plaintext` lines")]
        table: PathBuf,
    },
    #[command(about = "Dictionary attack with hashcat-style rules applied to each word")]
    Rule {
        #[arg(help = "Target hash (case-insensitive hex)")]
        hash: String,
        #[arg(short, long, help = "Wordlist file")]
        wordlist: PathBuf,
        #[arg(
            short,
            long,
            help = "Rules file (one rule per line); if omitted, built-in rules are used"
        )]
        rules: Option<PathBuf>,
        #[arg(
            short,
            long,
            value_enum,
            help = "Hash algorithm (auto-detect if omitted)"
        )]
        algo: Option<HashAlgo>,
    },
    #[command(about = "Mask attack (?l ?u ?d ?s ?a and literals, hashcat-style)")]
    Mask {
        #[arg(help = "Target hash (case-insensitive hex)")]
        hash: String,
        #[arg(short, long, help = "Mask, e.g. '?l?l?l?d?d' or 'flag{?d?d?d}'")]
        mask: String,
        #[arg(short, long, value_enum, help = "Hash algorithm")]
        algo: HashAlgo,
    },
    #[command(about = "Hybrid attack: wordlist candidates with numeric suffixes")]
    Hybrid {
        #[arg(help = "Target hash (case-insensitive hex)")]
        hash: String,
        #[arg(short, long, help = "Wordlist file")]
        wordlist: PathBuf,
        #[arg(
            short,
            long,
            value_enum,
            help = "Hash algorithm (auto-detect if omitted)"
        )]
        algo: Option<HashAlgo>,
        #[arg(long, default_value = "0", help = "Minimum suffix digits (inclusive)")]
        min_digits: u32,
        #[arg(long, default_value = "2", help = "Maximum suffix digits (inclusive)")]
        max_digits: u32,
        #[arg(long, help = "Also try prefixes instead of only suffixes")]
        also_prefix: bool,
    },
}

pub fn run(action: HashcrackAction) -> Result<()> {
    let hash = match &action {
        HashcrackAction::Dict { hash, .. }
        | HashcrackAction::Brute { hash, .. }
        | HashcrackAction::Lookup { hash, .. }
        | HashcrackAction::Rule { hash, .. }
        | HashcrackAction::Mask { hash, .. }
        | HashcrackAction::Hybrid { hash, .. } => hash.as_str(),
    };
    require_target_hash_len(hash)?;
    match action {
        HashcrackAction::Dict {
            hash,
            wordlist,
            algo,
            salt,
            salt_position,
        } => run_dict(&hash, &wordlist, algo, salt.as_deref(), salt_position),
        HashcrackAction::Brute {
            hash,
            algo,
            charset,
            preset,
            min_len,
            max_len,
            salt,
            salt_position,
        } => {
            let charset = match preset {
                Some(p) => preset_charset(p).to_string(),
                None => charset,
            };
            run_brute(
                &hash,
                algo,
                &charset,
                min_len,
                max_len,
                salt.as_deref(),
                salt_position,
            )
        }
        HashcrackAction::Lookup { hash, table } => run_lookup(&hash, &table),
        HashcrackAction::Rule {
            hash,
            wordlist,
            rules,
            algo,
        } => run_rule(&hash, &wordlist, rules.as_deref(), algo),
        HashcrackAction::Mask { hash, mask, algo } => run_mask(&hash, &mask, algo),
        HashcrackAction::Hybrid {
            hash,
            wordlist,
            algo,
            min_digits,
            max_digits,
            also_prefix,
        } => run_hybrid(&hash, &wordlist, algo, min_digits, max_digits, also_prefix),
    }
}

fn require_salt_len(salt: Option<&str>) -> Result<()> {
    if let Some(s) = salt
        && s.len() > MAX_SALT_LEN
    {
        anyhow::bail!("Salt exceeds maximum length of {MAX_SALT_LEN}");
    }
    Ok(())
}

fn require_target_hash_len(hash: &str) -> Result<()> {
    if hash.trim().len() > MAX_TARGET_HASH_HEX_LEN {
        anyhow::bail!("Target hash exceeds maximum length of {MAX_TARGET_HASH_HEX_LEN}");
    }
    Ok(())
}

fn run_dict(
    hash: &str,
    wordlist: &Path,
    algo: Option<HashAlgo>,
    salt: Option<&str>,
    pos: SaltPosition,
) -> Result<()> {
    require_salt_len(salt)?;
    let target = normalize_hash(hash);
    let buf = read_wordlist_buf(wordlist)?;
    check_wordlist_entry_lens(&buf)?;
    let candidates = wordlist_lines(&buf);

    let algos = match algo {
        Some(a) => vec![a],
        None => algos_for_hex_len(target.len()),
    };
    if algos.is_empty() {
        anyhow::bail!(
            "Could not auto-detect an algorithm for a {}-character hash; pass --algo explicitly",
            target.len()
        );
    }

    for a in algos {
        if let Some(found) = find_in_candidates(&target, a, salt, pos, &candidates) {
            println!("Found: {found}");
            return Ok(());
        }
    }
    println!("Not found");
    Ok(())
}

fn run_brute(
    hash: &str,
    algo: HashAlgo,
    charset: &str,
    min_len: usize,
    max_len: usize,
    salt: Option<&str>,
    pos: SaltPosition,
) -> Result<()> {
    let target = normalize_hash(hash);
    match brute_force(&target, algo, charset, min_len, max_len, salt, pos)? {
        Some(found) => println!("Found: {found}"),
        None => println!("Not found"),
    }
    Ok(())
}

fn run_lookup(hash: &str, table: &Path) -> Result<()> {
    match lookup_in_table_file(hash, table)? {
        Some(plain) => println!("Found: {plain}"),
        None => println!("Not found"),
    }
    Ok(())
}

fn hash_digest<D: Digest>(input: &[u8]) -> impl AsRef<[u8]> {
    let mut hasher = D::new();
    hasher.update(input);
    hasher.finalize()
}

fn md4_digest(input: &[u8]) -> [u8; 16] {
    let mut hasher = Md4::new();
    hasher.update(input);
    hasher.finalize()
}

fn ntlm_digest(input: &str) -> [u8; 16] {
    let mut hasher = Md4::new();
    for unit in input.encode_utf16() {
        hasher.update(&unit.to_le_bytes());
    }
    hasher.finalize()
}

fn digest_matches(algo: HashAlgo, input: &str, target: &[u8]) -> bool {
    match algo {
        HashAlgo::Md5 => hash_digest::<Md5>(input.as_bytes()).as_ref() == target,
        HashAlgo::Sha1 => hash_digest::<Sha1>(input.as_bytes()).as_ref() == target,
        HashAlgo::Sha256 => hash_digest::<Sha256>(input.as_bytes()).as_ref() == target,
        HashAlgo::Sha512 => hash_digest::<Sha512>(input.as_bytes()).as_ref() == target,
        HashAlgo::Md4 => md4_digest(input.as_bytes()) == target,
        HashAlgo::Ntlm => ntlm_digest(input) == target,
    }
}

fn decode_target_digest(target: &str) -> Option<Vec<u8>> {
    let target = target.trim();
    if target.len() > MAX_TARGET_HASH_HEX_LEN {
        return None;
    }
    hc_encoding::hex::decode_hex(&normalize_hash(target)).ok()
}

fn candidate_matches(
    algo: HashAlgo,
    word: &str,
    salt: Option<&str>,
    pos: SaltPosition,
    target: &[u8],
) -> bool {
    match salt {
        None => digest_matches(algo, word, target),
        Some(_) => digest_matches(algo, &apply_salt(word, salt, pos), target),
    }
}

#[must_use]
pub fn compute_hash(algo: HashAlgo, input: &str) -> String {
    match algo {
        HashAlgo::Md5 => encode_bytes(hash_digest::<Md5>(input.as_bytes()).as_ref()),
        HashAlgo::Sha1 => encode_bytes(hash_digest::<Sha1>(input.as_bytes()).as_ref()),
        HashAlgo::Sha256 => encode_bytes(hash_digest::<Sha256>(input.as_bytes()).as_ref()),
        HashAlgo::Sha512 => encode_bytes(hash_digest::<Sha512>(input.as_bytes()).as_ref()),
        HashAlgo::Md4 => encode_bytes(&md4_digest(input.as_bytes())),
        HashAlgo::Ntlm => encode_bytes(&ntlm_digest(input)),
    }
}

fn apply_salt(word: &str, salt: Option<&str>, pos: SaltPosition) -> String {
    match salt {
        None => word.to_string(),
        Some(s) => match pos {
            SaltPosition::Prefix => format!("{s}{word}"),
            SaltPosition::Suffix => format!("{word}{s}"),
        },
    }
}

fn normalize_hash(hash: &str) -> String {
    hash.trim().to_ascii_lowercase()
}

fn algos_for_hex_len(hex_len: usize) -> Vec<HashAlgo> {
    [
        HashAlgo::Md5,
        HashAlgo::Md4,
        HashAlgo::Ntlm,
        HashAlgo::Sha1,
        HashAlgo::Sha256,
        HashAlgo::Sha512,
    ]
    .into_iter()
    .filter(|a| a.hex_len() == hex_len)
    .collect()
}

fn preset_charset(preset: CharsetPreset) -> &'static str {
    match preset {
        CharsetPreset::Lower => "abcdefghijklmnopqrstuvwxyz",
        CharsetPreset::Upper => "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        CharsetPreset::Digits => "0123456789",
        CharsetPreset::Alnum => "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
        CharsetPreset::All => {
            "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~"
        }
    }
}

fn read_capped_text_file(path: &Path, max_bytes: usize, label: &str) -> Result<String> {
    let max_bytes = max_bytes.min(MAX_WORDLIST_BYTES);
    let file = std::fs::File::open(path)
        .with_context(|| format!("Failed to read {label}: {}", path.display()))?;
    let mut buf = Vec::new();
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .with_context(|| format!("Failed to read {label}: {}", path.display()))?;
    if buf.len() > max_bytes {
        anyhow::bail!(
            "{label} exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    Ok(match String::from_utf8(buf) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    })
}

pub fn read_wordlist_buf_with_limit(path: &Path, max_bytes: usize) -> Result<String> {
    read_capped_text_file(path, max_bytes, "Wordlist")
}

fn read_wordlist_buf(path: &Path) -> Result<String> {
    read_wordlist_buf_with_limit(path, MAX_WORDLIST_BYTES)
}

fn wordlist_lines(buf: &str) -> Vec<&str> {
    buf.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .filter(|line| !line.is_empty())
        .collect()
}

pub fn find_in_candidates<S: AsRef<str> + Sync>(
    target: &str,
    algo: HashAlgo,
    salt: Option<&str>,
    pos: SaltPosition,
    candidates: &[S],
) -> Option<String> {
    let target = decode_target_digest(target)?;
    candidates.par_iter().find_map_any(|word| {
        let word = word.as_ref();
        if candidate_matches(algo, word, salt, pos, &target) {
            Some(word.to_string())
        } else {
            None
        }
    })
}

pub fn brute_force(
    target: &str,
    algo: HashAlgo,
    charset: &str,
    min_len: usize,
    max_len: usize,
    salt: Option<&str>,
    pos: SaltPosition,
) -> Result<Option<String>> {
    require_salt_len(salt)?;
    let chars = wordgen::normalize_charset(charset)?;
    if min_len == 0 {
        anyhow::bail!("--min-len must be at least 1");
    }
    if max_len < min_len {
        anyhow::bail!("--max-len ({max_len}) must be >= --min-len ({min_len})");
    }
    if max_len > MAX_BRUTE_LEN {
        anyhow::bail!("Maximum candidate length {max_len} exceeds the limit of {MAX_BRUTE_LEN}");
    }

    let base = chars.len() as u128;
    let mut total: u128 = 0;
    for len in min_len..=max_len {
        let count = base
            .checked_pow(len as u32)
            .context("Brute-force search space overflowed")?;
        total = total
            .checked_add(count)
            .context("Brute-force search space overflowed")?;
        if total > MAX_BRUTE_SPACE {
            anyhow::bail!(
                "Search space exceeds the limit of {MAX_BRUTE_SPACE} candidates; narrow the charset or length range"
            );
        }
    }

    // Decode after parameter validation so a malformed target cannot hide
    // charset/length/search-space errors behind Ok(None).
    let Some(target) = decode_target_digest(target) else {
        return Ok(None);
    };

    let ascii_charset: Option<Vec<u8>> = if chars.iter().all(char::is_ascii) {
        Some(chars.iter().map(|&c| c as u8).collect())
    } else {
        None
    };

    for len in min_len..=max_len {
        let count = base.pow(len as u32);
        let found = if let (Some(charset), true) = (ascii_charset.as_deref(), len <= MAX_STACK_MASK)
        {
            (0..count).into_par_iter().find_map_any(|index| {
                let mut buf = [0u8; MAX_STACK_MASK];
                fill_ascii_index(index, charset, len, &mut buf);
                let word = std::str::from_utf8(&buf[..len]).expect("ASCII charset bytes");
                if candidate_matches(algo, word, salt, pos, &target) {
                    Some(word.to_owned())
                } else {
                    None
                }
            })
        } else {
            (0..count).into_par_iter().find_map_any(|index| {
                let word = index_to_word(index, &chars, len);
                if candidate_matches(algo, &word, salt, pos, &target) {
                    Some(word)
                } else {
                    None
                }
            })
        };
        if let Some(found) = found {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// Write mixed-radix `index` into `buf[..len]` using an ASCII charset.
/// Digits are MSD-first (same order as `index_to_word`).
fn fill_ascii_index(index: u128, charset: &[u8], len: usize, buf: &mut [u8]) {
    let base = charset.len() as u128;
    let mut remaining = index;
    for i in (0..len).rev() {
        buf[i] = charset[(remaining % base) as usize];
        remaining /= base;
    }
}

fn index_to_word(index: u128, chars: &[char], len: usize) -> String {
    let base = chars.len() as u128;
    let mut digits = vec![chars[0]; len];
    let mut remaining = index;
    for slot in digits.iter_mut().rev() {
        *slot = chars[(remaining % base) as usize];
        remaining /= base;
    }
    digits.into_iter().collect()
}

pub fn lookup_in_pairs<'a, I, S>(target: &str, pairs: I) -> Option<String>
where
    I: IntoIterator<Item = (S, S)>,
    S: AsRef<str> + 'a,
{
    let target = target.trim();
    for (hash, plain) in pairs {
        if hash.as_ref().trim().eq_ignore_ascii_case(target) {
            return Some(plain.as_ref().to_string());
        }
    }
    None
}

fn table_line_parts(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let (hash, plain) = if let Some((h, p)) = line.split_once(':') {
        (h, p)
    } else {
        line.split_once(char::is_whitespace)?
    };
    let hash = hash.trim();
    let plain = plain.trim();
    if hash.is_empty() {
        return None;
    }
    Some((hash, plain))
}

#[must_use]
pub fn parse_table_line(line: &str) -> Option<(String, String)> {
    table_line_parts(line).map(|(hash, plain)| (hash.to_string(), plain.to_string()))
}

pub fn lookup_in_table_file(target: &str, path: &Path) -> Result<Option<String>> {
    lookup_in_table_file_with_limit(target, path, MAX_WORDLIST_BYTES)
}

pub fn lookup_in_table_file_with_limit(
    target: &str,
    path: &Path,
    max_bytes: usize,
) -> Result<Option<String>> {
    let max_bytes = max_bytes.min(MAX_WORDLIST_BYTES);
    let file = std::fs::File::open(path)
        .with_context(|| format!("Failed to open table: {}", path.display()))?;
    let mut reader = std::io::BufReader::new(file.take((max_bytes as u64).saturating_add(1)));
    let target = target.trim();
    let mut line = String::new();
    let mut consumed = 0usize;
    let max_line = MAX_WORD_LEN.saturating_add(2);
    loop {
        line.clear();
        let n = reader
            .by_ref()
            .take(max_line as u64)
            .read_line(&mut line)
            .context("Failed to read table line")?;
        if n == 0 {
            break;
        }
        let content = line.strip_suffix('\n').unwrap_or(&line);
        let content = content.strip_suffix('\r').unwrap_or(content);
        if content.len() > MAX_WORD_LEN {
            anyhow::bail!(
                "Table entry exceeds maximum length of {MAX_WORD_LEN} bytes to prevent Denial of Service"
            );
        }
        consumed = consumed.saturating_add(line.len());
        if consumed > max_bytes {
            anyhow::bail!(
                "Table exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
            );
        }
        if let Some((hash, plain)) = table_line_parts(content)
            && hash.eq_ignore_ascii_case(target)
        {
            return Ok(Some(plain.to_string()));
        }
    }
    Ok(None)
}

const BUILTIN_RULES: &[&str] = &[
    ":", // identity
    "l", // lowercase
    "u", // uppercase
    "c", // capitalize
    "r", // reverse
    "d", // duplicate
    "$1",
    "$2",
    "$!",
    "$1$2$3",
    "^!",
    "c$1",
    "c$!",
    "u$1",
    "l$1",
    "l$2$0$2$4",
];

fn run_rule(
    hash: &str,
    wordlist: &Path,
    rules_path: Option<&Path>,
    algo: Option<HashAlgo>,
) -> Result<()> {
    let target = normalize_hash(hash);
    let rules_buf = match rules_path {
        Some(path) => Some(read_capped_text_file(
            path,
            MAX_RULE_FILE_BYTES,
            "Rules file",
        )?),
        None => None,
    };
    let rules: Vec<&str> = match &rules_buf {
        Some(buf) => wordlist_lines(buf),
        None => BUILTIN_RULES.to_vec(),
    };
    check_rules_len(rules.len())?;
    for rule in &rules {
        check_rule_len(rule)?;
    }
    let words_buf = read_wordlist_buf(wordlist)?;
    check_wordlist_entry_lens(&words_buf)?;
    let words = wordlist_lines(&words_buf);
    let algos = match algo {
        Some(a) => vec![a],
        None => algos_for_hex_len(target.len()),
    };
    if algos.is_empty() {
        anyhow::bail!(
            "Could not auto-detect an algorithm for a {}-character hash; pass --algo explicitly",
            target.len()
        );
    }

    for a in algos {
        if let Some(found) = rule_attack(&target, a, &words, &rules) {
            println!("Found: {found}");
            return Ok(());
        }
    }
    println!("Not found");
    Ok(())
}

fn run_mask(hash: &str, mask: &str, algo: HashAlgo) -> Result<()> {
    let target = normalize_hash(hash);
    match mask_attack(&target, algo, mask)? {
        Some(found) => println!("Found: {found}"),
        None => println!("Not found"),
    }
    Ok(())
}

fn run_hybrid(
    hash: &str,
    wordlist: &Path,
    algo: Option<HashAlgo>,
    min_digits: u32,
    max_digits: u32,
    also_prefix: bool,
) -> Result<()> {
    let target = normalize_hash(hash);
    let words_buf = read_wordlist_buf(wordlist)?;
    check_wordlist_entry_lens(&words_buf)?;
    let words = wordlist_lines(&words_buf);
    let algos = match algo {
        Some(a) => vec![a],
        None => algos_for_hex_len(target.len()),
    };
    if algos.is_empty() {
        anyhow::bail!(
            "Could not auto-detect an algorithm for a {}-character hash; pass --algo explicitly",
            target.len()
        );
    }
    for a in algos {
        if let Some(found) = hybrid_attack(&target, a, &words, min_digits, max_digits, also_prefix)?
        {
            println!("Found: {found}");
            return Ok(());
        }
    }
    println!("Not found");
    Ok(())
}

fn utf8_from_bytes(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("ASCII-safe byte edits preserve UTF-8")
}

/// Apply a minimal hashcat-like rule to a word.
/// Supported: `:` identity, `l` lower, `u` upper, `c` capitalize, `t` toggle,
/// `r` reverse, `d` duplicate, `$X` append, `^X` prepend.
#[must_use]
pub fn apply_rule(word: &str, rule: &str) -> String {
    let mut out = word.to_string();
    let mut chars = rule.chars();
    while let Some(c) = chars.next() {
        match c {
            'l' => out.make_ascii_lowercase(),
            'u' => out.make_ascii_uppercase(),
            'c' => {
                let mut bytes = std::mem::take(&mut out).into_bytes();
                bytes.make_ascii_lowercase();
                if let Some(b) = bytes.first_mut() {
                    b.make_ascii_uppercase();
                }
                out = utf8_from_bytes(bytes);
            }
            't' => {
                let mut bytes = std::mem::take(&mut out).into_bytes();
                for b in &mut bytes {
                    if b.is_ascii_uppercase() {
                        b.make_ascii_lowercase();
                    } else {
                        b.make_ascii_uppercase();
                    }
                }
                out = utf8_from_bytes(bytes);
            }
            'r' => {
                if out.is_ascii() {
                    let mut bytes = std::mem::take(&mut out).into_bytes();
                    bytes.reverse();
                    out = utf8_from_bytes(bytes);
                } else {
                    out = out.chars().rev().collect();
                }
            }
            'd' => {
                let n = out.len();
                if n.saturating_mul(2) > MAX_RULE_CANDIDATE_LEN {
                    continue;
                }
                let mut bytes = std::mem::take(&mut out).into_bytes();
                bytes.extend_from_within(0..n);
                out = utf8_from_bytes(bytes);
            }
            '$' => {
                if let Some(ch) = chars.next()
                    && out.len() < MAX_RULE_CANDIDATE_LEN
                {
                    out.push(ch);
                }
            }
            '^' => {
                if let Some(ch) = chars.next()
                    && out.len() < MAX_RULE_CANDIDATE_LEN
                {
                    out.insert(0, ch);
                }
            }
            _ => {}
        }
    }
    out
}

pub fn rule_attack<W, R>(target: &str, algo: HashAlgo, words: &[W], rules: &[R]) -> Option<String>
where
    W: AsRef<str> + Sync,
    R: AsRef<str> + Sync,
{
    let target = decode_target_digest(target)?;
    words.par_iter().find_map_any(|word| {
        let word = word.as_ref();
        for rule in rules {
            let candidate = apply_rule(word, rule.as_ref());
            if digest_matches(algo, &candidate, &target) {
                return Some(candidate);
            }
        }
        None
    })
}

/// Expand a mask into character class choices per position.
/// `?l` lower, `?u` upper, `?d` digits, `?s` special, `?a` all printable ascii,
/// `?h` hex lower, `??` literal `?`, otherwise literal char.
pub fn expand_mask(mask: &str) -> Result<Vec<Vec<char>>> {
    let chars: Vec<char> = mask.chars().collect();
    let mut positions: Vec<Vec<char>> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if positions.len() >= MAX_BRUTE_LEN {
            anyhow::bail!(
                "Maximum candidate length {} exceeds the limit of {MAX_BRUTE_LEN}",
                MAX_BRUTE_LEN + 1
            );
        }
        if chars[i] == '?' {
            i += 1;
            if i >= chars.len() {
                anyhow::bail!("Mask ends with dangling '?'");
            }
            let class = match chars[i] {
                'l' => "abcdefghijklmnopqrstuvwxyz".chars().collect(),
                'u' => "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().collect(),
                'd' => "0123456789".chars().collect(),
                's' => " !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~".chars().collect(),
                'a' => (0x20u8..=0x7eu8).map(|b| b as char).collect(),
                'h' => "0123456789abcdef".chars().collect(),
                '?' => vec!['?'],
                other => anyhow::bail!("Unknown mask class '?{other}'"),
            };
            positions.push(class);
        } else {
            positions.push(vec![chars[i]]);
        }
        i += 1;
    }
    if positions.is_empty() {
        anyhow::bail!("Mask is empty");
    }
    Ok(positions)
}

pub fn mask_attack(target: &str, algo: HashAlgo, mask: &str) -> Result<Option<String>> {
    let positions = expand_mask(mask)?;
    let mut total: u128 = 1;
    for pos in &positions {
        total = total
            .checked_mul(pos.len() as u128)
            .context("Mask search space overflowed")?;
        if total > MAX_BRUTE_SPACE {
            anyhow::bail!("Mask search space exceeds the limit of {MAX_BRUTE_SPACE} candidates");
        }
    }

    // Decode after mask/space validation so invalid hex cannot swallow
    // expand_mask or overflow errors.
    let Some(target) = decode_target_digest(target) else {
        return Ok(None);
    };

    let npos = positions.len();
    // Place value of position i = product of bases to its right.
    let mut places = vec![1u128; npos];
    for i in (0..npos.saturating_sub(1)).rev() {
        places[i] = places[i + 1]
            .checked_mul(positions[i + 1].len() as u128)
            .context("Mask place-value overflowed")?;
    }

    let stack_ok = npos <= MAX_STACK_MASK && positions.iter().flatten().all(char::is_ascii);

    let found = if stack_ok {
        (0..total).into_par_iter().find_map_any(|index| {
            let mut rem = index;
            let mut buf = [0u8; MAX_STACK_MASK];
            for i in 0..npos {
                let d = (rem / places[i]) as usize;
                rem %= places[i];
                buf[i] = positions[i][d] as u8;
            }
            let word = std::str::from_utf8(&buf[..npos]).expect("ASCII mask bytes");
            if digest_matches(algo, word, &target) {
                Some(word.to_owned())
            } else {
                None
            }
        })
    } else {
        (0..total).into_par_iter().find_map_any(|index| {
            let mut rem = index;
            let mut word = String::with_capacity(npos);
            for i in 0..npos {
                let d = (rem / places[i]) as usize;
                rem %= places[i];
                word.push(positions[i][d]);
            }
            if digest_matches(algo, &word, &target) {
                Some(word)
            } else {
                None
            }
        })
    };
    Ok(found)
}

pub fn hybrid_attack<S: AsRef<str> + Sync>(
    target: &str,
    algo: HashAlgo,
    words: &[S],
    min_digits: u32,
    max_digits: u32,
    also_prefix: bool,
) -> Result<Option<String>> {
    if max_digits > 6 {
        anyhow::bail!("--max-digits must be <= 6 (got {max_digits})");
    }
    if min_digits > max_digits {
        anyhow::bail!("--min-digits must be <= --max-digits");
    }

    let mut total: u128 = 0;
    for d in min_digits..=max_digits {
        let count = 10u128.pow(d);
        let variants = if also_prefix { 2u128 } else { 1u128 };
        // include bare word once when d range covers 0
        total = total
            .checked_add(
                (words.len() as u128)
                    .checked_mul(count)
                    .and_then(|v| v.checked_mul(variants))
                    .context("Hybrid search space overflowed")?,
            )
            .context("Hybrid search space overflowed")?;
        if total > MAX_BRUTE_SPACE {
            anyhow::bail!("Hybrid search space exceeds the limit of {MAX_BRUTE_SPACE} candidates");
        }
    }

    // Decode after digit-range and space checks so invalid hex cannot hide them.
    let Some(target) = decode_target_digest(target) else {
        return Ok(None);
    };

    let found = words.par_iter().find_map_any(|word| {
        let word = word.as_ref();
        let mut buf = String::with_capacity(word.len() + max_digits as usize);
        for digits in min_digits..=max_digits {
            let max_n = 10u32.pow(digits);
            for n in 0..max_n {
                buf.clear();
                buf.push_str(word);
                append_zero_padded(&mut buf, n, digits);
                if digest_matches(algo, &buf, &target) {
                    return Some(buf);
                }
                if also_prefix && digits > 0 {
                    buf.clear();
                    append_zero_padded(&mut buf, n, digits);
                    buf.push_str(word);
                    if digest_matches(algo, &buf, &target) {
                        return Some(buf);
                    }
                }
            }
        }
        None
    });
    Ok(found)
}

/// Append `n` as a `width`-digit decimal with leading zeros (`width == 0` is a
/// no-op).
fn append_zero_padded(buf: &mut String, mut n: u32, width: u32) {
    if width == 0 {
        return;
    }
    // `hybrid_attack` rejects width > 6, so 6 bytes always suffice.
    let width = width as usize;
    let mut tmp = [b'0'; 6];
    for i in (0..width).rev() {
        tmp[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    for &b in &tmp[..width] {
        buf.push(b as char);
    }
}

#[must_use]
pub fn builtin_rules() -> Vec<&'static str> {
    BUILTIN_RULES.to_vec()
}
