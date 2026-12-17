#[must_use]
pub fn tlv(tag: u8, contents: &[u8]) -> Vec<u8> {
    let length = contents.len();
    let mut der = vec![tag];
    if length < 0x80 {
        der.push(length as u8);
    } else if length < 0x100 {
        der.extend([0x81, length as u8]);
    } else {
        der.extend([0x82, (length >> 8) as u8, length as u8]);
    }
    der.extend_from_slice(contents);
    der
}
