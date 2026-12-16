use hc_digest::sha256::compress256;
use hc_digest::{Digest, LANES, Sha256};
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
        encode_bytes(&Sha256::digest(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn digests_abc() {
    assert_eq!(
        encode_bytes(&Sha256::digest(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn digests_the_448_bit_message_that_pads_into_a_second_block() {
    assert_eq!(
        encode_bytes(&Sha256::digest(TWO_BLOCKS)),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

#[test]
fn digests_the_896_bit_message() {
    assert_eq!(
        encode_bytes(&Sha256::digest(LONG)),
        "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
    );
}

#[test]
fn digests_a_million_a() {
    assert_eq!(
        encode_bytes(&Sha256::digest(&[b'a'; 1_000_000])),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn digests_every_prefix_length_up_to_300_bytes() {
    let data = pattern();
    let mut chain = Sha256::new();
    for len in 0..=300 {
        chain.update(&Sha256::digest(&data[..len]));
    }
    assert_eq!(
        encode_bytes(&chain.finalize()),
        "b90e35153500e9a471591550ee25a954527c6b4448afff95f7949a2ca93300ce"
    );
}

#[test]
fn update_in_two_parts_matches_one_shot_at_every_split() {
    let data = pattern();
    let whole = Sha256::digest(&data);
    for split in 0..=data.len() {
        let mut hasher = Sha256::new();
        hasher.update(&data[..split]);
        hasher.update(&data[split..]);
        assert_eq!(hasher.finalize(), whole, "split={split}");
    }
}

#[test]
fn clone_continues_from_the_same_state() {
    let data = pattern();
    let mut hasher = Sha256::new();
    hasher.update(&data[..150]);
    let mut fork = hasher.clone();
    hasher.update(&data[150..]);
    fork.update(&data[150..]);
    assert_eq!(hasher.finalize(), fork.finalize());
    assert_eq!(fork_digest::<Sha256>(&data), Sha256::digest(&data));
}

#[test]
fn compress256_of_the_padded_abc_block_gives_the_sha256_of_abc() {
    let mut state = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let mut block = [0u8; 64];
    block[..3].copy_from_slice(b"abc");
    block[3] = 0x80;
    block[63] = 24;
    compress256(&mut state, &[block]);
    let bytes: Vec<u8> = state.iter().flat_map(|word| word.to_be_bytes()).collect();
    assert_eq!(bytes, Sha256::digest(b"abc"));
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
            Sha256::digest_lanes(messages),
            messages.map(Sha256::digest),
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
        assert_eq!(Sha256::digest_lanes(messages), messages.map(Sha256::digest));
    }
}

#[test]
fn digest_lanes_matches_digest_for_different_block_counts() {
    let lanes = lane_messages();
    let lengths = [0, 55, 56, 64, 119, 120, 200, 300];
    let messages = std::array::from_fn(|lane| &lanes[lane][..lengths[lane]]);
    assert_eq!(Sha256::digest_lanes(messages), messages.map(Sha256::digest));
}
