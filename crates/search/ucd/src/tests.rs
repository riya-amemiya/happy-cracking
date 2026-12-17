use super::*;

fn parts(c: u32) -> Option<Vec<u32>> {
    decompose(c).map(|d| d.as_slice().to_vec())
}

#[test]
fn decompose_returns_the_full_canonical_decomposition() {
    assert_eq!(parts(0xc5), Some(vec![0x41, 0x30a]));
    assert_eq!(parts(0x1e69), Some(vec![0x73, 0x323, 0x307]));
    assert_eq!(parts(0x1f82), Some(vec![0x3b1, 0x313, 0x300, 0x345]));
}

#[test]
fn decompose_follows_singletons_to_their_end() {
    assert_eq!(parts(0x2126), Some(vec![0x3a9]));
    assert_eq!(parts(0x212b), Some(vec![0x41, 0x30a]));
}

#[test]
fn decompose_splits_hangul_syllables_into_jamo() {
    assert_eq!(parts(0xac00), Some(vec![0x1100, 0x1161]));
    assert_eq!(parts(0xac01), Some(vec![0x1100, 0x1161, 0x11a8]));
    assert_eq!(parts(0xd7a3), Some(vec![0x1112, 0x1175, 0x11c2]));
}

#[test]
fn decompose_returns_none_without_a_canonical_decomposition() {
    assert_eq!(parts(0x61), None);
    assert_eq!(parts(0xabff), None);
    assert_eq!(parts(0xd7a4), None);
    assert_eq!(parts(0xfb01), None);
    assert_eq!(parts(MAX_UNICODE + 1), None);
}

#[test]
fn compose_returns_primary_composites() {
    assert_eq!(compose(0x41, 0x30a), Some(0xc5));
    assert_eq!(compose(0x3b1, 0x313), Some(0x1f00));
    assert_eq!(compose(0x1f00, 0x300), Some(0x1f02));
    assert_eq!(compose(0x3c, 0x338), Some(0x226e));
}

#[test]
fn compose_skips_composition_exclusions() {
    assert_eq!(compose(0x915, 0x93c), None);
    assert_eq!(compose(0x308, 0x301), None);
    assert_eq!(compose(0x5d9, 0x5b4), None);
}

#[test]
fn compose_joins_hangul_jamo() {
    assert_eq!(compose(0x1100, 0x1161), Some(0xac00));
    assert_eq!(compose(0x1112, 0x1175), Some(0xd788));
    assert_eq!(compose(0xac00, 0x11a8), Some(0xac01));
    assert_eq!(compose(0xd788, 0x11c2), Some(0xd7a3));
}

#[test]
fn compose_refuses_hangul_pairs_outside_the_jamo_ranges() {
    assert_eq!(compose(0x1113, 0x1161), None);
    assert_eq!(compose(0x1100, 0x1176), None);
    assert_eq!(compose(0xac00, 0x11a7), None);
    assert_eq!(compose(0xac00, 0x11c3), None);
    assert_eq!(compose(0xac01, 0x11a8), None);
    assert_eq!(compose(0xac00, 0x1161), None);
}

#[test]
fn compose_returns_none_for_unrelated_pairs() {
    assert_eq!(compose(0x41, 0x42), None);
    assert_eq!(compose(0, 0), None);
    assert_eq!(compose(MAX_UNICODE, MAX_UNICODE), None);
}

#[test]
fn every_composite_decomposes_back_to_its_pair() {
    for &(a, b, c) in t::COMPOSITION {
        let mut expected = parts(a).unwrap_or_else(|| vec![a]);
        expected.extend(parts(b).unwrap_or_else(|| vec![b]));
        assert_eq!(parts(c), Some(expected), "{c:#x}");
    }
}

#[test]
fn normalization_tables_are_sorted() {
    assert!(t::DECOMPOSITION.windows(2).all(|w| w[0].0 < w[1].0));
    assert!(
        t::COMPOSITION
            .windows(2)
            .all(|w| (w[0].0, w[0].1) < (w[1].0, w[1].1))
    );
}

#[test]
fn decompose_finds_every_row_of_its_table() {
    for &(c, start, len) in t::DECOMPOSITION {
        let start = usize::from(start);
        assert_eq!(
            parts(c).as_deref(),
            Some(&t::DECOMPOSITION_PARTS[start..start + usize::from(len)]),
            "{c:#x}"
        );
    }
}

#[test]
fn decompose_returns_none_for_every_code_point_outside_its_table_and_the_hangul_syllables() {
    let mapped: std::collections::HashSet<u32> = t::DECOMPOSITION.iter().map(|r| r.0).collect();
    for c in (0..=MAX_UNICODE).filter(|c| !mapped.contains(c)) {
        assert_eq!(
            decompose(c).is_some(),
            (S_BASE..S_BASE + S_COUNT).contains(&c),
            "{c:#x}"
        );
    }
}

#[test]
fn parts_of_a_decomposition_have_no_decomposition() {
    assert!(
        t::DECOMPOSITION_PARTS
            .iter()
            .all(|&p| decompose(p).is_none())
    );
}

#[test]
fn compose_finds_every_row_of_its_table() {
    for &(a, b, c) in t::COMPOSITION {
        assert_eq!(compose(a, b), Some(c), "{a:#x} {b:#x}");
    }
}

#[test]
fn compose_returns_none_for_every_pair_of_its_code_points_outside_its_table() {
    let rows: std::collections::HashMap<(u32, u32), u32> =
        t::COMPOSITION.iter().map(|r| ((r.0, r.1), r.2)).collect();
    let firsts: std::collections::BTreeSet<u32> = t::COMPOSITION.iter().map(|r| r.0).collect();
    let seconds: std::collections::BTreeSet<u32> = t::COMPOSITION.iter().map(|r| r.1).collect();
    for &a in &firsts {
        for &b in &seconds {
            assert_eq!(compose(a, b), rows.get(&(a, b)).copied(), "{a:#x} {b:#x}");
        }
    }
}

#[test]
fn nfc_keeps_empty_and_ascii_text() {
    assert_eq!(nfc(""), "");
    assert_eq!(nfc("flag{plain}"), "flag{plain}");
}

#[test]
fn nfc_keeps_composed_text() {
    assert_eq!(nfc("r\u{e9}sum\u{e9}"), "r\u{e9}sum\u{e9}");
    assert_eq!(nfc("\u{30c9}\u{30ad}\u{d55c}"), "\u{30c9}\u{30ad}\u{d55c}");
}

#[test]
fn nfc_composes_a_base_and_its_marks() {
    assert_eq!(nfc("e\u{301}"), "\u{e9}");
    assert_eq!(nfc("\u{304b}\u{3099}"), "\u{304c}");
    assert_eq!(nfc("a\u{323}\u{302}"), "\u{1ead}");
}

#[test]
fn nfc_reorders_marks_by_combining_class() {
    assert_eq!(nfc("a\u{302}\u{323}"), "\u{1ead}");
    assert_eq!(nfc("\u{e9}\u{323}"), "\u{1eb9}\u{301}");
}

#[test]
fn nfc_leaves_a_mark_behind_a_mark_of_the_same_class() {
    assert_eq!(nfc("a\u{305}\u{301}"), "a\u{305}\u{301}");
}

#[test]
fn nfc_orders_a_long_run_of_marks() {
    let input = format!("a{}{}", "\u{301}".repeat(50_000), "\u{323}".repeat(50_000));
    let output = format!(
        "\u{1ea1}{}{}",
        "\u{323}".repeat(49_999),
        "\u{301}".repeat(50_000)
    );
    assert_eq!(nfc(&input), output);
}

#[test]
fn nfc_keeps_a_leading_mark() {
    assert_eq!(nfc("\u{301}a"), "\u{301}a");
    assert_eq!(nfc("\u{301}\u{323}a"), "\u{323}\u{301}a");
}

#[test]
fn nfc_decomposes_a_mark_that_has_a_decomposition() {
    assert_eq!(nfc("\u{340}"), "\u{300}");
    assert_eq!(nfc("u\u{344}"), "\u{1d8}");
}

#[test]
fn nfc_joins_hangul_jamo() {
    assert_eq!(nfc("\u{1112}\u{1161}\u{11ab}"), "\u{d55c}");
    assert_eq!(nfc("\u{ac00}\u{11a8}"), "\u{ac01}");
}

#[test]
fn nfc_keeps_a_hangul_syllable_that_joins_nothing_after_it() {
    assert_eq!(nfc("\u{ac01}\u{11a8}"), "\u{ac01}\u{11a8}");
    assert_eq!(nfc("\u{ac00}\u{1161}"), "\u{ac00}\u{1161}");
    assert_eq!(nfc("\u{ac00}\u{301}"), "\u{ac00}\u{301}");
}

#[test]
fn nfc_replaces_singletons_and_composition_exclusions() {
    assert_eq!(nfc("\u{2126}"), "\u{3a9}");
    assert_eq!(nfc("\u{958}"), "\u{915}\u{93c}");
    assert_eq!(nfc("\u{f900}\u{f901}"), "\u{8c48}\u{66f4}");
}

#[test]
fn nfc_joins_starters_that_follow_each_other() {
    assert_eq!(nfc("\u{9c7}\u{9be}"), "\u{9cb}");
    assert_eq!(nfc("\u{cc6}\u{cc2}\u{cd5}"), "\u{ccb}");
    assert_eq!(nfc("\u{1611e}\u{16123}"), "\u{16126}");
}

#[test]
fn nfc_does_not_join_a_starter_across_a_mark() {
    assert_eq!(nfc("\u{9c7}\u{9bc}\u{9be}"), "\u{9c7}\u{9bc}\u{9be}");
}

#[test]
fn nfc_class_is_zero_below_the_first_code_point_with_a_decomposition() {
    let block = &t::NFC_CLASS_BLOCKS[usize::from(t::NFC_CLASS_INDEX[0])];
    assert!(block[..0xc0].iter().all(|&v| v == 0));
    assert_eq!(nfc_class(0xc0), NFC_SPLIT);
}

#[test]
fn nfc_class_tells_the_rows_of_the_decomposition_table_apart() {
    let mapped: std::collections::HashSet<u32> = t::DECOMPOSITION.iter().map(|r| r.0).collect();
    for c in 0..=MAX_UNICODE {
        assert_eq!(
            mapped.contains(&c),
            matches!(nfc_class(c), NFC_SPLIT | NFC_LOOKUP),
            "{c:#x}"
        );
    }
}

#[test]
fn code_points_that_nfc_tries_to_join_to_a_starter_are_second_code_points_or_jamo() {
    let seconds: std::collections::HashSet<u32> = t::COMPOSITION.iter().map(|r| r.1).collect();
    for c in (0..=MAX_UNICODE).filter(|&c| nfc_class(c) == NFC_JOINS) {
        assert!(
            seconds.contains(&c)
                || (V_BASE..V_BASE + V_COUNT).contains(&c)
                || (T_BASE + 1..T_BASE + T_COUNT).contains(&c),
            "{c:#x}"
        );
    }
}

#[test]
fn code_points_that_nfc_holds_are_starters_that_join_nothing_before_them() {
    let seconds: std::collections::HashSet<u32> = t::COMPOSITION.iter().map(|r| r.1).collect();
    for c in (0..=MAX_UNICODE).filter(|&c| matches!(nfc_class(c), 0 | NFC_SPLIT)) {
        let head = decompose(c).map_or(c, |d| d.as_slice()[0]);
        assert_eq!(nfc_class(head), 0, "{c:#x}");
        assert!(!seconds.contains(&c) && !seconds.contains(&head), "{c:#x}");
        assert!(
            !(V_BASE..V_BASE + V_COUNT).contains(&head)
                && !(T_BASE + 1..T_BASE + T_COUNT).contains(&head),
            "{c:#x}"
        );
    }
}

#[test]
fn nfc_of_one_code_point_that_it_holds_is_that_code_point() {
    for ch in (0..=MAX_UNICODE)
        .filter(|&c| matches!(nfc_class(c), 0 | NFC_SPLIT))
        .filter_map(char::from_u32)
    {
        let mut text = Composer {
            out: String::new(),
            starter: None,
            marks: Vec::new(),
        };
        text.push(u32::from(ch), nfc_class(u32::from(ch)));
        text.write();
        assert_eq!(text.out, ch.to_string(), "{:#x}", u32::from(ch));
    }
}
