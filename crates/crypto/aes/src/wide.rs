use core::array::from_fn;
use core::slice::from_mut;

use crate::fixslice::{BATCH, State};
use crate::sbox;

const GROUPS: usize = 4;

pub(crate) const BLOCKS: usize = GROUPS * BATCH;

type Column = [[u32; GROUPS]; 8];

pub(crate) type Key = [Column; 4];

const ODD_ROWS: u32 = 0xff00_ff00;

const FOLD: [u32; 8] = [0, u32::MAX, 0, u32::MAX, u32::MAX, 0, 0, 0];

#[inline]
fn columns(lanes: &[u8; 16]) -> [u32; 4] {
    let (bytes, _) = lanes.as_chunks::<4>();
    [
        u32::from_le_bytes(bytes[0]),
        u32::from_le_bytes(bytes[1]),
        u32::from_le_bytes(bytes[2]),
        u32::from_le_bytes(bytes[3]),
    ]
}

#[inline]
fn exchange<const SHIFT: usize>(words: &mut [u32; 8], mask: u32) {
    for pair in 0..4 {
        let high = pair / SHIFT * 2 * SHIFT + pair % SHIFT;
        let low = high + SHIFT;
        let delta = ((words[high] >> SHIFT) ^ words[low]) & mask;
        words[high] ^= delta << SHIFT;
        words[low] ^= delta;
    }
}

#[inline]
fn transpose(columns: &mut [Column]) {
    for column in columns {
        for group in 0..GROUPS {
            let mut words: [u32; 8] = from_fn(|bit| column[bit][group]);
            exchange::<1>(&mut words, 0x5555_5555);
            exchange::<2>(&mut words, 0x3333_3333);
            exchange::<4>(&mut words, 0x0f0f_0f0f);
            for (plane, word) in column.iter_mut().zip(words) {
                plane[group] = word;
            }
        }
    }
}

#[inline]
fn load(blocks: &[[u8; 16]; BLOCKS]) -> [Column; 4] {
    let mut state = [[[0; GROUPS]; 8]; 4];
    for (index, block) in blocks.iter().enumerate() {
        let (group, bit) = (index / BATCH, index % BATCH);
        for (column, word) in state.iter_mut().zip(columns(block)) {
            column[bit][group] = word;
        }
    }
    transpose(&mut state);
    state
}

#[inline]
fn store(mut state: [Column; 4], frame: usize, blocks: &mut [[u8; 16]; BLOCKS]) {
    transpose(&mut state);
    for (index, block) in blocks.iter_mut().enumerate() {
        let (group, bit) = (index / BATCH, index % BATCH);
        for (place, bytes) in block.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *bytes = state[(place + 4 - frame % 4) % 4][bit][group].to_le_bytes();
        }
    }
}

pub(crate) fn spread(key: &State) -> Key {
    let words: [[u32; 4]; 8] = from_fn(|bit| columns(&key[bit]));
    from_fn(|column| from_fn(|bit| [words[bit][column]; GROUPS]))
}

#[inline]
fn add(columns: &mut [Column], key: &[Column]) {
    for (column, key) in columns.iter_mut().zip(key) {
        for (plane, key) in column.iter_mut().zip(key) {
            for (word, key) in plane.iter_mut().zip(key) {
                *word ^= key;
            }
        }
    }
}

#[inline]
fn swap_odd_rows(state: &mut [Column; 4]) {
    let (left, right) = state.split_at_mut(2);
    for (low, high) in left.iter_mut().zip(right) {
        for (low, high) in low
            .as_flattened_mut()
            .iter_mut()
            .zip(high.as_flattened_mut())
        {
            let delta = (*low ^ *high) & ODD_ROWS;
            *low ^= delta;
            *high ^= delta;
        }
    }
}

#[inline]
fn mix<const BACK: usize, const TWICE: usize>(state: &mut [Column; 4], key: &Key) {
    for group in 0..GROUPS {
        let words: [[u32; 4]; 8] = from_fn(|bit| from_fn(|column| state[column][bit][group]));
        let pairs: [[u32; 4]; 8] = from_fn(|bit| {
            from_fn(|column| words[bit][(column + BACK) % 4] ^ words[bit][column].rotate_right(8))
        });
        let mixed: [[u32; 4]; 8] = from_fn(|bit| {
            from_fn(|column| {
                words[bit][column].rotate_right(8)
                    ^ key[column][bit][group]
                    ^ pairs[bit][(column + TWICE) % 4].rotate_right(16)
                    ^ pairs[(bit + 7) % 8][column]
                    ^ (pairs[7][column] & FOLD[bit])
            })
        });
        for (index, column) in state.iter_mut().enumerate() {
            for (plane, mixed) in column.iter_mut().zip(mixed) {
                plane[group] = mixed[index];
            }
        }
    }
}

#[inline(never)]
fn rounds(keys: &[Key], states: &mut [[Column; 4]], done: usize) {
    let rounds = keys.len() - 1;
    for state in states.iter_mut() {
        add(&mut state[done..], &keys[0][done..]);
    }
    for (round, key) in keys.iter().enumerate().skip(1) {
        let skip = if round == 1 { done } else { 0 };
        for state in states.iter_mut() {
            for column in &mut state[skip..] {
                sbox::forward(column);
            }
        }
        if round == rounds {
            break;
        }
        for state in states.iter_mut() {
            match round % 4 {
                1 => mix::<3, 2>(state, key),
                2 => mix::<2, 0>(state, key),
                3 => mix::<1, 2>(state, key),
                _ => mix::<0, 0>(state, key),
            }
        }
    }
    for state in states.iter_mut() {
        if rounds % 4 == 2 {
            swap_odd_rows(state);
        }
        add(state, &keys[rounds]);
    }
}

pub(crate) type Head = [Column; 3];

pub(crate) fn head(keys: &[Key], nonce: &[u8; 12]) -> Head {
    let (bytes, _) = nonce.as_chunks::<4>();
    let mut planes: [[u32; 3]; 8] = from_fn(|bit| {
        from_fn(|index| {
            u32::from_le_bytes(bytes[index].map(|byte| 0u8.wrapping_sub(byte >> bit & 1)))
                ^ keys[0][index][bit][0]
        })
    });
    sbox::forward(&mut planes);
    from_fn(|index| from_fn(|bit| [planes[bit][index]; GROUPS]))
}

pub(crate) fn encrypt_counters(
    keys: &[Key],
    frame: usize,
    head: &Head,
    first: u32,
    blocks: &mut [[u8; 16]; BLOCKS],
) {
    let mut counters: Column = from_fn(|bit| {
        from_fn(|group| {
            first
                .wrapping_add((group * BATCH + bit) as u32)
                .swap_bytes()
        })
    });
    transpose(from_mut(&mut counters));
    let mut states = [[head[0], head[1], head[2], counters]];
    rounds(keys, &mut states, 3);
    store(states[0], frame, blocks);
}

pub(crate) fn encrypt(keys: &[Key], frame: usize, blocks: &mut [[u8; 16]; BLOCKS]) {
    let mut states = [load(blocks)];
    rounds(keys, &mut states, 0);
    store(states[0], frame, blocks);
}

pub(crate) fn encrypt_pair(keys: &[Key], frame: usize, blocks: &mut [[u8; 16]; 2 * BLOCKS]) {
    let (halves, _) = blocks.as_chunks_mut::<BLOCKS>();
    let mut states: [[Column; 4]; 2] = from_fn(|half| load(&halves[half]));
    rounds(keys, &mut states, 0);
    for (state, half) in states.into_iter().zip(halves) {
        store(state, frame, half);
    }
}
