use hc_noise::field::Fe;

const P: [u8; 32] = {
    let mut p = [0xffu8; 32];
    p[0] = 0xed;
    p[31] = 0x7f;
    p
};

fn sample() -> Fe {
    Fe::from_bytes(&std::array::from_fn(|i| {
        (i as u8).wrapping_mul(37).wrapping_add(11) & 0x7f
    }))
}

#[test]
fn bytes_roundtrip() {
    let mut bytes: [u8; 32] = std::array::from_fn(|i| (i as u8) ^ 0x5a);
    bytes[31] &= 0x7f;
    assert_eq!(Fe::from_bytes(&bytes).to_bytes(), bytes);
}

#[test]
fn modulus_reduces_to_zero() {
    assert!(Fe::from_bytes(&P).is_zero());
}

#[test]
fn values_above_the_modulus_reduce() {
    let mut above = P;
    above[0] += 5;
    assert_eq!(
        Fe::from_bytes(&above).to_bytes(),
        Fe::from_u64(5).to_bytes()
    );
}

#[test]
fn top_bit_is_ignored() {
    let mut with_top = [0u8; 32];
    with_top[0] = 9;
    with_top[31] = 0x80;
    assert_eq!(
        Fe::from_bytes(&with_top).to_bytes(),
        Fe::from_u64(9).to_bytes()
    );
}

#[test]
fn constants() {
    assert!(Fe::ZERO.is_zero());
    assert!(!Fe::ONE.is_zero());
    assert!(Fe::from_u64(1).equals(Fe::ONE));
}

#[test]
fn from_u64_handles_high_bits() {
    let expected: [u8; 32] = std::array::from_fn(|i| if i < 8 { 0xff } else { 0 });
    assert_eq!(Fe::from_u64(u64::MAX).to_bytes(), expected);
}

#[test]
fn add_and_sub_are_inverse() {
    let a = sample();
    let b = Fe::from_u64(123_456_789);
    assert!(a.add(b).sub(b).equals(a));
    assert!(Fe::ZERO.sub(Fe::ONE).add(Fe::ONE).is_zero());
}

#[test]
fn neg_adds_to_zero() {
    let a = sample();
    assert!(a.add(a.neg()).is_zero());
    let mut expected = P;
    expected[0] -= 1;
    assert_eq!(Fe::ONE.neg().to_bytes(), expected);
}

#[test]
fn mul_square_and_mul_small_agree() {
    let a = sample();
    assert!(a.square().equals(a.mul(a)));
    assert!(a.mul_small(121_666).equals(a.mul(Fe::from_u64(121_666))));
}

#[test]
fn squares_repeats_squaring() {
    let a = sample();
    assert!(a.squares(3).equals(a.square().square().square()));
}

#[test]
fn invert_gives_multiplicative_inverse() {
    let a = sample();
    assert!(a.mul(a.invert()).equals(Fe::ONE));
    assert!(Fe::ZERO.invert().is_zero());
}

#[test]
fn pow_p58_yields_square_root_of_minus_one() {
    let two = Fe::from_u64(2);
    let sqrt_m1 = two.pow_p58().square().mul(two);
    assert!(sqrt_m1.square().equals(Fe::ONE.neg()));
}

#[test]
fn reduce_keeps_the_value() {
    let a = sample().mul(sample());
    assert_eq!(a.reduce().to_bytes(), a.to_bytes());
}

#[test]
fn is_negative_reads_low_bit() {
    assert!(Fe::ONE.is_negative());
    assert!(!Fe::from_u64(2).is_negative());
    assert!(!Fe::ONE.neg().is_negative());
    assert!(Fe::from_u64(2).neg().is_negative());
}

#[test]
fn equals_detects_difference() {
    assert!(!Fe::ONE.equals(Fe::from_u64(2)));
}

#[test]
fn swap_swaps_only_when_chosen() {
    let (mut a, mut b) = (Fe::ONE, Fe::from_u64(2));
    Fe::swap(&mut a, &mut b, 0);
    assert!(a.equals(Fe::ONE) && b.equals(Fe::from_u64(2)));
    Fe::swap(&mut a, &mut b, 1);
    assert!(a.equals(Fe::from_u64(2)) && b.equals(Fe::ONE));
}

#[test]
fn assign_copies_only_when_chosen() {
    let mut a = Fe::ONE;
    a.assign(&Fe::from_u64(7), 0);
    assert!(a.equals(Fe::ONE));
    a.assign(&Fe::from_u64(7), 1);
    assert!(a.equals(Fe::from_u64(7)));
}
