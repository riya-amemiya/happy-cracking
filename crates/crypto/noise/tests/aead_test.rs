use hc_encoding::hex::{decode_hex, encode_bytes};
use hc_noise::aead::{TAG, open, open_in_place, seal, seal_in_place};
use hc_noise::blake2s;

const PLAINTEXT: &[u8] = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
const CIPHERTEXT: &str = "d31a8d34648e60db7b86afbc53ef7ec2a4aded51296e08fea9e2b5a736ee62d63dbea45e8ca9671282fafb69da92728b1a71de0a9e060b2905d6a5b67ecd3b3692ddbd7f2d778b8c9803aee328091b58fab324e4fad675945585808b4831d7bc3ff4def08e4b7a9de576d26586cec64b6116";
const TAG_HEX: &str = "1ae10b594f09e26a7e902ecbd0600691";

fn key() -> [u8; 32] {
    std::array::from_fn(|i| 0x80 + i as u8)
}

fn nonce() -> [u8; 12] {
    decode_hex("070000004041424344454647")
        .unwrap()
        .try_into()
        .unwrap()
}

fn ad() -> Vec<u8> {
    decode_hex("50515253c0c1c2c3c4c5c6c7").unwrap()
}

fn sealed() -> Vec<u8> {
    let mut out = vec![0; PLAINTEXT.len() + TAG];
    assert_eq!(
        seal(&key(), &nonce(), &ad(), PLAINTEXT, &mut out),
        Some(out.len())
    );
    out
}

#[test]
fn rfc8439_seal() {
    let out = sealed();
    let (text, tag) = out.split_at(PLAINTEXT.len());
    assert_eq!(encode_bytes(text), CIPHERTEXT);
    assert_eq!(encode_bytes(tag), TAG_HEX);
}

#[test]
fn rfc8439_open() {
    let mut out = vec![0; PLAINTEXT.len()];
    assert_eq!(
        open(&key(), &nonce(), &ad(), &sealed(), &mut out),
        Some(PLAINTEXT.len())
    );
    assert_eq!(out, PLAINTEXT);
}

#[test]
fn in_place_matches_out_of_place() {
    let mut data = PLAINTEXT.to_vec();
    let tag = seal_in_place(&key(), &nonce(), &ad(), &mut data);
    assert_eq!(encode_bytes(&data), CIPHERTEXT);
    assert_eq!(encode_bytes(&tag), TAG_HEX);
    assert!(open_in_place(&key(), &nonce(), &ad(), &mut data, &tag));
    assert_eq!(data, PLAINTEXT);
}

#[test]
fn flipped_bits_fail_to_open() {
    let original = sealed();
    let mut out = vec![0; PLAINTEXT.len()];
    for at in [0, PLAINTEXT.len() / 2, PLAINTEXT.len(), original.len() - 1] {
        let mut tampered = original.clone();
        tampered[at] ^= 1;
        assert_eq!(
            open(&key(), &nonce(), &ad(), &tampered, &mut out),
            None,
            "byte {at}"
        );
    }
}

#[test]
fn other_associated_data_fails_to_open() {
    let mut out = vec![0; PLAINTEXT.len()];
    assert_eq!(
        open(&key(), &nonce(), b"flag{ad}", &sealed(), &mut out),
        None
    );
}

#[test]
fn failed_in_place_open_leaves_the_data() {
    let mut data = PLAINTEXT.to_vec();
    let mut tag = seal_in_place(&key(), &nonce(), &ad(), &mut data);
    tag[0] ^= 1;
    let before = data.clone();
    assert!(!open_in_place(&key(), &nonce(), &ad(), &mut data, &tag));
    assert_eq!(data, before);
}

#[test]
fn empty_plaintext_carries_only_a_tag() {
    let mut out = [0; TAG];
    assert_eq!(seal(&key(), &nonce(), b"", b"", &mut out), Some(TAG));
    let mut back = [0; 0];
    assert_eq!(open(&key(), &nonce(), b"", &out, &mut back), Some(0));
}

#[test]
fn short_buffers_are_refused() {
    let mut out = vec![0; PLAINTEXT.len() + TAG - 1];
    assert_eq!(seal(&key(), &nonce(), &ad(), PLAINTEXT, &mut out), None);
    let mut back = vec![0; PLAINTEXT.len() - 1];
    assert_eq!(open(&key(), &nonce(), &ad(), &sealed(), &mut back), None);
    assert_eq!(
        open(&key(), &nonce(), &ad(), &[0; TAG - 1], &mut back),
        None
    );
}

#[test]
fn long_message_matches_reference() {
    let key: [u8; 32] = std::array::from_fn(|i| (i as u8).wrapping_mul(7).wrapping_add(3));
    let nonce: [u8; 12] = decode_hex("000000000706050403020100")
        .unwrap()
        .try_into()
        .unwrap();
    let plain: Vec<u8> = (0..65519).map(|i| (i % 251) as u8).collect();
    let mut out = vec![0; plain.len() + TAG];
    assert_eq!(
        seal(&key, &nonce, b"flag{aead}", &plain, &mut out),
        Some(out.len())
    );
    let (text, tag) = out.split_at(plain.len());
    assert_eq!(encode_bytes(tag), "f5e052e291d7337d96042721926d9d73");
    assert_eq!(
        encode_bytes(&blake2s::hash(&[text])),
        "14eba1130746de3a75bf20f3146f61abc7a5e4c98eabddc2401c18814eacf957"
    );
    let mut back = vec![0; plain.len()];
    assert_eq!(
        open(&key, &nonce, b"flag{aead}", &out, &mut back),
        Some(plain.len())
    );
    assert_eq!(back, plain);
}
