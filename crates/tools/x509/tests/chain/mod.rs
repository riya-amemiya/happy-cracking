use hc_x509::Anchor;

use crate::common::fixture;

pub const NOW: u64 = 1_767_225_600;

fn split(der: &'static [u8]) -> (&'static [u8], &'static [u8]) {
    let (header, length) = match der[1] {
        0x81 => (3, usize::from(der[2])),
        0x82 => (4, usize::from(der[2]) << 8 | usize::from(der[3])),
        short => (2, usize::from(short)),
    };
    der[header..].split_at(length)
}

#[must_use]
pub fn anchor(name: &str) -> Anchor {
    let (certificate, _) = split(fixture(name));
    let (mut tbs, _) = split(certificate);
    let mut fields = Vec::new();
    while !tbs.is_empty() {
        let (value, rest) = split(tbs);
        fields.push(value);
        tbs = rest;
    }
    Anchor {
        subject: fields[5],
        subject_public_key_info: fields[6],
        name_constraints: None,
    }
}
