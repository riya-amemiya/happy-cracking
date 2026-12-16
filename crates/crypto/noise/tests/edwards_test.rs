use hc_encoding::hex::{decode_hex, encode_bytes};
use hc_noise::edwards::Point;
use hc_noise::x25519;

const ORDER: &str = "edd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010";

fn bytes(hex: &str) -> [u8; 32] {
    decode_hex(hex).unwrap().try_into().unwrap()
}

fn small(value: u64) -> [u8; 32] {
    let mut scalar = [0; 32];
    scalar[..8].copy_from_slice(&value.to_le_bytes());
    scalar
}

fn identity() -> [u8; 32] {
    small(1)
}

fn scalars() -> Vec<[u8; 32]> {
    vec![
        [0; 32],
        small(1),
        small(2),
        small(0xdead_beef),
        std::array::from_fn(|i| (i as u8).wrapping_mul(29).wrapping_add(3)),
        std::array::from_fn(|i| (i as u8).wrapping_mul(29).wrapping_add(3) | 0x80),
        [0xff; 32],
    ]
}

#[test]
fn base_point_has_the_standard_encoding() {
    assert_eq!(
        encode_bytes(&Point::BASE.compress()),
        "5866666666666666666666666666666666666666666666666666666666666666"
    );
}

#[test]
fn base_point_maps_to_montgomery_nine() {
    assert_eq!(Point::BASE.to_montgomery(), x25519::BASE_POINT);
}

#[test]
fn identity_compresses_to_one() {
    assert_eq!(Point::IDENTITY.compress(), identity());
}

#[test]
fn decompress_roundtrips_compressed_points() {
    for scalar in scalars() {
        let encoded = Point::mul_base(&scalar).compress();
        let point = Point::decompress(&encoded).expect("on the curve");
        assert_eq!(point.compress(), encoded);
    }
}

#[test]
fn decompress_rejects_non_canonical_y() {
    let mut p = [0xff; 32];
    p[0] = 0xed;
    p[31] = 0x7f;
    assert!(Point::decompress(&p).is_none());
    let mut key = [0xff; 32];
    key[31] = 0x7f;
    assert!(Point::decompress(&key).is_none());
}

#[test]
fn decompress_rejects_zero_x_with_sign_bit() {
    let mut encoded = identity();
    encoded[31] |= 0x80;
    assert!(Point::decompress(&encoded).is_none());
}

#[test]
fn decompress_rejects_y_off_the_curve() {
    assert!(Point::decompress(&small(2)).is_none());
}

#[test]
fn mul_base_matches_variable_base_multiplication() {
    for scalar in scalars() {
        assert_eq!(
            Point::mul_base(&scalar).compress(),
            Point::BASE.mul(&scalar).compress()
        );
    }
}

#[test]
fn order_times_base_is_identity() {
    assert_eq!(Point::mul_base(&bytes(ORDER)).compress(), identity());
    assert_eq!(Point::BASE.mul(&bytes(ORDER)).compress(), identity());
}

#[test]
fn multiplication_distributes_over_scalar_addition() {
    let sum = Point::mul_base(&small(1_000_003)).add(&Point::mul_base(&small(77)));
    assert_eq!(
        sum.compress(),
        Point::mul_base(&small(1_000_080)).compress()
    );
}

#[test]
fn variable_base_multiplication_composes() {
    let point = Point::mul_base(&small(12_345));
    assert_eq!(
        point.mul(&small(678)).compress(),
        Point::mul_base(&small(12_345 * 678)).compress()
    );
}

#[test]
fn add_and_neg_cancel() {
    let point = Point::mul_base(&small(31_337));
    assert_eq!(point.add(&point.neg()).compress(), identity());
}

#[test]
fn double_matches_add() {
    let point = Point::mul_base(&small(4_242));
    assert_eq!(point.double().compress(), point.add(&point).compress());
}

#[test]
fn rfc8032_public_keys() {
    for (scalar, public) in [
        (
            "307c83864f2833cb427a2ef1c00a013cfdff2768d980c0a3a520f006904de94f",
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
        ),
        (
            "68bd9ed75882d52815a97585caf4790a7f6c6b3b7f821c5e259a24b02e502e51",
            "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
        ),
    ] {
        assert_eq!(
            encode_bytes(&Point::mul_base(&bytes(scalar)).compress()),
            public
        );
    }
}
