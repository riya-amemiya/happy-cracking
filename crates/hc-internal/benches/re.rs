use std::hint::black_box;
use std::time::{Duration, Instant};

use hc_internal::re::Regex;

const RUNS: usize = 7;

fn haystack() -> Vec<u8> {
    let words = [
        "build",
        "error",
        "warning",
        "compiling",
        "finished",
        "test",
        "passed",
        "failed",
        "running",
        "Downloading",
        "crate",
        "target",
        "release",
        "debug",
        "thread",
        "panicked",
        "\u{3b1}\u{3b2}\u{3b3}",
        "caf\u{e9}",
        "\u{65e5}\u{672c}\u{8a9e}",
        "foo_bar",
        "x86_64",
    ];
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let mut out = Vec::with_capacity(32 << 20);
    let mut line = 0usize;
    while out.len() < 32 << 20 {
        line += 1;
        out.extend_from_slice(format!("{line:>8} ").as_bytes());
        for _ in 0..4 + next(10) {
            out.extend_from_slice(words[next(words.len())].as_bytes());
            out.push(b' ');
            match next(40) {
                0 => out.extend_from_slice(b"https://example.com/path/to/page?q=1 "),
                1 => out.extend_from_slice(b"user@example.com "),
                2 => out.extend_from_slice(format!("{} ", next(100_000)).as_bytes()),
                _ => {}
            }
        }
        out.push(b'\n');
    }
    out
}

fn best<T>(mut run: impl FnMut() -> T) -> (Duration, T) {
    let mut best = Duration::MAX;
    let mut value = run();
    for _ in 0..RUNS {
        let start = Instant::now();
        value = black_box(run());
        best = best.min(start.elapsed());
    }
    (best, value)
}

fn rate(bytes: usize, time: Duration) -> f64 {
    bytes as f64 / time.as_secs_f64() / f64::from(1 << 20)
}

fn main() {
    let hay = haystack();
    let patterns = [
        "panicked",
        "(?i)panicked",
        "error|warning|failed",
        r"\w+@\w+\.com",
        r"(?m)^\s*\d+ error",
        r"[A-Z][a-z]+ing",
        r#"(?:https?|ftp|file)://[^\s<>"'`\\^{}|]+"#,
        r"\bfoo\w*",
        r"\p{Greek}+",
        r"\w+\s+\d+",
        r"(?-u)\w+\s+\d+",
        r"\d{5}",
        r"(?i)caf\u{e9}",
    ];
    println!(
        "{:<44} {:>10} {:>12} {:>12} {:>8} {:>10} {:>10}",
        "pattern", "matches", "ours MiB/s", "regex MiB/s", "ratio", "ours build", "regex build"
    );
    for pattern in patterns {
        let (ours_build, ours) = best(|| Regex::new(pattern).unwrap());
        let (theirs_build, theirs) = best(|| regex::bytes::Regex::new(pattern).unwrap());
        let (ours_time, ours_count) = best(|| ours.find_iter(&hay).count());
        let (theirs_time, theirs_count) = best(|| theirs.find_iter(&hay).count());
        assert_eq!(ours_count, theirs_count, "{pattern}");
        let ours_rate = rate(hay.len(), ours_time);
        let theirs_rate = rate(hay.len(), theirs_time);
        println!(
            "{:<44} {:>10} {:>12.0} {:>12.0} {:>8.2} {:>8.1}us {:>8.1}us",
            pattern,
            ours_count,
            ours_rate,
            theirs_rate,
            ours_rate / theirs_rate,
            ours_build.as_secs_f64() * 1e6,
            theirs_build.as_secs_f64() * 1e6,
        );
    }
}
