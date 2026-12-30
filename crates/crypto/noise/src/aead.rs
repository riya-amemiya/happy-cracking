use std::hint::black_box;

use crate::chacha20::ChaCha20;
use crate::poly1305::Poly1305;

pub const TAG: usize = 16;

fn wipe_secret(bytes: &mut [u8]) {
    bytes.fill(0);
    black_box(bytes);
}

fn start(key: &[u8; 32], nonce: &[u8; 12], ad: &[u8]) -> (ChaCha20, Poly1305) {
    let chacha = ChaCha20::new(key, nonce);
    let mut block = chacha.block(0);
    let mut poly = {
        let (halves, _) = block.as_chunks::<32>();
        Poly1305::new(&halves[0])
    };
    wipe_secret(&mut block);
    poly.update_padded(ad);
    (chacha, poly)
}

fn tag(mut poly: Poly1305, ad: usize, text: &[u8]) -> [u8; TAG] {
    poly.update_padded(text);
    let mut lengths = [0; 16];
    lengths[..8].copy_from_slice(&(ad as u64).to_le_bytes());
    lengths[8..].copy_from_slice(&(text.len() as u64).to_le_bytes());
    poly.update_padded(&lengths);
    poly.finalize()
}

fn equal(a: &[u8; TAG], b: &[u8; TAG]) -> bool {
    black_box(a.iter().zip(b).fold(0, |acc, (x, y)| acc | (x ^ y))) == 0
}

#[must_use]
pub fn seal(
    key: &[u8; 32],
    nonce: &[u8; 12],
    ad: &[u8],
    plain: &[u8],
    out: &mut [u8],
) -> Option<usize> {
    let length = plain.len() + TAG;
    let (text, rest) = out.get_mut(..length)?.split_at_mut(plain.len());
    let (chacha, poly) = start(key, nonce, ad);
    chacha.xor(1, plain, text);
    rest.copy_from_slice(&tag(poly, ad.len(), text));
    Some(length)
}

#[must_use]
pub fn open(
    key: &[u8; 32],
    nonce: &[u8; 12],
    ad: &[u8],
    sealed: &[u8],
    out: &mut [u8],
) -> Option<usize> {
    let (text, expected) = sealed.split_last_chunk::<TAG>()?;
    let target = out.get_mut(..text.len())?;
    let (chacha, poly) = start(key, nonce, ad);
    if !equal(&tag(poly, ad.len(), text), expected) {
        return None;
    }
    chacha.xor(1, text, target);
    Some(text.len())
}

#[must_use]
pub fn seal_in_place(key: &[u8; 32], nonce: &[u8; 12], ad: &[u8], data: &mut [u8]) -> [u8; TAG] {
    let (chacha, poly) = start(key, nonce, ad);
    chacha.apply(1, data);
    tag(poly, ad.len(), data)
}

#[must_use]
pub fn open_in_place(
    key: &[u8; 32],
    nonce: &[u8; 12],
    ad: &[u8],
    data: &mut [u8],
    expected: &[u8; TAG],
) -> bool {
    let (chacha, poly) = start(key, nonce, ad);
    if !equal(&tag(poly, ad.len(), data), expected) {
        return false;
    }
    chacha.apply(1, data);
    true
}

#[cfg(test)]
mod tests {
    use super::wipe_secret;

    #[test]
    fn wipe_secret_overwrites_bytes() {
        let mut bytes = [0xA5u8; 64];
        wipe_secret(&mut bytes);
        assert_eq!(bytes, [0; 64]);
    }

    #[test]
    fn wipe_secret_overwrites_a_filled_key() {
        let mut bytes = [0x5Au8; 32];
        wipe_secret(&mut bytes);
        assert!(bytes.iter().all(|&byte| byte == 0));
    }

    #[test]
    fn start_keeps_its_cipher_and_poly() {
        let key = [0xA5u8; 32];
        let nonce: [u8; 12] = hc_encoding::hex::decode_hex("070000004041424344454647")
            .unwrap()
            .try_into()
            .unwrap();
        let (chacha, poly) = super::start(&key, &nonce, b"");
        let mut data = [0u8; 64];
        chacha.apply(1, &mut data);
        assert_eq!(data, crate::chacha20::ChaCha20::new(&key, &nonce).block(1));
        let block = crate::chacha20::ChaCha20::new(&key, &nonce).block(0);
        let (halves, _) = block.as_chunks::<32>();
        let mut expected = crate::poly1305::Poly1305::new(&halves[0]);
        expected.update_padded(b"");
        assert_eq!(poly.finalize(), expected.finalize());
    }
}
