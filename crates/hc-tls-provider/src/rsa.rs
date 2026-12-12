use num_bigint::BigUint;

use crate::der;
use crate::digest::HashAlg;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Padding {
    Pkcs1,
    Pss,
}

const MIN_BITS: u64 = 2048;
const MAX_BITS: u64 = 8192;

struct PublicKey {
    n: BigUint,
    e: BigUint,
}

fn parse_public_key(der_bytes: &[u8]) -> Option<PublicKey> {
    let mut seq = der::sequence(der_bytes)?;
    let n = BigUint::from_bytes_be(seq.read_positive_integer()?);
    let e = BigUint::from_bytes_be(seq.read_positive_integer()?);
    if !seq.is_empty() {
        return None;
    }
    let bits = n.bits();
    if !(MIN_BITS..=MAX_BITS).contains(&bits) || e.bits() > 33 || e < BigUint::from(3u8) {
        return None;
    }
    if !e.bit(0) || !n.bit(0) {
        return None;
    }
    Some(PublicKey { n, e })
}

fn mgf1(hash: HashAlg, seed: &[u8], len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len + hash.output_len());
    let mut counter = 0u32;
    while out.len() < len {
        out.extend(hash.digest(&[seed, &counter.to_be_bytes()]));
        counter += 1;
    }
    out.truncate(len);
    out
}

fn verify_pkcs1(hash: HashAlg, em: &[u8], message: &[u8]) -> bool {
    let prefix = hash.digest_info_prefix();
    let digest = hash.digest(&[message]);
    let t_len = prefix.len() + digest.len();
    let Some(ps_len) = em.len().checked_sub(t_len + 3) else {
        return false;
    };
    if ps_len < 8 {
        return false;
    }
    let expected: Vec<u8> = [0x00, 0x01]
        .into_iter()
        .chain(std::iter::repeat_n(0xff, ps_len))
        .chain([0x00])
        .chain(prefix.iter().copied())
        .chain(digest)
        .collect();
    crate::ct::eq(&expected, em)
}

fn verify_pss(hash: HashAlg, em_full: &[u8], mod_bits: u64, message: &[u8]) -> bool {
    let em_bits = mod_bits - 1;
    let em_len = em_bits.div_ceil(8) as usize;
    let h_len = hash.output_len();
    let s_len = h_len;
    let Some(skip) = em_full.len().checked_sub(em_len) else {
        return false;
    };
    if em_full[..skip].iter().any(|&b| b != 0) {
        return false;
    }
    let em = &em_full[skip..];
    if em_len < h_len + s_len + 2 || em[em_len - 1] != 0xbc {
        return false;
    }
    let db_len = em_len - h_len - 1;
    let (masked_db, rest) = em.split_at(db_len);
    let h = &rest[..h_len];
    let unused_bits = 8 * em_len as u64 - em_bits;
    let top_mask = 0xffu8 >> unused_bits;
    if masked_db[0] & !top_mask != 0 {
        return false;
    }
    let mut db: Vec<u8> = masked_db
        .iter()
        .zip(mgf1(hash, h, db_len))
        .map(|(a, b)| a ^ b)
        .collect();
    db[0] &= top_mask;
    let ps_len = db_len - s_len - 1;
    if db[..ps_len].iter().any(|&b| b != 0) || db[ps_len] != 0x01 {
        return false;
    }
    let salt = &db[ps_len + 1..];
    let m_hash = hash.digest(&[message]);
    let h_prime = hash.digest(&[&[0u8; 8], &m_hash, salt]);
    crate::ct::eq(&h_prime, h)
}

#[must_use]
pub fn verify(
    padding: Padding,
    hash: HashAlg,
    public_key: &[u8],
    message: &[u8],
    signature: &[u8],
) -> bool {
    let Some(key) = parse_public_key(public_key) else {
        return false;
    };
    let mod_bits = key.n.bits();
    let k = mod_bits.div_ceil(8) as usize;
    if signature.len() != k {
        return false;
    }
    let s = BigUint::from_bytes_be(signature);
    if s >= key.n {
        return false;
    }
    let m = s.modpow(&key.e, &key.n).to_bytes_be();
    let mut em = vec![0u8; k - m.len()];
    em.extend(m);
    match padding {
        Padding::Pkcs1 => verify_pkcs1(hash, &em, message),
        Padding::Pss => verify_pss(hash, &em, mod_bits, message),
    }
}
