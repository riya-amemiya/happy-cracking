use std::hint::black_box;

use sha2::{Digest, Sha256, Sha384, Sha512};

use crate::digest::HashAlg;

fn wipe_secret(bytes: &mut [u8]) {
    bytes.fill(0);
    black_box(bytes);
}

fn run<D: Digest, const BLOCK: usize>(key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        let digest = D::digest(key);
        block[..digest.len()].copy_from_slice(&digest);
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = D::new();
    inner.update(block.map(|b| b ^ 0x36));
    for part in parts {
        inner.update(part);
    }
    let mut outer = D::new();
    outer.update(block.map(|b| b ^ 0x5c));
    wipe_secret(&mut block);
    outer.update(inner.finalize());
    outer.finalize().to_vec()
}

#[must_use]
pub fn sign(alg: HashAlg, key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    match alg {
        HashAlg::Sha256 => run::<Sha256, 64>(key, parts),
        HashAlg::Sha384 => run::<Sha384, 128>(key, parts),
        HashAlg::Sha512 => run::<Sha512, 128>(key, parts),
    }
}

#[must_use]
pub fn hkdf_extract(alg: HashAlg, salt: &[u8], ikm: &[u8]) -> Vec<u8> {
    sign(alg, salt, &[ikm])
}

#[must_use]
pub fn hkdf_expand(alg: HashAlg, prk: &[u8], info: &[&[u8]], len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len + alg.output_len());
    let mut previous = Vec::new();
    let mut counter = 1u8;
    while out.len() < len {
        let mut parts = Vec::with_capacity(info.len() + 2);
        parts.push(previous.as_slice());
        parts.extend_from_slice(info);
        let count = [counter];
        parts.push(&count);
        let block = sign(alg, prk, &parts);
        out.extend_from_slice(&block);
        previous = block;
        counter = counter.wrapping_add(1);
    }
    out.truncate(len);
    out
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
    fn wipe_secret_overwrites_a_sha384_block() {
        let mut bytes = [0x5Au8; 128];
        wipe_secret(&mut bytes);
        assert!(bytes.iter().all(|&b| b == 0));
    }
}
