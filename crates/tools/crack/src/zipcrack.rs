use crate::wordgen;
use hc_args::Subcommand;
use hc_error::{Context, Result};
use hc_noise::random::{Below, Rng};
use hc_zip::{Archive, LANES};
use std::fmt::Write as _;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

const MAX_BRUTE_SPACE: u128 = 1_000_000_000;

pub const MAX_BRUTE_LEN: usize = 32;

pub const MAX_ZIP_BYTES: usize = 64 * 1024 * 1024;

pub const MAX_WORDLIST_BYTES: usize = 256 * 1024 * 1024;

const MAX_VERIFY_UNCOMPRESSED: u64 = 16 * 1024 * 1024;

pub const MAX_ZIP_ENTRIES: usize = 10_000;

pub const MAX_WORD_LEN: usize = 64 * 1024;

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

#[derive(Subcommand)]
pub enum ZipcrackAction {
    #[command(about = "Dictionary attack against a password-protected zip")]
    Dict {
        #[arg(short, long, help = "Path to the encrypted zip file")]
        file: PathBuf,
        #[arg(short, long, help = "Path to the wordlist (one password per line)")]
        wordlist: PathBuf,
    },
    #[command(about = "Brute-force attack using wordgen charset enumeration")]
    Brute {
        #[arg(short, long, help = "Path to the encrypted zip file")]
        file: PathBuf,
        #[arg(
            short,
            long,
            help = "Characters to try in each position",
            default_value = "abcdefghijklmnopqrstuvwxyz0123456789"
        )]
        charset: String,
        #[arg(long, help = "Minimum password length", default_value = "1")]
        min_len: usize,
        #[arg(long, help = "Maximum password length", default_value = "4")]
        max_len: usize,
        #[arg(long, help = "Run even if the keyspace exceeds 1,000,000,000")]
        force: bool,
    },
    #[command(about = "Mask attack with ?d/?l/?u/?w/?a classes and ?c positions")]
    Mask {
        #[arg(short, long, help = "Path to the encrypted zip file")]
        file: PathBuf,
        #[arg(
            long,
            help = "Mask with literals, ?d/?l/?u/?w/?a classes, ?c custom positions, and ?? or \\? for a literal ?"
        )]
        mask: String,
        #[arg(
            short,
            long,
            default_value = "",
            help = "Characters for ?c positions (required only when the mask uses ?c)"
        )]
        charset: String,
    },
    #[command(about = "Random attack sampling wordgen candidates")]
    Random {
        #[arg(short, long, help = "Path to the encrypted zip file")]
        file: PathBuf,
        #[arg(long, help = "Length of each sampled password")]
        length: usize,
        #[arg(
            short = 'n',
            long,
            default_value_t = 1,
            help = "Number of passwords to try"
        )]
        count: u64,
        #[arg(
            short,
            long,
            default_value = wordgen::DEFAULT_CHARSET,
            help = "Characters to sample"
        )]
        charset: String,
    },
    #[command(about = "List entries in a zip (name, size, encryption)")]
    Info {
        #[arg(short, long, help = "Path to the zip file")]
        file: PathBuf,
    },
}

pub fn run(action: ZipcrackAction) -> Result<()> {
    match action {
        ZipcrackAction::Dict { file, wordlist } => {
            let bytes = read_zipcrack_bytes_with_limit(&file, MAX_ZIP_BYTES)?;
            let list_bytes = read_zipcrack_bytes_with_limit(&wordlist, MAX_WORDLIST_BYTES)?;
            let list = match String::from_utf8(list_bytes) {
                Ok(s) => s,
                Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
            };
            check_wordlist_entry_lens(&list)?;
            let words: Vec<&str> = list
                .lines()
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .collect();

            match dict_attack(&bytes, &words) {
                Some(found) => println!("Found password: {found}"),
                None => println!("Not found"),
            }
        }
        ZipcrackAction::Brute {
            file,
            charset,
            min_len,
            max_len,
            force,
        } => {
            let bytes = read_zipcrack_bytes_with_limit(&file, MAX_ZIP_BYTES)?;

            match brute_attack(&bytes, &charset, min_len, max_len, force)? {
                Some(found) => println!("Found password: {found}"),
                None => println!("Not found"),
            }
        }
        ZipcrackAction::Mask {
            file,
            mask,
            charset,
        } => {
            let bytes = read_zipcrack_bytes_with_limit(&file, MAX_ZIP_BYTES)?;
            match mask_attack(&bytes, &mask, &charset)? {
                Some(found) => println!("Found password: {found}"),
                None => println!("Not found"),
            }
        }
        ZipcrackAction::Random {
            file,
            length,
            count,
            charset,
        } => {
            let bytes = read_zipcrack_bytes_with_limit(&file, MAX_ZIP_BYTES)?;
            match random_attack(&bytes, &charset, length, count)? {
                Some(found) => println!("Found password: {found}"),
                None => println!("Not found"),
            }
        }
        ZipcrackAction::Info { file } => {
            let bytes = read_zipcrack_bytes_with_limit(&file, MAX_ZIP_BYTES)?;

            for entry in list_entries(&bytes)? {
                println!(
                    "{}  size={}  encrypted={}  method={}",
                    display_entry_name(&entry.name),
                    entry.size,
                    entry.encrypted,
                    entry.method
                );
            }
        }
    }
    Ok(())
}

pub struct EntryInfo {
    pub name: String,
    pub size: u64,
    pub encrypted: bool,
    pub method: String,
}

#[must_use]
pub fn display_entry_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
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

#[must_use]
pub fn verify_password(zip_bytes: &[u8], password: &str) -> bool {
    verify_password_with_limit(
        zip_bytes,
        password,
        MAX_VERIFY_UNCOMPRESSED,
        MAX_ZIP_ENTRIES,
    )
}

fn verify_password_with_limit(
    zip_bytes: &[u8],
    password: &str,
    max_uncompressed: u64,
    max_entries: usize,
) -> bool {
    open(zip_bytes, max_entries).is_some_and(|archive| verify(&archive, password, max_uncompressed))
}

fn open(zip_bytes: &[u8], max_entries: usize) -> Option<Archive<'_>> {
    Archive::parse(zip_bytes, max_entries)
        .ok()
        .filter(|archive| archive.entries().iter().all(|entry| entry.data().is_ok()))
}

fn verify(archive: &Archive<'_>, password: &str, max_uncompressed: u64) -> bool {
    let password = password.as_bytes();
    let encrypted = || archive.entries().iter().filter(|entry| entry.encrypted());
    if encrypted().next().is_none() || !encrypted().all(|entry| entry.check(password)) {
        return false;
    }
    let mut left = usize::try_from(max_uncompressed).unwrap_or(usize::MAX);
    for entry in encrypted() {
        let Some(out) = entry.decrypt(password, left) else {
            return false;
        };
        left -= out.len();
    }
    true
}

fn verify_group<S: AsRef<str>>(archive: &Archive<'_>, candidates: &[S]) -> Option<usize> {
    let first = candidates.first()?.as_ref().as_bytes();
    let screen = archive
        .entries()
        .iter()
        .find(|entry| entry.encrypted())?
        .check_lanes(std::array::from_fn(|lane| {
            candidates
                .get(lane)
                .map_or(first, |candidate| candidate.as_ref().as_bytes())
        }));
    candidates
        .iter()
        .zip(screen)
        .position(|(candidate, passed)| {
            passed && verify(archive, candidate.as_ref(), MAX_VERIFY_UNCOMPRESSED)
        })
}

#[must_use]
pub fn dict_attack(zip_bytes: &[u8], words: &[&str]) -> Option<String> {
    let archive = open(zip_bytes, MAX_ZIP_ENTRIES)?;
    hc_par::find_map_chunks(words, LANES, |group| {
        verify_group(&archive, group).map(|lane| group[lane].to_string())
    })
}

pub fn brute_attack(
    zip_bytes: &[u8],
    charset: &str,
    min_len: usize,
    max_len: usize,
    force: bool,
) -> Result<Option<String>> {
    let chars = wordgen::normalize_charset(charset)?;
    if min_len == 0 {
        hc_error::bail!("min-len must be at least 1");
    }
    if max_len < min_len {
        hc_error::bail!("max-len ({max_len}) must be >= min-len ({min_len})");
    }
    if max_len > MAX_BRUTE_LEN {
        hc_error::bail!("Maximum password length {max_len} exceeds the limit of {MAX_BRUTE_LEN}");
    }

    let total = wordgen::enumerated_total(&chars, min_len, max_len)?;
    if !force && total > MAX_BRUTE_SPACE {
        hc_error::bail!(
            "Brute-force keyspace ({total}) exceeds the limit of {MAX_BRUTE_SPACE}; pass --force to run anyway"
        );
    }

    let Some(archive) = open(zip_bytes, MAX_ZIP_ENTRIES) else {
        return Ok(None);
    };
    for len in min_len..=max_len {
        let count = wordgen::combination_count(chars.len(), len)?;
        let found = search_indexed(&archive, count, |index| {
            wordgen::candidate_from_index(&chars, len, index)
        });
        if found.is_some() {
            return Ok(found);
        }
    }

    Ok(None)
}

pub fn mask_attack(zip_bytes: &[u8], mask: &str, charset: &str) -> Result<Option<String>> {
    let plan = wordgen::mask_plan(mask, charset)?;
    if plan.output_len() > MAX_BRUTE_LEN {
        hc_error::bail!(
            "Maximum password length {} exceeds the limit of {MAX_BRUTE_LEN}",
            plan.output_len()
        );
    }
    let total = plan.total()?;
    if total > MAX_BRUTE_SPACE {
        hc_error::bail!("Mask keyspace ({total}) exceeds the limit of {MAX_BRUTE_SPACE}");
    }
    Ok(open(zip_bytes, MAX_ZIP_ENTRIES)
        .and_then(|archive| search_indexed(&archive, total, |index| plan.candidate(index))))
}

pub fn random_attack(
    zip_bytes: &[u8],
    charset: &str,
    length: usize,
    count: u64,
) -> Result<Option<String>> {
    let chars = wordgen::normalize_charset(charset)?;
    if length == 0 {
        hc_error::bail!("length must be at least 1");
    }
    if length > MAX_BRUTE_LEN {
        hc_error::bail!("Maximum password length {length} exceeds the limit of {MAX_BRUTE_LEN}");
    }
    if count == 0 {
        hc_error::bail!("count must be at least 1");
    }
    if u128::from(count) > MAX_BRUTE_SPACE {
        hc_error::bail!("Random attempt count ({count}) exceeds the limit of {MAX_BRUTE_SPACE}");
    }

    let pick = Below::new(chars.len());
    let source = Mutex::new(Rng::new().context("Failed to read random bytes")?);
    let Some(archive) = open(zip_bytes, MAX_ZIP_ENTRIES) else {
        return Ok(None);
    };
    let width = LANES as u64;
    let found = hc_par::find_map_any_init(
        count.div_ceil(width),
        || {
            (
                source.lock().unwrap_or_else(PoisonError::into_inner).fork(),
                std::array::from_fn::<_, LANES, _>(|_| String::with_capacity(length)),
                vec![0; length],
            )
        },
        |(rng, candidates, indices), group| {
            let filled = usize::try_from((count - group * width).min(width)).unwrap_or(LANES);
            for candidate in &mut candidates[..filled] {
                wordgen::append_random(candidate, &chars, indices, &pick, rng);
            }
            verify_group(&archive, &candidates[..filled]).map(|lane| candidates[lane].clone())
        },
    );
    Ok(found)
}

fn search_indexed(
    archive: &Archive<'_>,
    total: u128,
    candidate_at: impl Fn(u128) -> String + Sync,
) -> Option<String> {
    let width = LANES as u128;
    hc_par::find_map_any(total.div_ceil(width), |group| {
        let start = group * width;
        let mut candidates: Vec<String> = (start..(start + width).min(total))
            .map(&candidate_at)
            .collect();
        verify_group(archive, &candidates).map(|lane| candidates.swap_remove(lane))
    })
}

pub fn list_entries(zip_bytes: &[u8]) -> Result<Vec<EntryInfo>> {
    list_entries_with_limit(zip_bytes, MAX_ZIP_ENTRIES)
}

pub fn list_entries_with_limit(zip_bytes: &[u8], max_entries: usize) -> Result<Vec<EntryInfo>> {
    let archive = match Archive::parse(zip_bytes, max_entries) {
        Err(hc_zip::Error::TooManyEntries { .. }) => hc_error::bail!(
            "Zip exceeds maximum of {max_entries} entries to prevent Denial of Service"
        ),
        parsed => parsed.context("Failed to open zip archive")?,
    };
    archive
        .entries()
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            entry
                .data()
                .with_context(|| format!("Failed to read entry at index {i}"))?;
            Ok(EntryInfo {
                name: entry.name().into_owned(),
                size: entry.size(),
                encrypted: entry.encrypted(),
                method: format!("{:?}", entry.method()),
            })
        })
        .collect()
}

pub fn read_zipcrack_bytes_with_limit(path: &Path, max_bytes: usize) -> Result<Vec<u8>> {
    let max_bytes = max_bytes.min(MAX_WORDLIST_BYTES);
    let file = std::fs::File::open(path)
        .with_context(|| format!("Failed to open file: {}", path.display()))?;
    let mut buf = Vec::new();
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .with_context(|| format!("Failed to read file: {}", path.display()))?;
    if buf.len() > max_bytes {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use zip::AesMode;
    use zip::write::{FileOptions, ZipWriter};

    fn random_password() -> String {
        let charset: Vec<char> = ('a'..='z').chain('0'..='9').collect();
        let mut password = String::with_capacity(12);
        wordgen::append_random(
            &mut password,
            &charset,
            &mut [0; 12],
            &Below::new(charset.len()),
            &mut Rng::new().unwrap(),
        );
        password
    }

    fn make_encrypted_zip(password: &str, content: &[u8]) -> Vec<u8> {
        make_encrypted_zip_files(password, &[("flag.txt", content)])
    }

    fn make_encrypted_zip_files(password: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut writer = ZipWriter::new(&mut buf);
            for (name, content) in files {
                let options: FileOptions<'_, '_, ()> = FileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .with_aes_encryption(AesMode::Aes256, password);
                writer.start_file(*name, options).unwrap();
                writer.write_all(content).unwrap();
            }
            writer.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn verify_accepts_correct_password_via_streaming_sink() {
        let password = random_password();
        let bytes = make_encrypted_zip(&password, b"flag{zip_cracked}");
        assert!(verify_password(&bytes, &password));
        assert!(!verify_password(&bytes, &format!("{password}x")));
    }

    #[test]
    fn verify_rejects_when_decompressed_member_exceeds_byte_cap() {
        let password = random_password();
        let content = b"flag{zip_cracked}";
        let bytes = make_encrypted_zip(&password, content);
        assert!(
            verify_password_with_limit(&bytes, &password, content.len() as u64, MAX_ZIP_ENTRIES),
            "cap equal to uncompressed size must still accept"
        );
        assert!(
            !verify_password_with_limit(&bytes, &password, 4, MAX_ZIP_ENTRIES),
            "cap below uncompressed size must reject to bound zip-bomb expansion"
        );
    }

    #[test]
    fn verify_rejects_when_entry_count_exceeds_cap() {
        let password = random_password();
        let bytes = make_encrypted_zip_files(
            &password,
            &[("a.txt", b"aa"), ("b.txt", b"bb"), ("c.txt", b"cc")],
        );
        assert!(verify_password_with_limit(&bytes, &password, 16, 3));
        assert!(!verify_password_with_limit(&bytes, &password, 16, 2));
    }

    #[test]
    fn verify_rejects_when_total_uncompressed_exceeds_cap() {
        let password = random_password();
        let bytes = make_encrypted_zip_files(&password, &[("a.txt", b"aaaa"), ("b.txt", b"bbbb")]);
        assert!(verify_password_with_limit(&bytes, &password, 8, 8));
        assert!(!verify_password_with_limit(&bytes, &password, 4, 8));
    }

    #[test]
    fn list_entries_rejects_when_entry_count_exceeds_cap() {
        let password = random_password();
        let bytes = make_encrypted_zip_files(&password, &[("a.txt", b"aa"), ("b.txt", b"bb")]);
        assert_eq!(list_entries_with_limit(&bytes, 2).unwrap().len(), 2);
        let err = list_entries_with_limit(&bytes, 1).err().unwrap();
        assert!(err.to_string().contains("entries"));
    }
}
