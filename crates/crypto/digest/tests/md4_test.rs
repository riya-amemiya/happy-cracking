use hc_digest::{Digest, LANES, Md4};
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
        encode_bytes(&Md4::digest(b"")),
        "31d6cfe0d16ae931b73c59d7e0c089c0"
    );
}

#[test]
fn digests_abc() {
    assert_eq!(
        encode_bytes(&Md4::digest(b"abc")),
        "a448017aaf21d8525fc10ae87aa6729d"
    );
}

#[test]
fn digests_the_448_bit_message_that_pads_into_a_second_block() {
    assert_eq!(
        encode_bytes(&Md4::digest(TWO_BLOCKS)),
        "4691a9ec81b1a6bd1ab8557240b245c5"
    );
}

#[test]
fn digests_the_896_bit_message() {
    assert_eq!(
        encode_bytes(&Md4::digest(LONG)),
        "2102d1d94bd58ebf5aa25c305bb783ad"
    );
}

#[test]
fn digests_a_million_a() {
    assert_eq!(
        encode_bytes(&Md4::digest(&[b'a'; 1_000_000])),
        "bbce80cc6bb65e5c6745e30d4eeca9a4"
    );
}

#[test]
fn digests_every_prefix_length_up_to_300_bytes() {
    let data = pattern();
    let mut chain = Md4::new();
    for len in 0..=300 {
        chain.update(&Md4::digest(&data[..len]));
    }
    assert_eq!(
        encode_bytes(&chain.finalize()),
        "08d3d0d33eb4acf8f1a32badee95b24a"
    );
}

#[test]
fn update_in_two_parts_matches_one_shot_at_every_split() {
    let data = pattern();
    let whole = Md4::digest(&data);
    for split in 0..=data.len() {
        let mut hasher = Md4::new();
        hasher.update(&data[..split]);
        hasher.update(&data[split..]);
        assert_eq!(hasher.finalize(), whole, "split={split}");
    }
}

#[test]
fn clone_continues_from_the_same_state() {
    let data = pattern();
    let mut hasher = Md4::new();
    hasher.update(&data[..150]);
    let mut fork = hasher.clone();
    hasher.update(&data[150..]);
    fork.update(&data[150..]);
    assert_eq!(hasher.finalize(), fork.finalize());
    assert_eq!(fork_digest::<Md4>(&data), Md4::digest(&data));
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
            Md4::digest_lanes(messages),
            messages.map(Md4::digest),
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
        assert_eq!(Md4::digest_lanes(messages), messages.map(Md4::digest));
    }
}

#[test]
fn digest_lanes_matches_digest_for_different_block_counts() {
    let lanes = lane_messages();
    let lengths = [0, 55, 56, 64, 119, 120, 200, 300];
    let messages = std::array::from_fn(|lane| &lanes[lane][..lengths[lane]]);
    assert_eq!(Md4::digest_lanes(messages), messages.map(Md4::digest));
}
