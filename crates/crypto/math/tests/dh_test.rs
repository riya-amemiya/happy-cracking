use hc_bigint::BigUint;

use hc_math::dh;

#[test]
fn test_pubkey_basic() {
    // g=2, p=23, a=6 -> 2^6 mod 23 = 64 mod 23 = 18
    let g = BigUint::from(2u32);
    let p = BigUint::from(23u32);
    let a = BigUint::from(6u32);
    assert_eq!(
        dh::compute_pubkey(&g, &a, &p).unwrap(),
        BigUint::from(18u32)
    );
}

#[test]
fn test_pubkey_larger() {
    // g=5, p=23, a=15 -> 5^15 mod 23
    let g = BigUint::from(5u32);
    let p = BigUint::from(23u32);
    let a = BigUint::from(15u32);
    let expected = g.modpow(&a, &p);
    assert_eq!(dh::compute_pubkey(&g, &a, &p).unwrap(), expected);
}

#[test]
fn test_shared_secret_agreement() {
    let g = BigUint::from(5u32);
    let p = BigUint::from(23u32);
    let a = BigUint::from(6u32);
    let b = BigUint::from(15u32);

    let pub_a = dh::compute_pubkey(&g, &a, &p).unwrap();
    let pub_b = dh::compute_pubkey(&g, &b, &p).unwrap();

    let secret_a = dh::compute_shared_secret(&pub_b, &a, &p).unwrap();
    let secret_b = dh::compute_shared_secret(&pub_a, &b, &p).unwrap();

    assert_eq!(secret_a, secret_b);
}

#[test]
fn test_shared_secret_larger_prime() {
    // p=101 (prime), g=2
    let g = BigUint::from(2u32);
    let p = BigUint::from(101u32);
    let a = BigUint::from(37u32);
    let b = BigUint::from(73u32);

    let pub_a = dh::compute_pubkey(&g, &a, &p).unwrap();
    let pub_b = dh::compute_pubkey(&g, &b, &p).unwrap();

    let secret_a = dh::compute_shared_secret(&pub_b, &a, &p).unwrap();
    let secret_b = dh::compute_shared_secret(&pub_a, &b, &p).unwrap();

    assert_eq!(secret_a, secret_b);
}

#[test]
fn test_bsgs_basic() {
    // g=2, p=29, order=28 (since 2 is a generator of Z/29Z*)
    // Find x such that 2^x = 5 mod 29
    let g = BigUint::from(2u32);
    let p = BigUint::from(29u32);
    let target = BigUint::from(5u32);
    let order = BigUint::from(28u32);

    let x = dh::baby_step_giant_step(&g, &target, &p, &order).unwrap();
    assert_eq!(g.modpow(&x, &p), target);
}

#[test]
fn test_bsgs_dlog_one() {
    // g^0 = 1 mod p for any g, p
    let g = BigUint::from(3u32);
    let p = BigUint::from(17u32);
    let target = BigUint::from(1u32);
    let order = BigUint::from(16u32);

    let x = dh::baby_step_giant_step(&g, &target, &p, &order).unwrap();
    assert_eq!(g.modpow(&x, &p), target);
}

#[test]
fn test_bsgs_dlog_generator() {
    // g^1 = g mod p
    let g = BigUint::from(3u32);
    let p = BigUint::from(17u32);
    let target = BigUint::from(3u32);
    let order = BigUint::from(16u32);

    let x = dh::baby_step_giant_step(&g, &target, &p, &order).unwrap();
    assert_eq!(g.modpow(&x, &p), target);
}

#[test]
fn test_bsgs_ctf_scenario() {
    // g=2, p=101, order=100
    let g = BigUint::from(2u32);
    let p = BigUint::from(101u32);
    let order = BigUint::from(100u32);
    let secret = BigUint::from(42u32);

    let pub_key = dh::compute_pubkey(&g, &secret, &p).unwrap();
    let recovered = dh::baby_step_giant_step(&g, &pub_key, &p, &order).unwrap();

    // The recovered value may differ from secret by a multiple of order,
    // but g^recovered should equal the public key.
    assert_eq!(g.modpow(&recovered, &p), pub_key);
}

#[test]
fn test_full_dh_exchange_and_break() {
    let g = BigUint::from(5u32);
    let p = BigUint::from(23u32);
    let order = BigUint::from(22u32);
    let a_priv = BigUint::from(6u32);
    let b_priv = BigUint::from(15u32);

    let a_pub = dh::compute_pubkey(&g, &a_priv, &p).unwrap();
    let b_pub = dh::compute_pubkey(&g, &b_priv, &p).unwrap();

    let shared = dh::compute_shared_secret(&b_pub, &a_priv, &p).unwrap();

    let recovered_a = dh::baby_step_giant_step(&g, &a_pub, &p, &order).unwrap();

    let broken_secret = dh::compute_shared_secret(&b_pub, &recovered_a, &p).unwrap();
    assert_eq!(shared, broken_secret);
}

#[test]
fn test_pubkey_exponent_zero() {
    // g^0 mod p = 1
    let g = BigUint::from(7u32);
    let p = BigUint::from(23u32);
    let a = BigUint::from(0u32);
    assert_eq!(dh::compute_pubkey(&g, &a, &p).unwrap(), BigUint::from(1u32));
}

#[test]
fn test_pubkey_exponent_one() {
    // g^1 mod p = g mod p
    let g = BigUint::from(7u32);
    let p = BigUint::from(23u32);
    let a = BigUint::from(1u32);
    assert_eq!(dh::compute_pubkey(&g, &a, &p).unwrap(), BigUint::from(7u32));
}

#[test]
fn test_bsgs_order_zero() {
    let g = BigUint::from(2u32);
    let p = BigUint::from(23u32);
    let target = BigUint::from(5u32);
    let order = BigUint::from(0u32);
    assert!(dh::baby_step_giant_step(&g, &target, &p, &order).is_err());
}

fn prime_from(start: u128) -> u128 {
    (start..).find(|&n| hc_math::primes::is_prime(n)).unwrap()
}

#[test]
fn test_dlog_smooth_order_of_119_bits() {
    let k = (1u128..)
        .find(|k| hc_math::primes::is_prime((k << 100) + 1))
        .unwrap();
    let p = BigUint::from((k << 100) + 1);
    let order = &p - BigUint::ONE;
    let g = BigUint::from(3u32);
    let secret = BigUint::from(0x1234_5678_9abc_def0_1234_5678u128);
    let target = g.modpow(&secret, &p);

    let x = dh::baby_step_giant_step(&g, &target, &p, &order).unwrap();

    assert!(order.bits() > 100);
    assert!(x < order);
    assert_eq!(g.modpow(&x, &p), target);
}

#[test]
fn test_dlog_prime_order_subgroup_of_40_bits() {
    let q = prime_from(1 << 40);
    let j = (1u128..)
        .find(|j| hc_math::primes::is_prime(2 * j * q + 1))
        .unwrap();
    let p = BigUint::from(2 * j * q + 1);
    let order = BigUint::from(q);
    let g = BigUint::from(3u32).modpow(&BigUint::from(2 * j), &p);
    let secret = BigUint::from(q - 12345);
    let target = g.modpow(&secret, &p);

    assert_ne!(g, BigUint::ONE);
    assert_eq!(
        dh::baby_step_giant_step(&g, &target, &p, &order).unwrap(),
        secret
    );
}

#[test]
fn test_dlog_prime_power_order() {
    let p = BigUint::from(2u32).pow(16) + BigUint::ONE;
    let g = BigUint::from(3u32);
    let order = BigUint::from(65536u32);
    let secret = BigUint::from(54321u32);
    let target = g.modpow(&secret, &p);

    assert_eq!(
        dh::baby_step_giant_step(&g, &target, &p, &order).unwrap(),
        secret
    );
}

#[test]
fn test_dlog_modulus_above_one_limb() {
    let q = prime_from(1 << 30);
    let j = (1u128 << 60..)
        .find(|j| hc_math::primes::is_prime(2 * j * q + 1))
        .unwrap();
    let p = BigUint::from(2 * j * q + 1);
    let order = BigUint::from(q);
    let g = BigUint::from(5u32).modpow(&BigUint::from(2 * j), &p);
    let secret = BigUint::from(987_654_321u32);
    let target = g.modpow(&secret, &p);

    assert!(p.bits() > 64);
    assert_ne!(g, BigUint::ONE);
    assert_eq!(
        dh::baby_step_giant_step(&g, &target, &p, &order).unwrap(),
        secret
    );
}

#[test]
fn test_dlog_even_modulus() {
    let p = BigUint::from(202u32);
    let g = BigUint::from(3u32);
    let order = BigUint::from(100u32);
    let target = g.modpow(&BigUint::from(57u32), &p);

    let x = dh::baby_step_giant_step(&g, &target, &p, &order).unwrap();

    assert_eq!(g.modpow(&x, &p), target);
}

#[test]
fn test_dlog_order_one() {
    let p = BigUint::from(23u32);
    let one = BigUint::ONE;

    assert_eq!(
        dh::baby_step_giant_step(&one, &one, &p, &one).unwrap(),
        BigUint::ZERO
    );
}

#[test]
fn test_dlog_target_outside_the_group() {
    let g = BigUint::from(2u32);
    let p = BigUint::from(23u32);
    let target = BigUint::from(5u32);
    let order = BigUint::from(11u32);

    let err = dh::baby_step_giant_step(&g, &target, &p, &order).unwrap_err();

    assert_eq!(
        err.to_string(),
        "Discrete log not found (target may not be in the group generated by g)"
    );
}

#[test]
fn test_dlog_large_prime_factor_of_the_order() {
    let g = BigUint::from(2u32);
    let p = BigUint::from(23u32);
    let target = BigUint::from(5u32);
    let order = BigUint::from(6u32) * ((BigUint::ONE << 61u64) - BigUint::ONE);

    let err = dh::baby_step_giant_step(&g, &target, &p, &order).unwrap_err();

    assert_eq!(
        err.to_string(),
        "Order too large for BSGS algorithm (limit: sqrt(order) <= 4194304)"
    );
}

#[test]
fn test_dlog_rejects_oversized_order() {
    let g = BigUint::from(2u32);
    let p = BigUint::from(23u32);
    let target = BigUint::from(5u32);
    let order = BigUint::ONE << dh::MAX_DH_BITS;

    let err = dh::baby_step_giant_step(&g, &target, &p, &order).unwrap_err();

    assert!(err.to_string().contains("exceeds the maximum allowed"));
}
