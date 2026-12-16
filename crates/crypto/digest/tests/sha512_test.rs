use hc_digest::{Digest, LANES, Sha384, Sha512};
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
fn sha384_digests_the_empty_input() {
    assert_eq!(
        encode_bytes(&Sha384::digest(b"")),
        "38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b"
    );
}

#[test]
fn sha384_digests_abc() {
    assert_eq!(
        encode_bytes(&Sha384::digest(b"abc")),
        "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7"
    );
}

#[test]
fn sha384_digests_the_448_bit_message_that_pads_into_a_second_block() {
    assert_eq!(
        encode_bytes(&Sha384::digest(TWO_BLOCKS)),
        "3391fdddfc8dc7393707a65b1b4709397cf8b1d162af05abfe8f450de5f36bc6b0455a8520bc4e6f5fe95b1fe3c8452b"
    );
}

#[test]
fn sha384_digests_the_896_bit_message() {
    assert_eq!(
        encode_bytes(&Sha384::digest(LONG)),
        "09330c33f71147e83d192fc782cd1b4753111b173b3b05d22fa08086e3b0f712fcc7c71a557e2db966c3e9fa91746039"
    );
}

#[test]
fn sha384_digests_a_million_a() {
    assert_eq!(
        encode_bytes(&Sha384::digest(&[b'a'; 1_000_000])),
        "9d0e1809716474cb086e834e310a4a1ced149e9c00f248527972cec5704c2a5b07b8b3dc38ecc4ebae97ddd87f3d8985"
    );
}

#[test]
fn sha384_digests_every_prefix_length_up_to_300_bytes() {
    let data = pattern();
    let mut chain = Sha384::new();
    for len in 0..=300 {
        chain.update(&Sha384::digest(&data[..len]));
    }
    assert_eq!(
        encode_bytes(&chain.finalize()),
        "80e3889f16595105b3522047c1e668b4e51531d98a660101516923ebdb1cf359b8a3bd514465820fa194d12fa7cc37f6"
    );
}

#[test]
fn sha384_update_in_two_parts_matches_one_shot_at_every_split() {
    let data = pattern();
    let whole = Sha384::digest(&data);
    for split in 0..=data.len() {
        let mut hasher = Sha384::new();
        hasher.update(&data[..split]);
        hasher.update(&data[split..]);
        assert_eq!(hasher.finalize(), whole, "split={split}");
    }
}

#[test]
fn sha384_clone_continues_from_the_same_state() {
    let data = pattern();
    let mut hasher = Sha384::new();
    hasher.update(&data[..150]);
    let mut fork = hasher.clone();
    hasher.update(&data[150..]);
    fork.update(&data[150..]);
    assert_eq!(hasher.finalize(), fork.finalize());
    assert_eq!(fork_digest::<Sha384>(&data), Sha384::digest(&data));
}

#[test]
fn sha512_digests_the_empty_input() {
    assert_eq!(
        encode_bytes(&Sha512::digest(b"")),
        "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"
    );
}

#[test]
fn sha512_digests_abc() {
    assert_eq!(
        encode_bytes(&Sha512::digest(b"abc")),
        "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
    );
}

#[test]
fn sha512_digests_the_448_bit_message_that_pads_into_a_second_block() {
    assert_eq!(
        encode_bytes(&Sha512::digest(TWO_BLOCKS)),
        "204a8fc6dda82f0a0ced7beb8e08a41657c16ef468b228a8279be331a703c33596fd15c13b1b07f9aa1d3bea57789ca031ad85c7a71dd70354ec631238ca3445"
    );
}

#[test]
fn sha512_digests_the_896_bit_message() {
    assert_eq!(
        encode_bytes(&Sha512::digest(LONG)),
        "8e959b75dae313da8cf4f72814fc143f8f7779c6eb9f7fa17299aeadb6889018501d289e4900f7e4331b99dec4b5433ac7d329eeb6dd26545e96e55b874be909"
    );
}

#[test]
fn sha512_digests_a_million_a() {
    assert_eq!(
        encode_bytes(&Sha512::digest(&[b'a'; 1_000_000])),
        "e718483d0ce769644e2e42c7bc15b4638e1f98b13b2044285632a803afa973ebde0ff244877ea60a4cb0432ce577c31beb009c5c2c49aa2e4eadb217ad8cc09b"
    );
}

#[test]
fn sha512_digests_every_prefix_length_up_to_300_bytes() {
    let data = pattern();
    let mut chain = Sha512::new();
    for len in 0..=300 {
        chain.update(&Sha512::digest(&data[..len]));
    }
    assert_eq!(
        encode_bytes(&chain.finalize()),
        "da20b3b598f77f25e2e2d1941e345bfe16543f32378fbc8447fbb64f038964cea0808c9d450e5e83ac095f5656c102b2ff15a8e0501c7553a7afe1e0256b5e09"
    );
}

#[test]
fn sha512_update_in_two_parts_matches_one_shot_at_every_split() {
    let data = pattern();
    let whole = Sha512::digest(&data);
    for split in 0..=data.len() {
        let mut hasher = Sha512::new();
        hasher.update(&data[..split]);
        hasher.update(&data[split..]);
        assert_eq!(hasher.finalize(), whole, "split={split}");
    }
}

#[test]
fn sha512_clone_continues_from_the_same_state() {
    let data = pattern();
    let mut hasher = Sha512::new();
    hasher.update(&data[..150]);
    let mut fork = hasher.clone();
    hasher.update(&data[150..]);
    fork.update(&data[150..]);
    assert_eq!(hasher.finalize(), fork.finalize());
    assert_eq!(fork_digest::<Sha512>(&data), Sha512::digest(&data));
}

fn lane_messages() -> [Vec<u8>; LANES] {
    let data = pattern();
    std::array::from_fn(|lane| data.iter().map(|byte| byte ^ lane as u8).collect())
}

#[test]
fn sha384_digest_lanes_matches_digest_at_every_length_up_to_300_bytes() {
    let lanes = lane_messages();
    for len in 0..=300 {
        let messages = std::array::from_fn(|lane| &lanes[lane][..len]);
        assert_eq!(
            Sha384::digest_lanes(messages),
            messages.map(Sha384::digest),
            "len={len}"
        );
    }
}

#[test]
fn sha384_digest_lanes_matches_digest_for_different_lengths_of_the_same_block_count() {
    let lanes = lane_messages();
    for lengths in [
        [0, 10, 30, 50, 70, 90, 100, 111],
        [112, 113, 120, 128, 150, 200, 220, 239],
    ] {
        let messages = std::array::from_fn(|lane| &lanes[lane][..lengths[lane]]);
        assert_eq!(Sha384::digest_lanes(messages), messages.map(Sha384::digest));
    }
}

#[test]
fn sha384_digest_lanes_matches_digest_for_different_block_counts() {
    let lanes = lane_messages();
    let lengths = [0, 111, 112, 128, 239, 240, 260, 300];
    let messages = std::array::from_fn(|lane| &lanes[lane][..lengths[lane]]);
    assert_eq!(Sha384::digest_lanes(messages), messages.map(Sha384::digest));
}

#[test]
fn sha512_digest_lanes_matches_digest_at_every_length_up_to_300_bytes() {
    let lanes = lane_messages();
    for len in 0..=300 {
        let messages = std::array::from_fn(|lane| &lanes[lane][..len]);
        assert_eq!(
            Sha512::digest_lanes(messages),
            messages.map(Sha512::digest),
            "len={len}"
        );
    }
}

#[test]
fn sha512_digest_lanes_matches_digest_for_different_lengths_of_the_same_block_count() {
    let lanes = lane_messages();
    for lengths in [
        [0, 10, 30, 50, 70, 90, 100, 111],
        [112, 113, 120, 128, 150, 200, 220, 239],
    ] {
        let messages = std::array::from_fn(|lane| &lanes[lane][..lengths[lane]]);
        assert_eq!(Sha512::digest_lanes(messages), messages.map(Sha512::digest));
    }
}

#[test]
fn sha512_digest_lanes_matches_digest_for_different_block_counts() {
    let lanes = lane_messages();
    let lengths = [0, 111, 112, 128, 239, 240, 260, 300];
    let messages = std::array::from_fn(|lane| &lanes[lane][..lengths[lane]]);
    assert_eq!(Sha512::digest_lanes(messages), messages.map(Sha512::digest));
}
