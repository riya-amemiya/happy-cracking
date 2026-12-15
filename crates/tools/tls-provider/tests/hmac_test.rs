mod common;

use common::unhex;
use hc_tls_provider::hmac::{HMAC_SHA256, HMAC_SHA384, HMAC_SHA512};
use rustls::crypto::hmac::Hmac;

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
fn rfc4231_sha256() {
    for (key, data, expected, _, _) in CASES {
        let tag = HMAC_SHA256.with_key(&key_bytes(key)).sign(&[&unhex(data)]);
        assert_eq!(tag.as_ref(), unhex(expected));
    }
}

#[test]
fn rfc4231_sha384() {
    for (key, data, _, expected, _) in CASES {
        let tag = HMAC_SHA384.with_key(&key_bytes(key)).sign(&[&unhex(data)]);
        assert_eq!(tag.as_ref(), unhex(expected));
    }
}

#[test]
fn rfc4231_sha512() {
    for (key, data, _, _, expected) in CASES {
        let tag = HMAC_SHA512.with_key(&key_bytes(key)).sign(&[&unhex(data)]);
        assert_eq!(tag.as_ref(), unhex(expected));
    }
}

#[test]
fn sign_concat_matches_sign() {
    let key = HMAC_SHA256.with_key(b"secret");
    assert_eq!(
        key.sign_concat(b"fl", &[b"ag", b"{h"], b"mac}").as_ref(),
        key.sign(&[b"flag{hmac}"]).as_ref()
    );
}

#[test]
fn key_reuse_is_stateless() {
    let key = HMAC_SHA384.with_key(b"secret");
    assert_eq!(
        key.sign(&[b"flag{a}"]).as_ref(),
        key.sign(&[b"flag{a}"]).as_ref()
    );
}

#[test]
fn lengths() {
    assert_eq!(HMAC_SHA256.hash_output_len(), 32);
    assert_eq!(HMAC_SHA384.hash_output_len(), 48);
    assert_eq!(HMAC_SHA512.hash_output_len(), 64);
    assert_eq!(HMAC_SHA256.with_key(b"").tag_len(), 32);
    assert_eq!(HMAC_SHA384.with_key(b"").tag_len(), 48);
    assert_eq!(HMAC_SHA512.with_key(b"").tag_len(), 64);
}
