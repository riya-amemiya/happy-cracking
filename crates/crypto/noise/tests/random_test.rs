use hc_noise::chacha20::ChaCha20;
use hc_noise::random::{Below, Rng, Secret, fill, secret};
use std::collections::HashSet;
use std::thread;

const KEY: [u8; 32] = [7; 32];

#[test]
fn fills_the_buffer() {
    let mut a = [0u8; 64];
    let mut b = [0u8; 64];
    fill(&mut a).unwrap();
    fill(&mut b).unwrap();
    assert_ne!(a, [0; 64]);
    assert_ne!(a, b);
}

#[test]
fn empty_buffer_is_fine() {
    fill(&mut []).unwrap();
}

#[test]
fn rng_fills_with_the_chacha20_keystream_of_its_key() {
    let mut expected = [0u8; 2500];
    ChaCha20::new(&KEY, &[0; 12]).apply(0, &mut expected);
    let mut bytes = [0u8; 2500];
    Rng::from_key(&KEY).fill(&mut bytes);
    assert_eq!(bytes, expected);
}

#[test]
fn rng_reads_the_keystream_as_little_endian_words() {
    let mut expected = [0u8; 16];
    ChaCha20::new(&KEY, &[0; 12]).apply(0, &mut expected);
    let mut rng = Rng::from_key(&KEY);
    assert_eq!(rng.next_u64().to_le_bytes(), expected[..8]);
    assert_eq!(rng.next_u64().to_le_bytes(), expected[8..]);
}

#[test]
fn rngs_of_two_keys_give_different_words() {
    assert_ne!(
        Rng::from_key(&KEY).next_u64(),
        Rng::from_key(&[8; 32]).next_u64()
    );
}

#[test]
fn new_rngs_give_different_words() {
    assert_ne!(
        Rng::new().unwrap().next_u64(),
        Rng::new().unwrap().next_u64()
    );
}

#[test]
fn fork_takes_its_key_from_the_next_32_bytes() {
    let mut key = [0u8; 32];
    Rng::from_key(&KEY).fill(&mut key);
    assert_eq!(
        Rng::from_key(&KEY).fork().next_u64(),
        Rng::from_key(&key).next_u64()
    );
}

#[test]
fn fork_leaves_the_parent_after_the_key_of_the_child() {
    let mut bytes = [0u8; 40];
    Rng::from_key(&KEY).fill(&mut bytes);
    let mut parent = Rng::from_key(&KEY);
    let mut child = parent.fork();
    assert_eq!(parent.next_u64().to_le_bytes(), bytes[32..]);
    assert_ne!(child.next_u64().to_le_bytes(), bytes[32..]);
}

#[test]
fn two_forks_of_one_rng_give_different_words() {
    let mut parent = Rng::from_key(&KEY);
    assert_ne!(parent.fork().next_u64(), parent.fork().next_u64());
}

#[test]
fn below_draws_only_indices_under_the_bound() {
    let mut indices = vec![usize::MAX; 10_000];
    Below::new(62).fill(&mut Rng::from_key(&KEY), &mut indices);
    assert!(indices.iter().all(|&index| index < 62));
}

#[test]
fn below_draws_every_index_under_the_bound() {
    let mut indices = vec![0usize; 10_000];
    Below::new(62).fill(&mut Rng::from_key(&KEY), &mut indices);
    assert!((0..62).all(|value| indices.contains(&value)));
}

#[test]
fn below_draws_each_index_about_equally_often() {
    let mut indices = vec![0usize; 300_000];
    Below::new(3).fill(&mut Rng::from_key(&KEY), &mut indices);
    let mut counts = [0usize; 3];
    for index in indices {
        counts[index] += 1;
    }
    assert!(
        counts.iter().all(|count| count.abs_diff(100_000) < 1_500),
        "{counts:?}"
    );
}

#[test]
fn below_draws_each_pair_of_neighbours_about_equally_often() {
    let mut indices = vec![0usize; 300_000];
    Below::new(3).fill(&mut Rng::from_key(&KEY), &mut indices);
    let mut counts = [0usize; 9];
    for pair in indices.as_chunks::<2>().0 {
        counts[pair[0] * 3 + pair[1]] += 1;
    }
    assert!(
        counts.iter().all(|count| count.abs_diff(16_667) < 800),
        "{counts:?}"
    );
}

#[test]
fn below_fills_slices_shorter_and_longer_than_the_indices_of_one_word() {
    for length in [0, 1, 9, 10, 100] {
        let mut indices = vec![usize::MAX; length];
        Below::new(62).fill(&mut Rng::from_key(&KEY), &mut indices);
        assert!(indices.iter().all(|&index| index < 62), "{length}");
    }
}

#[test]
fn below_of_1_draws_only_0() {
    let mut indices = [9usize; 100];
    Below::new(1).fill(&mut Rng::from_key(&KEY), &mut indices);
    assert_eq!(indices, [0; 100]);
}

#[test]
fn below_of_0_draws_only_0() {
    let mut indices = [9usize; 100];
    Below::new(0).fill(&mut Rng::from_key(&KEY), &mut indices);
    assert_eq!(indices, [0; 100]);
}

#[test]
fn below_of_the_largest_bound_draws_under_it() {
    let mut indices = [usize::MAX; 100];
    Below::new(usize::MAX).fill(&mut Rng::from_key(&KEY), &mut indices);
    assert!(indices.iter().all(|&index| index < usize::MAX));
}

#[test]
fn secret_gives_the_second_half_of_block_zero_for_32_bytes() {
    let mut bytes = [0u8; 32];
    Secret::from_key(&KEY).fill(&mut bytes);
    assert_eq!(bytes, ChaCha20::new(&KEY, &[0; 12]).block(0)[32..]);
}

#[test]
fn secret_takes_the_first_half_of_block_zero_as_its_next_key() {
    let next = *ChaCha20::new(&KEY, &[0; 12])
        .block(0)
        .first_chunk::<32>()
        .unwrap();
    let mut secret = Secret::from_key(&KEY);
    secret.fill(&mut [0u8; 32]);
    let mut bytes = [0u8; 32];
    secret.fill(&mut bytes);
    assert_eq!(bytes, ChaCha20::new(&next, &[0; 12]).block(0)[32..]);
}

#[test]
fn secret_continues_a_long_buffer_with_the_blocks_from_one() {
    let cipher = ChaCha20::new(&KEY, &[0; 12]);
    let mut expected = [0u8; 200];
    expected[..32].copy_from_slice(&cipher.block(0)[32..]);
    cipher.apply(1, &mut expected[32..]);
    let mut bytes = [0u8; 200];
    Secret::from_key(&KEY).fill(&mut bytes);
    assert_eq!(bytes, expected);
}

#[test]
fn secret_overwrites_what_the_buffer_held() {
    let mut zeroes = [0u8; 200];
    Secret::from_key(&KEY).fill(&mut zeroes);
    let mut ones = [0xffu8; 200];
    Secret::from_key(&KEY).fill(&mut ones);
    assert_eq!(ones, zeroes);
}

#[test]
fn secret_fills_a_buffer_shorter_than_half_a_block() {
    let mut bytes = [0u8; 5];
    Secret::from_key(&KEY).fill(&mut bytes);
    assert_eq!(bytes, ChaCha20::new(&KEY, &[0; 12]).block(0)[32..37]);
}

#[test]
fn secret_takes_a_new_key_after_each_mebibyte() {
    let block = ChaCha20::new(&KEY, &[0; 12]).block(0);
    let next = *block.first_chunk::<32>().unwrap();
    let mut bytes = vec![0u8; (1 << 20) + 32];
    Secret::from_key(&KEY).fill(&mut bytes);
    assert_eq!(bytes[..32], block[32..]);
    assert_eq!(
        bytes[1 << 20..],
        ChaCha20::new(&next, &[0; 12]).block(0)[32..]
    );
}

#[test]
fn secret_keeps_its_key_for_an_empty_buffer() {
    let mut secret = Secret::from_key(&KEY);
    secret.fill(&mut []);
    let mut bytes = [0u8; 32];
    secret.fill(&mut bytes);
    assert_eq!(bytes, ChaCha20::new(&KEY, &[0; 12]).block(0)[32..]);
}

#[test]
fn secret_gives_different_bytes_after_a_reseed() {
    let mut reseeded = Secret::from_key(&KEY);
    reseeded.reseed().unwrap();
    let mut bytes = [0u8; 32];
    reseeded.fill(&mut bytes);
    assert_ne!(bytes, ChaCha20::new(&KEY, &[0; 12]).block(0)[32..]);
}

#[test]
fn new_secrets_give_different_bytes() {
    let mut a = [0u8; 32];
    let mut b = [0u8; 32];
    Secret::new().unwrap().fill(&mut a);
    Secret::new().unwrap().fill(&mut b);
    assert_ne!(a, b);
}

#[test]
fn secret_of_the_thread_gives_new_bytes_on_every_call() {
    let mut seen = HashSet::new();
    for _ in 0..3000 {
        let mut bytes = [0u8; 16];
        secret(&mut bytes).unwrap();
        assert!(seen.insert(bytes));
    }
}

#[test]
fn secrets_of_two_threads_give_different_bytes() {
    let draw = || {
        let mut bytes = [0u8; 32];
        secret(&mut bytes).unwrap();
        bytes
    };
    let other = thread::spawn(draw).join().unwrap();
    assert_ne!(draw(), other);
}

#[test]
fn secret_of_the_thread_accepts_an_empty_buffer() {
    secret(&mut []).unwrap();
}
