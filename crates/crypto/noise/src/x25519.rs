use std::hint::black_box;

use crate::edwards;
use crate::field::Fe;

pub const BASE_POINT: [u8; 32] = {
    let mut base = [0; 32];
    base[0] = 9;
    base
};

fn clamp(scalar: &[u8; 32]) -> [u8; 32] {
    let mut k = *scalar;
    k[0] &= 0xf8;
    k[31] &= 0x7f;
    k[31] |= 0x40;
    k
}

#[must_use]
pub fn x25519(scalar: &[u8; 32], u: &[u8; 32]) -> [u8; 32] {
    let k = clamp(scalar);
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
    x2.mul(z2.invert()).to_bytes()
}

#[must_use]
pub fn public_key(scalar: &[u8; 32]) -> [u8; 32] {
    edwards::comb(&clamp(scalar)).to_montgomery()
}

#[must_use]
pub fn shared_secret(scalar: &[u8; 32], peer: &[u8; 32]) -> Option<[u8; 32]> {
    let secret = x25519(scalar, peer);
    let zero = black_box(secret.iter().fold(0, |acc, byte| acc | byte)) == 0;
    (!zero).then_some(secret)
}
