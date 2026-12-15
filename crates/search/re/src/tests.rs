use super::{Regex, RegexBuilder, RegexSet, RegexSetBuilder};

fn spans_ours(re: &Regex, hay: &[u8]) -> Vec<(usize, usize)> {
    re.find_iter(hay).map(|m| (m.start(), m.end())).collect()
}

fn spans_theirs(re: &regex::bytes::Regex, hay: &[u8]) -> Vec<(usize, usize)> {
    re.find_iter(hay).map(|m| (m.start(), m.end())).collect()
}

fn check(pattern: &str, hays: &[&[u8]]) {
    let theirs = regex::bytes::Regex::new(pattern);
    let ours = Regex::new(pattern);
    match (&theirs, &ours) {
        (Ok(t), Ok(o)) => {
            for hay in hays {
                assert_eq!(
                    spans_ours(o, hay),
                    spans_theirs(t, hay),
                    "pattern {pattern:?} hay {:?}",
                    String::from_utf8_lossy(hay)
                );
                assert_eq!(
                    o.is_match(hay),
                    t.is_match(hay),
                    "is_match {pattern:?} hay {hay:?}"
                );
                assert_eq!(
                    o.find_iter(hay).count(),
                    t.find_iter(hay).count(),
                    "count {pattern:?} hay {hay:?}"
                );
                let mut ol = o.capture_locations();
                let mut tl = t.capture_locations();
                let om = o.captures_read(&mut ol, hay).map(|m| (m.start(), m.end()));
                let tm = t.captures_read(&mut tl, hay).map(|m| (m.start(), m.end()));
                assert_eq!(om, tm, "captures {pattern:?} hay {hay:?}");
                for i in 0..tl.len() {
                    assert_eq!(ol.get(i), tl.get(i), "group {i} of {pattern:?} hay {hay:?}");
                }
            }
        }
        (Err(_), Err(_)) => {}
        (t, o) => panic!(
            "pattern {pattern:?}: regex {:?} ours {:?}",
            t.as_ref().err(),
            o.as_ref().err()
        ),
    }
}

const HAYS: &[&[u8]] = &[
    b"",
    b"a",
    b"abc",
    b"foo bar baz",
    b"xxaxxbxxabcabc\nfoo\r\nbar\n",
    b"Hello, World! hello world HELLO",
    b"line one\nline two\n\nline four",
    b"\r\n\r\n",
    b"_word_ boundary-test 123 456.789",
    b"https://example.com/path?q=1 and ftp://x.y",
    b"caf\xc3\xa9 na\xc3\xafve \xce\xb1\xce\xb2\xce\xb3 \xe6\x97\xa5\xe6\x9c\xac \xf0\x9f\x98\x80",
    b"\xff\xfe invalid \xc3 utf8 \x80",
    b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaab",
    b"KELVIN \xe2\x84\xaa sign and \xc5\xbf long s",
];

#[test]
fn matches_agree_with_the_regex_crate() {
    let patterns = [
        "a",
        "abc",
        "a|b",
        "ab|a",
        "a|ab",
        "a*",
        "a+",
        "a?",
        "a*?",
        "a+?",
        "a??",
        "a{2}",
        "a{2,}",
        "a{2,3}",
        "a{2,3}?",
        "(a)(b)?",
        "(a|ab)(c|bcd)?",
        "x*",
        "",
        "^",
        "$",
        "^$",
        "(?m)^",
        "(?m)$",
        "(?m)^$",
        "(?m)^line",
        "(?m)two$",
        "(?mR)^$",
        "(?mR)$",
        "(?R)$",
        r"\b",
        r"\B",
        r"\bfoo\b",
        r"\w+",
        r"\W+",
        r"\d+",
        r"\D",
        r"\s+",
        r"\S+",
        r"(?-u)\w+",
        r"(?-u)\b",
        r"(?-u:\xff)",
        r"(?-u)[\x80-\xff]+",
        r"(?-u).",
        ".",
        "(?s).",
        ".+",
        "(?s).+",
        "[a-c]+",
        "[^a-c]+",
        "[[:alpha:]]+",
        "[[:^alpha:]]+",
        "[a-z&&[^aeiou]]+",
        "[a-z--[b-y]]+",
        "[a-c~~b-d]+",
        r"\p{Greek}+",
        r"\p{L}+",
        r"\pN",
        r"\P{L}+",
        r"\p{Han}",
        r"(?i)hello",
        r"(?i)k",
        r"(?i)s",
        r"(?i)[a-z]+",
        r"(?i)\p{Lu}",
        r"(?-u:(?i)hello)",
        "(?U)a+",
        "(?U)a+?",
        "(?x) a b c # comment",
        r"(?x)a\ b",
        r"(?P<name>\w+)\s(?<other>\w+)",
        r"(\w+)@(\w+)\.com",
        r"(?:https?|ftp|file)://[^\s<>]+",
        r#"(?:https?|ftp|file)://[^\s<>"'`\\^{}|]+"#,
        r"\b{start}\w",
        r"\w\b{end}",
        r"\b{start-half}foo",
        r"o\b{end-half}",
        r"\<\w+\>",
        r"\Aabc",
        r"abc\z",
        r"\A",
        r"\z",
        r"(a*)*",
        r"(a*)+",
        r"(a|b)*c",
        r"(a+|b+)*",
        r"((a)|b)+",
        r"(?i)caf\u{e9}",
        r"\x{1F600}",
        r"\u00e9",
        r"[\u{3b1}-\u{3b3}]+",
        r"\.",
        r"\d{3}",
        r"[0-9]{3}\.[0-9]+",
        r"a.c",
        r"a.*c",
        r"a.*?c",
        r"o+",
        r"\n",
        r"\r\n",
        r"[\r\n]+",
        r"(?m)^\s*$",
        r"(foo|bar|baz)",
        r"ba[rz]",
        r"(?i)world",
        "Hello|World",
        r"[^\n]*",
        "a**",
        "(?i)",
        r"\b\w",
        r"\w\b",
        r"(?-u)\B",
        r"\Bo",
        r"\.\d",
        "(",
        ")",
        "[",
        "a{",
        r"\1",
        "(?i",
        "a{3,2}",
        r"\p{Bogus}",
        "[z-a]",
        r"(?-u)[\u{e9}]",
        "x{2}{3}",
        r"\b{2}",
        "[]a]",
        "[^]a]",
        "[a-]",
        "[-a]",
        r"[\-\]]",
        r"\_\%",
        r"[a&&b]",
        r"(?s:.)\z",
        r"(?m:.)$",
        r"(?-u)\u{e9}",
        r"(?-u)[\x{e9}]",
        r"(?-u)\x{e9}",
        r"(?-u)[\xe9]",
        r"(.*?)+\p{Greek}",
        r"(?:)",
        "(?i-u)K",
        r"(?i)\u{212a}",
        r"[\p{Greek}&&\p{Lu}]+",
        r"\p{gc=Lu}",
        r"\p{sc=Greek}",
        r"\p{scx=Greek}",
        r"\p{Lowercase_Letter}",
        r"\p{Alphabetic}+",
        r"\p{White_Space}",
    ];
    for p in patterns {
        check(p, HAYS);
    }
}

#[test]
fn find_at_uses_bytes_before_the_start_as_context() {
    let ours = Regex::new(r"\bfoo").unwrap();
    let theirs = regex::bytes::Regex::new(r"\bfoo").unwrap();
    let hay = b"xfoo foo";
    for at in 0..=hay.len() {
        assert_eq!(
            ours.find_at(hay, at).map(|m| m.range()),
            theirs.find_at(hay, at).map(|m| m.range())
        );
    }
}

#[test]
fn builder_flags_agree_with_the_regex_crate() {
    let hay: &[u8] = b"Foo\nfoo\r\nFOO bar";
    for (ci, ml, dot, crlf) in [
        (true, false, false, false),
        (false, true, false, false),
        (false, true, false, true),
        (false, false, true, false),
        (true, true, true, true),
    ] {
        for pattern in ["foo", "^foo$", ".+", "o$"] {
            let ours = RegexBuilder::new(pattern)
                .case_insensitive(ci)
                .multi_line(ml)
                .dot_matches_new_line(dot)
                .crlf(crlf)
                .build()
                .unwrap();
            let theirs = regex::bytes::RegexBuilder::new(pattern)
                .case_insensitive(ci)
                .multi_line(ml)
                .dot_matches_new_line(dot)
                .crlf(crlf)
                .build()
                .unwrap();
            assert_eq!(
                spans_ours(&ours, hay),
                spans_theirs(&theirs, hay),
                "{pattern} {ci} {ml} {dot} {crlf}"
            );
        }
    }
}

#[test]
fn line_terminators_agree_with_the_regex_crate() {
    let hays: &[&[u8]] = &[
        b"foo\x00bar\nbaz\r\nqux\x00",
        b"\x00\x00a\x00",
        b"one\ntwo\rthree\r\n",
        b"abaab\xffzz\xff",
        b"word_\x00 \x00_end",
        b"",
    ];
    let patterns = [
        "^",
        "$",
        "^.*$",
        r"^\w+$",
        ".",
        ".+",
        "(?s:.+)",
        "(?R:^.+$)",
        "^a|b$",
        r"\b.\b",
        r"(?R:$)\x00|\x00(?m:^)",
        "^(?R:^)",
        r"[^\n]+$",
    ];
    for term in [b'\n', 0, b'\r', b'a', b'_', 0xff, 0x80] {
        for unicode in [true, false] {
            for multi_line in [true, false] {
                for pattern in patterns {
                    let ours = RegexBuilder::new(pattern)
                        .line_terminator(term)
                        .unicode(unicode)
                        .multi_line(multi_line)
                        .build();
                    let theirs = regex::bytes::RegexBuilder::new(pattern)
                        .line_terminator(term)
                        .unicode(unicode)
                        .multi_line(multi_line)
                        .build();
                    let (ours, theirs) = match (ours, theirs) {
                        (Ok(o), Ok(t)) => (o, t),
                        (Err(_), Err(_)) => continue,
                        (o, t) => panic!(
                            "{pattern:?} term {term} unicode {unicode}: ours {:?} regex {:?}",
                            o.err(),
                            t.err()
                        ),
                    };
                    for hay in hays {
                        assert_eq!(
                            spans_ours(&ours, hay),
                            spans_theirs(&theirs, hay),
                            "{pattern:?} term {term} unicode {unicode} multi {multi_line} hay {hay:?}"
                        );
                        for at in 0..=hay.len() {
                            assert_eq!(
                                ours.shortest_match_at(hay, at).is_some(),
                                theirs.shortest_match_at(hay, at).is_some(),
                                "{pattern:?} term {term} at {at} hay {hay:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn random_patterns_agree_with_the_regex_crate() {
    let atoms = [
        "a",
        "b",
        "ab",
        ".",
        r"\w",
        r"\d",
        r"\s",
        "[ab]",
        "[^a]",
        "^",
        "$",
        r"\b",
        r"\B",
        "(?m:^)",
        "(?m:$)",
        "é",
        r"\p{Greek}",
        "(?i:A)",
        "x",
    ];
    let reps = ["", "*", "+", "?", "{2}", "{1,3}", "*?", "+?", "??"];
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let hays: &[&[u8]] = &[
        b"ab ba aab x\nxa\xc3\xa9b 12 \xce\xb1\xce\xb2 A",
        b"aaaa bbbb abab",
        b"\n\nb a\n",
    ];
    for _ in 0..3000 {
        let mut pattern = String::new();
        let terms = 1 + next(4);
        for t in 0..terms {
            if t > 0 && next(4) == 0 {
                pattern.push('|');
            }
            let group = next(5) == 0;
            if group {
                pattern.push('(');
            }
            for _ in 0..=next(3) {
                pattern.push_str(atoms[next(atoms.len())]);
                pattern.push_str(reps[next(reps.len())]);
            }
            if group {
                pattern.push(')');
                pattern.push_str(reps[next(reps.len())]);
            }
        }
        check(&pattern, hays);
    }
}

#[test]
fn literal_jumps_agree_with_the_regex_crate() {
    let patterns = [
        r"\w+@\w+\.com",
        r"(?m)^\s*\d+ error",
        r"\d+-\d+",
        r"a+b",
        r"x*y",
        r"[a-z]+ing",
        r"\s*error",
        r"(?:ab|a)c",
        r"\b\w+@",
        r"\w+\b@x",
        r"(?i)\w+@",
        r"(\d+)\.(\d+)",
        r"[^@]+@",
        r"b*aab",
        r"b*aa",
        r"\w+é",
        r"\p{Greek}+ x",
        r"(?-u)\w+\x00",
        "error|warning|failed",
        "ab|abc",
        "abc|ab",
        "foo|bar|baz",
        "a|b|c|d",
        "[abc]",
        "(?:foo|bar)",
        "(foo)|(bar)",
        r"(?:https?|ftp|file)://[^\s]+",
        r"foo\w*",
        r"\bfoo\w*",
        "a[^z]*z",
        "ab+c",
        r"(?m)^ab|cd$",
        "[A-Z][a-z]+ing",
        r"\w+ing",
        "a+aaa",
        "(?:ab)+aba",
        r"[a-z]*ing\b",
        r"\b[A-Z]\w*ing",
        "(?:[a-z]{6}|[a-z]{2})ing",
    ];
    let long_a = "a".repeat(3000);
    let long_az = format!("{long_a}z");
    let words = "user@example.com a@b.com @@ x@.com bob@site.org ".repeat(40);
    let mut hays: Vec<&[u8]> = HAYS.to_vec();
    hays.extend([
        &b"user@example.com a@b.com @@ x@.com bob@site.org"[..],
        b"  12 error\n3 error\nx 4 error\n 5 errors\n\n6 error",
        b"10-20 3- -4 5--6 7-8-9",
        b"aaab ab b aab baab aaaab aaaaab",
        b"xxy y yy xyxy",
        b"testing sing ing RING Xing Abing aaaa ababa King Bring abcinging",
        b"abc ac aac abac abcabc",
        b"error warning failed errorwarning failedfailed",
        b"foo bar baz foobar barfoo",
        b"1.2 33.44 .5 6. 7.8.9",
        b"caf\xc3\xa9 \xce\xb1\xce\xb2 x \xce\xb3 xx w\xc3\xa9",
        b"ab\x00 \x00 \xff\x00",
        long_a.as_bytes(),
        long_az.as_bytes(),
        words.as_bytes(),
    ]);
    for pattern in patterns {
        check(pattern, &hays);
        let ours = Regex::new(pattern).unwrap();
        let theirs = regex::bytes::Regex::new(pattern).unwrap();
        for hay in hays.iter().filter(|hay| hay.len() <= 200) {
            for at in 0..=hay.len() {
                assert_eq!(
                    ours.find_at(hay, at).map(|m| (m.start(), m.end())),
                    theirs.find_at(hay, at).map(|m| (m.start(), m.end())),
                    "find_at {pattern:?} {at} {hay:?}"
                );
                assert_eq!(
                    ours.is_match_at(hay, at),
                    theirs.is_match_at(hay, at),
                    "is_match_at {pattern:?} {at} {hay:?}"
                );
            }
        }
    }
}

#[test]
fn random_literal_jumps_agree_with_the_regex_crate() {
    let parts = [
        r"\w", r"\d", r"\s", "a", "b", "[^-]", ".", "(?m:^)", r"\b", "é", "(?:a|bb)",
    ];
    let lits = ["-", "@", "--", "-a", "@b", "a-", "x"];
    let reps = ["", "*", "+", "?", "{2}", "{0,2}", "*?", "+?"];
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let hays: &[&[u8]] = &[
        b"ab-cd a--b -a- @b a@bb 12-34 x-\n-x\xc3\xa9-a bb@",
        b"--a-a- aa@@bb@ \xc3\xa9@\xc3\xa9 \n@\n- 9-9-9",
    ];
    for _ in 0..2000 {
        let mut pattern = String::new();
        for _ in 0..=next(2) {
            pattern.push_str(parts[next(parts.len())]);
            pattern.push_str(reps[next(reps.len())]);
        }
        pattern.push_str(lits[next(lits.len())]);
        for _ in 0..next(3) {
            pattern.push_str(parts[next(parts.len())]);
            pattern.push_str(reps[next(reps.len())]);
        }
        check(&pattern, hays);
        let (Ok(ours), Ok(theirs)) = (Regex::new(&pattern), regex::bytes::Regex::new(&pattern))
        else {
            continue;
        };
        for hay in hays {
            for at in 0..=hay.len() {
                assert_eq!(
                    ours.find_at(hay, at).map(|m| (m.start(), m.end())),
                    theirs.find_at(hay, at).map(|m| (m.start(), m.end())),
                    "find_at {pattern:?} {at} {hay:?}"
                );
            }
        }
    }
}

#[test]
fn random_literal_jumps_inside_the_prefix_alphabet_agree_with_the_regex_crate() {
    let parts = [
        "[A-Z]",
        "[a-z]",
        r"\w",
        "[ab]",
        "a",
        "(?:ab|b)",
        r"\b",
        "(?i:a)",
        ".",
        "[^ ]",
        "\u{e9}",
        "(?:[a-z]{4}|[a-z])",
        "(?:aab|b)",
    ];
    let lits = ["ing", "aba", "aaa", "abab", "bab", "ab@"];
    let reps = ["", "*", "+", "?", "{2}", "{1,3}", "*?", "+?"];
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let hays: &[&[u8]] = &[
        b"Abing bing Xaaa abababab Caba ABING aaaa babab King ing Xing\nYabab ab@ Bab@",
        b"aaaaaaa ababab@ \xc3\xa9ing \xc3\xa9aba Zaaaba ing@ xxing Ring",
    ];
    for _ in 0..2000 {
        let mut pattern = String::new();
        for _ in 0..=next(3) {
            pattern.push_str(parts[next(parts.len())]);
            pattern.push_str(reps[next(reps.len())]);
        }
        pattern.push_str(lits[next(lits.len())]);
        for _ in 0..next(2) {
            pattern.push_str(parts[next(parts.len())]);
            pattern.push_str(reps[next(reps.len())]);
        }
        check(&pattern, hays);
        let (Ok(ours), Ok(theirs)) = (Regex::new(&pattern), regex::bytes::Regex::new(&pattern))
        else {
            continue;
        };
        for hay in hays {
            for at in 0..=hay.len() {
                assert_eq!(
                    ours.find_at(hay, at).map(|m| (m.start(), m.end())),
                    theirs.find_at(hay, at).map(|m| (m.start(), m.end())),
                    "find_at {pattern:?} {at} {hay:?}"
                );
                assert_eq!(
                    ours.is_match_at(hay, at),
                    theirs.is_match_at(hay, at),
                    "is_match_at {pattern:?} {at} {hay:?}"
                );
            }
        }
    }
}

#[test]
fn random_literal_sets_agree_with_the_regex_crate() {
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let alphabet = b"abc-";
    for _ in 0..1500 {
        let lits: Vec<String> = (0..2 + next(3))
            .map(|_| {
                (0..3 + next(4))
                    .map(|_| char::from(alphabet[next(alphabet.len())]))
                    .collect()
            })
            .collect();
        let mut pattern = lits.join("|");
        match next(4) {
            0 => pattern = format!("(?:{pattern})x?"),
            1 => pattern = format!("(?:{pattern})[ab]"),
            _ => {}
        }
        let hays: Vec<Vec<u8>> = (0..3)
            .map(|_| {
                (0..next(300))
                    .map(|_| alphabet[next(alphabet.len())])
                    .collect()
            })
            .collect();
        let hays: Vec<&[u8]> = hays.iter().map(Vec::as_slice).collect();
        check(&pattern, &hays);
        let ours = Regex::new(&pattern).unwrap();
        let theirs = regex::bytes::Regex::new(&pattern).unwrap();
        for hay in &hays {
            for at in (0..=hay.len()).step_by(7) {
                assert_eq!(
                    ours.find_at(hay, at).map(|m| (m.start(), m.end())),
                    theirs.find_at(hay, at).map(|m| (m.start(), m.end())),
                    "find_at {pattern:?} {at} {hay:?}"
                );
                assert_eq!(
                    ours.is_match_at(hay, at),
                    theirs.is_match_at(hay, at),
                    "is_match_at {pattern:?} {at} {hay:?}"
                );
            }
        }
    }
}

#[test]
fn literal_sets_forget_the_previous_haystack_in_a_reused_buffer() {
    let re = Regex::new("error|warning|failed").unwrap();
    let mut buf = b"error .......... warning .......... failed ..........".to_vec();
    assert_eq!(re.find(&buf).map(|m| (m.start(), m.end())), Some((0, 5)));
    assert_eq!(spans_ours(&re, &buf), [(0, 5), (17, 24), (36, 42)]);
    buf.copy_from_slice(b"........... failed ..... error ............ warning..");
    assert_eq!(
        re.find_at(&buf, 1).map(|m| (m.start(), m.end())),
        Some((12, 18))
    );
    assert_eq!(spans_ours(&re, &buf), [(12, 18), (25, 30), (44, 51)]);
}

#[test]
fn literal_sets_find_matches_around_the_end_of_a_search_window() {
    let window = super::prefilter::WINDOW;
    let ours = Regex::new("error|warning|failed").unwrap();
    let theirs = regex::bytes::Regex::new("error|warning|failed").unwrap();
    let mut hay = vec![b'.'; 3 * window + 100];
    let words: [(usize, &[u8]); 6] = [
        (window - 3, b"warning"),
        (window + 40, b"error"),
        (2 * window - 5, b"error"),
        (2 * window, b"failed"),
        (3 * window - 1, b"failed"),
        (3 * window + 95, b"error"),
    ];
    for (at, word) in words {
        hay[at..at + word.len()].copy_from_slice(word);
    }
    assert_eq!(
        spans_ours(&ours, &hay),
        words.map(|(at, word)| (at, at + word.len()))
    );
    for at in [
        0,
        window - 4,
        window - 3,
        window - 2,
        window,
        2 * window - 4,
        2 * window + 1,
        3 * window,
        hay.len(),
    ] {
        assert_eq!(
            ours.find_at(&hay, at).map(|m| (m.start(), m.end())),
            theirs.find_at(&hay, at).map(|m| (m.start(), m.end())),
            "at {at}"
        );
    }
}

#[test]
fn literal_sets_find_matches_around_the_end_of_a_search_window_after_candidates_that_fail() {
    let window = super::prefilter::WINDOW;
    let pattern = r"(?:error|warning|failed)\b";
    let ours = Regex::new(pattern).unwrap();
    let theirs = regex::bytes::Regex::new(pattern).unwrap();
    let mut hay = vec![b'.'; 3 * window + 100];
    let words: [(usize, &[u8]); 10] = [
        (10, b"failedx"),
        (300, b"error"),
        (window - 3, b"warnings"),
        (window + 40, b"error"),
        (2 * window - 5, b"errors"),
        (2 * window, b"failed"),
        (2 * window + 9, b"warnings"),
        (3 * window - 8, b"errors"),
        (3 * window - 1, b"failed"),
        (3 * window + 90, b"errors"),
    ];
    for (at, word) in words {
        hay[at..at + word.len()].copy_from_slice(word);
    }
    assert_eq!(
        spans_ours(&ours, &hay),
        [
            (300, 305),
            (window + 40, window + 45),
            (2 * window, 2 * window + 6),
            (3 * window - 1, 3 * window + 5),
        ]
    );
    for at in [
        0,
        11,
        301,
        window - 4,
        window - 2,
        window + 41,
        2 * window - 6,
        2 * window - 4,
        2 * window + 1,
        3 * window - 9,
        3 * window,
        hay.len(),
    ] {
        assert_eq!(
            ours.find_at(&hay, at).map(|m| (m.start(), m.end())),
            theirs.find_at(&hay, at).map(|m| (m.start(), m.end())),
            "find_at {at}"
        );
        assert_eq!(
            ours.shortest_match_at(&hay, at),
            theirs.shortest_match_at(&hay, at),
            "shortest_match_at {at}"
        );
    }
}

#[test]
fn the_first_candidate_of_a_search_is_the_leftmost_literal_of_a_set_in_every_chunk() {
    let ours = Regex::new("error|warning|failed").unwrap();
    let theirs = regex::bytes::Regex::new("error|warning|failed").unwrap();
    let mut hay = vec![b'.'; 60_000];
    let words: [(usize, &[u8]); 9] = [
        (40, b"failed"),
        (50, b"error"),
        (253, b"warning"),
        (1278, b"failed"),
        (1290, b"error"),
        (5376, b"error"),
        (21_757, b"warning"),
        (54_527, b"error"),
        (59_994, b"failed"),
    ];
    for (at, word) in words {
        hay[at..at + word.len()].copy_from_slice(word);
    }
    let starts = (0..300)
        .chain(
            words
                .iter()
                .flat_map(|&(at, _)| at.saturating_sub(300)..at + 9),
        )
        .chain([hay.len() - 1])
        .filter(|&at| at <= hay.len());
    for at in starts {
        assert_eq!(
            ours.find_at(&hay, at).map(|m| (m.start(), m.end())),
            theirs.find_at(&hay, at).map(|m| (m.start(), m.end())),
            "find_at {at}"
        );
        assert_eq!(
            ours.shortest_match_at(&hay, at),
            theirs.shortest_match_at(&hay, at),
            "shortest_match_at {at}"
        );
    }
}

#[test]
fn a_literal_that_starts_with_another_one_adds_no_search_of_its_own() {
    use super::prefilter::{Dense, Prefilter};
    let prefilter = |pattern: &str| Regex::new(pattern).unwrap().inner.prefilter.clone();
    assert!(matches!(
        prefilter("http|https"),
        Some(Prefilter::Substring(_))
    ));
    assert!(matches!(
        prefilter("https|http|ftp"),
        Some(Prefilter::Rare(rare))
            if matches!(&rare.dense, Some(Dense::Set(finders)) if finders.len() == 2)
    ));
    assert!(matches!(
        prefilter("impl|implements|trait"),
        Some(Prefilter::Set(set)) if set.finders.len() == 2
    ));
    assert!(matches!(
        prefilter(r"(?:impl|implements)\s+\w+ for"),
        Some(Prefilter::Substring(_))
    ));
    let hays: [&[u8]; 7] = [
        b"http https ftp httpx ftps",
        b"https",
        b"htt",
        b"impl implements trait imp traits",
        b"impl Display for Point implements Debug for",
        b"implements\tClone for",
        b"",
    ];
    check("http|https", &hays);
    check("http|https|ftp", &hays);
    check("https|http|ftp", &hays);
    check("(?:https|http|ftp)://", &hays);
    check("impl|implements|trait", &hays);
    check(r"(?:impl|implements)\s+\w+ for", &hays);
}

#[test]
fn a_pattern_with_an_inner_literal_keeps_the_literals_that_start_with_another_one() {
    use super::prefilter::Prefilter;
    let inner = Regex::new(r"(?:error|errors)[^:]*: \d+").unwrap();
    assert!(inner.inner.prefilter.is_none());
    assert!(inner.inner.split.is_some());
    let prefix = Regex::new(r"(?:warn|warning)\w* in \d+").unwrap();
    assert!(matches!(prefix.inner.prefilter, Some(Prefilter::Rare(_))));
    let hays: [&[u8]; 5] = [
        b"error: 12 errors found: 3",
        b"errors in 4 files: 17 error",
        b"warning in 12 warn in 3 warnings in 45",
        b"warn in x",
        b"",
    ];
    check(r"(?:error|errors)[^:]*: \d+", &hays);
    check(r"(?:warn|warning)\w* in \d+", &hays);
}

#[test]
fn split_replaces_the_prefix_prefilter_only_when_its_literal_is_much_rarer() {
    let kept = Regex::new(r"fn [a-z_]+\(").unwrap();
    assert!(kept.inner.prefilter.is_some());
    assert!(kept.inner.split.is_none());
    let kept = Regex::new(r"let \w+ =").unwrap();
    assert!(kept.inner.prefilter.is_some());
    let replaced = Regex::new(r#"(?:https?|ftp|file)://[^\s<>"'`\\^{}|]+"#).unwrap();
    assert!(replaced.inner.prefilter.is_none());
    assert!(replaced.inner.split.is_some());
}

#[test]
fn split_replaces_a_rare_byte_prefilter_that_has_a_dense_search() {
    use super::prefilter::Prefilter;
    let prefix = Regex::new(r#"(?:println|eprintln)!\(""#).unwrap();
    assert!(matches!(
        &prefix.inner.prefilter,
        Some(Prefilter::Rare(rare)) if rare.dense.is_some()
    ));
    let pattern = r#"(?:println|eprintln)!\("[^"]*\{:\?\}"#;
    let replaced = Regex::new(pattern).unwrap();
    assert!(replaced.inner.prefilter.is_none());
    assert!(replaced.inner.split.is_some());
    check(
        pattern,
        &[
            br#"println!("{:?}", a); eprintln!("b {:?}", b); print!("{:?}", c);"#,
            br#"println!("no debug form"); format!("{:?}", d)"#,
            br#"eprintln!("{:?}"#,
            br#"println!("{:?"#,
            b"",
        ],
    );
    let kept = Regex::new(r"(?:error|warning|failed): \d+").unwrap();
    assert!(matches!(kept.inner.prefilter, Some(Prefilter::Set(_))));
    assert!(kept.inner.split.is_none());
}

fn agree_at(ours: &Regex, theirs: &regex::bytes::Regex, hay: &[u8], at: usize, what: &str) {
    assert_eq!(
        ours.find_at(hay, at).map(|m| (m.start(), m.end())),
        theirs.find_at(hay, at).map(|m| (m.start(), m.end())),
        "find_at {what} at {at}"
    );
    assert_eq!(
        ours.is_match_at(hay, at),
        theirs.is_match_at(hay, at),
        "is_match_at {what} at {at}"
    );
    assert_eq!(
        ours.shortest_match_at(hay, at),
        theirs.shortest_match_at(hay, at),
        "shortest_match_at {what} at {at}"
    );
}

fn agree_stepping(
    ours: &Regex,
    theirs: &regex::bytes::Regex,
    hay: &[u8],
    what: &str,
    mut gap: impl FnMut() -> usize,
) {
    let mut at = 0;
    while at <= hay.len() {
        let found = theirs.find_at(hay, at).map(|m| (m.start(), m.end()));
        assert_eq!(
            ours.find_at(hay, at).map(|m| (m.start(), m.end())),
            found,
            "find_at {what} at {at}"
        );
        let Some((_, end)) = found else {
            break;
        };
        at = end + gap();
    }
}

#[test]
fn searches_that_choose_their_way_at_run_time_agree_with_the_regex_crate_on_mixed_haystacks() {
    let window = super::prefilter::WINDOW;
    let mut seed: u64 = 0x94d0_49bb_1331_11eb;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let cases: [(&str, &[&str]); 11] = [
        ("unsafe|extern", &["unsafe", "extern"]),
        ("TODO|FIXME|XXX", &["TODO", "FIXME", "XXX"]),
        ("fo|ba", &["fo", "ba"]),
        ("i32|u32|f32", &["i32", "u32", "f32"]),
        ("(?i)error", &["error", "Error", "ERROR"]),
        (
            "(?:self|Self|super|crate)::",
            &["self::", "Self::", "super::", "crate::"],
        ),
        ("in|at|on|or", &["in", "at", "on", "or"]),
        (
            "Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday",
            &["Monday", "Friday", "Sunday"],
        ),
        (r"(?:unsafe|extern)\b", &["unsafe", "extern", "externs"]),
        ("(?:fo|ba)[a-z]+", &["fox", "bax", "foo"]),
        (r"(?:in|at|on|or)\b", &["in", "at", "ont", "or"]),
    ];
    for (pattern, words) in cases {
        let ours = Regex::new(pattern).unwrap();
        let theirs = regex::bytes::Regex::new(pattern).unwrap();
        let letters: Vec<u8> = words.concat().bytes().chain(*b" \n").collect();
        for _ in 0..3 {
            let mut hay = Vec::new();
            while hay.len() < 2 * window + 5000 {
                let crowded = next(2) == 0;
                let pieces = 12 + 300 * next(2);
                for _ in 0..=next(400) {
                    if next(pieces) == 0 {
                        hay.extend_from_slice(words[next(words.len())].as_bytes());
                    } else if crowded {
                        hay.extend((0..next(16)).map(|_| letters[next(letters.len())]));
                    } else {
                        hay.resize(hay.len() + next(16), b'.');
                    }
                }
            }
            assert_eq!(
                spans_ours(&ours, &hay),
                spans_theirs(&theirs, &hay),
                "pattern {pattern:?}"
            );
            agree_stepping(&ours, &theirs, &hay, pattern, || next(80));
            for _ in 0..300 {
                agree_at(&ours, &theirs, &hay, next(hay.len() + 1), pattern);
            }
        }
    }
}

#[test]
fn a_dense_search_finds_the_literals_around_the_end_of_a_stretch() {
    use super::prefilter::Prefilter;
    let window = super::prefilter::WINDOW;
    let sample = super::prefilter::SAMPLE;
    let cases = [
        ("unsafe|extern", "efasnu nretxe ", "extern"),
        ("TODO|FIXME|HACK", "ODOT EMXIF KCAH ", "FIXME"),
        ("fo|ba", "of ab ", "ba"),
        ("i32|u32|f32", "23i 23u 23f ", "u32"),
        ("(?i)error", "rorre RORRE ", "ErRoR"),
    ];
    for (pattern, noise, word) in cases {
        let ours = Regex::new(pattern).unwrap();
        assert!(
            matches!(
                &ours.inner.prefilter,
                Some(Prefilter::Rare(rare)) if rare.dense.is_some()
            ),
            "{pattern}"
        );
        let theirs = regex::bytes::Regex::new(pattern).unwrap();
        let len = word.len();
        for back in [len, len - 1, 1, 0] {
            let mut hay: Vec<u8> = noise.bytes().cycle().take(2 * window + 100).collect();
            hay[window + sample..2 * window - 50].fill(b'.');
            let end = hay.len();
            for edge in [sample, window, 2 * window, end - len + back] {
                hay[edge - back..edge - back + len].copy_from_slice(word.as_bytes());
            }
            let what = format!("pattern {pattern:?} back {back}");
            assert_eq!(
                spans_ours(&ours, &hay),
                spans_theirs(&theirs, &hay),
                "{what}"
            );
            for edge in [sample, window, 2 * window] {
                for at in edge - back - 1..=edge - back + 1 {
                    agree_at(&ours, &theirs, &hay, at, &what);
                }
                agree_at(&ours, &theirs, &hay, edge, &what);
            }
            for at in [0, 1, end - len, end - len + 1, end] {
                agree_at(&ours, &theirs, &hay, at, &what);
            }
        }
    }
}

#[test]
fn a_stretch_counted_in_one_haystack_hides_no_literal_of_the_next_haystack_at_its_address() {
    let window = super::prefilter::WINDOW;
    let cases = [
        ("unsafe|extern", "efasnu nretxe ", "unsafe", "extern"),
        ("fo|ba", "of ab ", "fo", "ba"),
        ("in|at|on|or", "ni ta no ro ", "in", "or"),
    ];
    for (pattern, noise, first, second) in cases {
        let ours = Regex::new(pattern).unwrap();
        let theirs = regex::bytes::Regex::new(pattern).unwrap();
        let agree = |hay: &[u8], what: &str| {
            let what = format!("pattern {pattern:?}, {what}");
            assert_eq!(spans_ours(&ours, hay), spans_theirs(&theirs, hay), "{what}");
            agree_stepping(&ours, &theirs, hay, &what, || 0);
        };
        let put = |buf: &mut [u8], at: usize, word: &str| {
            buf[at..at + word.len()].copy_from_slice(word.as_bytes());
        };
        let mut buf: Vec<u8> = noise.bytes().cycle().take(window + 6000).collect();
        for at in (40..3000).step_by(120) {
            put(&mut buf, at, first);
        }
        put(&mut buf, window - 1, second);
        agree(&buf, "crowded");
        buf.fill(b'.');
        put(&mut buf, 100, second);
        put(&mut buf, 2900, first);
        put(&mut buf, window + 5990, second);
        agree(&buf, "sparse at the same address");
        agree(&buf[..3000], "sparse and shorter");
        agree(&buf[..103], "one short line");
        for (slot, byte) in buf.iter_mut().zip(noise.bytes().cycle()) {
            *slot = byte;
        }
        for at in (40..3000).step_by(120) {
            put(&mut buf, at, second);
        }
        put(&mut buf, window + 2090, first);
        agree(&buf, "crowded again");
        agree(&buf[..window + 2100], "crowded and shorter");
        agree(&buf[..2500], "crowded and much shorter");
    }
}

#[test]
fn haystacks_around_the_lengths_at_which_a_search_changes_its_way_agree_with_the_regex_crate() {
    let sample = super::prefilter::SAMPLE;
    let short = super::prefilter::SHORT;
    let cases = [
        ("unsafe|extern", "efasnu nretxe ", "extern"),
        ("fo|ba", "of ab ", "ba"),
        ("in|at|on|or", "ni ta no ro ", "on"),
        (
            "Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday",
            "yadnoM yadirF yadnuS ",
            "Friday",
        ),
    ];
    for (pattern, noise, word) in cases {
        let ours = Regex::new(pattern).unwrap();
        let theirs = regex::bytes::Regex::new(pattern).unwrap();
        for len in [
            short - 1,
            short,
            short + 1,
            sample - 1,
            sample,
            sample + 1,
            2 * sample + 7,
        ] {
            let mut hay: Vec<u8> = noise.bytes().cycle().take(len).collect();
            for at in [len / 2, len - word.len()] {
                hay[at..at + word.len()].copy_from_slice(word.as_bytes());
            }
            let what = format!("pattern {pattern:?} length {len}");
            assert_eq!(
                spans_ours(&ours, &hay),
                spans_theirs(&theirs, &hay),
                "{what}"
            );
            agree_stepping(&ours, &theirs, &hay, &what, || 0);
            for at in [
                0,
                1,
                len / 2,
                len / 2 + 1,
                len.saturating_sub(sample + 1),
                len.saturating_sub(sample),
                len.saturating_sub(sample - 1),
                len.saturating_sub(short + 1),
                len.saturating_sub(short),
                len.saturating_sub(short - 1),
                len - word.len(),
                len - 1,
                len,
            ] {
                agree_at(&ours, &theirs, &hay, at, &what);
            }
        }
    }
}

#[test]
fn haystacks_around_the_length_that_one_pass_compares_agree_with_the_regex_crate() {
    let brief = super::columns::BRIEF;
    let words: &[&[u8]] = &[
        b"error", b"Error", b"ERR", b"warning", b"warn", b"failed", b"fo", b"foo", b"foobar",
        b"ar", b"ring", b"if", b"fn", b"as", b"or", b"ing", b"ete", b"et", b"x", b"e", b"g", b" ",
        b"  ", b"\n", b"\0", b"\0\0\0",
    ];
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    for pattern in [
        "error",
        "fo|ar",
        "if|fn|as|or",
        "error|warning|failed",
        "foo|foobar|ring",
        "(?i)error",
        "(?i)(?:error|warning)",
        "(?:fo|ar)[a-z]*x",
        r"(?:if|fn|as)\s+[a-z]",
        r"(?:error|warning|failed)\s+[a-z]",
        "[a-z]+ing",
        r"\w+ing\b",
        r"^\s*fn",
        r"(?m)^\s*fn",
        "[efg]+x?",
        r"\bfn\b",
        "",
        r"\x00\x00\x00|ete",
        r"(?i)\x00\x00\x00|ete",
        r"(?:\x00\x00\x00|ete)x",
    ] {
        let ours = Regex::new(pattern).unwrap();
        let theirs = regex::bytes::Regex::new(pattern).unwrap();
        for len in (0..=2 * brief + 12).chain([255, 256, 257]) {
            for _ in 0..10 {
                let mut hay = Vec::new();
                while hay.len() < len {
                    hay.extend_from_slice(words[next(words.len())]);
                }
                hay.truncate(len);
                let what = format!(
                    "pattern {pattern:?} hay {:?}",
                    String::from_utf8_lossy(&hay)
                );
                assert_eq!(
                    spans_ours(&ours, &hay),
                    spans_theirs(&theirs, &hay),
                    "{what}"
                );
                for at in [0, next(len + 1), len.saturating_sub(next(brief + 6)), len] {
                    agree_at(&ours, &theirs, &hay, at, &what);
                }
            }
        }
    }
}

#[test]
fn a_search_inside_a_loop_over_the_matches_of_the_same_regex_leaves_the_loop_intact() {
    let hay = b"fn error() { if warning { failed } } // foobar ring, error or warning as if";
    for pattern in [
        "error",
        "if|fn|as|or",
        "error|warning|failed",
        "(?i)(?:error|warning)",
        r"(?:if|fn|as)\s+[a-z]",
        "[a-z]+ing",
        r"\bfn\b",
        "[efg]+x?",
    ] {
        let re = Regex::new(pattern).unwrap();
        let theirs = regex::bytes::Regex::new(pattern).unwrap();
        let mut seen = Vec::new();
        for m in re.find_iter(hay) {
            assert_eq!(
                re.is_match(b"no match here"),
                theirs.is_match(b"no match here")
            );
            assert_eq!(
                re.find(&hay[m.start()..]).map(|m| (m.start(), m.end())),
                Some((0, m.end() - m.start())),
                "{pattern:?}"
            );
            assert_eq!(re.find_iter(hay).count(), theirs.find_iter(hay).count());
            seen.push((m.start(), m.end()));
        }
        assert_eq!(seen, spans_theirs(&theirs, hay), "{pattern:?}");
    }
}

#[derive(Clone, Copy)]
struct SetOptions {
    case_insensitive: bool,
    unicode: bool,
    dot: bool,
    dfa_limit: usize,
}

const SET_DEFAULT: SetOptions = SetOptions {
    case_insensitive: false,
    unicode: true,
    dot: false,
    dfa_limit: 2 * (1 << 20),
};

fn check_set(patterns: &[&str], opts: SetOptions, hays: &[&[u8]]) {
    let ours = RegexSetBuilder::new(patterns)
        .case_insensitive(opts.case_insensitive)
        .unicode(opts.unicode)
        .dot_matches_new_line(opts.dot)
        .dfa_size_limit(opts.dfa_limit)
        .build();
    let theirs = regex::bytes::RegexSetBuilder::new(patterns)
        .case_insensitive(opts.case_insensitive)
        .unicode(opts.unicode)
        .dot_matches_new_line(opts.dot)
        .dfa_size_limit(opts.dfa_limit)
        .build();
    match (theirs, ours) {
        (Ok(t), Ok(o)) => {
            for hay in hays {
                assert_eq!(
                    o.matches(hay).iter().collect::<Vec<_>>(),
                    t.matches(hay).iter().collect::<Vec<_>>(),
                    "set {patterns:?} hay {:?}",
                    String::from_utf8_lossy(hay)
                );
                assert_eq!(
                    o.is_match(hay),
                    t.is_match(hay),
                    "is_match {patterns:?} hay {hay:?}"
                );
            }
        }
        (Err(_), Err(_)) => {}
        (t, o) => panic!("set {patterns:?}: regex {:?} ours {:?}", t.err(), o.err()),
    }
}

const PATHS: &[&[u8]] = &[
    b"",
    b"a",
    b"src/main.rs",
    b"target/debug/build/foo.o",
    b"docs/README.MD",
    b"a/b/c/d/e/f.tar.gz",
    b".gitignore",
    b"node_modules/x/index.js",
    b"logs/2026/app.log",
    b"caf\xc3\xa9/na\xc3\xafve.txt",
    b"\xff\xfe/bad\x80.bin",
    b"line\nbreak.rs",
];

#[test]
fn set_matches_agree_with_the_regex_crate() {
    let sets: &[&[&str]] = &[
        &[],
        &[""],
        &["a", "b", "ab"],
        &[
            r"(?-u)^(?:.*/)?target$",
            r"(?-u)^(?:.*/)?[^/]*\.o$",
            r"(?-u)^logs/.*$",
        ],
        &[r"(?-u)^.*\.rs$", r"(?-u)^src/.*$", r"(?-u)^.*$"],
        &[r"^tmp$", r"^a\.log$", r"^keep\.log$", r"^logs$"],
        &[r".\.rs$", r".\.md$", r".\.gz$", r".\.txt$"],
        &[r"\bnaïve\b", r"\w+\.txt", r"é"],
        &[r"(?m)^break", r"line$", r"(?s)line.break"],
        &[r"\d+", r"[a-z]+/[a-z]+", r"x{2,}", r"(a|b)*c"],
        &[r"\Bb", r"\b{start}d", r"o\b{end}", r"(?i)readme"],
        &["(", "a"],
    ];
    for &set in sets {
        check_set(set, SET_DEFAULT, PATHS);
        check_set(
            set,
            SetOptions {
                case_insensitive: true,
                ..SET_DEFAULT
            },
            PATHS,
        );
        check_set(
            set,
            SetOptions {
                unicode: false,
                ..SET_DEFAULT
            },
            PATHS,
        );
        check_set(
            set,
            SetOptions {
                dot: true,
                ..SET_DEFAULT
            },
            PATHS,
        );
    }
}

#[test]
fn set_matches_agree_when_the_dfa_gives_up() {
    let sets: &[&[&str]] = &[
        &[r"\b\w+\b", r"é\b", r"\Bx"],
        &[
            r"[a-z]{3}\d",
            r"\w{4}/\w",
            r".*\.(?:rs|md|gz)$",
            r"(?:a|b|c|d)+e",
        ],
    ];
    for &set in sets {
        check_set(
            set,
            SetOptions {
                dfa_limit: 0,
                ..SET_DEFAULT
            },
            PATHS,
        );
        check_set(set, SET_DEFAULT, PATHS);
    }
}

#[test]
fn set_reports_a_program_over_the_size_limit() {
    let err = RegexSetBuilder::new([r"\w{100}", "a"])
        .size_limit(1000)
        .build()
        .unwrap_err();
    assert_eq!(err, super::Error::CompiledTooBig(1000));
}

#[test]
fn set_matches_iterate_from_both_ends() {
    let set = RegexSetBuilder::new(["a", "x", "b", "c"]).build().unwrap();
    let found = set.matches(b"cab");
    assert_eq!(found.iter().collect::<Vec<_>>(), vec![0, 2, 3]);
    assert_eq!(found.iter().rev().collect::<Vec<_>>(), vec![3, 2, 0]);
    assert_eq!((&found).into_iter().count(), 3);
    assert!(!RegexSet::empty().is_match(b"anything"));
    assert_eq!(RegexSet::empty().matches(b"").iter().count(), 0);
}

#[test]
fn set_clones_search_from_several_threads() {
    let patterns = [r".\.rs$", r"^src/", r"\d+", r"(?i)readme"];
    let set = RegexSetBuilder::new(patterns).build().unwrap();
    let theirs = regex::bytes::RegexSet::new(patterns).unwrap();
    let expected: Vec<Vec<usize>> = PATHS
        .iter()
        .map(|hay| theirs.matches(hay).iter().collect())
        .collect();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let set = set.clone();
            let expected = &expected;
            scope.spawn(move || {
                for _ in 0..200 {
                    for (hay, want) in PATHS.iter().zip(expected) {
                        assert_eq!(&set.matches(hay).iter().collect::<Vec<_>>(), want);
                        assert_eq!(set.is_match(hay), !want.is_empty());
                    }
                }
            });
        }
    });
}

#[test]
fn two_sets_searched_in_turn_on_one_thread_keep_their_answers() {
    let groups: [&[&str]; 2] = [
        &[r".\.rs$", r"^src/"],
        &[r"\d+", r"(?i)readme", r"o$", r"^logs/.*\.log$"],
    ];
    let ours = groups.map(|patterns| RegexSetBuilder::new(patterns).build().unwrap());
    let theirs = groups.map(|patterns| regex::bytes::RegexSet::new(patterns).unwrap());
    for _ in 0..3 {
        for hay in PATHS {
            for (o, t) in ours.iter().zip(&theirs) {
                assert_eq!(
                    o.matches(hay).iter().collect::<Vec<_>>(),
                    t.matches(hay).iter().collect::<Vec<_>>()
                );
                assert_eq!(o.is_match(hay), t.is_match(hay));
            }
        }
    }
}

#[test]
fn random_sets_agree_with_the_regex_crate() {
    let atoms = [
        "a", "b", "ab", ".", r"\w", r"\d", "[ab]", "[^a]", "^", "$", r"\b", "(?m:^)", "é", "/",
        r"\.", "x",
    ];
    let reps = ["", "*", "+", "?", "{2}", "*?"];
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let hays: &[&[u8]] = &[
        b"ab/ba.aab x\nxa\xc3\xa9b 12",
        b"aaaa/bbbb.abab",
        b"\n\nb a\n",
        b"",
    ];
    for _ in 0..1500 {
        let count = 1 + next(5);
        let end = next(2) == 0;
        let patterns: Vec<String> = (0..count)
            .map(|_| {
                let mut pattern = String::new();
                for _ in 0..=next(3) {
                    pattern.push_str(atoms[next(atoms.len())]);
                    pattern.push_str(reps[next(reps.len())]);
                }
                if end {
                    pattern.push('$');
                }
                pattern
            })
            .collect();
        let set: Vec<&str> = patterns.iter().map(String::as_str).collect();
        check_set(&set, SET_DEFAULT, hays);
    }
}

fn columns_of(re: &Regex) -> Option<&super::columns::Columns> {
    use super::prefilter::{Dense, Prefilter};
    match re.inner.prefilter.as_ref()? {
        Prefilter::Columns(columns) => Some(columns.as_ref()),
        Prefilter::Rare(rare) => match rare.dense.as_ref()? {
            Dense::Columns(columns) => Some(columns.as_ref()),
            Dense::Set(_) => None,
        },
        _ => None,
    }
}

#[test]
fn column_prefilter_agrees_with_the_regex_crate_on_random_haystacks() {
    let alphabet = b"eErRoOfFnNtThHbBaAdDiIlLmMuUwWgG xz\n";
    let mut seed: u64 = 0x5851_f42d_4c95_7f2d;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let cases = [
        ("(?i)fn", 1),
        ("(?i)the", 1),
        ("(?i)error", 1),
        ("fo|ba", 2),
        ("if|fn|as", 3),
        ("if|fn|as|or", 4),
        ("(?i)(?:foo|bar)", 2),
        ("(?i)(?:the|and|for)", 3),
        ("(?i)(?:the|and|for|not)", 4),
        ("(?i)(?:in|at|on|or|be)", 5),
        ("(?i)(?:in|at|on|or|be|if)", 6),
        ("(?i)(?:the|and|for|not|him|let|but)", 7),
        ("in|at|on|or|be|if|to|do", 8),
        ("in|at|on|or|be|if|to|do|of", 9),
        ("in|at|on|or|be|if|to|do|of|as", 10),
        ("(?i)(?:in|at|on|or|be|if|to|do|of|am|we)", 11),
        ("in|at|on|or|be|if|to|do|of|as|we|up", 12),
        ("(?i)(?:error|warning)", 2),
        (
            "Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday",
            5,
        ),
        ("(?:fo|ba)[a-z]+", 2),
        ("(?i)(?:the|and|for) +[a-z]", 3),
        (r"(?:in|at|on|or)\b", 4),
    ];
    for (pattern, terms) in cases {
        let ours = Regex::new(pattern).unwrap();
        let Some(columns) = columns_of(&ours) else {
            panic!("{pattern} has no column prefilter");
        };
        assert_eq!(columns.terms(), terms, "{pattern}");
        let theirs = regex::bytes::Regex::new(pattern).unwrap();
        for round in 0..1500 {
            let len = if round % 64 == 0 {
                2048 + next(4096)
            } else {
                next(700)
            };
            let hay: Vec<u8> = (0..len).map(|_| alphabet[next(alphabet.len())]).collect();
            assert_eq!(
                spans_ours(&ours, &hay),
                spans_theirs(&theirs, &hay),
                "pattern {pattern:?} hay {:?}",
                String::from_utf8_lossy(&hay)
            );
            let at = next(hay.len() + 1);
            assert_eq!(
                ours.find_at(&hay, at).map(|m| (m.start(), m.end())),
                theirs.find_at(&hay, at).map(|m| (m.start(), m.end())),
                "pattern {pattern:?} at {at} hay {:?}",
                String::from_utf8_lossy(&hay)
            );
        }
    }
}

#[test]
fn case_insensitive_alternations_agree_with_the_regex_crate_on_random_haystacks() {
    let words: &[&[u8]] = &[
        b"error",
        b"Warning",
        b"FAILED",
        b"panicked",
        b"timeOut",
        b"get",
        b"Post",
        b"delete",
        b"options",
        b"May",
        b"march",
        b"December",
        b"kiss",
        b"KI\xc5\xbfS",
        b"\xe2\x84\xaaiss",
        b"abcdefghijklmnopqrstuvwxyz",
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0",
        b"abcdefghijklmnopQRSTUVWXYZ1",
        b" ",
        b"\n",
        b"x",
    ];
    let mut seed: u64 = 0x1405_7b7e_f767_814f;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    for pattern in [
        "(?i)(?:error|warning)",
        "(?i)error|(?i)warning|(?i)failed|(?i)panicked|(?i)timeout",
        "(?i)(?:get|post|put|delete|patch|head|options)",
        "January|February|March|April|May|June|July|August|September|October|November|December",
        "(?i)(?:may|march|december)",
        "(?i)kiss",
        "(?i)(?:abcdefghijklmnopqrstuvwxyz0|abcdefghijklmnopqrstuvwxyz1)",
        "abcdefghijklmnopqrstuvwxyz|ABCDEFGHIJKLMNOPQRSTUVWXYZ0|abcdefghijklmnopQRSTUVWXYZ1|kiss|May",
        "error|Error|ERROR|warning",
        "(?i:err)or|(?i:warn)ing",
    ] {
        let ours = Regex::new(pattern).unwrap();
        let theirs = regex::bytes::Regex::new(pattern).unwrap();
        for _ in 0..1500 {
            let mut hay = Vec::new();
            for _ in 0..next(9) {
                hay.extend_from_slice(words[next(words.len())]);
            }
            assert_eq!(
                spans_ours(&ours, &hay),
                spans_theirs(&theirs, &hay),
                "pattern {pattern:?} hay {:?}",
                String::from_utf8_lossy(&hay)
            );
            assert_eq!(
                ours.find_iter(&hay).count(),
                theirs.find_iter(&hay).count(),
                "count {pattern:?} hay {:?}",
                String::from_utf8_lossy(&hay)
            );
        }
    }
}

#[test]
fn an_alternation_of_many_words_is_searched_by_the_starts_of_its_words() {
    let words: Vec<String> = (0..120u8)
        .map(|i| {
            let letter = |k: u8| char::from(b'a' + k % 5);
            format!("{}{}{}x{i}", letter(i), letter(i / 5), letter(i / 25))
        })
        .collect();
    let pattern = words.join("|");
    let ours = Regex::new(&pattern).unwrap();
    assert!(ours.inner.prefilter.is_some());
    let theirs = regex::bytes::Regex::new(&pattern).unwrap();
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let filler = b"abcdex0123456789 ";
    for _ in 0..600 {
        let mut hay = Vec::new();
        for _ in 0..next(12) {
            if next(3) == 0 {
                hay.extend_from_slice(words[next(words.len())].as_bytes());
            } else {
                hay.extend((0..next(9)).map(|_| filler[next(filler.len())]));
            }
        }
        assert_eq!(
            spans_ours(&ours, &hay),
            spans_theirs(&theirs, &hay),
            "hay {:?}",
            String::from_utf8_lossy(&hay)
        );
    }
}

#[test]
fn a_set_of_literals_takes_the_prefilter_that_suits_its_bytes() {
    use super::prefilter::{Dense, Prefilter};
    let prefilter = |pattern: &str| Regex::new(pattern).unwrap().inner.prefilter.clone();
    let dense = |pattern: &str| match prefilter(pattern) {
        Some(Prefilter::Rare(rare)) => rare.dense.clone(),
        other => panic!("{pattern} has {other:?}"),
    };
    assert!(dense("zip|jar").is_none());
    assert!(matches!(dense("unsafe|extern"), Some(Dense::Set(_))));
    assert!(matches!(dense("foo|bar"), Some(Dense::Set(_))));
    assert!(matches!(dense("TODO|FIXME|XXX"), Some(Dense::Set(_))));
    assert!(matches!(dense("fo|ba"), Some(Dense::Columns(_))));
    assert!(matches!(dense("i32|u32|f32"), Some(Dense::Columns(_))));
    assert!(matches!(
        dense("(?:self|Self|super|crate)::"),
        Some(Dense::Columns(_))
    ));
    assert!(matches!(
        dense("(?i)(?:error|warning)"),
        Some(Dense::Columns(_))
    ));
    assert!(matches!(
        prefilter("error|warning|failed"),
        Some(Prefilter::Set(_))
    ));
    assert!(matches!(
        prefilter("in|at|on|or"),
        Some(Prefilter::Columns(_))
    ));
    assert!(matches!(
        prefilter("January|February|March|April|May|June|July|August|September"),
        Some(Prefilter::Columns(_))
    ));
    assert!(matches!(
        prefilter("in|at|on|or|be|if|to|do|of|as|we|up|by"),
        Some(Prefilter::Multi(_))
    ));
}

#[test]
fn a_dense_search_with_fewer_terms_or_literals_takes_a_stretch_over_after_fewer_failed_candidates()
{
    use super::prefilter::{Dense, Prefilter};
    let quota = |pattern: &str| match Regex::new(pattern).unwrap().inner.prefilter.clone() {
        Some(Prefilter::Rare(rare)) => rare.dense.as_ref().map(Dense::quota),
        other => panic!("{pattern} has {other:?}"),
    };
    assert_eq!(quota("zip|jar"), None);
    assert_eq!(quota("i32|u32|f32"), Some(2));
    assert_eq!(quota("fo|ba"), Some(5));
    assert_eq!(quota("foo|bar|baz|qux"), Some(7));
    assert_eq!(quota("GET|POST|PUT|DELETE"), Some(10));
    assert_eq!(quota("unsafe|extern"), Some(10));
    assert_eq!(quota("TODO|FIXME|XXX"), Some(15));
}

#[test]
fn a_thread_keeps_the_caches_of_several_regexes_without_the_shared_pool() {
    let regexes: Vec<Regex> = ["a+", "b+", "c+", r"\w+"]
        .iter()
        .map(|p| Regex::new(p).unwrap())
        .collect();
    for _ in 0..3 {
        for re in &regexes {
            assert!(re.is_match(b"abc"));
        }
    }
    for re in &regexes {
        assert!(re.inner.pool.lock().unwrap().is_empty());
    }
}

#[test]
fn a_thread_keeps_eight_caches_and_returns_the_others_to_the_shared_pool() {
    std::thread::spawn(|| {
        let regexes: Vec<Regex> = (1..=10)
            .map(|n| Regex::new(&format!(r"\w{{{n}}}")).unwrap())
            .collect();
        for _ in 0..3 {
            for re in &regexes {
                assert!(re.is_match(b"aaaaaaaaaa"));
            }
        }
        for (at, re) in regexes.iter().enumerate() {
            assert_eq!(
                re.inner.pool.lock().unwrap().len(),
                usize::from(at >= 8),
                "regex {at}"
            );
        }
    })
    .join()
    .unwrap();
}

#[test]
fn the_slot_of_a_dropped_regex_goes_to_a_regex_that_had_none() {
    std::thread::spawn(|| {
        let mut regexes: Vec<Regex> = (1..=9)
            .map(|n| Regex::new(&format!(r"\w{{{n}}}")).unwrap())
            .collect();
        for re in &regexes {
            assert!(re.is_match(b"aaaaaaaaa"));
        }
        let last = regexes.pop().unwrap();
        assert_eq!(last.inner.pool.lock().unwrap().len(), 1);
        drop(regexes.swap_remove(3));
        assert!(last.is_match(b"aaaaaaaaa"));
        assert!(last.inner.pool.lock().unwrap().is_empty());
        for re in &regexes {
            assert!(re.is_match(b"aaaaaaaaa"));
            assert!(re.inner.pool.lock().unwrap().is_empty());
        }
    })
    .join()
    .unwrap();
}

fn holds_a_cache(re: &Regex) -> bool {
    let key = std::sync::Arc::as_ptr(&re.inner).addr();
    super::LOCAL.with(|slots| slots.borrow().keys.contains(&key))
        || !re.inner.pool.lock().unwrap().is_empty()
}

#[test]
fn a_search_call_on_a_haystack_without_the_first_literal_of_a_match_takes_no_cache() {
    std::thread::spawn(|| {
        for (pattern, literal) in [
            (r"(?:error|warning)\s+\d", &b"an error x"[..]),
            (r"(?:if|fn|as)\s+[a-z]", b"as,"),
            (r"unsafe\s+fn", b"unsafe"),
            (r"[a-z]+ing", b"ing"),
            (r"\w+@\w+", b"@"),
        ] {
            let re = Regex::new(pattern).unwrap();
            assert!(re.inner.prefilter.is_some() || re.inner.split.is_some());
            let hay = b"no match here";
            let mut locs = re.capture_locations();
            assert!(re.find(hay).is_none(), "{pattern:?}");
            assert!(!re.is_match(hay), "{pattern:?}");
            assert!(re.shortest_match(hay).is_none(), "{pattern:?}");
            assert!(re.captures_read(&mut locs, hay).is_none(), "{pattern:?}");
            assert!(re.find_iter(hay).next().is_none(), "{pattern:?}");
            assert!(!holds_a_cache(&re), "{pattern:?}");
            assert!(!re.is_match(literal), "{pattern:?}");
            assert!(holds_a_cache(&re), "{pattern:?}");
        }
    })
    .join()
    .unwrap();
}

#[test]
fn a_pattern_of_literals_alone_is_found_and_iterated_without_a_cache() {
    std::thread::spawn(|| {
        for pattern in ["unsafe", "fo|ar", "if|fn|as|or", "error|warning|failed"] {
            let re = Regex::new(pattern).unwrap();
            let theirs = regex::bytes::Regex::new(pattern).unwrap();
            for hay in [
                &b"fn far() { unsafe { foo() } } // an error or a warning as if"[..],
                b"no match here",
            ] {
                assert_eq!(
                    re.find(hay).map(|m| (m.start(), m.end())),
                    theirs.find(hay).map(|m| (m.start(), m.end())),
                    "{pattern:?}"
                );
                assert_eq!(re.is_match(hay), theirs.is_match(hay), "{pattern:?}");
                assert_eq!(
                    spans_ours(&re, hay),
                    spans_theirs(&theirs, hay),
                    "{pattern:?}"
                );
            }
            assert!(!holds_a_cache(&re), "{pattern:?}");
        }
    })
    .join()
    .unwrap();
}

#[test]
fn ten_sets_searched_in_turn_on_one_thread_keep_their_answers() {
    let patterns = [
        r".\.rs$",
        r"^src/",
        r"\d+",
        r"(?i)readme",
        r"o$",
        r"^logs/.*\.log$",
    ];
    let groups: Vec<[&str; 2]> = (0..10)
        .map(|n| [patterns[n % 6], patterns[(n + 1) % 6]])
        .collect();
    let ours: Vec<RegexSet> = groups
        .iter()
        .map(|group| RegexSetBuilder::new(group).build().unwrap())
        .collect();
    let theirs: Vec<regex::bytes::RegexSet> = groups
        .iter()
        .map(|group| regex::bytes::RegexSet::new(group).unwrap())
        .collect();
    for _ in 0..3 {
        for hay in PATHS {
            for (o, t) in ours.iter().zip(&theirs) {
                assert_eq!(
                    o.matches(hay).iter().collect::<Vec<_>>(),
                    t.matches(hay).iter().collect::<Vec<_>>()
                );
                assert_eq!(o.is_match(hay), t.is_match(hay));
            }
        }
    }
}

#[test]
fn unicode_properties_agree_with_the_regex_crate_on_code_points_older_than_unicode_17() {
    let all: String = (0..=0x1_ffff)
        .chain(0xe_0000..=0xe_0fff)
        .filter_map(char::from_u32)
        .collect();
    let hay: Vec<u8> = regex::bytes::Regex::new(r"\p{age=16.0}+")
        .unwrap()
        .find_iter(all.as_bytes())
        .flat_map(|m| m.as_bytes().to_vec())
        .collect();
    for name in [
        "age=1.1",
        "age=6.0",
        "age=v12_1",
        "Age=16.0",
        "wb=Extend",
        "Word_Break=Katakana",
        "wb=MidNumLet",
        "wb=Numeric",
        "wb=Hebrew_Letter",
        "wb=ExtendNumLet",
        "sb=Upper",
        "Sentence_Break=STerm",
        "sb=Numeric",
        "sb=Close",
        "sb=ATerm",
        "gcb=Extend",
        "gcb=SpacingMark",
        "Grapheme_Cluster_Break=L",
        "gcb=ZWJ",
        "gcb=Regional_Indicator",
        "gcb=LVT",
        "Bidi_Mirrored",
        "Bidi_M",
        "Hyphen",
        "Other_Alphabetic",
        "OAlpha",
        "Other_Default_Ignorable_Code_Point",
        "ODI",
        "Other_Grapheme_Extend",
        "OGr_Ext",
        "Other_ID_Continue",
        "OIDC",
        "Other_ID_Start",
        "OIDS",
        "Other_Lowercase",
        "OLower",
        "Other_Math",
        "OMath",
        "Other_Uppercase",
        "OUpper",
        "cntrl",
        "digit",
        "punct",
        "Combining_Mark",
        "gc=any",
        "any",
        "assigned",
        "ascii",
        "Greek",
        "Hiragana",
        "sc=Han",
        "scx=Common",
        "scx=Zyyy",
        "scx=Hira",
        "isGreek",
        "is_greek",
        "Is Lu",
        "IsAlphabetic",
        "Gr\u{e9}ek",
        "Word-Break=Mid_Letter",
        "cf",
        "sc",
    ] {
        for pattern in [format!(r"\p{{{name}}}"), format!(r"\P{{{name}}}")] {
            assert_eq!(
                spans_ours(&Regex::new(&pattern).unwrap(), &hay),
                spans_theirs(&regex::bytes::Regex::new(&pattern).unwrap(), &hay),
                "pattern {pattern:?}"
            );
        }
    }
}

#[test]
fn unicode_property_names_are_rejected_as_by_the_regex_crate() {
    for name in [
        "age",
        "gc",
        "gcb",
        "sb",
        "wb",
        "script",
        "scx",
        "isc",
        "is_c",
        "isC",
        "age=unassigned",
        "age=4.2",
        "wb=other",
        "gcb=E_Base",
        "gcb=eb",
        "alpha=yes",
        "Bidi_M=y",
        "blk=Basic_Latin",
        "sc=any",
        "scx=Lu",
        "gc=Greek",
        "Other_Lowercas",
    ] {
        let pattern = format!(r"\p{{{name}}}");
        assert!(
            regex::bytes::Regex::new(&pattern).is_err(),
            "regex accepts {pattern:?}"
        );
        assert!(Regex::new(&pattern).is_err(), "hc-re accepts {pattern:?}");
    }
}

#[test]
fn age_names_the_code_points_that_unicode_17_added() {
    let old = Regex::new(r"\p{age=16.0}").unwrap();
    let new = Regex::new(r"\p{age=17.0}").unwrap();
    assert!(old.is_match("\u{20c0}".as_bytes()));
    assert!(new.is_match("\u{20c0}".as_bytes()));
    assert!(!old.is_match("\u{20c1}".as_bytes()));
    assert!(new.is_match("\u{20c1}".as_bytes()));
    assert!(!old.is_match("\u{20c2}".as_bytes()));
    assert!(!new.is_match("\u{20c2}".as_bytes()));
    let all: String = (0..=0x10_ffff).filter_map(char::from_u32).collect();
    assert_eq!(
        Regex::new(r"[\p{age=17.0}&&\P{age=16.0}]")
            .unwrap()
            .find_iter(all.as_bytes())
            .count(),
        4803
    );
}
