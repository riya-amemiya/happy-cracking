mod common;

use common::unhex;
use hc_tls_provider::chacha20::{block, xor_stream};

const PLAINTEXT: &[u8] = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";

fn nonce(hex: &str) -> [u8; 12] {
    unhex(hex).try_into().unwrap()
}

fn key() -> [u8; 32] {
    std::array::from_fn(|i| i as u8)
}

#[test]
fn rfc8439_block() {
    let nonce: [u8; 12] = unhex("000000090000004a00000000").try_into().unwrap();
    assert_eq!(
        block(&key(), 1, &nonce).to_vec(),
        unhex(
            "10f1e7e4d13b5915500fdd1fa32071c4c7d1f4c733c068030422aa9ac3d46c4ed2826446079faa0914c2d705d98b02a2b5129cd1de164eb9cbd083e8a2503c4e"
        )
    );
}

#[test]
fn rfc8439_encryption() {
    let nonce: [u8; 12] = unhex("000000000000004a00000000").try_into().unwrap();
    let mut data = PLAINTEXT.to_vec();
    xor_stream(&key(), 1, &nonce, &mut data);
    assert_eq!(
        data,
        unhex(
            "6e2e359a2568f98041ba0728dd0d6981e97e7aec1d4360c20a27afccfd9fae0bf91b65c5524733ab8f593dabcd62b3571639d624e65152ab8f530c359f0861d807ca0dbf500d6a6156a38e088a22b65e52bc514d16ccf806818ce91ab77937365af90bbf74a35be6b40b8eedf2785e42874d"
        )
    );
}

#[test]
fn roundtrip() {
    let nonce = nonce("070707070707070707070707");
    let mut data = b"flag{chacha20}".to_vec();
    xor_stream(&key(), 1, &nonce, &mut data);
    assert_ne!(data, b"flag{chacha20}");
    xor_stream(&key(), 1, &nonce, &mut data);
    assert_eq!(data, b"flag{chacha20}");
}

#[test]
fn empty_input() {
    let mut data = Vec::new();
    xor_stream(&key(), 1, &nonce("000000000000000000000000"), &mut data);
    assert_eq!(data, Vec::<u8>::new());
}

#[test]
fn stream_continues_across_blocks() {
    let nonce = nonce("030303030303030303030303");
    let mut data = vec![0u8; 130];
    xor_stream(&key(), 5, &nonce, &mut data);
    let expected: Vec<u8> = (5..8)
        .flat_map(|c| block(&key(), c, &nonce))
        .take(130)
        .collect();
    assert_eq!(data, expected);
}
