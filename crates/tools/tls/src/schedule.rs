use std::hint::black_box;

use hc_tls_provider::digest::HashAlg;
use hc_tls_provider::hmac;

fn wipe_secret(bytes: &mut [u8]) {
    bytes.fill(0);
    black_box(bytes);
}

pub fn expand_label(
    alg: HashAlg,
    secret: &[u8],
    label: &[u8],
    context: &[u8],
    len: usize,
) -> Vec<u8> {
    let length = u16::try_from(len).unwrap_or(u16::MAX).to_be_bytes();
    let label_len = [u8::try_from(6 + label.len()).unwrap_or(u8::MAX)];
    let context_len = [u8::try_from(context.len()).unwrap_or(u8::MAX)];
    hmac::hkdf_expand(
        alg,
        secret,
        &[&length, &label_len, b"tls13 ", label, &context_len, context],
        len,
    )
}

pub fn derive_secret(alg: HashAlg, secret: &[u8], label: &[u8], hash: &[u8]) -> Vec<u8> {
    expand_label(alg, secret, label, hash, alg.output_len())
}

pub fn empty_hash(alg: HashAlg) -> Vec<u8> {
    alg.digest(&[])
}

pub fn prf(alg: HashAlg, secret: &[u8], label: &[u8], seed: &[&[u8]], len: usize) -> Vec<u8> {
    let mut parts = Vec::with_capacity(seed.len() + 1);
    parts.push(label);
    parts.extend_from_slice(seed);
    let mut a = hmac::sign(alg, secret, &parts);
    let mut out = Vec::with_capacity(len + alg.output_len());
    while out.len() < len {
        let mut block_parts = Vec::with_capacity(parts.len() + 1);
        block_parts.push(a.as_slice());
        block_parts.extend_from_slice(&parts);
        out.extend_from_slice(&hmac::sign(alg, secret, &block_parts));
        a = hmac::sign(alg, secret, &[&a]);
    }
    if let Some(tail) = out.get_mut(len..) {
        wipe_secret(tail);
    }
    out.truncate(len);
    wipe_secret(&mut a);
    out
}

pub struct TrafficKeys {
    pub key: Vec<u8>,
    pub iv: [u8; 12],
}

pub fn traffic_keys(alg: HashAlg, secret: &[u8], key_len: usize) -> TrafficKeys {
    let key = expand_label(alg, secret, b"key", &[], key_len);
    let iv = expand_label(alg, secret, b"iv", &[], 12);
    TrafficKeys {
        key,
        iv: std::array::from_fn(|i| iv[i]),
    }
}

#[cfg(test)]
mod tests {
    use super::{prf, wipe_secret};
    use hc_tls_provider::digest::HashAlg;

    #[test]
    fn wipe_secret_overwrites_bytes() {
        let mut bytes = [0xA5u8; 64];
        wipe_secret(&mut bytes);
        assert_eq!(bytes, [0; 64]);
    }

    #[test]
    fn prf_keeps_its_okm() {
        let short = prf(HashAlg::Sha256, b"secret", b"label", &[b"seed"], 42);
        let long = prf(HashAlg::Sha256, b"secret", b"label", &[b"seed"], 96);
        assert_eq!(short.len(), 42);
        assert_eq!(long.len(), 96);
        assert_eq!(&long[..42], short.as_slice());
    }
}
