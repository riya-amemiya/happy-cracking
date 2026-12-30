mod common;

use common::unhex;
use hc_tls_provider::digest::HashAlg;
use hc_tls_provider::hmac::{hkdf_expand, hkdf_extract, sign};

fn key_bytes(key: &str) -> Vec<u8> {
    if key.is_empty() {
        vec![0xaa; 131]
    } else {
        unhex(key)
    }
}

const CASES: &[(&str, &str, &str, &str, &str)] = &[
    (
        "0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b",
        "4869205468657265",
        "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
        "afd03944d84895626b0825f4ab46907f15f9dadbe4101ec682aa034c7cebc59cfaea9ea9076ede7f4af152e8b2fa9cb6",
        "87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cdedaa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854",
    ),
    (
        "4a656665",
        "7768617420646f2079612077616e7420666f72206e6f7468696e673f",
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
        "af45d2e376484031617f78d2b58a6b1b9c7ef464f5a01b47e42ec3736322445e8e2240ca5e69e2c78b3239ecfab21649",
        "164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea2505549758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737",
    ),
    (
        "",
        "54657374205573696e67204c6172676572205468616e20426c6f636b2d53697a65204b6579202d2048617368204b6579204669727374",
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54",
        "4ece084485813e9088d2c63a041bc5b44f9ef1012a2b588f3cd11f05033ac4c60c2ef6ab4030fe8296248df163f44952",
        "80b24263c7c1a3ebb71493c1dd7be8b49b46d1f41b4aeec1121b013783f8f3526b56d037e05f2598bd0fd2215d6a1e5295e64f73f63f0aec8b915a985d786598",
    ),
];

#[test]
fn sign_matches_rfc4231_for_sha256() {
    for (key, data, expected, _, _) in CASES {
        assert_eq!(
            sign(HashAlg::Sha256, &key_bytes(key), &[&unhex(data)]),
            unhex(expected)
        );
    }
}

#[test]
fn sign_matches_rfc4231_for_sha384() {
    for (key, data, _, expected, _) in CASES {
        assert_eq!(
            sign(HashAlg::Sha384, &key_bytes(key), &[&unhex(data)]),
            unhex(expected)
        );
    }
}

#[test]
fn sign_matches_rfc4231_for_sha512() {
    for (key, data, _, _, expected) in CASES {
        assert_eq!(
            sign(HashAlg::Sha512, &key_bytes(key), &[&unhex(data)]),
            unhex(expected)
        );
    }
}

#[test]
fn sign_over_parts_matches_sign_over_their_concatenation() {
    assert_eq!(
        sign(HashAlg::Sha256, b"secret", &[b"fl", b"ag", b"{h", b"mac}"]),
        sign(HashAlg::Sha256, b"secret", &[b"flag{hmac}"])
    );
}

#[test]
fn sign_returns_a_tag_as_long_as_the_hash() {
    assert_eq!(sign(HashAlg::Sha256, b"", &[]).len(), 32);
    assert_eq!(sign(HashAlg::Sha384, b"", &[]).len(), 48);
    assert_eq!(sign(HashAlg::Sha512, b"", &[]).len(), 64);
}

#[test]
fn hkdf_matches_rfc5869_with_salt_and_info() {
    let prk = hkdf_extract(
        HashAlg::Sha256,
        &unhex("000102030405060708090a0b0c"),
        &[0x0b; 22],
    );
    assert_eq!(
        prk,
        unhex("077709362c2e32df0ddc3f0dc47bba6390b6c73bb50f9c3122ec844ad7c2b3e5")
    );
    assert_eq!(
        hkdf_expand(HashAlg::Sha256, &prk, &[&unhex("f0f1f2f3f4f5f6f7f8f9")], 42),
        unhex(
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
        )
    );
}

#[test]
fn hkdf_matches_rfc5869_without_salt_or_info() {
    let prk = hkdf_extract(HashAlg::Sha256, &[], &[0x0b; 22]);
    assert_eq!(
        prk,
        unhex("19ef24a32c717b167f33a91d6f648bdf96596776afdb6377ac434c1c293ccb04")
    );
    assert_eq!(
        hkdf_expand(HashAlg::Sha256, &prk, &[], 42),
        unhex(
            "8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d9d201395faa4b61a96c8"
        )
    );
}

#[test]
fn hkdf_expand_over_info_parts_matches_their_concatenation() {
    let prk = hkdf_extract(HashAlg::Sha384, &[], b"flag{hkdf}");
    assert_eq!(
        prk,
        unhex(
            "3ce6e591334eef6b4cc526ce42d9e4989abb643bb22b52d9e37bfd4309bf2d8270dde698e642db344320e8b31aaad0b2"
        )
    );
    assert_eq!(
        hkdf_expand(HashAlg::Sha384, &prk, &[b"tls13 ", b"key"], 16),
        unhex("d2f5d49e5b519f096a7fbdaba3c326b9")
    );
}

#[test]
fn hkdf_expand_returns_exactly_the_requested_length() {
    let prk = hkdf_extract(HashAlg::Sha256, &unhex("73616c74"), b"ikm");
    for len in [0, 1, 31, 32, 33, 100] {
        assert_eq!(
            hkdf_expand(HashAlg::Sha256, &prk, &[b"info"], len).len(),
            len
        );
    }
}

#[test]
fn hkdf_expand_refuses_more_than_255_blocks() {
    let prk = hkdf_extract(HashAlg::Sha256, &[], b"ikm");
    assert_eq!(
        hkdf_expand(HashAlg::Sha256, &prk, &[], 32 * 255).len(),
        32 * 255
    );
    assert!(hkdf_expand(HashAlg::Sha256, &prk, &[], 32 * 255 + 1).is_empty());
    assert!(hkdf_expand(HashAlg::Sha384, &prk, &[], 48 * 255 + 1).is_empty());
    assert!(hkdf_expand(HashAlg::Sha512, &prk, &[], 64 * 255 + 1).is_empty());
}

#[test]
fn hkdf_expand_keeps_its_rfc5869_prefix_at_255_blocks() {
    let prk = hkdf_extract(HashAlg::Sha256, &[], &[0x0b; 22]);
    let short = hkdf_expand(HashAlg::Sha256, &prk, &[], 42);
    let long = hkdf_expand(HashAlg::Sha256, &prk, &[], 32 * 255);
    assert_eq!(
        short,
        unhex(
            "8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d9d201395faa4b61a96c8"
        )
    );
    assert_eq!(long.len(), 32 * 255);
    assert_eq!(&long[..42], short.as_slice());
}
