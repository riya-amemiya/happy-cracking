use crate::field25519::Fe;

pub const BASE_POINT: [u8; 32] = {
    let mut base = [0u8; 32];
    base[0] = 9;
    base
};

#[must_use]
pub fn x25519(scalar: &[u8; 32], u: &[u8; 32]) -> [u8; 32] {
    let mut k = *scalar;
    k[0] &= 0xf8;
    k[31] &= 0x7f;
    k[31] |= 0x40;
    let mut u_bytes = *u;
    u_bytes[31] &= 0x7f;
    let x1 = Fe::from_bytes(&u_bytes);
    let mut x2 = Fe::ONE;
    let mut z2 = Fe::ZERO;
    let mut x3 = x1;
    let mut z3 = Fe::ONE;
    let mut swap = 0u64;
    for t in (0..255).rev() {
        let bit = u64::from((k[t / 8] >> (t % 8)) & 1);
        swap ^= bit;
        Fe::cswap(&mut x2, &mut x3, swap);
        Fe::cswap(&mut z2, &mut z3, swap);
        swap = bit;
        let a = x2.add(&z2);
        let aa = a.square();
        let b = x2.sub(&z2);
        let bb = b.square();
        let e = aa.sub(&bb);
        let c = x3.add(&z3);
        let d = x3.sub(&z3);
        let da = d.mul(&a);
        let cb = c.mul(&b);
        x3 = da.add(&cb).square();
        z3 = x1.mul(&da.sub(&cb).square());
        x2 = aa.mul(&bb);
        z2 = e.mul(&aa.add(&e.mul_small(121_665)));
    }
    Fe::cswap(&mut x2, &mut x3, swap);
    Fe::cswap(&mut z2, &mut z3, swap);
    x2.mul(&z2.invert()).to_bytes()
}

#[must_use]
pub fn public_key(scalar: &[u8; 32]) -> [u8; 32] {
    x25519(scalar, &BASE_POINT)
}

#[must_use]
pub fn shared_secret(scalar: &[u8; 32], peer: &[u8; 32]) -> Option<[u8; 32]> {
    let secret = x25519(scalar, peer);
    if crate::ct::eq(&secret, &[0u8; 32]) {
        None
    } else {
        Some(secret)
    }
}
