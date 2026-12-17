use hc_bigint::BigUint;

const SEEDS: [u64; 8] = [
    0x9e37_79b9_7f4a_7c15,
    0xbf58_476d_1ce4_e5b9,
    0x94d0_49bb_1331_11eb,
    0x2545_f491_4f6c_dd1d,
    0xd6e8_feb8_6659_fd93,
    0xa076_1d64_78bd_642f,
    0xe703_7ed1_a0b4_28db,
    0x8ebc_6af0_9c88_c6e3,
];

const THREE_LIMB_MODULUS: &str = "7b07ce91e590613664f0eeb9026e6076dc1b77ae0bf34dad";
const THREE_LIMB_BASE: &str = "34295178f6f0a76bcdfd98d3b0bc076a8aa499ea7376232";

const RSA_P: &str = concat!(
    "1448397492841607834527904569659054309087534373278231568921038801725089",
    "5020107207714798804521060968476609203978344386755750215024257711355063",
    "9700370889157469784807678468434101687229391214510809924168677440061071",
    "9762921573729018162340167589618170250603585089869967014322149712044521",
    "76675401632220574157674009129",
);

const RSA_Q: &str = concat!(
    "1763863482655188516660171779445043004331453466546176685371325094963730",
    "9282807292642318221813065883565450388167547696231446534605953149706752",
    "0627241990694003449424570624011506656847227630818213076554800030710667",
    "9429592636784381065209550173622981824739142331009553253087397391549650",
    "57515719234108855945823692623",
);

const RSA_D: &str = concat!(
    "2335422692058214057597879621436161146795110346567707551787155606526441",
    "6843495120182804524536788622464179880645409851838738042032348166600958",
    "6577065228875583634336668459495937288137138232932078166417242955799924",
    "3694329476728586821651334820128760127178739398219876353869448102399603",
    "6920339604112996392955903293358164221698677842478817788301489186129743",
    "6076438044738856539404682646610300137817318930167227270953376843472773",
    "9861835884099031752932675094149826063942411030069153743714276377796844",
    "3085607722904433716709156659652726208362537123969286427014765628789564",
    "760203809757316419454602298973899149489056784511303000353",
);

fn big(text: &str) -> BigUint {
    text.parse().unwrap()
}

fn hex(text: &str) -> BigUint {
    BigUint::from_str_radix(text, 16).unwrap()
}

fn xorshift(state: u64) -> u64 {
    let a = state ^ (state << 13);
    let b = a ^ (a >> 7);
    b ^ (b << 17)
}

fn operand(seed: u64, limbs: usize) -> BigUint {
    let bytes: Vec<u8> = std::iter::successors(Some(seed), |&state| Some(xorshift(state)))
        .skip(1)
        .take(limbs)
        .flat_map(u64::to_le_bytes)
        .collect();
    BigUint::from_bytes_le(&bytes)
}

fn odd_operand(seed: u64, limbs: usize) -> BigUint {
    let value = operand(seed, limbs);
    if value.bit(0) { value } else { value + 1u8 }
}

fn fnv1a(value: &BigUint) -> u64 {
    value
        .to_bytes_be()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
}

fn mersenne(exponent: u32) -> BigUint {
    BigUint::from(2u8).pow(exponent) - BigUint::ONE
}

fn rsa_modulus() -> BigUint {
    big(RSA_P) * big(RSA_Q)
}

#[test]
fn modpow_with_a_one_limb_odd_modulus() {
    let modulus = BigUint::from(0xffff_ffff_ffff_ffc5u64);
    let base = BigUint::from(0x1234_5678_9abc_def0u64);
    let exponent = hex("10000000000003039");
    assert_eq!(
        base.modpow(&exponent, &modulus),
        BigUint::from(0xcbcf_b5fe_318e_f34eu64)
    );
}

#[test]
fn modpow_with_a_two_limb_odd_modulus() {
    let modulus = mersenne(127);
    let exponent = hex("10000000000000000000003039");
    assert_eq!(
        BigUint::from(3u8).modpow(&exponent, &modulus),
        hex("19c31cd6866f0e526d69952eff675947")
    );
}

#[test]
fn modpow_with_a_three_limb_odd_modulus() {
    let exponent = hex("9562b0e6c8c3d7da57c9f356597e6908");
    assert_eq!(
        hex(THREE_LIMB_BASE).modpow(&exponent, &hex(THREE_LIMB_MODULUS)),
        hex("35677977c3d094566c2f5a6cfabe418b5f0b469d0732d334")
    );
}

#[test]
fn modpow_with_a_32_limb_odd_modulus_matches_the_reference() {
    let modulus = odd_operand(SEEDS[3], 32);
    let base = operand(SEEDS[4], 32);
    let exponent = operand(SEEDS[5], 32);
    let result = base.modpow(&exponent, &modulus);
    assert_eq!(result.bits(), 2045);
    assert_eq!(fnv1a(&result), 0x6e18_21a5_22d7_6184);
}

#[test]
fn modpow_with_a_64_limb_odd_modulus_matches_the_reference() {
    let modulus = odd_operand(SEEDS[6], 64);
    let base = operand(SEEDS[7], 64);
    let exponent = operand(SEEDS[0], 16);
    let result = base.modpow(&exponent, &modulus);
    assert_eq!(result.bits(), 4095);
    assert_eq!(fnv1a(&result), 0xcbca_7ba7_1bdc_6e8b);
}

#[test]
fn modpow_with_a_modulus_of_all_ones_limbs() {
    let modulus = hex("ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff");
    let exponent = hex("8000000000000000000000000000000000000000000000000000000000000013");
    assert_eq!(
        BigUint::from(3u8).modpow(&exponent, &modulus),
        hex("65295cb6558f1f1037d5fd0aac5a4910bbb3ce50e680ee1169b9941a9a6fa17c")
    );
}

#[test]
fn modpow_with_a_modulus_whose_top_limb_is_one() {
    let modulus = hex("10000000000000001");
    assert_eq!(
        BigUint::from(5u8).modpow(&hex("10000000000000000000000000"), &modulus),
        hex("e8d3d16bc5c44366")
    );
}

#[test]
fn modpow_agrees_with_repeated_multiplication() {
    let modulus = hex(THREE_LIMB_MODULUS);
    let base = hex(THREE_LIMB_BASE);
    let powers = std::iter::successors(Some(BigUint::ONE), |power| Some(power * &base % &modulus));
    for (exponent, expected) in (0u32..40).zip(powers) {
        assert_eq!(
            base.modpow(&BigUint::from(exponent), &modulus),
            expected,
            "exponent {exponent}"
        );
    }
}

#[test]
fn modpow_with_a_one_limb_even_modulus() {
    let exponent = BigUint::from(1u128 << 70);
    assert_eq!(
        BigUint::from(7u8).modpow(&exponent, &BigUint::from(1000u16)),
        BigUint::from(401u16)
    );
}

#[test]
fn modpow_with_a_two_limb_even_modulus() {
    let modulus = hex("30000000000000000");
    let base = hex("fedcba9876543210123456789abcdef1");
    assert_eq!(
        base.modpow(&BigUint::from(65_537u32), &modulus),
        hex("10034a844a22cdef1")
    );
}

#[test]
fn modpow_with_a_two_limb_even_modulus_and_one_limb_powers() {
    let modulus = BigUint::from((1u128 << 64) + 2);
    assert_eq!(
        BigUint::from(3u8).modpow(&BigUint::from(5u8), &modulus),
        BigUint::from(243u8)
    );
}

#[test]
fn modpow_with_a_power_of_two_modulus() {
    let modulus = BigUint::from(2u8).pow(130);
    let exponent = hex("10000000000000001");
    assert_eq!(
        BigUint::from(3u8).modpow(&exponent, &modulus),
        hex("5670a967b8badc0000000000000003")
    );
}

#[test]
fn modpow_with_a_32_limb_even_modulus_matches_the_reference() {
    let modulus = odd_operand(SEEDS[1], 32) + 1u8;
    let base = operand(SEEDS[2], 32);
    let exponent = operand(SEEDS[3], 4);
    let result = base.modpow(&exponent, &modulus);
    assert_eq!(result.bits(), 2047);
    assert_eq!(fnv1a(&result), 0x77fa_ac07_24ea_8f19);
}

#[test]
fn modpow_with_modulus_one_is_zero() {
    let modulus = BigUint::ONE;
    assert!(
        BigUint::from(5u8)
            .modpow(&BigUint::from(3u8), &modulus)
            .is_zero()
    );
    assert!(BigUint::ZERO.modpow(&BigUint::ZERO, &modulus).is_zero());
    assert!(
        hex(THREE_LIMB_BASE)
            .modpow(&BigUint::ZERO, &modulus)
            .is_zero()
    );
}

#[test]
fn modpow_with_exponent_zero_is_one() {
    let base = hex(THREE_LIMB_BASE);
    assert_eq!(
        base.modpow(&BigUint::ZERO, &hex(THREE_LIMB_MODULUS)),
        BigUint::ONE
    );
    assert_eq!(
        base.modpow(&BigUint::ZERO, &BigUint::from(1000u16)),
        BigUint::ONE
    );
    assert_eq!(
        BigUint::ZERO.modpow(&BigUint::ZERO, &BigUint::from(7u8)),
        BigUint::ONE
    );
}

#[test]
fn modpow_with_exponent_one_reduces_the_base() {
    let base = hex("1000000000000000000000000000000000000000000000000000000000000000000000000011");
    assert_eq!(
        base.modpow(&BigUint::ONE, &hex(THREE_LIMB_MODULUS)),
        hex("52b0824d171fe2ffeab0b672dc19e62c6ec0e550f422114c")
    );
}

#[test]
fn modpow_of_a_base_larger_than_the_modulus() {
    let base = hex("1000000000000000000000000000000000000000000000000000000000000000000000000011");
    assert_eq!(
        base.modpow(&BigUint::from(65_537u32), &hex(THREE_LIMB_MODULUS)),
        hex("213084a0b62fc188c9201775bc29e7612a62ac0d11e4bcd2")
    );
}

#[test]
fn modpow_of_a_multiple_of_the_modulus_is_zero() {
    let modulus = hex(THREE_LIMB_MODULUS);
    let base = &modulus * 5u8;
    assert!(base.modpow(&BigUint::from(3u8), &modulus).is_zero());
}

#[test]
fn modpow_of_zero_is_zero_for_a_positive_exponent() {
    assert!(
        BigUint::ZERO
            .modpow(&BigUint::from(65_537u32), &hex(THREE_LIMB_MODULUS))
            .is_zero()
    );
}

#[test]
fn modpow_of_the_modulus_minus_one_alternates_between_two_values() {
    let modulus = hex(THREE_LIMB_MODULUS);
    let base = &modulus - 1u8;
    assert_eq!(base.modpow(&BigUint::from(65_537u32), &modulus), base);
    assert_eq!(
        base.modpow(&BigUint::from(65_536u32), &modulus),
        BigUint::ONE
    );
}

#[test]
#[should_panic(expected = "attempt to calculate with zero modulus!")]
fn modpow_with_a_zero_modulus_panics() {
    let _ = BigUint::from(2u8).modpow(&BigUint::from(3u8), &BigUint::ZERO);
}

#[test]
fn rsa_decryption_recovers_the_message() {
    let modulus = rsa_modulus();
    let message = BigUint::from_bytes_be(b"flag{montgomery_multiplication}");
    let ciphertext = message.modpow(&BigUint::from(65_537u32), &modulus);
    assert_ne!(ciphertext, message);
    assert_eq!(ciphertext.modpow(&big(RSA_D), &modulus), message);
}

#[test]
fn rsa_ciphertext_matches_the_reference() {
    let message = BigUint::from_bytes_be(b"flag{montgomery_multiplication}");
    let ciphertext = message.modpow(&BigUint::from(65_537u32), &rsa_modulus());
    assert_eq!(ciphertext.bits(), 2048);
    assert_eq!(fnv1a(&ciphertext), 0x7b4e_a5bc_fbab_ba84);
}

#[test]
fn rsa_signature_verifies_with_the_public_exponent() {
    let modulus = rsa_modulus();
    let message = BigUint::from_bytes_be(b"flag{montgomery_multiplication}");
    let signature = message.modpow(&big(RSA_D), &modulus);
    assert_eq!(fnv1a(&signature), 0x1ef9_3fb1_93e1_2e0f);
    assert_eq!(
        signature.modpow(&BigUint::from(65_537u32), &modulus),
        message
    );
}

#[test]
fn fermat_little_theorem_holds_for_a_two_limb_mersenne_prime() {
    let prime = mersenne(127);
    let exponent = &prime - 1u8;
    for base in [2u128, 3, 12_345, 1 << 100] {
        assert_eq!(
            BigUint::from(base).modpow(&exponent, &prime),
            BigUint::ONE,
            "base {base}"
        );
    }
}

#[test]
fn fermat_little_theorem_holds_for_a_nine_limb_mersenne_prime() {
    let prime = mersenne(521);
    let exponent = &prime - 1u8;
    for base in [2u128, 3, 12_345, u128::MAX] {
        assert_eq!(
            BigUint::from(base).modpow(&exponent, &prime),
            BigUint::ONE,
            "base {base}"
        );
    }
}

#[test]
fn fermat_little_theorem_holds_for_a_1024_bit_prime() {
    let prime = big(RSA_P);
    let exponent = &prime - 1u8;
    let flag = BigUint::from_bytes_be(b"flag{fermat}");
    for base in [BigUint::from(2u8), BigUint::from(3u8), flag.clone()] {
        assert_eq!(base.modpow(&exponent, &prime), BigUint::ONE);
    }
    assert_eq!(flag.modpow(&prime, &prime), flag);
}

#[test]
fn fermat_test_rejects_the_rsa_modulus() {
    let modulus = rsa_modulus();
    let exponent = &modulus - 1u8;
    assert_ne!(BigUint::from(2u8).modpow(&exponent, &modulus), BigUint::ONE);
}
