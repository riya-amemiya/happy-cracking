use hc_encoding::hex::encode_bytes;
use hc_noise::blake2s::{BLOCK, Blake2s, OUT, hash};

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

#[test]
fn empty_input() {
    assert_eq!(
        encode_bytes(&hash(&[])),
        "69217a3079908094e11121d042354a7c1f55b6482ca1a51e1b250dfd1ed0eef9"
    );
}

#[test]
fn abc() {
    assert_eq!(
        encode_bytes(&hash(&[b"abc"])),
        "508c5e8c327c14e2e1a72ba34eeb452f37458b209ed63a294d999b4c86675982"
    );
}

#[test]
fn block_boundaries() {
    let data: Vec<u8> = (0..=64).collect();
    assert_eq!(
        encode_bytes(&hash(&[&data[..BLOCK]])),
        "56f34e8b96557e90c1f24b52d0c89d51086acf1b00f634cf1dde9233b8eaaa3e"
    );
    assert_eq!(
        encode_bytes(&hash(&[&data])),
        "1b53ee94aaf34e4b159d48de352c7f0661d0a40edff95a0b1639b4090e974472"
    );
}

#[test]
fn several_blocks() {
    assert_eq!(
        encode_bytes(&hash(&[&pattern(1000)])),
        "1c067a5e746fb0f6734efac9a8cdb0e11061f0077f255184365c690115392501"
    );
}

#[test]
fn chunked_updates_match_one_shot() {
    let data = pattern(1000);
    for chunk in [1, 7, 63, 64, 65, 200] {
        let mut state = Blake2s::new();
        for part in data.chunks(chunk) {
            state.update(part);
        }
        assert_eq!(state.finalize(), hash(&[&data]), "chunk {chunk}");
    }
}

#[test]
fn parts_hash_as_their_concatenation() {
    let data = pattern(300);
    assert_eq!(
        hash(&[&data[..10], &data[10..64], &data[64..]]),
        hash(&[&data])
    );
}

#[test]
fn clone_continues_independently() {
    let mut state = Blake2s::default();
    state.update(b"flag{");
    let mut fork = state.clone();
    state.update(b"ignored");
    fork.update(b"blake2s}");
    assert_eq!(fork.finalize(), hash(&[b"flag{blake2s}"]));
    assert_eq!(state.finalize().len(), OUT);
}
