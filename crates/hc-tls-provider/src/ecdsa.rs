use num_bigint::BigUint;

use crate::der;
use crate::digest::HashAlg;
use crate::nist::Curve;

fn to_fixed(value: &BigUint, len: usize) -> Vec<u8> {
    let bytes = value.to_bytes_be();
    let mut out = vec![0u8; len.saturating_sub(bytes.len())];
    out.extend(bytes);
    out
}

#[must_use]
pub fn verify<const N: usize>(
    curve: &Curve<N>,
    hash: HashAlg,
    public_key: &[u8],
    message: &[u8],
    signature: &[u8],
) -> bool {
    let Some(mut seq) = der::sequence(signature) else {
        return false;
    };
    let (Some(r), Some(s)) = (seq.read_positive_integer(), seq.read_positive_integer()) else {
        return false;
    };
    if !seq.is_empty() {
        return false;
    }
    let Some(q) = curve.decode_uncompressed(public_key) else {
        return false;
    };
    let len = curve.scalar_len();
    let n = BigUint::from_bytes_be(&curve.order_be());
    let r = BigUint::from_bytes_be(r);
    let s = BigUint::from_bytes_be(s);
    let zero = BigUint::ZERO;
    if r == zero || s == zero || r >= n || s >= n {
        return false;
    }
    let digest = hash.digest(&[message]);
    let e = BigUint::from_bytes_be(&digest[..digest.len().min(len)]) % &n;
    let w = s.modpow(&(&n - 2u8), &n);
    let u1 = (&e * &w) % &n;
    let u2 = (&r * &w) % &n;
    let point = curve.add(
        &curve.mul(&curve.generator(), &to_fixed(&u1, len)),
        &curve.mul(&q, &to_fixed(&u2, len)),
    );
    curve
        .affine_x(&point)
        .is_some_and(|x| BigUint::from_bytes_be(&x) % &n == r)
}
