use std::sync::OnceLock;

use hc_noise::edwards::Point;
use num_bigint::BigUint;

use crate::digest::HashAlg;

fn order() -> &'static BigUint {
    static ORDER: OnceLock<BigUint> = OnceLock::new();
    ORDER.get_or_init(|| {
        (BigUint::from(1u8) << 252u32)
            + BigUint::parse_bytes(b"27742317777372353535851937790883648493", 10)
                .unwrap_or_default()
    })
}

fn scalar(value: &BigUint) -> [u8; 32] {
    let mut out = [0u8; 32];
    let bytes = value.to_bytes_le();
    out[..bytes.len()].copy_from_slice(&bytes);
    out
}

#[must_use]
pub fn verify(public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let (Ok(public), Ok(sig)) = (
        <&[u8; 32]>::try_from(public_key),
        <&[u8; 64]>::try_from(signature),
    ) else {
        return false;
    };
    let Some(a) = Point::decompress(public) else {
        return false;
    };
    let (r_bytes, s_bytes) = sig.split_at(32);
    let s = BigUint::from_bytes_le(s_bytes);
    if s >= *order() {
        return false;
    }
    let k = BigUint::from_bytes_le(&HashAlg::Sha512.digest(&[r_bytes, public, message])) % order();
    let r_check = Point::mul_base(&scalar(&s)).add(&a.mul(&scalar(&k)).neg());
    crate::ct::eq(&r_check.compress(), r_bytes)
}
