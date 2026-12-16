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
