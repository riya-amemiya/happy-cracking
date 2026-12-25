use hc_bigint::BigUint;
use hc_math::rsa;

#[test]
fn test_common_modulus_zero_modulus_panic() {
    let n = BigUint::ZERO;
    let e1 = BigUint::from(19u32);
    let e2 = BigUint::from(17u32);
    let c1 = BigUint::from(1u32);
    let c2 = BigUint::from(2u32);

    let res = rsa::common_modulus_attack(&n, &e1, &e2, &c1, &c2);
    assert!(res.is_err());
}

#[test]
fn test_hastad_zero_modulus_panic() {
    let c1 = BigUint::from(1u32);
    let c2 = BigUint::from(2u32);
    let c3 = BigUint::from(3u32);
    let n1 = BigUint::ZERO; // Panic here
    let n2 = BigUint::from(5u32);
    let n3 = BigUint::from(7u32);
    let e = 3;

    let cs = vec![c1, c2, c3];
    let ns = vec![n1, n2, n3];

    let res = rsa::hastad_broadcast(&cs, &ns, e);
    assert!(res.is_err());
}

#[test]
fn test_pollard_p1_zero_modulus_no_panic() {
    let n = BigUint::ZERO;
    let b = 100;
    let res = rsa::pollard_p1(&n, b);
    assert!(res.is_err());
}

#[test]
fn test_pollard_rho_factor_zero_modulus_no_panic() {
    let n = BigUint::ZERO;
    let res = hc_math::primes::pollard_rho_biguint(&n);
    assert!(res.is_err());
}

#[test]
fn test_ecm_factor_zero_modulus_no_panic() {
    let n = BigUint::ZERO;
    let res = hc_math::primes::ecm_biguint(&n);
    assert!(res.is_err());
}

#[test]
fn test_fermat_factor_zero_modulus_no_panic() {
    let n = BigUint::ZERO;
    let res = rsa::fermat_factor(&n, 100);
    assert!(res.is_err());
}

#[test]
fn test_wiener_attack_zero_modulus_no_panic() {
    let n = BigUint::ZERO;
    let e = BigUint::from(17u32);
    let res = rsa::wiener_attack(&e, &n);
    assert!(res.is_err());
}

#[test]
fn test_fermat_factor_one_modulus() {
    let n = BigUint::ONE;
    let res = rsa::fermat_factor(&n, 100);
    assert!(res.is_err());
}
#[test]
fn test_pollard_p1_dos_large_bound() {
    let n = BigUint::from(3233u32);
    let b = rsa::MAX_POLLARD_P1_BOUND + 1;
    let res = rsa::pollard_p1(&n, b);
    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(err_msg.contains("exceeds the maximum allowed limit"));
}

#[test]
fn test_fermat_factor_dos_large_iters() {
    let n = BigUint::from(3233u32);
    let res = rsa::fermat_factor(&n, rsa::MAX_FERMAT_ITERS + 1);
    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(err_msg.contains("prevent DoS") || err_msg.contains("maximum allowed"));
}

#[test]
fn test_modpow_rejects_oversized_modulus() {
    let base = BigUint::from(65u32);
    let exp = BigUint::from(17u32);
    let n = BigUint::from(1u32) << rsa::MAX_RSA_BITS;
    let err = rsa::big_modpow(&base, &exp, &n).unwrap_err();
    assert!(err.to_string().contains("exceeds the maximum allowed"));
}

#[test]
fn test_modpow_rejects_oversized_exponent() {
    let base = BigUint::from(65u32);
    let exp = BigUint::from(1u32) << rsa::MAX_RSA_BITS;
    let n = BigUint::from(3233u32);
    let err = rsa::big_modpow(&base, &exp, &n).unwrap_err();
    assert!(err.to_string().contains("exceeds the maximum allowed"));
}

#[test]
fn test_modpow_accepts_modulus_at_bit_limit() {
    let base = BigUint::from(2u32);
    let exp = BigUint::from(1u32);
    let n = BigUint::from(1u32) << (rsa::MAX_RSA_BITS - 1);
    assert_eq!(n.bits(), rsa::MAX_RSA_BITS);
    assert_eq!(rsa::big_modpow(&base, &exp, &n).unwrap(), base);
}

#[test]
fn test_compute_d_rejects_oversized_prime() {
    let p = BigUint::from(1u32) << rsa::MAX_RSA_BITS;
    let q = BigUint::from(53u32);
    let e = BigUint::from(17u32);
    let err = rsa::compute_d(&p, &q, &e).unwrap_err();
    assert!(err.to_string().contains("exceeds the maximum allowed"));
}

#[test]
fn test_fermat_factor_rejects_oversized_modulus() {
    let n = BigUint::from(1u32) << rsa::MAX_RSA_BITS;
    let err = rsa::fermat_factor(&n, 100).unwrap_err();
    assert!(err.to_string().contains("exceeds the maximum allowed"));
}

#[test]
fn test_common_modulus_rejects_oversized_modulus() {
    let n = BigUint::from(1u32) << rsa::MAX_RSA_BITS;
    let e1 = BigUint::from(17u32);
    let e2 = BigUint::from(19u32);
    let c1 = BigUint::from(1u32);
    let c2 = BigUint::from(2u32);
    let err = rsa::common_modulus_attack(&n, &e1, &e2, &c1, &c2).unwrap_err();
    assert!(err.to_string().contains("exceeds the maximum allowed"));
}

#[test]
fn test_common_modulus_rejects_oversized_exponent() {
    let n = BigUint::from(3233u32);
    let e1 = BigUint::from(1u32) << rsa::MAX_RSA_BITS;
    let e2 = BigUint::from(19u32);
    let c1 = BigUint::from(1u32);
    let c2 = BigUint::from(2u32);
    let err = rsa::common_modulus_attack(&n, &e1, &e2, &c1, &c2).unwrap_err();
    assert!(err.to_string().contains("exceeds the maximum allowed"));
}

#[test]
fn test_hastad_rejects_oversized_modulus() {
    let huge = BigUint::from(1u32) << rsa::MAX_RSA_BITS;
    let err = rsa::hastad_broadcast(
        &[
            BigUint::from(1u32),
            BigUint::from(2u32),
            BigUint::from(3u32),
        ],
        &[huge, BigUint::from(5u32), BigUint::from(7u32)],
        3,
    )
    .unwrap_err();
    assert!(err.to_string().contains("exceeds the maximum allowed"));
}

#[test]
fn test_hastad_rejects_oversized_ciphertext() {
    let huge = BigUint::from(1u32) << rsa::MAX_RSA_BITS;
    let err = rsa::hastad_broadcast(
        &[huge, BigUint::from(2u32), BigUint::from(3u32)],
        &[
            BigUint::from(5u32),
            BigUint::from(7u32),
            BigUint::from(11u32),
        ],
        3,
    )
    .unwrap_err();
    assert!(err.to_string().contains("exceeds the maximum allowed"));
}

#[test]
fn test_hastad_rejects_excessive_e() {
    let err = rsa::hastad_broadcast(&[], &[], rsa::MAX_HASTAD_E + 1).unwrap_err();
    assert!(err.to_string().contains("exceeds the maximum allowed"));
}

#[test]
fn test_hastad_e_at_limit_is_allowed() {
    rsa::check_hastad_e(1).unwrap();
    rsa::check_hastad_e(rsa::MAX_HASTAD_E).unwrap();
}

#[test]
fn test_hastad_cli_rejects_excessive_e() {
    let err = rsa::run(rsa::RsaAction::Hastad {
        e: (rsa::MAX_HASTAD_E + 1).to_string(),
        ciphertexts: "1,2,3".to_string(),
        moduli: "5,7,11".to_string(),
    })
    .unwrap_err();
    assert!(err.to_string().contains("exceeds the maximum allowed"));
}

#[test]
fn test_hastad_cli_rejects_excessive_pair_list() {
    let values = vec!["1"; rsa::MAX_HASTAD_E as usize + 1].join(",");
    let err = rsa::run(rsa::RsaAction::Hastad {
        e: "3".to_string(),
        ciphertexts: values.clone(),
        moduli: values,
    })
    .unwrap_err();
    assert!(err.to_string().contains("exceeds maximum"));
}

#[test]
fn test_small_e_rejects_oversized_ciphertext() {
    let action = rsa::RsaAction::SmallE {
        c: (BigUint::from(1u32) << rsa::MAX_RSA_BITS).to_string(),
        e: "3".to_string(),
    };
    let err = rsa::run(action).unwrap_err();
    assert!(err.to_string().contains("exceeds the maximum allowed"));
}

#[test]
fn test_parse_rsa_int_rejects_oversized_decimal() {
    let huge = "1".repeat(rsa::MAX_RSA_DEC_LEN + 1);
    let start = std::time::Instant::now();
    let err = rsa::parse_rsa_int(&huge, "n").unwrap_err();
    let duration = start.elapsed();
    assert!(err.to_string().contains("Denial of Service"));
    assert!(
        duration.as_millis() < 100,
        "decimal length rejection took too long: {duration:?}"
    );
}

#[test]
fn test_parse_rsa_int_accepts_digit_limit() {
    let value = format!("{:0>width$}", 3233, width = rsa::MAX_RSA_DEC_LEN);
    assert_eq!(value.len(), rsa::MAX_RSA_DEC_LEN);
    assert_eq!(
        rsa::parse_rsa_int(&value, "n").unwrap(),
        BigUint::from(3233u32)
    );
}

#[test]
fn test_encrypt_cli_rejects_oversized_decimal_n() {
    let huge = "1".repeat(rsa::MAX_RSA_DEC_LEN + 1);
    let err = rsa::run(rsa::RsaAction::Encrypt {
        m: "65".to_string(),
        e: "17".to_string(),
        n: huge,
    })
    .unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}
