use crate::encode::tlv;

fn elements(mut der: &[u8]) -> Vec<Vec<u8>> {
    let mut elements = Vec::new();
    while !der.is_empty() {
        let (header, length) = match der[1] {
            0x81 => (3, usize::from(der[2])),
            0x82 => (4, usize::from(der[2]) << 8 | usize::from(der[3])),
            short => (2, usize::from(short)),
        };
        let (element, rest) = der.split_at(header + length);
        elements.push(element.to_vec());
        der = rest;
    }
    elements
}

fn contents(element: &[u8]) -> &[u8] {
    match element[1] {
        0x81 => &element[3..],
        0x82 => &element[4..],
        _ => &element[2..],
    }
}

#[must_use]
pub fn rebuild(certificate: &[u8], edit: impl FnOnce(&mut Vec<Vec<u8>>)) -> Vec<u8> {
    let mut parts = elements(contents(certificate));
    let mut fields = elements(contents(&parts[0]));
    edit(&mut fields);
    parts[0] = tlv(0x30, &fields.concat());
    tlv(0x30, &parts.concat())
}
