use hc_roots::{Anchor, TLS_SERVER_ROOTS};
use std::collections::HashSet;

fn elements(mut der: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    let mut out = Vec::new();
    while let [tag, first, rest @ ..] = der {
        let (len, rest) = if *first < 0x80 {
            (usize::from(*first), rest)
        } else {
            let count = usize::from(first & 0x7f);
            let (digits, rest) = rest.split_at_checked(count)?;
            let len = digits
                .iter()
                .fold(0usize, |acc, &b| (acc << 8) | usize::from(b));
            (len, rest)
        };
        let (value, rest) = rest.split_at_checked(len)?;
        out.push((*tag, value));
        der = rest;
    }
    der.is_empty().then_some(out)
}

fn roots() -> Vec<Anchor> {
    TLS_SERVER_ROOTS.to_vec()
}

fn find(name: &[u8]) -> Vec<Anchor> {
    roots()
        .into_iter()
        .filter(|anchor| anchor.subject.windows(name.len()).any(|w| w == name))
        .collect()
}

#[test]
fn tls_server_roots_holds_the_112_roots_trusted_for_websites() {
    assert_eq!(TLS_SERVER_ROOTS.len(), 112);
}

#[test]
fn every_subject_is_a_sequence_of_relative_distinguished_names() {
    for anchor in roots() {
        let rdns = elements(anchor.subject).expect("subject is DER");
        assert!(!rdns.is_empty());
        for (tag, rdn) in rdns {
            assert_eq!(tag, 0x31);
            let attributes = elements(rdn).expect("relative distinguished name is DER");
            assert!(attributes.iter().all(|&(tag, _)| tag == 0x30));
        }
    }
}

#[test]
fn every_public_key_is_an_algorithm_and_a_bit_string() {
    for anchor in roots() {
        let parts = elements(anchor.subject_public_key_info).expect("key is DER");
        let tags: Vec<u8> = parts.iter().map(|&(tag, _)| tag).collect();
        assert_eq!(tags, [0x30, 0x03]);
        assert_eq!(parts[1].1.first(), Some(&0));
    }
}

#[test]
fn every_subject_and_public_key_appears_once() {
    let subjects: HashSet<&[u8]> = roots().iter().map(|a| a.subject).collect();
    let keys: HashSet<&[u8]> = roots().iter().map(|a| a.subject_public_key_info).collect();
    assert_eq!(subjects.len(), 112);
    assert_eq!(keys.len(), 112);
}

#[test]
fn only_the_tubitak_root_is_constrained_to_names_under_tr() {
    let constrained: Vec<Anchor> = roots()
        .into_iter()
        .filter(|anchor| anchor.name_constraints.is_some())
        .collect();
    assert_eq!(constrained.len(), 1);
    assert_eq!(
        constrained[0].name_constraints,
        Some(&b"\xa0\x07\x30\x05\x82\x03.tr"[..])
    );
    assert_eq!(find(b"TUBITAK Kamu SM SSL Kok Sertifikasi"), constrained);
}

#[test]
fn isrg_root_x1_holds_its_rsa_key() {
    let found = find(b"ISRG Root X1");
    assert_eq!(found.len(), 1);
    let parts = elements(found[0].subject_public_key_info).expect("key is DER");
    assert_eq!(
        parts[0].1,
        b"\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x01\x01\x05\x00"
    );
    assert_eq!(parts[1].1.len(), 527);
}

#[test]
fn isrg_root_x2_holds_its_p384_key() {
    let found = find(b"ISRG Root X2");
    assert_eq!(found.len(), 1);
    let parts = elements(found[0].subject_public_key_info).expect("key is DER");
    assert_eq!(
        parts[0].1,
        b"\x06\x07\x2a\x86\x48\xce\x3d\x02\x01\x06\x05\x2b\x81\x04\x00\x22"
    );
    assert_eq!(parts[1].1.len(), 98);
    assert_eq!(parts[1].1[1], 0x04);
}
