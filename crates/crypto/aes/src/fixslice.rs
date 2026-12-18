use core::array::{from_fn, from_mut};
use core::ops::{BitAnd, BitOr, BitXor, Not};
use std::sync::OnceLock;

use crate::sbox;
use crate::table::{Columns, TableAes, expand_key};
use crate::{sliced, wide};

pub(crate) const BATCH: usize = 8;

const MAX_ROUNDS: usize = 14;

const LANES: usize = 16;

type Lanes = [u8; LANES];

pub(crate) type State = [Lanes; 8];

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
fn sub_bytes(state: &mut State) {
    let mut planes = state.map(|lanes| lanes.map(Lane));
    sbox::forward(&mut planes);
    *state = planes.map(|lanes| lanes.map(|Lane(byte)| byte));
}

#[inline]
fn sub_bytes_two(states: &mut [State; 2]) {
    let mut planes: [[Lane; 2 * LANES]; 8] =
        from_fn(|bit| from_fn(|lane| Lane(states[lane / LANES][bit][lane % LANES])));
    sbox::forward(&mut planes);
    for (bit, plane) in planes.iter().enumerate() {
        for (lane, Lane(byte)) in plane.iter().enumerate() {
            states[lane / LANES][bit][lane % LANES] = *byte;
        }
    }
}

#[derive(Clone, Copy)]
struct Lane(u8);

impl BitAnd for Lane {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}

impl BitOr for Lane {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitXor for Lane {
    type Output = Self;

    fn bitxor(self, other: Self) -> Self {
        Self(self.0 ^ other.0)
    }
}

impl Not for Lane {
    type Output = Self;

    fn not(self) -> Self {
        Self(!self.0)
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
fn mix<const BACK: usize, const TWICE: usize, const N: usize>(
    states: &mut [State; N],
    key: &State,
) {
    for state in states {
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
}

macro_rules! shuffled_lanes {
    ($lanes:ident, $index:ident) => {
        [
            $lanes[$index[0]],
            $lanes[$index[1]],
            $lanes[$index[2]],
            $lanes[$index[3]],
            $lanes[$index[4]],
            $lanes[$index[5]],
            $lanes[$index[6]],
            $lanes[$index[7]],
            $lanes[$index[8]],
            $lanes[$index[9]],
            $lanes[$index[10]],
            $lanes[$index[11]],
            $lanes[$index[12]],
            $lanes[$index[13]],
            $lanes[$index[14]],
            $lanes[$index[15]],
        ]
    };
}

macro_rules! shuffled_planes {
    ($state:expr, $columns:expr, $rows:expr) => {{
        let index = const { shuffled($columns, $rows, ALL_ROWS) };
        let [s0, s1, s2, s3, s4, s5, s6, s7] = &$state;
        [
            shuffled_lanes!(s0, index),
            shuffled_lanes!(s1, index),
            shuffled_lanes!(s2, index),
            shuffled_lanes!(s3, index),
            shuffled_lanes!(s4, index),
            shuffled_lanes!(s5, index),
            shuffled_lanes!(s6, index),
            shuffled_lanes!(s7, index),
        ]
    }};
}

fn inverse_round<const BACK: usize, const TWICE: usize>(state: &mut State, key: &State) {
    let twice = shuffled_planes!(*state, TWICE, 2);
    for lane in 0..LANES {
        let [q0, q1, q2, q3, q4, q5, q6, q7] = from_fn(|bit| state[bit][lane] ^ twice[bit][lane]);
        let quadrupled = [q6, q6 ^ q7, q0 ^ q7, q1 ^ q6, q2 ^ q6 ^ q7, q3 ^ q7, q4, q5];
        for (plane, byte) in state.iter_mut().zip(quadrupled) {
            plane[lane] ^= byte;
        }
    }
    let rotated = shuffled_planes!(*state, 0, 1);
    let mut pair = shuffled_planes!(*state, BACK, 0);
    add(&mut pair, &rotated);
    let twice = shuffled_planes!(pair, TWICE, 2);
    for lane in 0..LANES {
        let [p0, p1, p2, p3, p4, p5, p6, p7] = from_fn(|bit| pair[bit][lane]);
        let doubled = [p7, p0 ^ p7, p1, p2 ^ p7, p3 ^ p7, p4, p5, p6];
        for (bit, plane) in state.iter_mut().enumerate() {
            plane[lane] = rotated[bit][lane] ^ doubled[bit] ^ twice[bit][lane] ^ key[bit][lane];
        }
    }
}

#[inline]
fn unmix(state: &mut State, round: usize, key: &State) {
    match round % 4 {
        1 => inverse_round::<3, 2>(state, key),
        2 => inverse_round::<2, 0>(state, key),
        3 => inverse_round::<1, 2>(state, key),
        _ => inverse_round::<0, 0>(state, key),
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
    let placement = PLACEMENTS[FRAMES[2]][2];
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

#[inline]
fn place(key: &Lanes, frame: usize, shifts: usize) -> State {
    let placed = PLACEMENTS[frame % 4][shifts % 4].map(|index| key[usize::from(index) % LANES]);
    let (halves, _) = placed.as_chunks::<8>();
    let halves = [0, 1].map(|half| u64::from_le_bytes(halves[half]));
    from_fn(|bit| {
        let [low, high] = halves.map(|half| ((half >> bit) & 0x0101_0101_0101_0101) * 0xff);
        let mut plane = [0; LANES];
        plane[..8].copy_from_slice(&low.to_le_bytes());
        plane[8..].copy_from_slice(&high.to_le_bytes());
        plane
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
    wide: OnceLock<Box<[wide::Key; MAX_ROUNDS + 1]>>,
    sliced: OnceLock<Box<[sliced::Key]>>,
}

const fn frames() -> [usize; MAX_ROUNDS + 1] {
    let mut frames = [0; MAX_ROUNDS + 1];
    let mut step = 1;
    while step <= MAX_ROUNDS {
        frames[step] = (frames[step - 1] + 4 - step % 4) % 4;
        step += 1;
    }
    frames
}

const FRAMES: [usize; MAX_ROUNDS + 1] = frames();

impl RoundKeys {
    #[inline]
    pub(crate) fn new(key: &[u8]) -> Option<Self> {
        let (rounds, words) = expand_key(key, sbox::sub_word)?;
        let (round_words, _) = words.as_chunks::<4>();
        let bytes: [Lanes; MAX_ROUNDS + 1] = from_fn(|round| {
            let fold = if round == 0 { 0 } else { 0x63 };
            from_fn(|lane| round_words[round][lane / 4].to_le_bytes()[lane % 4] ^ fold)
        });
        let masked = |round: usize, mask: u8| bytes[round].map(|byte| byte ^ mask);
        let encrypt = Schedule {
            keys: from_fn(|round| match round {
                0 => place(&masked(0, sbox::INPUT_MASK), 0, 0),
                _ if round < rounds => place(
                    &masked(round, sbox::INPUT_MASK ^ sbox::OUTPUT_MASK),
                    FRAMES[round],
                    round % 4,
                ),
                _ if round == rounds => {
                    place(&masked(round, sbox::OUTPUT_MASK), FRAMES[rounds - 1], 0)
                }
                _ => State::default(),
            }),
            frame: FRAMES[rounds - 1],
        };
        Some(Self {
            rounds,
            bytes,
            encrypt,
            decrypt: OnceLock::new(),
            wide: OnceLock::new(),
            sliced: OnceLock::new(),
        })
    }

    #[inline]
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
        for (round, key) in keys[..=rounds].iter().enumerate().skip(1) {
            sub_bytes(&mut state);
            if round == rounds {
                break;
            }
            match round % 4 {
                1 => mix::<3, 2, 1>(from_mut(&mut state), key),
                2 => mix::<2, 0, 1>(from_mut(&mut state), key),
                3 => mix::<1, 2, 1>(from_mut(&mut state), key),
                _ => mix::<0, 0, 1>(from_mut(&mut state), key),
            }
        }
        if rounds % 4 == 2 {
            swap_odd_rows(&mut state);
        }
        add(&mut state, &keys[rounds]);
        unframe(&mut state, self.encrypt.frame);
        transpose(&mut state);
        *blocks = state;
    }

    pub(crate) fn encrypt_two(&self, blocks: &mut [[u8; 16]; 2 * BATCH]) {
        let rounds = self.rounds;
        let keys = &self.encrypt.keys;
        let (halves, _) = blocks.as_chunks_mut::<BATCH>();
        let mut states: [State; 2] = from_fn(|half| halves[half]);
        for state in &mut states {
            transpose(state);
            add(state, &keys[0]);
        }
        for (round, key) in keys[..=rounds].iter().enumerate().skip(1) {
            sub_bytes_two(&mut states);
            if round == rounds {
                break;
            }
            match round % 4 {
                1 => mix::<3, 2, 2>(&mut states, key),
                2 => mix::<2, 0, 2>(&mut states, key),
                3 => mix::<1, 2, 2>(&mut states, key),
                _ => mix::<0, 0, 2>(&mut states, key),
            }
        }
        for state in &mut states {
            if rounds % 4 == 2 {
                swap_odd_rows(state);
            }
            add(state, &keys[rounds]);
            unframe(state, self.encrypt.frame);
            transpose(state);
        }
        for (half, state) in halves.iter_mut().zip(states) {
            *half = state;
        }
    }

    fn wide_keys(&self) -> &[wide::Key] {
        &self
            .wide
            .get_or_init(|| Box::new(self.encrypt.keys.each_ref().map(wide::spread)))
            [..=self.rounds]
    }

    pub(crate) fn encrypt_wide(&self, blocks: &mut [[u8; 16]; wide::BLOCKS]) {
        wide::encrypt(self.wide_keys(), self.encrypt.frame, blocks);
    }

    pub(crate) fn encrypt_pair(&self, blocks: &mut [[u8; 16]; 2 * wide::BLOCKS]) {
        wide::encrypt_pair(self.wide_keys(), self.encrypt.frame, blocks);
    }

    fn sliced_keys(&self) -> &[sliced::Key] {
        self.sliced.get_or_init(|| {
            let rounds = self.rounds;
            self.bytes[..=rounds]
                .iter()
                .enumerate()
                .map(|(round, bytes)| {
                    let mask = match round {
                        0 => sbox::INPUT_MASK,
                        _ if round < rounds => sbox::INPUT_MASK ^ sbox::OUTPUT_MASK,
                        _ => sbox::OUTPUT_MASK,
                    };
                    sliced::Key::new(bytes.map(|byte| byte ^ mask))
                })
                .collect()
        })
    }

    pub(crate) fn sliced_head(&self, nonce: &[u8; 12], first: u32) -> sliced::Head {
        sliced::head(self.sliced_keys(), nonce, first)
    }

    pub(crate) fn encrypt_sliced(
        &self,
        head: &sliced::Head,
        first: u32,
        blocks: &mut [[u8; 16]; sliced::BLOCKS],
    ) {
        sliced::encrypt_counters(self.sliced_keys(), head, first, blocks);
    }

    pub(crate) fn counter_head(&self, nonce: &[u8; 12]) -> wide::Head {
        wide::head(self.wide_keys(), nonce)
    }

    pub(crate) fn encrypt_counters(
        &self,
        head: &wide::Head,
        first: u32,
        blocks: &mut [[u8; 16]; wide::BLOCKS],
    ) {
        wide::encrypt_counters(self.wide_keys(), self.encrypt.frame, head, first, blocks);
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
        for round in (0..rounds).rev() {
            sbox::inverse(&mut state);
            if round > 0 {
                unmix(&mut state, round, &keys[round]);
            }
        }
        add(&mut state, &keys[0]);
        unframe(&mut state, schedule.frame);
        transpose(&mut state);
        *blocks = state;
    }

    pub(crate) fn encrypt_pair_with<const K: usize>(
        &self,
        first: &mut [[u8; 16]; BATCH],
        second: &mut [[u8; 16]; BATCH],
        extra: &mut [[u8; 16]; K],
        table: &TableAes,
    ) {
        let mut words = table.start_split(extra);
        let rounds = self.rounds;
        let keys = &self.encrypt.keys;
        let mut a = *first;
        let mut b = *second;
        transpose(&mut a);
        transpose(&mut b);
        add(&mut a, &keys[0]);
        add(&mut b, &keys[0]);
        for (round, key) in keys[..rounds].iter().enumerate().skip(1) {
            sbox::forward(&mut a);
            sbox::forward(&mut b);
            match round % 4 {
                1 => {
                    mix::<3, 2, 1>(from_mut(&mut a), key);
                    mix::<3, 2, 1>(from_mut(&mut b), key);
                }
                2 => {
                    mix::<2, 0, 1>(from_mut(&mut a), key);
                    mix::<2, 0, 1>(from_mut(&mut b), key);
                }
                3 => {
                    mix::<1, 2, 1>(from_mut(&mut a), key);
                    mix::<1, 2, 1>(from_mut(&mut b), key);
                }
                _ => {
                    mix::<0, 0, 1>(from_mut(&mut a), key);
                    mix::<0, 0, 1>(from_mut(&mut b), key);
                }
            }
            words.round(table, round);
        }
        sbox::forward(&mut a);
        sbox::forward(&mut b);
        words.finish(table, extra);
        for state in [&mut a, &mut b] {
            if rounds % 4 == 2 {
                swap_odd_rows(state);
            }
            add(state, &keys[rounds]);
            unframe(state, self.encrypt.frame);
            transpose(state);
        }
        *first = a;
        *second = b;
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
                *bytes = ((s[(group + 1) % 4] & EVEN_ROWS | s[(group + 3) % 4] & !EVEN_ROWS)
                    ^ u32::from_ne_bytes([sbox::INPUT_MASK; 4]))
                .to_le_bytes();
            }
            lanes
        });
        transpose(&mut state);
        self.encrypt_from::<3, K, _>(state, words, blocks, extra, table);
    }

    #[inline]
    fn encrypt_from<const FIRST: usize, const K: usize, L: Columns<K>>(
        &self,
        mut state: State,
        mut words: L,
        blocks: &mut [[u8; 16]; BATCH],
        extra: &mut [[u8; 16]; K],
        table: &TableAes,
    ) {
        let rounds = self.rounds;
        let keys = &self.encrypt.keys;
        for (round, key) in keys[..rounds].iter().enumerate().skip(FIRST) {
            sbox::forward(&mut state);
            match round % 4 {
                1 => mix::<3, 2, 1>(from_mut(&mut state), key),
                2 => mix::<2, 0, 1>(from_mut(&mut state), key),
                3 => mix::<1, 2, 1>(from_mut(&mut state), key),
                _ => mix::<0, 0, 1>(from_mut(&mut state), key),
            }
            words.round(table, round);
        }
        sbox::forward(&mut state);
        words.finish(table, extra);
        if rounds % 4 == 2 {
            swap_odd_rows(&mut state);
        }
        add(&mut state, &keys[rounds]);
        unframe(&mut state, self.encrypt.frame);
        transpose(&mut state);
        *blocks = state;
    }

    pub(crate) fn decrypt_pair_with<const K: usize>(
        &self,
        first: &mut [[u8; 16]; BATCH],
        second: &mut [[u8; 16]; BATCH],
        extra: &mut [[u8; 16]; K],
        table: &TableAes,
    ) {
        let rounds = self.rounds;
        let schedule = self.inverse();
        let keys = &schedule.keys;
        let mut words = table.inverse_start_split(extra);
        let mut a = *first;
        let mut b = *second;
        transpose(&mut a);
        transpose(&mut b);
        add(&mut a, &keys[rounds]);
        add(&mut b, &keys[rounds]);
        if rounds % 4 == 2 {
            swap_odd_rows(&mut a);
            swap_odd_rows(&mut b);
        }
        for round in (0..rounds).rev() {
            sbox::inverse(&mut a);
            sbox::inverse(&mut b);
            if round > 0 {
                unmix(&mut a, round, &keys[round]);
                unmix(&mut b, round, &keys[round]);
                table.inverse_round_split(&mut words, rounds - round);
            }
        }
        table.inverse_finish_split(&words, extra);
        for state in [&mut a, &mut b] {
            add(state, &keys[0]);
            unframe(state, schedule.frame);
            transpose(state);
        }
        *first = a;
        *second = b;
    }
}
