use hc_encoding::hex::{decode_hex, encode_bytes};
use hc_noise::chacha20::{BATCH, ChaCha20, block, xor_stream};

const PLAINTEXT: &[u8] = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";

fn nonce(hex: &str) -> [u8; 12] {
    decode_hex(hex).unwrap().try_into().unwrap()
}

fn key() -> [u8; 32] {
    std::array::from_fn(|i| i as u8)
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

fn keystream(counter: u32, nonce: &[u8; 12], len: usize) -> Vec<u8> {
    (0..len.div_ceil(64) as u32)
        .flat_map(|i| block(&key(), counter.wrapping_add(i), nonce))
        .take(len)
        .collect()
}

#[test]
fn rfc8439_block() {
    assert_eq!(
        encode_bytes(&block(&key(), 1, &nonce("000000090000004a00000000"))),
        "10f1e7e4d13b5915500fdd1fa32071c4c7d1f4c733c068030422aa9ac3d46c4ed2826446079faa0914c2d705d98b02a2b5129cd1de164eb9cbd083e8a2503c4e"
    );
}

#[test]
fn rfc8439_encryption() {
    let mut data = PLAINTEXT.to_vec();
    xor_stream(&key(), 1, &nonce("000000000000004a00000000"), &mut data);
    assert_eq!(
        encode_bytes(&data),
        "6e2e359a2568f98041ba0728dd0d6981e97e7aec1d4360c20a27afccfd9fae0bf91b65c5524733ab8f593dabcd62b3571639d624e65152ab8f530c359f0861d807ca0dbf500d6a6156a38e088a22b65e52bc514d16ccf806818ce91ab77937365af90bbf74a35be6b40b8eedf2785e42874d"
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
    assert_eq!(data, keystream(5, &nonce, 130));
}

#[test]
fn stream_continues_across_batches() {
    let nonce = nonce("0a0b0c0d0e0f101112131415");
    for len in [BATCH - 1, BATCH, BATCH + 1, 3 * BATCH + 77] {
        let mut data = vec![0u8; len];
        xor_stream(&key(), 9, &nonce, &mut data);
        assert_eq!(data, keystream(9, &nonce, len), "length {len}");
    }
}

#[test]
fn counter_wraps_after_the_last_block() {
    let nonce = nonce("000000000000000000000001");
    let mut data = vec![0u8; 200];
    xor_stream(&key(), u32::MAX - 1, &nonce, &mut data);
    assert_eq!(data, keystream(u32::MAX - 1, &nonce, 200));
}

#[test]
fn xor_writes_the_same_bytes_as_apply() {
    let cipher = ChaCha20::new(&key(), &nonce("1f1e1d1c1b1a191817161514"));
    for len in [0, 1, 63, 64, 65, BATCH + 5, 2 * BATCH] {
        let input = pattern(len);
        let mut output = vec![0u8; len];
        cipher.xor(3, &input, &mut output);
        let mut in_place = input.clone();
        cipher.apply(3, &mut in_place);
        assert_eq!(output, in_place, "length {len}");
    }
}

#[test]
fn block_method_matches_free_function() {
    let nonce = nonce("000000090000004a00000000");
    assert_eq!(
        ChaCha20::new(&key(), &nonce).block(1),
        block(&key(), 1, &nonce)
    );
}
