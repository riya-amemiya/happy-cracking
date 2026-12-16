use hc_encoding::hex::{decode_hex, encode_bytes};
use hc_noise::poly1305::{Poly1305, mac};

fn key() -> [u8; 32] {
    decode_hex("85d6be7857556d337f4452fe42d506a80103808afb0db2fd4abff6af4149f51b")
        .unwrap()
        .try_into()
        .unwrap()
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

#[test]
fn rfc8439_tag() {
    assert_eq!(
        encode_bytes(&mac(&key(), b"Cryptographic Forum Research Group")),
        "a8061dc1305136c6c22b8baf0c0127a9"
    );
}

#[test]
fn empty_message() {
    assert_eq!(
        encode_bytes(&mac(&key(), b"")),
        "0103808afb0db2fd4abff6af4149f51b"
    );
}

#[test]
fn multi_block_partial_tail() {
    let message: Vec<u8> = (0..33).collect();
    assert_eq!(
        encode_bytes(&mac(&key(), &message)),
        "4b43c889c067c2fa13a0f416f5b91d74"
    );
}

#[test]
fn long_messages_match_reference() {
    for (len, tag) in [
        (1024, "aa0a05a39fee93ec92555d719e0b38cb"),
        (5000, "f8db77ab9849d5a32ba355ab2cefed35"),
        (65519, "d06da5ac061dd2cef74c3775c506f7a6"),
    ] {
        assert_eq!(
            encode_bytes(&mac(&key(), &pattern(len))),
            tag,
            "length {len}"
        );
    }
}

#[test]
fn all_ones_key_and_message_carry_through() {
    let key = [0xff; 32];
    for (len, tag) in [
        (1024, "25d4926a53bb480da228ec61e0a31a38"),
        (65519, "8dae94fc18ac63c76ba1aaea1b4526fa"),
    ] {
        assert_eq!(
            encode_bytes(&mac(&key, &vec![0xff; len])),
            tag,
            "length {len}"
        );
    }
}

#[test]
fn incremental_matches_mac() {
    let message: Vec<u8> = (0..33).collect();
    let mut poly = Poly1305::new(&key());
    poly.update_padded(&message[..32]);
    poly.update_final_partial(&message[32..]);
    assert_eq!(poly.finalize(), mac(&key(), &message));
}

#[test]
fn chunked_updates_match_mac() {
    let message = pattern(5000);
    for chunk in [16, 64, 1024, 4096] {
        let mut poly = Poly1305::new(&key());
        let (whole, tail) = message.split_at(message.len() - message.len() % chunk);
        for part in whole.chunks(chunk) {
            poly.update_padded(part);
        }
        poly.update_final_partial(tail);
        assert_eq!(poly.finalize(), mac(&key(), &message), "chunk {chunk}");
    }
}

#[test]
fn update_padded_pads_with_zeros() {
    let mut padded = Poly1305::new(&key());
    padded.update_padded(b"flag{p}");
    let mut explicit = Poly1305::new(&key());
    explicit.update_padded(&[b"flag{p}".as_slice(), &[0u8; 9]].concat());
    assert_eq!(padded.finalize(), explicit.finalize());
}
