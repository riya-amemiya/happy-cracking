use hc_args::Subcommand;
use hc_error::Result;
use std::collections::HashSet;
use std::fmt::Write as _;

use crate::autodecode;
use hc_analysis::{cipherid, frequency};
use hc_cipher::{affine, atbash, railfence, rot, substitution, vigenere};

const COMMON_WORDS: &[&str] = &[
    "the", "be", "to", "of", "and", "a", "in", "that", "have", "it", "for", "not", "on", "with",
    "he", "as", "you", "do", "at", "this", "but", "his", "by", "from", "they", "we", "flag", "is",
    "are", "was", "were", "hello", "world", "secret", "password", "key", "crypto",
];

const WORDS_BY_FIRST: [&[&str]; 26] = [
    &["and", "a", "as", "at", "are"],
    &["be", "but", "by"],
    &["crypto"],
    &["do"],
    &[],
    &["for", "from", "flag"],
    &[],
    &["have", "he", "his", "hello"],
    &["in", "it", "is"],
    &[],
    &["key"],
    &[],
    &[],
    &["not"],
    &["of", "on"],
    &["password"],
    &[],
    &[],
    &["secret"],
    &["the", "to", "that", "this", "they"],
    &[],
    &[],
    &["with", "we", "was", "were", "world"],
    &[],
    &["you"],
    &[],
];

#[derive(Subcommand)]
pub enum SolveAction {
    #[command(about = "Aggressively try encodings and classic ciphers against input")]
    Run {
        #[arg(help = "Ciphertext or encoded text")]
        input: String,
        #[arg(
            short,
            long,
            default_value_t = 15,
            help = "Maximum candidates to print"
        )]
        top: usize,
        #[arg(long, default_value_t = 8, help = "Max rail-fence rails to try")]
        max_rails: usize,
        #[arg(
            long,
            default_value_t = 800,
            help = "Hill-climbing iterations for substitution solve"
        )]
        substitution_iters: usize,
        #[arg(long, help = "Also run deep recursive decoding")]
        aggressive: bool,
        #[arg(
            long,
            default_value_t = 6,
            help = "Max recursive decode depth when --aggressive"
        )]
        max_depth: usize,
    },
}

#[derive(Debug, Clone)]
pub struct SolveCandidate {
    pub method: String,
    pub plaintext: String,
    pub score: f64,
    pub is_flag: bool,
}

pub const MAX_SOLVE_BYTES: usize = 64 * 1024;
pub const MAX_SOLVE_TOP: usize = 32;

pub fn check_solve_input_len(input: &str, max_bytes: usize) -> Result<()> {
    let max_bytes = max_bytes.min(MAX_SOLVE_BYTES);
    if input.len() > max_bytes {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    Ok(())
}

pub fn check_solve_top(top: usize) -> Result<()> {
    if top > MAX_SOLVE_TOP {
        hc_error::bail!(
            "Solve candidate limit {top} exceeds the maximum allowed of {MAX_SOLVE_TOP} to prevent Denial of Service"
        );
    }
    Ok(())
}

#[must_use]
pub fn display_solve_text(text: &str) -> String {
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

pub fn run(action: SolveAction) -> Result<()> {
    match action {
        SolveAction::Run {
            input,
            top,
            max_rails,
            substitution_iters,
            aggressive,
            max_depth,
        } => {
            check_solve_input_len(&input, MAX_SOLVE_BYTES)?;
            check_solve_top(top)?;
            substitution::check_solve_iterations(substitution_iters)?;
            let results = solve(
                &input,
                &SolveOptions {
                    max_rails,
                    substitution_iters,
                    aggressive,
                    max_depth,
                },
            );
            print_results(&results, top);
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SolveOptions {
    pub max_rails: usize,
    pub substitution_iters: usize,
    pub aggressive: bool,
    pub max_depth: usize,
}

impl Default for SolveOptions {
    fn default() -> Self {
        Self {
            max_rails: 8,
            substitution_iters: 800,
            aggressive: false,
            max_depth: 6,
        }
    }
}

#[must_use]
pub fn solve(input: &str, options: &SolveOptions) -> Vec<SolveCandidate> {
    let mut out: Vec<SolveCandidate> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let trimmed = input.trim();
    if trimmed.is_empty() {
        return out;
    }

    push_candidate(
        &mut out,
        &mut seen,
        "identity".to_string(),
        trimmed.to_string(),
    );

    for c in cipherid::analyze(trimmed) {
        if c.confidence >= 0.3 {
            push_candidate(
                &mut out,
                &mut seen,
                format!("cipherid:{}", c.name),
                format!("{} ({})", c.reason, c.confidence),
            );
        }
    }

    for (enc, decoded) in autodecode::detect_and_decode(trimmed) {
        push_candidate(&mut out, &mut seen, format!("decode:{enc}"), decoded);
    }

    if options.aggressive {
        for (path, decoded) in autodecode::decode_tree(trimmed, options.max_depth, 64) {
            push_candidate(&mut out, &mut seen, format!("aggressive:{path}"), decoded);
        }
    }

    try_classic_ciphers(trimmed, options, &mut out, &mut seen);

    let decoded_layers: Vec<String> = out
        .iter()
        .filter(|c| c.method.starts_with("decode:") || c.method.starts_with("aggressive:"))
        .map(|c| c.plaintext.clone())
        .take(12)
        .collect();
    for layer in decoded_layers {
        try_classic_ciphers(&layer, options, &mut out, &mut seen);
    }

    out.sort_by(|a, b| {
        b.is_flag
            .cmp(&a.is_flag)
            .then_with(|| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.method.cmp(&b.method))
    });
    out
}

fn push_candidate(
    out: &mut Vec<SolveCandidate>,
    seen: &mut HashSet<String>,
    method: String,
    plaintext: String,
) {
    if plaintext.is_empty() || !seen.insert(format!("{method}|{plaintext}")) {
        return;
    }
    let score = score_plaintext(&plaintext);
    let is_flag = looks_like_flag(&plaintext);
    out.push(SolveCandidate {
        method,
        plaintext,
        score,
        is_flag,
    });
}

const AFFINE_A: [i32; 12] = [1, 3, 5, 7, 9, 11, 15, 17, 19, 21, 23, 25];
const PARALLEL_CLASSIC_MIN: usize = 512;

#[derive(Clone, Copy)]
enum ClassicJob {
    Rot13,
    Rot47,
    Atbash,
    Caesar(u8),
    Railfence(usize),
    Affine { a: i32, b: i32 },
}

fn classic_jobs(max_rails: usize) -> Vec<ClassicJob> {
    let mut jobs = Vec::with_capacity(3 + 26 + max_rails.saturating_sub(1) + AFFINE_A.len() * 26);
    jobs.extend([ClassicJob::Rot13, ClassicJob::Rot47, ClassicJob::Atbash]);
    jobs.extend((0..26).map(ClassicJob::Caesar));
    jobs.extend((2..=max_rails).map(ClassicJob::Railfence));
    for &a in &AFFINE_A {
        for b in 0..26 {
            jobs.push(ClassicJob::Affine { a, b });
        }
    }
    jobs
}

fn run_classic_job(text: &str, job: ClassicJob) -> Option<(String, String)> {
    match job {
        ClassicJob::Rot13 => Some(("rot13".to_string(), rot::rot13(text))),
        ClassicJob::Rot47 => Some(("rot47".to_string(), rot::rot47(text))),
        ClassicJob::Atbash => Some(("atbash".to_string(), atbash::transform(text))),
        ClassicJob::Caesar(shift) => Some((
            format!("caesar:shift={shift}"),
            rot::rotate(text, (26 - (shift % 26)) % 26),
        )),
        ClassicJob::Railfence(rails) => railfence::decrypt(text, rails)
            .ok()
            .map(|plain| (format!("railfence:rails={rails}"), plain)),
        ClassicJob::Affine { a, b } => affine::decrypt(text, a, b)
            .ok()
            .map(|plain| (format!("affine:a={a},b={b}"), plain)),
    }
}

fn scored_candidate(method: String, plaintext: String) -> Option<SolveCandidate> {
    if plaintext.is_empty() {
        return None;
    }
    Some(SolveCandidate {
        score: score_plaintext(&plaintext),
        is_flag: looks_like_flag(&plaintext),
        method,
        plaintext,
    })
}

fn push_scored(
    out: &mut Vec<SolveCandidate>,
    seen: &mut HashSet<String>,
    candidate: SolveCandidate,
) {
    if !seen.insert(format!("{}|{}", candidate.method, candidate.plaintext)) {
        return;
    }
    out.push(candidate);
}

fn try_classic_ciphers(
    text: &str,
    options: &SolveOptions,
    out: &mut Vec<SolveCandidate>,
    seen: &mut HashSet<String>,
) {
    let letters: String = text.chars().filter(char::is_ascii_alphabetic).collect();
    if letters.len() < 3 {
        return;
    }

    let max_rails = options.max_rails.clamp(2, 20);
    if text.len() >= PARALLEL_CLASSIC_MIN && hc_par::threads() > 1 {
        let jobs = classic_jobs(max_rails);
        let scored = hc_par::map(jobs.len(), |i| {
            run_classic_job(text, jobs[i])
                .and_then(|(method, plain)| scored_candidate(method, plain))
        });
        for candidate in scored.into_iter().flatten() {
            push_scored(out, seen, candidate);
        }
    } else {
        push_candidate(out, seen, "rot13".to_string(), rot::rot13(text));
        push_candidate(out, seen, "rot47".to_string(), rot::rot47(text));
        push_candidate(out, seen, "atbash".to_string(), atbash::transform(text));

        for shift in 0..26u8 {
            let plain = rot::rotate(text, (26 - (shift % 26)) % 26);
            push_candidate(out, seen, format!("caesar:shift={shift}"), plain);
        }

        for rails in 2..=max_rails {
            if let Ok(plain) = railfence::decrypt(text, rails) {
                push_candidate(out, seen, format!("railfence:rails={rails}"), plain);
            }
        }

        for &a in &AFFINE_A {
            for b in 0..26i32 {
                if let Ok(plain) = affine::decrypt(text, a, b) {
                    push_candidate(out, seen, format!("affine:a={a},b={b}"), plain);
                }
            }
        }
    }

    if letters.len() >= 20 {
        let key_lens = vigenere::estimate_key_length(text, 16);
        for &(key_len, _) in key_lens.iter().take(3) {
            if key_len == 0 {
                continue;
            }
            let Ok(key) = vigenere::recover_key(text, key_len) else {
                continue;
            };
            if let Ok(plain) = vigenere::decrypt(text, &key) {
                push_candidate(out, seen, format!("vigenere:key={key}"), plain);
            }
        }
    }

    if letters.len() >= 40
        && options.substitution_iters > 0
        && let Ok((key, plain, _score)) = substitution::solve(text, options.substitution_iters)
    {
        push_candidate(out, seen, format!("substitution:key={key}"), plain);
    }
}

#[must_use]
pub fn looks_like_flag(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut saw_open = false;
    let mut saw_close = false;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'}' {
            saw_close = true;
            continue;
        }
        if b != b'{' {
            continue;
        }
        saw_open = true;
        if (i >= 4 && bytes[i - 4..i].eq_ignore_ascii_case(b"flag"))
            || (i >= 3 && bytes[i - 3..i].eq_ignore_ascii_case(b"ctf"))
            || (i >= 7 && bytes[i - 7..i].eq_ignore_ascii_case(b"picoctf"))
            || (i >= 2 && bytes[i - 2..i].eq_ignore_ascii_case(b"hk"))
        {
            return true;
        }
    }
    saw_open && saw_close && (8..=200).contains(&text.len())
}

/// Higher score = more likely English / CTF plaintext.
#[must_use]
pub fn score_plaintext(text: &str) -> f64 {
    if text.is_empty() {
        return f64::NEG_INFINITY;
    }

    let mut score = 0.0f64;

    if looks_like_flag(text) {
        score += 1000.0;
    }

    let mut printable = 0usize;
    let mut spaces = 0usize;
    let mut letters = 0usize;
    if text.is_ascii() {
        for &b in text.as_bytes() {
            if !b.is_ascii_control() || matches!(b, b'\n' | b'\t' | b'\r') {
                printable += 1;
            }
            if b == b' ' {
                spaces += 1;
            }
            if b.is_ascii_alphabetic() {
                letters += 1;
            }
        }
    } else {
        for c in text.chars() {
            if !c.is_control() || c == '\n' || c == '\t' || c == '\r' {
                printable += 1;
            }
            if c == ' ' {
                spaces += 1;
            }
            if c.is_ascii_alphabetic() {
                letters += 1;
            }
        }
    }
    score += (printable as f64 / text.len() as f64) * 50.0;

    let mut found = [false; COMMON_WORDS.len()];
    for token in text.split(|c: char| !c.is_ascii_alphabetic()) {
        if token.is_empty() {
            continue;
        }
        let first = token.as_bytes()[0].to_ascii_lowercase();
        for &w in WORDS_BY_FIRST[(first - b'a') as usize] {
            if token.eq_ignore_ascii_case(w) {
                if let Some(i) = COMMON_WORDS.iter().position(|&x| x == w)
                    && !found[i]
                {
                    found[i] = true;
                    score += 8.0;
                }
                break;
            }
        }
    }

    let chi = frequency::chi_squared(text);
    if chi.is_finite() {
        // Lower chi-squared is better; map into a positive contribution
        score += (200.0 / (1.0 + chi)).min(80.0);
    }

    if letters > 0 {
        score += (spaces as f64 / letters as f64 * 20.0).min(15.0);
    }

    let non_print = text.len() - printable;
    score -= non_print as f64 * 5.0;

    score
}

fn print_results(results: &[SolveCandidate], top: usize) {
    if results.is_empty() {
        println!("No candidates produced");
        return;
    }

    let flags: Vec<&SolveCandidate> = results.iter().filter(|c| c.is_flag).collect();
    if !flags.is_empty() {
        println!("=== Flag-like hits ===");
        for c in flags.iter().take(top) {
            println!(
                "[{:.1}] {} => {}",
                c.score,
                c.method,
                display_solve_text(&c.plaintext)
            );
        }
        println!();
    }

    println!("=== Top candidates ===");
    for c in results.iter().take(top) {
        let mark = if c.is_flag { " FLAG" } else { "" };
        println!(
            "[{:.1}{}] {} => {}",
            c.score,
            mark,
            c.method,
            display_solve_text(&c.plaintext)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{COMMON_WORDS, WORDS_BY_FIRST};

    #[test]
    fn words_by_first_covers_common_words() {
        let mut seen = 0usize;
        for (i, bucket) in WORDS_BY_FIRST.iter().enumerate() {
            for &word in *bucket {
                assert_eq!(word.as_bytes()[0], b'a' + i as u8);
                assert!(COMMON_WORDS.contains(&word));
                seen += 1;
            }
        }
        assert_eq!(seen, COMMON_WORDS.len());
        for &word in COMMON_WORDS {
            let i = (word.as_bytes()[0] - b'a') as usize;
            assert!(WORDS_BY_FIRST[i].contains(&word));
        }
    }
}
