use hc_math::primes;

#[test]
fn test_factorize_prime() {
    assert_eq!(primes::factorize(7), vec![(7, 1)]);
}

#[test]
fn test_factorize_composite() {
    // 12 = 2^2 * 3
    assert_eq!(primes::factorize(12), vec![(2, 2), (3, 1)]);
}

#[test]
fn test_factorize_power_of_two() {
    assert_eq!(primes::factorize(64), vec![(2, 6)]);
}

#[test]
fn test_factorize_large() {
    // 2310 = 2 * 3 * 5 * 7 * 11
    assert_eq!(
        primes::factorize(2310),
        vec![(2, 1), (3, 1), (5, 1), (7, 1), (11, 1)]
    );
}

#[test]
fn test_factorize_one() {
    assert_eq!(primes::factorize(1), vec![]);
}

#[test]
fn test_factorize_zero() {
    assert_eq!(primes::factorize(0), vec![]);
}

#[test]
fn test_factorize_two() {
    assert_eq!(primes::factorize(2), vec![(2, 1)]);
}

#[test]
fn test_is_prime_small() {
    assert!(!primes::is_prime(0));
    assert!(!primes::is_prime(1));
    assert!(primes::is_prime(2));
    assert!(primes::is_prime(3));
    assert!(!primes::is_prime(4));
    assert!(primes::is_prime(5));
}

#[test]
fn test_is_prime_known() {
    assert!(primes::is_prime(97));
    assert!(primes::is_prime(101));
    assert!(primes::is_prime(7919));
}

#[test]
fn test_is_prime_composite() {
    assert!(!primes::is_prime(100));
    assert!(!primes::is_prime(1000));
    assert!(!primes::is_prime(9));
}

#[test]
fn test_format_factors_single() {
    assert_eq!(primes::format_factors(&[(7, 1)]), "7");
}

#[test]
fn test_format_factors_with_exponents() {
    assert_eq!(
        primes::format_factors(&[(2, 2), (3, 1), (7, 1)]),
        "2^2 × 3 × 7"
    );
}

#[test]
fn test_format_factors_empty() {
    assert_eq!(primes::format_factors(&[]), "1");
}

#[test]
fn test_factorize_roundtrip() {
    let n = 360_u128; // 2^3 * 3^2 * 5
    let factors = primes::factorize(n);
    let product: u128 = factors.iter().map(|(p, e)| p.pow(*e)).product();
    assert_eq!(product, n);
}

#[test]
fn test_is_prime_large_performance() {
    use std::time::Instant;

    // 64-bit prime: 2^64 - 59
    let large_prime = 18446744073709551557;
    let start = Instant::now();
    let result = primes::is_prime(large_prime);
    let duration = start.elapsed();
    assert!(result);
    assert!(
        duration.as_millis() < 50,
        "Miller-Rabin should be very fast for u64"
    );

    // 128-bit prime: 2^127 - 1 (Mersenne prime)
    let larger_prime: u128 = 170141183460469231731687303715884105727;
    let start = Instant::now();
    let result = primes::is_prime(larger_prime);
    let duration = start.elapsed();
    assert!(result);
    assert!(
        duration.as_millis() < 50,
        "Miller-Rabin should be very fast for u128"
    );
}

#[test]
fn test_factorize_large_prime_performance() {
    use std::time::Instant;

    // 64-bit prime should be instant
    let large_prime = 18446744073709551557;
    let start = Instant::now();
    let factors = primes::factorize(large_prime);
    let duration = start.elapsed();
    assert_eq!(factors, vec![(large_prime, 1)]);
    assert!(
        duration.as_millis() < 50,
        "Factorize for prime should be instant"
    );

    // 128-bit prime should be instant
    let larger_prime: u128 = 170141183460469231731687303715884105727;
    let start = Instant::now();
    let factors = primes::factorize(larger_prime);
    let duration = start.elapsed();
    assert_eq!(factors, vec![(larger_prime, 1)]);
    assert!(
        duration.as_millis() < 50,
        "Factorize for large prime should be instant"
    );
}

#[test]
fn test_factorize_90_bit_semiprime() {
    assert_eq!(
        primes::factorize(618970020095284307826627907),
        vec![(17592186056779, 1), (35184372089833, 1)]
    );
}

#[test]
fn test_factorize_two_64_bit_primes_above_2_127() {
    assert_eq!(
        primes::factorize(340282366920938443503997519678033423301),
        vec![(18446744073709550593, 1), (18446744073709551557, 1)]
    );
}

#[test]
fn test_factorize_three_primes_above_2_40() {
    assert_eq!(
        primes::factorize(10633823966591229844693752100595701691),
        vec![(1099511627791, 1), (2199023255579, 1), (4398046511119, 1)]
    );
}

#[test]
fn test_factorize_square_of_61_bit_prime() {
    assert_eq!(
        primes::factorize(1329227995784915948996626364332246081),
        vec![(1152921504606847009, 2)]
    );
}

#[test]
fn test_factorize_small_factor_times_large_prime() {
    assert_eq!(
        primes::factorize(17 * 18446744073709551557),
        vec![(17, 1), (18446744073709551557, 1)]
    );
}

#[test]
fn test_is_prime_composite_above_2_127() {
    assert!(!primes::is_prime(340282366920938443503997519678033423301));
}

#[test]
fn test_is_prime_primes_above_2_127() {
    assert!(primes::is_prime(255211775190703847597530955573826158773));
    assert!(primes::is_prime(340282366920938463463374607431768211297));
}

fn prime_from(start: u128) -> u128 {
    (start..).find(|&n| primes::is_prime(n)).unwrap()
}

#[test]
fn test_ecm_factors_two_48_bit_primes() {
    let p = prime_from(1 << 47);
    let q = prime_from((1 << 48) - (1 << 40));
    let n = hc_bigint::BigUint::from(p * q);

    let (d, rest) = primes::ecm_biguint(&n).unwrap();

    assert_eq!(&d * &rest, n);
    assert!(d == hc_bigint::BigUint::from(p) || d == hc_bigint::BigUint::from(q));
}

#[test]
fn test_ecm_factors_two_small_primes() {
    let n = hc_bigint::BigUint::from(1009u32 * 1013);

    let (d, rest) = primes::ecm_biguint(&n).unwrap();

    assert_eq!(&d * &rest, n);
    assert!(d == hc_bigint::BigUint::from(1009u32) || d == hc_bigint::BigUint::from(1013u32));
}

#[test]
fn test_ecm_even_number() {
    let n = hc_bigint::BigUint::from(100u32);

    let (d, rest) = primes::ecm_biguint(&n).unwrap();

    assert_eq!(d, hc_bigint::BigUint::from(2u32));
    assert_eq!(rest, hc_bigint::BigUint::from(50u32));
}

#[test]
fn test_ecm_refuses_zero() {
    let err = primes::ecm_biguint(&hc_bigint::BigUint::ZERO).unwrap_err();
    assert_eq!(err.to_string(), "Cannot factorize n <= 1");
}

#[test]
fn test_ecm_refuses_one() {
    let err = primes::ecm_biguint(&hc_bigint::BigUint::ONE).unwrap_err();
    assert_eq!(err.to_string(), "Cannot factorize n <= 1");
}

#[test]
fn test_ecm_fails_on_prime() {
    let n = hc_bigint::BigUint::from(prime_from(1 << 40));
    let err = primes::ecm_biguint(&n).unwrap_err();
    assert_eq!(
        err.to_string(),
        "The elliptic curve method failed to factor n"
    );
}

#[test]
fn test_pollard_rho_biguint_above_u128() {
    let p = hc_bigint::BigUint::from(prime_from(1 << 30));
    let q = (hc_bigint::BigUint::ONE << 127u64) - hc_bigint::BigUint::ONE;
    let n = &p * &q;

    let (d, rest) = primes::pollard_rho_biguint(&n).unwrap();

    assert_eq!(d, p);
    assert_eq!(rest, q);
}

#[test]
fn test_pollard_rho_biguint_gives_up_on_prime_above_u128() {
    let n = (hc_bigint::BigUint::ONE << 521u64) - hc_bigint::BigUint::ONE;
    let err = primes::pollard_rho_biguint(&n).unwrap_err();
    assert_eq!(err.to_string(), "Pollard's Rho failed to factor n");
}

#[test]
fn test_factorize_biguint_48_bit_factor_above_u128() {
    let p = hc_bigint::BigUint::from(prime_from(1 << 47));
    let q = (hc_bigint::BigUint::ONE << 89u64) - hc_bigint::BigUint::ONE;

    let factors = primes::factorize_biguint(&p * &q);

    assert_eq!(factors, vec![(p, 1), (q, 1)]);
}
