use std::hint::black_box;
use std::time::{Duration, Instant};

use hc_re::{Regex, RegexBuilder, RegexSetBuilder};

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

struct Flags {
    unicode: bool,
    dot_matches_new_line: bool,
    case_insensitive: bool,
}

struct SetCase {
    name: &'static str,
    patterns: &'static [&'static str],
    flags: Flags,
    names: bool,
}

const SETS: [SetCase; 3] = [
    SetCase {
        name: "ignore rules",
        patterns: &[
            r"^(?:.*/)?target$",
            r"^(?:.*/)?node\x5Fmodules$",
            r"^(?:.*/)?[^/]*\x2Elog$",
            r"^(?:.*/)?[^/]*\x2Eo$",
            r"^(?:.*/)?[^/]*\x2Etmp$",
            r"^build/[^/]*\x2Ejson$",
            r"^docs/(?:.*/)?[^/]*\x2Emd$",
            r"^(?:.*/)?\x2Egit$",
            r"^(?:.*/)?Cargo\x2Elock$",
            r"^vendor$",
            r"^(?:.*/)?notes\x2E[^/]*$",
            r"^(?:.*/)?test\x5F[^/]*$",
        ],
        flags: Flags {
            unicode: false,
            dot_matches_new_line: true,
            case_insensitive: false,
        },
        names: false,
    },
    SetCase {
        name: "globs",
        patterns: &[
            r"(?-u)^(?:/?|.*/)src(?:/|/.*/)[^/]*\.rs$",
            r"(?-u)^[^/]*\.(?:toml|lock)$",
            r"(?-u)^(?:/?|.*/)target/.*$",
            r"(?-u)^docs/[^/]*/[^/]*\.md$",
            r"(?-u)^(?:/?|.*/)[^/]*[0-9][^/]*\.log$",
            r"(?-u)^(?:/?|.*/)tests/[^/]*\.(?:rs|json)$",
        ],
        flags: Flags {
            unicode: true,
            dot_matches_new_line: true,
            case_insensitive: false,
        },
        names: false,
    },
    SetCase {
        name: "extensions",
        patterns: &[r".\.rs$", r".\.toml$", r".\.md$", r".\.json$", r".\.lock$"],
        flags: Flags {
            unicode: true,
            dot_matches_new_line: false,
            case_insensitive: true,
        },
        names: true,
    },
];

fn paths() -> Vec<Vec<u8>> {
    let dirs = [
        "src",
        "crates",
        "target",
        "debug",
        "node_modules",
        "docs",
        "tests",
        "build",
        "vendor",
        ".git",
        "search",
        "re",
    ];
    let stems = [
        "main",
        "lib",
        "mod",
        "index",
        "README",
        "Cargo",
        "config",
        "notes",
        "test_utils",
        "build2",
        "r\u{e9}sum\u{e9}",
        "\u{65e5}\u{672c}\u{8a9e}",
    ];
    let exts = [
        ".rs", ".toml", ".md", ".log", ".o", ".tmp", ".json", ".RS", ".lock", "",
    ];
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    (0..200_000)
        .map(|_| {
            let mut path = Vec::new();
            for _ in 0..next(6) {
                path.extend_from_slice(dirs[next(dirs.len())].as_bytes());
                path.push(b'/');
            }
            if next(4) == 0 {
                path.extend_from_slice(dirs[next(dirs.len())].as_bytes());
            } else {
                path.extend_from_slice(stems[next(stems.len())].as_bytes());
                path.extend_from_slice(exts[next(exts.len())].as_bytes());
            }
            path
        })
        .collect()
}

fn nanos(count: usize, time: Duration) -> f64 {
    time.as_secs_f64() * 1e9 / count as f64
}

fn sets() {
    let paths = paths();
    let names: Vec<&[u8]> = paths
        .iter()
        .map(|path| path.rsplit(|&b| b == b'/').next().unwrap_or(path))
        .collect();
    let whole: Vec<&[u8]> = paths.iter().map(Vec::as_slice).collect();
    println!();
    println!(
        "{:<14} {:>8} {:>9} {:>9} {:>6} {:>9} {:>9} {:>6} {:>10} {:>10}",
        "set",
        "matched",
        "ours any",
        "regex any",
        "ratio",
        "ours all",
        "regex all",
        "ratio",
        "ours build",
        "regex build"
    );
    for case in &SETS {
        let hays = if case.names { &names } else { &whole };
        let (ours_build, ours) = best(|| {
            RegexSetBuilder::new(case.patterns)
                .unicode(case.flags.unicode)
                .dot_matches_new_line(case.flags.dot_matches_new_line)
                .case_insensitive(case.flags.case_insensitive)
                .build()
                .unwrap()
        });
        let (theirs_build, theirs) = best(|| {
            regex::bytes::RegexSetBuilder::new(case.patterns)
                .unicode(case.flags.unicode)
                .dot_matches_new_line(case.flags.dot_matches_new_line)
                .case_insensitive(case.flags.case_insensitive)
                .build()
                .unwrap()
        });
        let (ours_any, ours_hits) = best(|| hays.iter().filter(|hay| ours.is_match(hay)).count());
        let (theirs_any, theirs_hits) =
            best(|| hays.iter().filter(|hay| theirs.is_match(hay)).count());
        assert_eq!(ours_hits, theirs_hits, "{}", case.name);
        let (ours_all, ours_sum) = best(|| {
            hays.iter()
                .map(|hay| ours.matches(hay).iter().sum::<usize>())
                .sum::<usize>()
        });
        let (theirs_all, theirs_sum) = best(|| {
            hays.iter()
                .map(|hay| theirs.matches(hay).iter().sum::<usize>())
                .sum::<usize>()
        });
        assert_eq!(ours_sum, theirs_sum, "{}", case.name);
        println!(
            "{:<14} {:>8} {:>7.1}ns {:>7.1}ns {:>6.2} {:>7.1}ns {:>7.1}ns {:>6.2} {:>8.1}us {:>8.1}us",
            case.name,
            ours_hits,
            nanos(hays.len(), ours_any),
            nanos(hays.len(), theirs_any),
            theirs_any.as_secs_f64() / ours_any.as_secs_f64(),
            nanos(hays.len(), ours_all),
            nanos(hays.len(), theirs_all),
            theirs_all.as_secs_f64() / ours_all.as_secs_f64(),
            ours_build.as_secs_f64() * 1e6,
            theirs_build.as_secs_f64() * 1e6,
        );
    }
}

fn turns() {
    let paths = paths();
    let patterns: Vec<&str> = SETS[0]
        .patterns
        .iter()
        .chain(SETS[1].patterns)
        .copied()
        .collect();
    println!();
    println!(
        "{:<8} {:>5} {:>9} {:>9} {:>9} {:>6}",
        "in turn", "count", "matched", "ours", "regex", "ratio"
    );
    for count in [1, 2, 4, 8, 16] {
        let ours: Vec<_> = patterns[..count]
            .iter()
            .map(|pattern| {
                RegexBuilder::new(pattern)
                    .unicode(false)
                    .dot_matches_new_line(true)
                    .build()
                    .unwrap()
            })
            .collect();
        let theirs: Vec<_> = patterns[..count]
            .iter()
            .map(|pattern| {
                regex::bytes::RegexBuilder::new(pattern)
                    .unicode(false)
                    .dot_matches_new_line(true)
                    .build()
                    .unwrap()
            })
            .collect();
        let (ours_time, ours_hits) = best(|| {
            paths
                .iter()
                .map(|path| ours.iter().filter(|re| re.is_match(path)).count())
                .sum::<usize>()
        });
        let (theirs_time, theirs_hits) = best(|| {
            paths
                .iter()
                .map(|path| theirs.iter().filter(|re| re.is_match(path)).count())
                .sum::<usize>()
        });
        assert_eq!(ours_hits, theirs_hits, "{count} regexes in turn");
        println!(
            "{:<8} {:>5} {:>9} {:>7.1}ns {:>7.1}ns {:>6.2}",
            "regex",
            count,
            ours_hits,
            nanos(paths.len() * count, ours_time),
            nanos(paths.len() * count, theirs_time),
            theirs_time.as_secs_f64() / ours_time.as_secs_f64(),
        );
    }
    let ours: Vec<_> = SETS[0]
        .patterns
        .chunks(3)
        .map(|rules| {
            RegexSetBuilder::new(rules)
                .unicode(false)
                .dot_matches_new_line(true)
                .build()
                .unwrap()
        })
        .collect();
    let theirs: Vec<_> = SETS[0]
        .patterns
        .chunks(3)
        .map(|rules| {
            regex::bytes::RegexSetBuilder::new(rules)
                .unicode(false)
                .dot_matches_new_line(true)
                .build()
                .unwrap()
        })
        .collect();
    let (ours_time, ours_hits) = best(|| {
        paths
            .iter()
            .map(|path| {
                ours.iter()
                    .map(|set| set.matches(path).iter().count())
                    .sum::<usize>()
            })
            .sum::<usize>()
    });
    let (theirs_time, theirs_hits) = best(|| {
        paths
            .iter()
            .map(|path| {
                theirs
                    .iter()
                    .map(|set| set.matches(path).iter().count())
                    .sum::<usize>()
            })
            .sum::<usize>()
    });
    assert_eq!(ours_hits, theirs_hits, "sets in turn");
    println!(
        "{:<8} {:>5} {:>9} {:>7.1}ns {:>7.1}ns {:>6.2}",
        "set",
        ours.len(),
        ours_hits,
        nanos(paths.len() * ours.len(), ours_time),
        nanos(paths.len() * ours.len(), theirs_time),
        theirs_time.as_secs_f64() / ours_time.as_secs_f64(),
    );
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
    sets();
    turns();
}
