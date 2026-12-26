use std::hint::black_box;

use crate::edwards;
use crate::field::Fe;

pub const BASE_POINT: [u8; 32] = {
    let mut base = [0; 32];
    base[0] = 9;
    base
};

fn wipe_secret(bytes: &mut [u8]) {
    bytes.fill(0);
    black_box(bytes);
}

fn clamp(scalar: &[u8; 32]) -> [u8; 32] {
    let mut k = *scalar;
    k[0] &= 0xf8;
    k[31] &= 0x7f;
    k[31] |= 0x40;
    k
}

#[must_use]
pub fn x25519(scalar: &[u8; 32], u: &[u8; 32]) -> [u8; 32] {
    let mut k = clamp(scalar);
    let mut point = *u;
    point[31] &= 0x7f;
    let x1 = Fe::from_bytes(&point);
    let mut x2 = Fe::ONE;
    let mut z2 = Fe::ZERO;
    let mut x3 = x1;
    let mut z3 = Fe::ONE;
    let mut swap = 0;
    for t in (0..255).rev() {
        let bit = u64::from((k[t / 8] >> (t % 8)) & 1);
        swap ^= bit;
        Fe::swap(&mut x2, &mut x3, swap);
        Fe::swap(&mut z2, &mut z3, swap);
        swap = bit;
        let a = x2.add_lazy(z2);
        let b = x2.sub(z2);
        let c = x3.add_lazy(z3);
        let d = x3.sub(z3);
        let aa = a.square();
        let bb = b.square();
        let da = d.mul(a);
        let cb = c.mul(b);
        let e = aa.sub(bb);
        x3 = da.add_lazy(cb).square();
        z3 = x1.mul(da.sub(cb).square());
        x2 = aa.mul(bb);
        z2 = e.mul(bb.add_lazy(e.mul_small(121_666)));
    }
    Fe::swap(&mut x2, &mut x3, swap);
    Fe::swap(&mut z2, &mut z3, swap);
    let out = x2.mul(z2.invert()).to_bytes();
    wipe_secret(&mut k);
    out
}

#[must_use]
pub fn public_key(scalar: &[u8; 32]) -> [u8; 32] {
    let mut k = clamp(scalar);
    let point = edwards::comb(&k).to_montgomery();
    wipe_secret(&mut k);
    point
}

#[must_use]
pub fn shared_secret(scalar: &[u8; 32], peer: &[u8; 32]) -> Option<[u8; 32]> {
    let secret = x25519(scalar, peer);
    let zero = black_box(secret.iter().fold(0, |acc, byte| acc | byte)) == 0;
    (!zero).then_some(secret)
}

#[cfg(test)]
mod tests {
    use super::wipe_secret;

    #[test]
    fn wipe_secret_overwrites_bytes() {
        let mut bytes = [0xA5u8; 32];
        wipe_secret(&mut bytes);
        assert_eq!(bytes, [0; 32]);
    }

    #[test]
    fn wipe_secret_overwrites_a_filled_key() {
        let mut bytes = [0x5Au8; 32];
        wipe_secret(&mut bytes);
        assert!(bytes.iter().all(|&byte| byte == 0));
    }

    #[test]
    fn x25519_keeps_its_public_key() {
        let scalar = [0xA5u8; 32];
        let expected = super::x25519(&scalar, &super::BASE_POINT);
        assert_eq!(super::public_key(&scalar), expected);
        assert_eq!(scalar, [0xA5u8; 32]);
    }
}
