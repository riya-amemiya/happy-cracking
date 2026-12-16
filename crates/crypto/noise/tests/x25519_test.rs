use hc_encoding::hex::{decode_hex, encode_bytes};
use hc_noise::x25519;

const VECTORS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "010e1b2835424f5c697683909daab7c4d1deebf805121f2c394653606d7a8794",
        "031425364758697a8b9cadbecfe0f102132435465768798a9bacbdcedff00112",
        "3c58087c24435f33eaa89fc528d5b10c31953d353ee3b3b1e4c9254ad98a814d",
        "8b849d256373431c639f77ffbc2a73e31574c47eb80018e6b7d0bd20b123e22a",
        "845e2b73f758a5dffbd8981f166381fbd75f652024f7473d95f9e1c3303be42a",
    ),
    (
        "1e2b3845525f6c798693a0adbac7d4e1eefb0815222f3c495663707d8a97a4b1",
        "2233445566778899aabbccddeeff102132435465768798a9bacbdcedfe0f2031",
        "a65becf7204cbb01a72c11fba6034e8528f6989fe02138b4d473c4de084c4655",
        "73b951dacaae145661f87c21ef9fc0ff0be5701400459853a9f62e0630e4353d",
        "977026ac9fa9499eace35fc2b7333220abebac38c1db03583cf60a4f48d2285b",
    ),
    (
        "3b4855626f7c8996a3b0bdcad7e4f1fe0b1825323f4c596673808d9aa7b4c1ce",
        "415263748596a7b8c9daebfc0d1e2f405162738495a6b7c8d9eafb0c1d2e3f50",
        "93f1260616e7855bcacb5f1aa378c6e9674a87fdd0eea7fa09d907e7a8df7107",
        "f8ff6eef57fff933562359a7a129538ea4307714a3949a7cfc9772d2743aff29",
        "ac13f0ca551e9e05e82588e2a98be160e81a0c4eb4fa2cf7f8e671e6de36ab45",
    ),
];

fn key(s: &str) -> [u8; 32] {
    decode_hex(s).unwrap().try_into().expect("32 bytes")
}

#[test]
fn public_keys_match_reference() {
    for (a, b, pub_a, pub_b, _) in VECTORS {
        assert_eq!(x25519::public_key(&key(a)), key(pub_a));
        assert_eq!(x25519::public_key(&key(b)), key(pub_b));
    }
}

#[test]
fn public_key_matches_the_ladder_on_the_base_point() {
    for (a, b, ..) in VECTORS {
        for scalar in [key(a), key(b), [0; 32], [0xff; 32]] {
            assert_eq!(
                x25519::public_key(&scalar),
                x25519::x25519(&scalar, &x25519::BASE_POINT)
            );
        }
    }
}

#[test]
fn shared_secrets_match_reference_from_both_sides() {
    for (a, b, pub_a, pub_b, shared) in VECTORS {
        let from_a = x25519::shared_secret(&key(a), &key(pub_b)).expect("non-zero");
        let from_b = x25519::shared_secret(&key(b), &key(pub_a)).expect("non-zero");
        assert_eq!(from_a, key(shared));
        assert_eq!(from_a, from_b);
    }
}

#[test]
fn rfc7748_iterations() {
    let mut k = x25519::BASE_POINT;
    let mut u = x25519::BASE_POINT;
    for round in 1..=1000 {
        let next = x25519::x25519(&k, &u);
        u = k;
        k = next;
        if round == 1 {
            assert_eq!(
                encode_bytes(&k),
                "422c8e7a6227d7bca1350b3e2bb7279f7897b87bb6854b783c60e80311ae3079"
            );
        }
    }
    assert_eq!(
        encode_bytes(&k),
        "684cf59ba83309552800ef566f2f4d3c1c3887c49360e3875f2eb94d99532c51"
    );
}

#[test]
fn base_point_is_nine() {
    let mut expected = [0u8; 32];
    expected[0] = 9;
    assert_eq!(x25519::BASE_POINT, expected);
}

#[test]
fn x25519_ignores_the_top_bit_of_u() {
    let (a, _, _, pub_b, shared) = VECTORS[0];
    let mut peer = key(pub_b);
    peer[31] |= 0x80;
    assert_eq!(x25519::x25519(&key(a), &peer), key(shared));
}

#[test]
fn low_order_points_give_no_shared_secret() {
    let scalar = key(VECTORS[0].0);
    assert!(x25519::shared_secret(&scalar, &[0u8; 32]).is_none());
    let mut one = [0u8; 32];
    one[0] = 1;
    assert!(x25519::shared_secret(&scalar, &one).is_none());
}
