use std::hint::black_box;

use crate::chacha20::ChaCha20;
use crate::poly1305::Poly1305;

pub const TAG: usize = 16;

fn start(key: &[u8; 32], nonce: &[u8; 12], ad: &[u8]) -> (ChaCha20, Poly1305) {
    let chacha = ChaCha20::new(key, nonce);
    let block = chacha.block(0);
    let (halves, _) = block.as_chunks::<32>();
    let mut poly = Poly1305::new(&halves[0]);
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
