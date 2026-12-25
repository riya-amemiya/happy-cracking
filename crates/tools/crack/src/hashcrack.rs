use crate::wordgen;
use hc_args::{Subcommand, ValueEnum};
use hc_digest::{Digest, LANES, Md4, Md5, Sha1, Sha256, Sha512};
use hc_encoding::hex::encode_bytes;
use hc_error::{Context, Result};
use std::io::{BufRead, Read};
use std::ops::Range;
use std::path::{Path, PathBuf};

const MAX_BRUTE_SPACE: u128 = 1_000_000_000;

pub const MAX_BRUTE_LEN: usize = 32;

pub const MAX_SALT_LEN: usize = 1024;

pub const MAX_TARGET_HASH_HEX_LEN: usize = 128;

const INDEX_CHUNK: u64 = 4096;

const WORD_CHUNK: usize = 1024;

const RULE_WORD_CHUNK: usize = 16;

const HYBRID_WORD_CHUNK: usize = 4;

pub const MAX_RULE_CANDIDATE_LEN: usize = 256;

pub const MAX_WORDLIST_BYTES: usize = 256 * 1024 * 1024;

pub const MAX_RULE_FILE_BYTES: usize = 16 * 1024 * 1024;

pub const MAX_RULES: usize = 250_000;

pub const MAX_RULE_LEN: usize = 1_024;

pub const MAX_WORD_LEN: usize = 64 * 1024;

pub fn check_rules_len(count: usize) -> Result<()> {
    if count > MAX_RULES {
        hc_error::bail!(
            "Rules file exceeds maximum of {MAX_RULES} rules to prevent Denial of Service"
        );
    }
    Ok(())
}

pub fn check_rule_len(rule: &str) -> Result<()> {
    if rule.len() > MAX_RULE_LEN {
        hc_error::bail!(
            "Rule exceeds maximum length of {MAX_RULE_LEN} bytes to prevent Denial of Service"
        );
    }
    Ok(())
}

pub fn check_word_len(word: &str) -> Result<()> {
    if word.len() > MAX_WORD_LEN {
        hc_error::bail!(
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
        hc_error::bail!("Salt exceeds maximum length of {MAX_SALT_LEN}");
    }
    Ok(())
}

fn require_target_hash_len(hash: &str) -> Result<()> {
    if hash.trim().len() > MAX_TARGET_HASH_HEX_LEN {
        hc_error::bail!("Target hash exceeds maximum length of {MAX_TARGET_HASH_HEX_LEN}");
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
        hc_error::bail!(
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
    D::digest(input)
}

fn md4_digest(input: &[u8]) -> [u8; 16] {
    Md4::digest(input)
}

fn ntlm_digest(input: &str) -> [u8; 16] {
    let mut hasher = Md4::new();
    for unit in input.encode_utf16() {
        hasher.update(&unit.to_le_bytes());
    }
    hasher.finalize()
}

fn decode_target_digest(target: &str) -> Option<Vec<u8>> {
    let target = target.trim();
    if target.len() > MAX_TARGET_HASH_HEX_LEN {
        return None;
    }
    hc_encoding::hex::decode_hex(&normalize_hash(target)).ok()
}

struct Batch<'a> {
    algo: HashAlgo,
    target: &'a [u8],
    salt: Option<&'a str>,
    pos: SaltPosition,
    inputs: [Vec<u8>; LANES],
    words: [Range<usize>; LANES],
    wide: [Vec<u8>; LANES],
    filled: usize,
    batched: bool,
}

impl<'a> Batch<'a> {
    fn new(algo: HashAlgo, target: &'a [u8], salt: Option<&'a str>, pos: SaltPosition) -> Self {
        Self {
            algo,
            target,
            salt,
            pos,
            inputs: std::array::from_fn(|_| Vec::new()),
            words: std::array::from_fn(|_| 0..0),
            wide: std::array::from_fn(|_| Vec::new()),
            filled: 0,
            batched: match algo {
                HashAlgo::Sha1 => Sha1::batched(),
                HashAlgo::Sha256 => Sha256::batched(),
                HashAlgo::Sha512 => Sha512::batched(),
                HashAlgo::Md5 | HashAlgo::Md4 | HashAlgo::Ntlm => true,
            },
        }
    }

    fn check(&mut self, word: &[u8]) -> Option<String> {
        let hit = match (self.algo, self.salt) {
            (HashAlgo::Sha1, None) if !self.batched => Sha1::digest(word).as_ref() == self.target,
            (HashAlgo::Sha256, None) if !self.batched => {
                Sha256::digest(word).as_ref() == self.target
            }
            (HashAlgo::Sha512, None) if !self.batched => {
                Sha512::digest(word).as_ref() == self.target
            }
            _ => return self.push(|input| input.extend_from_slice(word)),
        };
        hit.then(|| candidate(word))
    }

    fn push(&mut self, write: impl FnOnce(&mut Vec<u8>)) -> Option<String> {
        let lane = self.filled;
        let input = &mut self.inputs[lane];
        input.clear();
        if let (Some(salt), SaltPosition::Prefix) = (self.salt, self.pos) {
            input.extend_from_slice(salt.as_bytes());
        }
        let start = input.len();
        write(input);
        let word = start..input.len();
        if let (Some(salt), SaltPosition::Suffix) = (self.salt, self.pos) {
            input.extend_from_slice(salt.as_bytes());
        }
        let hit = match self.algo {
            HashAlgo::Sha1 if !self.batched => Sha1::digest(input).as_ref() == self.target,
            HashAlgo::Sha256 if !self.batched => Sha256::digest(input).as_ref() == self.target,
            HashAlgo::Sha512 if !self.batched => Sha512::digest(input).as_ref() == self.target,
            _ => {
                self.words[lane] = word;
                self.filled += 1;
                return if self.filled == LANES {
                    self.flush()
                } else {
                    None
                };
            }
        };
        hit.then(|| candidate(&input[word]))
    }

    fn flush(&mut self) -> Option<String> {
        let filled = std::mem::take(&mut self.filled);
        if filled == 0 {
            return None;
        }
        let inputs: [&[u8]; LANES] = std::array::from_fn(|lane| {
            self.inputs[if lane < filled { lane } else { 0 }].as_slice()
        });
        let lane = match self.algo {
            HashAlgo::Md5 => matching(&Md5::digest_lanes(inputs), self.target),
            HashAlgo::Md4 => matching(&Md4::digest_lanes(inputs), self.target),
            HashAlgo::Sha1 => matching(&Sha1::digest_lanes(inputs), self.target),
            HashAlgo::Sha256 => matching(&Sha256::digest_lanes(inputs), self.target),
            HashAlgo::Sha512 => matching(&Sha512::digest_lanes(inputs), self.target),
            HashAlgo::Ntlm => {
                for (wide, input) in self.wide.iter_mut().zip(inputs) {
                    wide.clear();
                    let text = std::str::from_utf8(input).expect("candidates are UTF-8 text");
                    for unit in text.encode_utf16() {
                        wide.extend_from_slice(&unit.to_le_bytes());
                    }
                }
                let wide = std::array::from_fn(|lane| self.wide[lane].as_slice());
                matching(&Md4::digest_lanes(wide), self.target)
            }
        }?;
        Some(candidate(&self.inputs[lane][self.words[lane].clone()]))
    }
}

fn matching<O: AsRef<[u8]>>(digests: &[O; LANES], target: &[u8]) -> Option<usize> {
    digests.iter().position(|digest| digest.as_ref() == target)
}

fn candidate(word: &[u8]) -> String {
    String::from_utf8(word.to_vec()).expect("candidates are UTF-8 text")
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
        hc_error::bail!(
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
    hc_par::find_map_chunks(candidates, WORD_CHUNK, |chunk| {
        let mut batch = Batch::new(algo, &target, salt, pos);
        chunk
            .iter()
            .find_map(|word| batch.check(word.as_ref().as_bytes()))
            .or_else(|| batch.flush())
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
        hc_error::bail!("--min-len must be at least 1");
    }
    if max_len < min_len {
        hc_error::bail!("--max-len ({max_len}) must be >= --min-len ({min_len})");
    }
    if max_len > MAX_BRUTE_LEN {
        hc_error::bail!("Maximum candidate length {max_len} exceeds the limit of {MAX_BRUTE_LEN}");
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
            hc_error::bail!(
                "Search space exceeds the limit of {MAX_BRUTE_SPACE} candidates; narrow the charset or length range"
            );
        }
    }

    // Decode after parameter validation so a malformed target cannot hide
    // charset/length/search-space errors behind Ok(None).
    let Some(target) = decode_target_digest(target) else {
        return Ok(None);
    };

    let symbols = Symbols::new(&chars);
    for len in min_len..=max_len {
        let positions = vec![&symbols; len];
        let batch = || Batch::new(algo, &target, salt, pos);
        if let Some(found) = search_positions(&positions, batch) {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

struct Symbols {
    bytes: Vec<u8>,
    ends: Vec<usize>,
}

impl Symbols {
    fn new(chars: &[char]) -> Self {
        let mut bytes = Vec::new();
        let mut ends = Vec::with_capacity(chars.len());
        for c in chars {
            bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            ends.push(bytes.len());
        }
        Self { bytes, ends }
    }

    fn len(&self) -> usize {
        self.ends.len()
    }

    fn get(&self, index: usize) -> &[u8] {
        let start = index.checked_sub(1).map_or(0, |prev| self.ends[prev]);
        &self.bytes[start..self.ends[index]]
    }
}

fn search_positions<'a>(
    positions: &[&Symbols],
    batch: impl Fn() -> Batch<'a> + Sync,
) -> Option<String> {
    let total = positions.iter().try_fold(1u64, |total, symbols| {
        total.checked_mul(symbols.len() as u64)
    })?;
    hc_par::find_map_any(total.div_ceil(INDEX_CHUNK), |chunk| {
        let start = chunk * INDEX_CHUNK;
        let end = total.min(start + INDEX_CHUNK);
        search_range(positions, start, end, batch())
    })
}

fn search_range(
    positions: &[&Symbols],
    start: u64,
    end: u64,
    mut batch: Batch<'_>,
) -> Option<String> {
    let mut digits = [0usize; MAX_BRUTE_LEN];
    let mut rest = start;
    for (digit, symbols) in digits.iter_mut().zip(positions).rev() {
        let base = symbols.len() as u64;
        *digit = (rest % base) as usize;
        rest /= base;
    }
    let digits = &mut digits[..positions.len()];
    let mut word = Vec::new();
    let mut ends = [0usize; MAX_BRUTE_LEN];
    let mut changed = 0usize;
    for _ in start..end {
        word.truncate(changed.checked_sub(1).map_or(0, |prev| ends[prev]));
        for ((&digit, symbols), end) in digits[changed..]
            .iter()
            .zip(&positions[changed..])
            .zip(&mut ends[changed..])
        {
            match symbols.get(digit) {
                &[byte] => word.push(byte),
                symbol => word.extend_from_slice(symbol),
            }
            *end = word.len();
        }
        let found = batch.check(&word);
        if found.is_some() {
            return found;
        }
        changed = digits.len();
        for (digit, symbols) in digits.iter_mut().zip(positions).rev() {
            changed -= 1;
            *digit += 1;
            if *digit < symbols.len() {
                break;
            }
            *digit = 0;
        }
    }
    batch.flush()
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
            hc_error::bail!(
                "Table entry exceeds maximum length of {MAX_WORD_LEN} bytes to prevent Denial of Service"
            );
        }
        consumed = consumed.saturating_add(line.len());
        if consumed > max_bytes {
            hc_error::bail!(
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
        hc_error::bail!(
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
        hc_error::bail!(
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
    let mut out = String::new();
    apply_rule_into(word, rule, &mut out);
    out
}

fn apply_rule_into(word: &str, rule: &str, out: &mut String) {
    out.clear();
    out.push_str(word);
    let mut chars = rule.chars();
    while let Some(c) = chars.next() {
        match c {
            'l' => out.make_ascii_lowercase(),
            'u' => out.make_ascii_uppercase(),
            'c' => {
                let mut bytes = std::mem::take(out).into_bytes();
                bytes.make_ascii_lowercase();
                if let Some(b) = bytes.first_mut() {
                    b.make_ascii_uppercase();
                }
                *out = utf8_from_bytes(bytes);
            }
            't' => {
                let mut bytes = std::mem::take(out).into_bytes();
                for b in &mut bytes {
                    if b.is_ascii_uppercase() {
                        b.make_ascii_lowercase();
                    } else {
                        b.make_ascii_uppercase();
                    }
                }
                *out = utf8_from_bytes(bytes);
            }
            'r' => {
                if out.is_ascii() {
                    let mut bytes = std::mem::take(out).into_bytes();
                    bytes.reverse();
                    *out = utf8_from_bytes(bytes);
                } else {
                    *out = out.chars().rev().collect();
                }
            }
            'd' => {
                let n = out.len();
                if n.saturating_mul(2) > MAX_RULE_CANDIDATE_LEN {
                    continue;
                }
                let mut bytes = std::mem::take(out).into_bytes();
                bytes.extend_from_within(0..n);
                *out = utf8_from_bytes(bytes);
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
}

pub fn rule_attack<W, R>(target: &str, algo: HashAlgo, words: &[W], rules: &[R]) -> Option<String>
where
    W: AsRef<str> + Sync,
    R: AsRef<str> + Sync,
{
    let target = decode_target_digest(target)?;
    hc_par::find_map_chunks(words, RULE_WORD_CHUNK, |chunk| {
        let mut batch = Batch::new(algo, &target, None, SaltPosition::Suffix);
        let mut candidate = String::new();
        chunk
            .iter()
            .find_map(|word| {
                rules.iter().find_map(|rule| {
                    apply_rule_into(word.as_ref(), rule.as_ref(), &mut candidate);
                    batch.check(candidate.as_bytes())
                })
            })
            .or_else(|| batch.flush())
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
            hc_error::bail!(
                "Maximum candidate length {} exceeds the limit of {MAX_BRUTE_LEN}",
                MAX_BRUTE_LEN + 1
            );
        }
        if chars[i] == '?' {
            i += 1;
            if i >= chars.len() {
                hc_error::bail!("Mask ends with dangling '?'");
            }
            let class = match chars[i] {
                'l' => "abcdefghijklmnopqrstuvwxyz".chars().collect(),
                'u' => "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().collect(),
                'd' => "0123456789".chars().collect(),
                's' => " !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~".chars().collect(),
                'a' => (0x20u8..=0x7eu8).map(|b| b as char).collect(),
                'h' => "0123456789abcdef".chars().collect(),
                '?' => vec!['?'],
                other => hc_error::bail!("Unknown mask class '?{other}'"),
            };
            positions.push(class);
        } else {
            positions.push(vec![chars[i]]);
        }
        i += 1;
    }
    if positions.is_empty() {
        hc_error::bail!("Mask is empty");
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
            hc_error::bail!("Mask search space exceeds the limit of {MAX_BRUTE_SPACE} candidates");
        }
    }

    // Decode after mask/space validation so invalid hex cannot swallow
    // expand_mask or overflow errors.
    let Some(target) = decode_target_digest(target) else {
        return Ok(None);
    };

    let symbols: Vec<Symbols> = positions.iter().map(|chars| Symbols::new(chars)).collect();
    let symbols: Vec<&Symbols> = symbols.iter().collect();
    let batch = || Batch::new(algo, &target, None, SaltPosition::Suffix);
    Ok(search_positions(&symbols, batch))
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
        hc_error::bail!("--max-digits must be <= 6 (got {max_digits})");
    }
    if min_digits > max_digits {
        hc_error::bail!("--min-digits must be <= --max-digits");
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
            hc_error::bail!(
                "Hybrid search space exceeds the limit of {MAX_BRUTE_SPACE} candidates"
            );
        }
    }

    // Decode after digit-range and space checks so invalid hex cannot hide them.
    let Some(target) = decode_target_digest(target) else {
        return Ok(None);
    };

    let found = hc_par::find_map_chunks(words, HYBRID_WORD_CHUNK, |chunk| {
        let mut batch = Batch::new(algo, &target, None, SaltPosition::Suffix);
        chunk
            .iter()
            .find_map(|word| {
                let word = word.as_ref().as_bytes();
                (min_digits..=max_digits).find_map(|digits| {
                    (0..10u32.pow(digits)).find_map(|n| {
                        batch
                            .push(|input| {
                                input.extend_from_slice(word);
                                append_zero_padded(input, n, digits);
                            })
                            .or_else(|| {
                                (also_prefix && digits > 0)
                                    .then(|| {
                                        batch.push(|input| {
                                            append_zero_padded(input, n, digits);
                                            input.extend_from_slice(word);
                                        })
                                    })
                                    .flatten()
                            })
                    })
                })
            })
            .or_else(|| batch.flush())
    });
    Ok(found)
}

/// Append `n` as a `width`-digit decimal with leading zeros (`width == 0` is a
/// no-op).
fn append_zero_padded(buf: &mut Vec<u8>, mut n: u32, width: u32) {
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
    buf.extend_from_slice(&tmp[..width]);
}

#[must_use]
pub fn builtin_rules() -> Vec<&'static str> {
    BUILTIN_RULES.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(
        algo: HashAlgo,
        target: &[u8],
        salt: Option<&str>,
        pos: SaltPosition,
        count: usize,
    ) -> Option<String> {
        let mut batch = Batch {
            batched: true,
            ..Batch::new(algo, target, salt, pos)
        };
        (0..count)
            .find_map(|index| batch.check(format!("flag{{w{index}}}").as_bytes()))
            .or_else(|| batch.flush())
    }

    #[test]
    fn batched_sha_finds_a_word_in_a_full_group() {
        let word = "flag{w13}";
        let found = Some(word.to_string());
        let (sha1, sha256, sha512) = (
            Sha1::digest(word.as_bytes()),
            Sha256::digest(word.as_bytes()),
            Sha512::digest(word.as_bytes()),
        );
        let pos = SaltPosition::Suffix;
        assert_eq!(search(HashAlgo::Sha1, &sha1, None, pos, 16), found);
        assert_eq!(search(HashAlgo::Sha256, &sha256, None, pos, 16), found);
        assert_eq!(search(HashAlgo::Sha512, &sha512, None, pos, 16), found);
    }

    #[test]
    fn batched_sha_finds_a_word_in_the_group_that_flush_ends() {
        let digest = Sha256::digest(b"flag{w17}");
        assert_eq!(
            search(HashAlgo::Sha256, &digest, None, SaltPosition::Suffix, 19),
            Some("flag{w17}".to_string())
        );
    }

    #[test]
    fn batched_sha_finds_nothing_for_another_digest() {
        let digest = Sha256::digest(b"flag{w40}");
        assert_eq!(
            search(HashAlgo::Sha256, &digest, None, SaltPosition::Suffix, 19),
            None
        );
    }

    #[test]
    fn batched_sha_hashes_the_salt_on_its_side() {
        let found = Some("flag{w5}".to_string());
        let before = Sha1::digest(b"NaClflag{w5}");
        let after = Sha512::digest(b"flag{w5}NaCl");
        assert_eq!(
            search(
                HashAlgo::Sha1,
                &before,
                Some("NaCl"),
                SaltPosition::Prefix,
                9
            ),
            found
        );
        assert_eq!(
            search(
                HashAlgo::Sha512,
                &after,
                Some("NaCl"),
                SaltPosition::Suffix,
                9
            ),
            found
        );
    }
}
