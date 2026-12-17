const CONSTANTS: [u32; 4] = [0x6170_7865, 0x3320_646e, 0x7962_2d32, 0x6b20_6574];
const LANES: usize = 16;
pub const BATCH: usize = 64 * LANES;
const GROUP: usize = 8;
const HALF: usize = GROUP / 2;

macro_rules! quarter {
    ($x:ident, $a:literal, $b:literal, $c:literal, $d:literal) => {
        $x[$a] = $x[$a].wrapping_add($x[$b]);
        $x[$d] = ($x[$d] ^ $x[$a]).rotate_left(16);
        $x[$c] = $x[$c].wrapping_add($x[$d]);
        $x[$b] = ($x[$b] ^ $x[$c]).rotate_left(12);
        $x[$a] = $x[$a].wrapping_add($x[$b]);
        $x[$d] = ($x[$d] ^ $x[$a]).rotate_left(8);
        $x[$c] = $x[$c].wrapping_add($x[$d]);
        $x[$b] = ($x[$b] ^ $x[$c]).rotate_left(7);
    };
}

macro_rules! double_round {
    ($x:ident) => {
        quarter!($x, 0, 4, 8, 12);
        quarter!($x, 1, 5, 9, 13);
        quarter!($x, 2, 6, 10, 14);
        quarter!($x, 3, 7, 11, 15);
        quarter!($x, 0, 5, 10, 15);
        quarter!($x, 1, 6, 11, 12);
        quarter!($x, 2, 7, 8, 13);
        quarter!($x, 3, 4, 9, 14);
    };
}

macro_rules! permute {
    ($state:expr, $counter:expr) => {{
        let mut start = $state;
        start[12] = $counter;
        let mut x = start;
        double_round!(x);
        double_round!(x);
        double_round!(x);
        double_round!(x);
        double_round!(x);
        double_round!(x);
        double_round!(x);
        double_round!(x);
        double_round!(x);
        double_round!(x);
        let out: [u32; 16] = std::array::from_fn(|i| x[i].wrapping_add(start[i]));
        out
    }};
}

macro_rules! quarter_pair {
    ($x:ident, $y:ident, $a:literal, $b:literal, $c:literal, $d:literal) => {
        $x[$a] = $x[$a].wrapping_add($x[$b]);
        $y[$a] = $y[$a].wrapping_add($y[$b]);
        $x[$d] = ($x[$d] ^ $x[$a]).rotate_left(16);
        $y[$d] = ($y[$d] ^ $y[$a]).rotate_left(16);
        $x[$c] = $x[$c].wrapping_add($x[$d]);
        $y[$c] = $y[$c].wrapping_add($y[$d]);
        $x[$b] = ($x[$b] ^ $x[$c]).rotate_left(12);
        $y[$b] = ($y[$b] ^ $y[$c]).rotate_left(12);
        $x[$a] = $x[$a].wrapping_add($x[$b]);
        $y[$a] = $y[$a].wrapping_add($y[$b]);
        $x[$d] = ($x[$d] ^ $x[$a]).rotate_left(8);
        $y[$d] = ($y[$d] ^ $y[$a]).rotate_left(8);
        $x[$c] = $x[$c].wrapping_add($x[$d]);
        $y[$c] = $y[$c].wrapping_add($y[$d]);
        $x[$b] = ($x[$b] ^ $x[$c]).rotate_left(7);
        $y[$b] = ($y[$b] ^ $y[$c]).rotate_left(7);
    };
}

macro_rules! double_round_pair {
    ($x:ident, $y:ident) => {
        quarter_pair!($x, $y, 0, 4, 8, 12);
        quarter_pair!($x, $y, 1, 5, 9, 13);
        quarter_pair!($x, $y, 2, 6, 10, 14);
        quarter_pair!($x, $y, 3, 7, 11, 15);
        quarter_pair!($x, $y, 0, 5, 10, 15);
        quarter_pair!($x, $y, 1, 6, 11, 12);
        quarter_pair!($x, $y, 2, 7, 8, 13);
        quarter_pair!($x, $y, 3, 4, 9, 14);
    };
}

macro_rules! permute_pair {
    ($state:expr, $first:expr, $second:expr) => {{
        let mut low = $state;
        low[12] = $first;
        let mut high = $state;
        high[12] = $second;
        let mut x = low;
        let mut y = high;
        double_round_pair!(x, y);
        double_round_pair!(x, y);
        double_round_pair!(x, y);
        double_round_pair!(x, y);
        double_round_pair!(x, y);
        double_round_pair!(x, y);
        double_round_pair!(x, y);
        double_round_pair!(x, y);
        double_round_pair!(x, y);
        double_round_pair!(x, y);
        let out: [[u32; 2]; 16] =
            std::array::from_fn(|i| [x[i].wrapping_add(low[i]), y[i].wrapping_add(high[i])]);
        out
    }};
}

#[derive(Clone)]
pub struct ChaCha20 {
    state: [u32; 16],
}

impl ChaCha20 {
    #[must_use]
    pub fn new(key: &[u8; 32], nonce: &[u8; 12]) -> ChaCha20 {
        let mut state = [0; 16];
        state[..4].copy_from_slice(&CONSTANTS);
        for (word, chunk) in state[4..12].iter_mut().zip(key.as_chunks::<4>().0) {
            *word = u32::from_le_bytes(*chunk);
        }
        for (word, chunk) in state[13..].iter_mut().zip(nonce.as_chunks::<4>().0) {
            *word = u32::from_le_bytes(*chunk);
        }
        ChaCha20 { state }
    }

    #[must_use]
    pub fn block(&self, counter: u32) -> [u8; 64] {
        let words = permute!(self.state, counter);
        let mut out = [0; 64];
        for (chunk, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(words) {
            *chunk = word.to_le_bytes();
        }
        out
    }

    #[inline(never)]
    fn stream(&self, counter: u32, count: usize, keys: &mut [[u32; LANES]; 16]) {
        let count = count.min(LANES);
        let grouped = if cfg!(target_arch = "aarch64") {
            count / GROUP * GROUP
        } else {
            0
        };
        for at in (0..grouped).step_by(GROUP) {
            let first = counter.wrapping_add(at as u32);
            let mut group = [[0; GROUP]; 16];
            for lane in 0..HALF {
                let words = permute_pair!(
                    self.state,
                    first.wrapping_add(lane as u32),
                    first.wrapping_add((lane + HALF) as u32)
                );
                for (row, [low, high]) in group.iter_mut().zip(words) {
                    row[lane] = low;
                    row[lane + HALF] = high;
                }
            }
            for (row, group) in keys.iter_mut().zip(group) {
                row[at..at + GROUP].copy_from_slice(&group);
            }
        }
        for lane in grouped..count {
            let words = permute!(self.state, counter.wrapping_add(lane as u32));
            for (row, word) in keys.iter_mut().zip(words) {
                row[lane] = word;
            }
        }
    }

    pub fn xor(&self, counter: u32, input: &[u8], output: &mut [u8]) {
        let mut keys = [[0; LANES]; 16];
        let mut counter = counter;
        for (batch, target) in input.chunks(BATCH).zip(output.chunks_mut(BATCH)) {
            let count = batch.len().div_ceil(64);
            self.stream(counter, count, &mut keys);
            let (whole, tail) = batch.as_chunks::<64>();
            let (into, rest) = target.as_chunks_mut::<64>();
            for (lane, (block, out)) in whole.iter().zip(into.iter_mut()).enumerate() {
                let words = block.as_chunks::<4>().0;
                for ((word, out), row) in words.iter().zip(out.as_chunks_mut::<4>().0).zip(&keys) {
                    *out = (u32::from_le_bytes(*word) ^ row[lane]).to_le_bytes();
                }
            }
            let lane = whole.len();
            for (at, (byte, out)) in tail.iter().zip(rest).enumerate() {
                *out = byte ^ keys[at / 4][lane].to_le_bytes()[at % 4];
            }
            counter = counter.wrapping_add(count as u32);
        }
    }

    pub fn apply(&self, counter: u32, data: &mut [u8]) {
        let mut keys = [[0; LANES]; 16];
        let mut counter = counter;
        for batch in data.chunks_mut(BATCH) {
            let count = batch.len().div_ceil(64);
            self.stream(counter, count, &mut keys);
            let (whole, tail) = batch.as_chunks_mut::<64>();
            for (lane, block) in whole.iter_mut().enumerate() {
                for (word, row) in block.as_chunks_mut::<4>().0.iter_mut().zip(&keys) {
                    *word = (u32::from_le_bytes(*word) ^ row[lane]).to_le_bytes();
                }
            }
            let lane = whole.len();
            for (at, byte) in tail.iter_mut().enumerate() {
                *byte ^= keys[at / 4][lane].to_le_bytes()[at % 4];
            }
            counter = counter.wrapping_add(count as u32);
        }
    }
}

#[must_use]
pub fn block(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> [u8; 64] {
    ChaCha20::new(key, nonce).block(counter)
}

pub fn xor_stream(key: &[u8; 32], counter: u32, nonce: &[u8; 12], data: &mut [u8]) {
    ChaCha20::new(key, nonce).apply(counter, data);
}
