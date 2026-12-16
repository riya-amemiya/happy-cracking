use hc_digest::{Digest, LANES, Sha1};
use hc_encoding::hex::encode_bytes;

const TWO_BLOCKS: &[u8] = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";

const LONG: &[u8] = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";

fn pattern() -> Vec<u8> {
    (0..300).map(|i| (i % 251) as u8).collect()
}

fn fork_digest<D: Digest>(data: &[u8]) -> D::Output {
    let mut hasher = D::new();
    hasher.update(&data[..100]);
    let fork = hasher.clone();
    hasher.update(b"ignored");
    let mut fork = fork;
    fork.update(&data[100..]);
    fork.finalize()
}

#[test]
fn digests_the_empty_input() {
    assert_eq!(
        encode_bytes(&Sha1::digest(b"")),
        "da39a3ee5e6b4b0d3255bfef95601890afd80709"
    );
}

#[test]
fn digests_abc() {
    assert_eq!(
        encode_bytes(&Sha1::digest(b"abc")),
        "a9993e364706816aba3e25717850c26c9cd0d89d"
    );
}

#[test]
fn digests_the_448_bit_message_that_pads_into_a_second_block() {
    assert_eq!(
        encode_bytes(&Sha1::digest(TWO_BLOCKS)),
        "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
    );
}

#[test]
fn digests_the_896_bit_message() {
    assert_eq!(
        encode_bytes(&Sha1::digest(LONG)),
        "a49b2446a02c645bf419f995b67091253a04a259"
    );
}

#[test]
fn digests_a_million_a() {
    assert_eq!(
        encode_bytes(&Sha1::digest(&[b'a'; 1_000_000])),
        "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
    );
}

#[test]
fn digests_every_prefix_length_up_to_300_bytes() {
    let data = pattern();
    let mut chain = Sha1::new();
    for len in 0..=300 {
        chain.update(&Sha1::digest(&data[..len]));
    }
    assert_eq!(
        encode_bytes(&chain.finalize()),
        "6804e4ea9a6a8d4892d67a40ced19afe1455116c"
    );
}

#[test]
fn update_in_two_parts_matches_one_shot_at_every_split() {
    let data = pattern();
    let whole = Sha1::digest(&data);
    for split in 0..=data.len() {
        let mut hasher = Sha1::new();
        hasher.update(&data[..split]);
        hasher.update(&data[split..]);
        assert_eq!(hasher.finalize(), whole, "split={split}");
    }
}

#[test]
fn clone_continues_from_the_same_state() {
    let data = pattern();
    let mut hasher = Sha1::new();
    hasher.update(&data[..150]);
    let mut fork = hasher.clone();
    hasher.update(&data[150..]);
    fork.update(&data[150..]);
    assert_eq!(hasher.finalize(), fork.finalize());
    assert_eq!(fork_digest::<Sha1>(&data), Sha1::digest(&data));
}

fn lane_messages() -> [Vec<u8>; LANES] {
    let data = pattern();
    std::array::from_fn(|lane| data.iter().map(|byte| byte ^ lane as u8).collect())
}

#[test]
fn digest_lanes_matches_digest_at_every_length_up_to_300_bytes() {
    let lanes = lane_messages();
    for len in 0..=300 {
        let messages = std::array::from_fn(|lane| &lanes[lane][..len]);
        assert_eq!(
            Sha1::digest_lanes(messages),
            messages.map(Sha1::digest),
            "len={len}"
        );
    }
}

#[test]
fn digest_lanes_matches_digest_for_different_lengths_of_the_same_block_count() {
    let lanes = lane_messages();
    for lengths in [
        [0, 3, 10, 20, 30, 40, 50, 55],
        [56, 57, 60, 64, 70, 100, 110, 119],
    ] {
        let messages = std::array::from_fn(|lane| &lanes[lane][..lengths[lane]]);
        assert_eq!(Sha1::digest_lanes(messages), messages.map(Sha1::digest));
    }
}

#[test]
fn digest_lanes_matches_digest_for_different_block_counts() {
    let lanes = lane_messages();
    let lengths = [0, 55, 56, 64, 119, 120, 200, 300];
    let messages = std::array::from_fn(|lane| &lanes[lane][..lengths[lane]]);
    assert_eq!(Sha1::digest_lanes(messages), messages.map(Sha1::digest));
}
