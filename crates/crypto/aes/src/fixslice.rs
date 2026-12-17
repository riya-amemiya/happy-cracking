use core::array::from_fn;
use std::sync::OnceLock;

use crate::sbox;
use crate::table::{TableAes, expand_key};

pub(crate) const BATCH: usize = 8;

const MAX_ROUNDS: usize = 14;

const LANES: usize = 16;

type Lanes = [u8; LANES];

type State = [Lanes; 8];

const ALL_ROWS: usize = 0b1111;

const ODD_BYTES: u64 = 0xff00_ff00_ff00_ff00;

const fn shuffled(columns: usize, rows: usize, moved: usize) -> [usize; LANES] {
    let mut index = [0; LANES];
    let mut lane = 0;
    while lane < LANES {
        let row = lane % 4;
        let shift = if moved >> row & 1 == 1 { columns } else { 0 };
        index[lane] = 4 * ((lane / 4 + shift) % 4) + (row + rows) % 4;
        lane += 1;
    }
    index
}

#[inline]
fn permute<const COLUMNS: usize, const ROWS: usize, const MOVED: usize>(lanes: &Lanes) -> Lanes {
    let index = const { shuffled(COLUMNS, ROWS, MOVED) };
    [
        lanes[index[0]],
        lanes[index[1]],
        lanes[index[2]],
        lanes[index[3]],
        lanes[index[4]],
        lanes[index[5]],
        lanes[index[6]],
        lanes[index[7]],
        lanes[index[8]],
        lanes[index[9]],
        lanes[index[10]],
        lanes[index[11]],
        lanes[index[12]],
        lanes[index[13]],
        lanes[index[14]],
        lanes[index[15]],
    ]
}

#[inline]
fn permuted<const COLUMNS: usize, const ROWS: usize, const MOVED: usize>(state: &State) -> State {
    let [s0, s1, s2, s3, s4, s5, s6, s7] = state;
    [
        permute::<COLUMNS, ROWS, MOVED>(s0),
        permute::<COLUMNS, ROWS, MOVED>(s1),
        permute::<COLUMNS, ROWS, MOVED>(s2),
        permute::<COLUMNS, ROWS, MOVED>(s3),
        permute::<COLUMNS, ROWS, MOVED>(s4),
        permute::<COLUMNS, ROWS, MOVED>(s5),
        permute::<COLUMNS, ROWS, MOVED>(s6),
        permute::<COLUMNS, ROWS, MOVED>(s7),
    ]
}

#[inline]
fn swap_odd_rows(state: &mut State) {
    for plane in state {
        let (low, high) = plane.split_at(8);
        let low = u64::from_le_bytes(low.try_into().unwrap_or_default());
        let high = u64::from_le_bytes(high.try_into().unwrap_or_default());
        let delta = (low ^ high) & ODD_BYTES;
        plane[..8].copy_from_slice(&(low ^ delta).to_le_bytes());
        plane[8..].copy_from_slice(&(high ^ delta).to_le_bytes());
    }
}

#[inline]
fn add(state: &mut State, key: &State) {
    for (byte, key) in state.as_flattened_mut().iter_mut().zip(key.as_flattened()) {
        *byte ^= key;
    }
}

#[inline]
fn sum(left: &State, right: &State) -> State {
    let mut out = *left;
    add(&mut out, right);
    out
}

#[inline]
fn exchange<const SHIFT: usize>(bytes: &mut [u8; 8], mask: u8) {
    for pair in 0..4 {
        let high = pair / SHIFT * 2 * SHIFT + pair % SHIFT;
        let low = high + SHIFT;
        let delta = ((bytes[high] >> SHIFT) ^ bytes[low]) & mask;
        bytes[high] ^= delta << SHIFT;
        bytes[low] ^= delta;
    }
}

#[inline]
fn transpose(state: &mut State) {
    for lane in 0..LANES {
        let mut bytes: [u8; 8] = from_fn(|bit| state[bit][lane]);
        exchange::<1>(&mut bytes, 0x55);
        exchange::<2>(&mut bytes, 0x33);
        exchange::<4>(&mut bytes, 0x0f);
        for (plane, byte) in state.iter_mut().zip(bytes) {
            plane[lane] = byte;
        }
    }
}

#[inline]
fn unframe(state: &mut State, frame: usize) {
    *state = match frame {
        1 => permuted::<3, 0, ALL_ROWS>(state),
        2 => permuted::<2, 0, ALL_ROWS>(state),
        3 => permuted::<1, 0, ALL_ROWS>(state),
        _ => return,
    };
}

#[inline]
fn mix<const BACK: usize, const TWICE: usize>(state: &mut State, key: &State) {
    let rotated = permuted::<0, 1, ALL_ROWS>(state);
    let pair = sum(&permuted::<BACK, 0, ALL_ROWS>(state), &rotated);
    let twice = permuted::<TWICE, 2, ALL_ROWS>(&pair);
    for lane in 0..LANES {
        let [p0, p1, p2, p3, p4, p5, p6, p7] = from_fn(|bit| pair[bit][lane]);
        let doubled = [p7, p0 ^ p7, p1, p2 ^ p7, p3 ^ p7, p4, p5, p6];
        for (bit, plane) in state.iter_mut().enumerate() {
            plane[lane] = rotated[bit][lane] ^ doubled[bit] ^ twice[bit][lane] ^ key[bit][lane];
        }
    }
}

#[inline]
fn premix<const TWICE: usize>(state: &mut State) {
    let twice = permuted::<TWICE, 2, ALL_ROWS>(state);
    for lane in 0..LANES {
        let [q0, q1, q2, q3, q4, q5, q6, q7] = from_fn(|bit| state[bit][lane] ^ twice[bit][lane]);
        let quadrupled = [q6, q6 ^ q7, q0 ^ q7, q1 ^ q6, q2 ^ q6 ^ q7, q3 ^ q7, q4, q5];
        for (plane, byte) in state.iter_mut().zip(quadrupled) {
            plane[lane] ^= byte;
        }
    }
}

#[inline]
fn unmix(state: &mut State, round: usize, key: &State) {
    match round % 4 {
        1 => {
            premix::<2>(state);
            mix::<3, 2>(state, key);
        }
        2 => {
            premix::<0>(state);
            mix::<2, 0>(state, key);
        }
        3 => {
            premix::<2>(state);
            mix::<1, 2>(state, key);
        }
        _ => {
            premix::<0>(state);
            mix::<0, 0>(state, key);
        }
    }
}

const fn placements() -> [[[u8; LANES]; 4]; 4] {
    let mut index = [[[0; LANES]; 4]; 4];
    let mut frame = 0;
    while frame < 4 {
        let mut shifts = 0;
        while shifts < 4 {
            let mut lane = 0;
            while lane < LANES {
                let row = lane % 4;
                let column = (lane / 4 + frame + 4 - shifts * row % 4) % 4;
                index[frame][shifts][lane] = (4 * column + row) as u8;
                lane += 1;
            }
            shifts += 1;
        }
        frame += 1;
    }
    index
}

const PLACEMENTS: [[[u8; LANES]; 4]; 4] = placements();

const EVEN_ROWS: u32 = 0x00ff_00ff;

const fn places_second_round_by_rows() -> bool {
    let placement = PLACEMENTS[frame_after(2)][2];
    let mut lane = 0;
    while lane < LANES {
        let row = lane % 4;
        let column = (lane / 4 + if row % 2 == 0 { 1 } else { 3 }) % 4;
        if placement[lane] as usize != 4 * column + row {
            return false;
        }
        lane += 1;
    }
    true
}

const _: () = assert!(places_second_round_by_rows());

fn place(key: &Lanes, frame: usize, shifts: usize) -> State {
    let bytes = u128::from_le_bytes(
        PLACEMENTS[frame % 4][shifts % 4].map(|index| key[usize::from(index) % LANES]),
    );
    from_fn(|bit| {
        let ones = bytes >> bit & 0x0101_0101_0101_0101_0101_0101_0101_0101;
        (ones * 0xff).to_le_bytes()
    })
}

#[derive(Clone)]
struct Schedule {
    keys: [State; MAX_ROUNDS + 1],
    frame: usize,
}

#[derive(Clone)]
pub(crate) struct RoundKeys {
    rounds: usize,
    bytes: [Lanes; MAX_ROUNDS + 1],
    encrypt: Schedule,
    decrypt: OnceLock<Box<Schedule>>,
}

const fn frame_after(round: usize) -> usize {
    let mut frame = 0;
    let mut step = 1;
    while step <= round {
        frame = (frame + 4 - step % 4) % 4;
        step += 1;
    }
    frame
}

impl RoundKeys {
    pub(crate) fn new(key: &[u8]) -> Option<Self> {
        let (rounds, words) = expand_key(key, sbox::sub_word)?;
        let (round_words, _) = words.as_chunks::<4>();
        let bytes: [Lanes; MAX_ROUNDS + 1] = from_fn(|round| {
            let fold = if round == 0 { 0 } else { 0x63 };
            from_fn(|lane| round_words[round][lane / 4].to_le_bytes()[lane % 4] ^ fold)
        });
        let encrypt = Schedule {
            keys: from_fn(|round| match round {
                0 => place(&bytes[0], 0, 0),
                _ if round < rounds => place(&bytes[round], frame_after(round), round % 4),
                _ if round == rounds => place(&bytes[round], frame_after(rounds - 1), 0),
                _ => State::default(),
            }),
            frame: frame_after(rounds - 1),
        };
        Some(Self {
            rounds,
            bytes,
            encrypt,
            decrypt: OnceLock::new(),
        })
    }

    fn inverse(&self) -> &Schedule {
        self.decrypt.get_or_init(|| {
            let (rounds, bytes) = (self.rounds, &self.bytes);
            let mut decrypt = Box::new(Schedule {
                keys: [State::default(); MAX_ROUNDS + 1],
                frame: 0,
            });
            decrypt.keys[rounds] = place(&bytes[rounds], 0, 0);
            for round in (1..rounds).rev() {
                let mut key = place(&bytes[round], decrypt.frame, round % 4);
                unmix(&mut key, round, &State::default());
                decrypt.keys[round] = key;
                decrypt.frame = (decrypt.frame + 4 - round % 4) % 4;
            }
            decrypt.keys[0] = place(&bytes[0], decrypt.frame, 0);
            decrypt
        })
    }

    pub(crate) fn encrypt(&self, blocks: &mut [[u8; 16]; BATCH]) {
        let rounds = self.rounds;
        let keys = &self.encrypt.keys;
        let mut state = *blocks;
        transpose(&mut state);
        add(&mut state, &keys[0]);
        for (round, key) in keys[..rounds].iter().enumerate().skip(1) {
            sbox::forward(&mut state);
            match round % 4 {
                1 => mix::<3, 2>(&mut state, key),
                2 => mix::<2, 0>(&mut state, key),
                3 => mix::<1, 2>(&mut state, key),
                _ => mix::<0, 0>(&mut state, key),
            }
        }
        sbox::forward(&mut state);
        if rounds % 4 == 2 {
            swap_odd_rows(&mut state);
        }
        add(&mut state, &keys[rounds]);
        unframe(&mut state, self.encrypt.frame);
        transpose(&mut state);
        *blocks = state;
    }

    pub(crate) fn decrypt(&self, blocks: &mut [[u8; 16]; BATCH]) {
        let rounds = self.rounds;
        let schedule = self.inverse();
        let keys = &schedule.keys;
        let mut state = *blocks;
        transpose(&mut state);
        add(&mut state, &keys[rounds]);
        if rounds % 4 == 2 {
            swap_odd_rows(&mut state);
        }
        sbox::inverse(&mut state);
        for (round, key) in keys[..rounds].iter().enumerate().skip(1).rev() {
            unmix(&mut state, round, key);
            sbox::inverse(&mut state);
        }
        add(&mut state, &keys[0]);
        unframe(&mut state, schedule.frame);
        transpose(&mut state);
        *blocks = state;
    }

    pub(crate) fn encrypt_with<const K: usize>(
        &self,
        blocks: &mut [[u8; 16]; BATCH],
        extra: &mut [[u8; 16]; K],
        table: &TableAes,
    ) {
        let words = table.start(extra);
        let mut state = *blocks;
        transpose(&mut state);
        add(&mut state, &self.encrypt.keys[0]);
        self.encrypt_from::<1, K>(state, words, blocks, extra, table);
    }

    pub(crate) fn encrypt_counters_with<const K: usize>(
        &self,
        second: [[u32; 4]; BATCH],
        words: [[u32; 4]; K],
        blocks: &mut [[u8; 16]; BATCH],
        extra: &mut [[u8; 16]; K],
        table: &TableAes,
    ) {
        let mut state = second.map(|s| {
            let mut lanes = [0; LANES];
            for (group, bytes) in lanes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                *bytes = (s[(group + 1) % 4] & EVEN_ROWS | s[(group + 3) % 4] & !EVEN_ROWS)
                    .to_le_bytes();
            }
            lanes
        });
        transpose(&mut state);
        self.encrypt_from::<3, K>(state, words, blocks, extra, table);
    }

    #[inline]
    fn encrypt_from<const FIRST: usize, const K: usize>(
        &self,
        mut state: State,
        mut words: [[u32; 4]; K],
        blocks: &mut [[u8; 16]; BATCH],
        extra: &mut [[u8; 16]; K],
        table: &TableAes,
    ) {
        let rounds = self.rounds;
        let keys = &self.encrypt.keys;
        for (round, key) in keys[..rounds].iter().enumerate().skip(FIRST) {
            sbox::forward(&mut state);
            match round % 4 {
                1 => mix::<3, 2>(&mut state, key),
                2 => mix::<2, 0>(&mut state, key),
                3 => mix::<1, 2>(&mut state, key),
                _ => mix::<0, 0>(&mut state, key),
            }
            table.round(&mut words, round);
        }
        sbox::forward(&mut state);
        table.finish(words, extra);
        if rounds % 4 == 2 {
            swap_odd_rows(&mut state);
        }
        add(&mut state, &keys[rounds]);
        unframe(&mut state, self.encrypt.frame);
        transpose(&mut state);
        *blocks = state;
    }

    pub(crate) fn decrypt_with<const K: usize>(
        &self,
        blocks: &mut [[u8; 16]; BATCH],
        extra: &mut [[u8; 16]; K],
        table: &TableAes,
    ) {
        let rounds = self.rounds;
        let schedule = self.inverse();
        let keys = &schedule.keys;
        let mut words = table.inverse_start(extra);
        let mut state = *blocks;
        transpose(&mut state);
        add(&mut state, &keys[rounds]);
        if rounds % 4 == 2 {
            swap_odd_rows(&mut state);
        }
        sbox::inverse(&mut state);
        for (step, (round, key)) in keys[..rounds].iter().enumerate().skip(1).rev().enumerate() {
            unmix(&mut state, round, key);
            sbox::inverse(&mut state);
            table.inverse_round(&mut words, step + 1);
        }
        table.inverse_finish(words, extra);
        add(&mut state, &keys[0]);
        unframe(&mut state, schedule.frame);
        transpose(&mut state);
        *blocks = state;
    }
}
